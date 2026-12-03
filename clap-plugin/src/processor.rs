//! Audio-thread state: the polyphonic synth, the host-synced sequencer and
//! the parameter values the audio thread currently uses.
//!
//! Everything here is safe Rust. The FFI layer decodes raw CLAP events into
//! [`HostEvent`]s or addressed note events and splits each block at event times;
//! this module never
//! allocates, locks or panics after [`Processor::new`].
//! Host notes retain their address and voice generation in a fixed table,
//! including during sustain and release tails. Sequencer releases carry
//! their own generations, so the two sources cannot release each other's notes.

use crate::params::{build_patch, ParamId, ParamStore, ParamValues, POLYPHONY};
use crate::sequencer::{HostSequencer, TransportInfo};
use shelloop::{
    protect_master, CompiledSynthPatch, EngineCommand, Pattern, RealtimeSynth, VoiceId,
};

/// A host event decoded from the CLAP event list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HostEvent {
    /// CLAP note-on. `channel`/`key` of -1 are wildcards (ignored for note-on).
    NoteOn {
        channel: i16,
        key: i16,
        velocity: f64,
    },
    NoteOff {
        channel: i16,
        key: i16,
    },
    Choke {
        channel: i16,
        key: i16,
    },
    /// Raw MIDI 1.0 bytes.
    Midi([u8; 3]),
    ParamValue {
        id: u32,
        value: f64,
    },
    Transport(Option<TransportInfo>),
}

/// Full CLAP input-note address. Only port zero exists; -1 is the sole
/// wildcard. Kept separate from the public compatibility event variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NoteAddress {
    port: i16,
    channel: i16,
    key: i16,
    note_id: i32,
}

impl NoteAddress {
    pub(crate) fn new(port: i16, channel: i16, key: i16, note_id: i32) -> Option<Self> {
        if !(-1..=0).contains(&port)
            || !(-1..=15).contains(&channel)
            || !(-1..=127).contains(&key)
            || note_id < -1
        {
            return None;
        }
        Some(Self {
            port,
            channel,
            key,
            note_id,
        })
    }

    fn matches(self, voice: Self) -> bool {
        (self.port == -1 || self.port == voice.port)
            && (self.channel == -1 || self.channel == voice.channel)
            && (self.key == -1 || self.key == voice.key)
            && (self.note_id == -1 || self.note_id == voice.note_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum NoteAction {
    On(f64),
    Off,
    Choke,
}

#[derive(Debug, Clone, Copy)]
struct HostVoice {
    address: NoteAddress,
    voice_id: VoiceId,
    key_held: bool,
}

/// Master-volume smoothing time constant.
const MASTER_SMOOTHING_SECS: f32 = 0.005;

#[derive(Debug)]
pub struct Processor {
    sample_rate: f32,
    synth: RealtimeSynth,
    sequencer: HostSequencer,
    values: ParamValues,
    patch_dirty: bool,
    /// One address per actual synth slot. The generation protects entries
    /// whose slot was subsequently stolen by another host or sequencer note.
    host_voices: [Option<HostVoice>; POLYPHONY],
    master: f32,
    master_coeff: f32,
}

impl Processor {
    /// Build at the host sample rate. Allocates; call from `activate`.
    pub fn new(sample_rate: f64, values: ParamValues, pattern: &Pattern) -> Result<Self, String> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err("sample rate must be finite and positive".into());
        }
        let rate = sample_rate as f32;
        let patch = build_patch(&values, rate);
        let synth = RealtimeSynth::new_with_patch(rate, patch, POLYPHONY)?;
        let mut sequencer = HostSequencer::new(pattern, sample_rate)?;
        sequencer.set_enabled(values[ParamId::Sequencer.index()] >= 0.5, &mut |_| {});
        Ok(Self {
            sample_rate: rate,
            synth,
            sequencer,
            values,
            patch_dirty: false,
            host_voices: [None; POLYPHONY],
            master: values[ParamId::MasterVolume.index()] as f32,
            master_coeff: 1.0 - (-1.0 / (MASTER_SMOOTHING_SECS * rate)).exp(),
        })
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn active_voices(&self) -> usize {
        self.synth.active_voice_count()
    }

    pub fn sequencer(&self) -> &HostSequencer {
        &self.sequencer
    }

    /// Adopt values on the audio thread after a state load or parameter flush.
    pub fn sync_params(&mut self, values: ParamValues) {
        self.values = values;
        self.patch_dirty = true;
        // Disabling the sequencer releases notes using the new envelope.
        self.apply_pending_patch();
        let synth = &mut self.synth;
        self.sequencer.set_enabled_tracked(
            values[ParamId::Sequencer.index()] >= 0.5,
            &mut |command, voice_id| sequencer_command(synth, command, voice_id),
        );
    }

    pub fn handle(&mut self, event: HostEvent, store: &ParamStore) {
        self.prune_finished_notes();
        // Batch adjacent parameter changes, but commit them before the next
        // note, sustain or transport event. ADSR timing is captured when a
        // voice starts or releases, not when its first sample is rendered.
        if !matches!(event, HostEvent::ParamValue { .. }) {
            self.apply_pending_patch();
        }
        match event {
            HostEvent::NoteOn {
                channel,
                key,
                velocity,
            } => {
                if let (Some(channel), Some(key)) = (exact_channel(channel), exact_key(key)) {
                    if velocity.is_finite() && velocity > 0.0 {
                        self.note_on(channel, key, velocity.min(1.0) as f32);
                    }
                }
            }
            HostEvent::NoteOff { channel, key } => self.release_matching(channel, key),
            HostEvent::Choke { channel, key } => {
                if channel == -1 && key == -1 {
                    self.panic();
                } else if let Some(address) = NoteAddress::new(0, channel, key, -1) {
                    self.choke_address(address);
                }
            }
            HostEvent::Midi(data) => self.handle_midi(data),
            HostEvent::ParamValue { id, value } => self.set_param(id, value, store),
            HostEvent::Transport(info) => {
                let synth = &mut self.synth;
                self.sequencer.sync_tracked(info, &mut |command, voice_id| {
                    sequencer_command(synth, command, voice_id)
                });
            }
        }
    }

    /// Native CLAP notes retain the complete address while the existing
    /// public HostEvent constructors keep their key-based compatibility API.
    pub(crate) fn handle_note(&mut self, action: NoteAction, address: NoteAddress) {
        self.prune_finished_notes();
        self.apply_pending_patch();
        match action {
            NoteAction::On(velocity) => {
                if address.port == 0
                    && address.channel >= 0
                    && address.key >= 0
                    && velocity.is_finite()
                    && (0.0..=1.0).contains(&velocity)
                {
                    // A native zero-velocity note is a valid, silent voice;
                    // only raw MIDI interprets zero velocity as note-off.
                    self.start_host_note(address, velocity as f32);
                }
            }
            NoteAction::Off => self.release_address(address),
            NoteAction::Choke => {
                if address.channel == -1 && address.key == -1 && address.note_id == -1 {
                    // Preserve the plugin-wide panic for an explicit all-note
                    // choke. An identified or otherwise scoped choke is local.
                    self.panic();
                } else {
                    self.choke_address(address);
                }
            }
        }
    }

    fn note_on(&mut self, channel: u8, key: u8, velocity: f32) {
        let address = NoteAddress {
            port: 0,
            channel: i16::from(channel),
            key: i16::from(key),
            note_id: -1,
        };
        // Preserve the MIDI/legacy key-retrigger policy. Native CLAP note
        // events use start_host_note directly and can overlap at one key.
        self.release_address(address);
        self.start_host_note(address, velocity);
    }

    fn start_host_note(&mut self, address: NoteAddress, velocity: f32) {
        if let Ok(voice_id) =
            self.synth
                .start_note(address.channel as u8, address.key as u8, velocity)
        {
            self.host_voices[usize::from(voice_id.slot)] = Some(HostVoice {
                address,
                voice_id,
                key_held: true,
            });
        }
    }

    fn release_matching(&mut self, channel: i16, key: i16) {
        if let Some(address) = NoteAddress::new(0, channel, key, -1) {
            self.release_address(address);
        }
    }

    fn release_address(&mut self, address: NoteAddress) {
        for voice in self.host_voices.iter_mut().flatten() {
            if voice.key_held && address.matches(voice.address) {
                voice.key_held = false;
                self.synth.release_voice(voice.voice_id);
            }
        }
    }

    fn choke_address(&mut self, address: NoteAddress) {
        for slot in &mut self.host_voices {
            if let Some(voice) = slot.filter(|voice| address.matches(voice.address)) {
                self.synth.choke_voice(voice.voice_id);
                *slot = None;
            }
        }
    }

    fn prune_finished_notes(&mut self) {
        for slot in &mut self.host_voices {
            if slot.is_some_and(|voice| !self.synth.voice_is_alive(voice.voice_id)) {
                *slot = None;
            }
        }
    }

    fn handle_midi(&mut self, data: [u8; 3]) {
        let channel = data[0] & 0x0F;
        let a = data[1] & 0x7F;
        let b = data[2] & 0x7F;
        match data[0] & 0xF0 {
            0x90 if b > 0 => self.note_on(channel, a, f32::from(b) / 127.0),
            0x80 | 0x90 => self.release_matching(i16::from(channel), i16::from(a)),
            0xB0 => match a {
                64 => self.synth.handle(EngineCommand::Sustain {
                    channel,
                    enabled: b >= 64,
                }),
                1 => self.synth.handle(EngineCommand::ModWheel {
                    value: f32::from(b) / 127.0,
                }),
                120 | 123 => self.panic(),
                _ => {}
            },
            _ => {}
        }
    }

    fn set_param(&mut self, raw_id: u32, value: f64, store: &ParamStore) {
        let Some(id) = ParamId::from_raw(raw_id) else {
            return;
        };
        let Some(value) = id.spec().sanitize(value) else {
            return;
        };
        store.set(id, value);
        self.values[id.index()] = value;
        match id {
            ParamId::Sequencer => {
                // This parameter can itself release notes at this timestamp.
                self.apply_pending_patch();
                let synth = &mut self.synth;
                self.sequencer
                    .set_enabled_tracked(value >= 0.5, &mut |command, voice_id| {
                        sequencer_command(synth, command, voice_id)
                    });
            }
            ParamId::MasterVolume => {}
            _ => self.patch_dirty = true,
        }
    }

    /// Stop every voice and forget held and sequenced notes.
    pub fn panic(&mut self) {
        self.synth.handle(EngineCommand::Panic);
        self.sequencer.clear();
        self.host_voices = [None; POLYPHONY];
    }

    /// Release sequencer notes (processing stopped).
    pub fn release_sequencer(&mut self) {
        self.apply_pending_patch();
        let synth = &mut self.synth;
        self.sequencer
            .release_all_tracked(&mut |command, voice_id| {
                sequencer_command(synth, command, voice_id)
            });
    }

    fn apply_pending_patch(&mut self) {
        if !self.patch_dirty {
            return;
        }
        self.patch_dirty = false;
        let patch = build_patch(&self.values, self.sample_rate);
        // build_patch clamps every field, so this cannot fail in practice;
        // if it ever did, the change is ignored and the old patch stays.
        if let Ok(compiled) = CompiledSynthPatch::new(self.sample_rate, patch) {
            self.synth.apply_patch(compiled);
        }
    }

    /// Render `frames` samples, passing each finished mono sample (already
    /// through `protect_master`) to `write` with its index.
    pub fn render(&mut self, frames: std::ops::Range<usize>, mut write: impl FnMut(usize, f32)) {
        self.apply_pending_patch();
        let target = self.values[ParamId::MasterVolume.index()] as f32;
        for frame in frames {
            let synth = &mut self.synth;
            self.sequencer
                .tick_tracked(&mut |command, voice_id| sequencer_command(synth, command, voice_id));
            let sample = self.synth.next_sample();
            self.master += (target - self.master) * self.master_coeff;
            write(frame, protect_master(sample * self.master));
        }
        self.prune_finished_notes();
    }
}

/// Bind each sequencer onset to its real voice and release that generation
/// later, even when the host plays the same channel/key or steals its slot.
fn sequencer_command(
    synth: &mut RealtimeSynth,
    command: EngineCommand,
    voice_id: Option<VoiceId>,
) -> Option<VoiceId> {
    match command {
        EngineCommand::NoteOn {
            channel,
            note,
            velocity,
        } => synth.start_note(channel, note, velocity).ok(),
        EngineCommand::NoteOff { .. } => {
            if let Some(voice_id) = voice_id {
                synth.release_voice(voice_id);
            }
            None
        }
        _ => {
            synth.handle(command);
            None
        }
    }
}

fn exact_channel(channel: i16) -> Option<u8> {
    u8::try_from(channel).ok().filter(|channel| *channel < 16)
}

fn exact_key(key: i16) -> Option<u8> {
    u8::try_from(key).ok().filter(|key| *key < 128)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::default_values;

    fn processor() -> Processor {
        let pattern = shelloop::parse_pattern_json(crate::BUNDLED_PATTERN_JSON).unwrap();
        Processor::new(48_000.0, default_values(), &pattern).unwrap()
    }

    fn render(processor: &mut Processor, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames];
        processor.render(0..frames, |index, sample| out[index] = sample);
        out
    }

    #[test]
    fn wildcard_note_off_releases_everything() {
        let store = ParamStore::default();
        let mut p = processor();
        for key in [60, 64, 67] {
            p.handle(
                HostEvent::NoteOn {
                    channel: 0,
                    key,
                    velocity: 0.8,
                },
                &store,
            );
        }
        assert_eq!(p.active_voices(), 3);
        p.handle(
            HostEvent::NoteOff {
                channel: -1,
                key: -1,
            },
            &store,
        );
        render(&mut p, 48_000);
        assert_eq!(p.active_voices(), 0);
    }

    #[test]
    fn repeated_note_on_does_not_orphan_voices() {
        let store = ParamStore::default();
        let mut p = processor();
        for _ in 0..3 {
            p.handle(HostEvent::Midi([0x90, 60, 100]), &store);
        }
        p.handle(HostEvent::Midi([0x80, 60, 0]), &store);
        render(&mut p, 48_000);
        assert_eq!(p.active_voices(), 0);
    }

    #[test]
    fn sustain_pedal_holds_until_released() {
        let store = ParamStore::default();
        let mut p = processor();
        p.handle(HostEvent::Midi([0xB0, 64, 127]), &store);
        p.handle(HostEvent::Midi([0x90, 60, 100]), &store);
        p.handle(HostEvent::Midi([0x90, 60, 0]), &store);
        render(&mut p, 24_000);
        assert_eq!(p.active_voices(), 1);
        p.handle(HostEvent::Midi([0xB0, 64, 0]), &store);
        render(&mut p, 48_000);
        assert_eq!(p.active_voices(), 0);
    }

    #[test]
    fn cc123_panics() {
        let store = ParamStore::default();
        let mut p = processor();
        p.handle(HostEvent::Midi([0x90, 60, 100]), &store);
        p.handle(HostEvent::Midi([0xB0, 123, 0]), &store);
        assert_eq!(p.active_voices(), 0);
        assert!(render(&mut p, 256).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn pending_release_patch_applies_before_releasing_sequencer() {
        let store = ParamStore::default();
        let mut p = processor();
        p.handle(
            HostEvent::ParamValue {
                id: ParamId::Sequencer.raw(),
                value: 1.0,
            },
            &store,
        );
        p.handle(
            HostEvent::Transport(Some(TransportInfo {
                playing: true,
                song_pos_beats: 0.0,
                tempo: 120.0,
            })),
            &store,
        );
        assert!(render(&mut p, 512).iter().any(|sample| sample.abs() > 0.01));
        p.handle(
            HostEvent::ParamValue {
                id: ParamId::AmpRelease.raw(),
                value: 0.0,
            },
            &store,
        );
        p.release_sequencer();
        assert!(render(&mut p, 512).iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn param_events_update_store_and_ignore_garbage() {
        let store = ParamStore::default();
        let mut p = processor();
        p.handle(
            HostEvent::ParamValue {
                id: ParamId::Cutoff.raw(),
                value: 500.0,
            },
            &store,
        );
        p.handle(
            HostEvent::ParamValue {
                id: ParamId::Cutoff.raw(),
                value: f64::NAN,
            },
            &store,
        );
        p.handle(
            HostEvent::ParamValue {
                id: 999,
                value: 1.0,
            },
            &store,
        );
        assert_eq!(store.get(ParamId::Cutoff), 500.0);
        render(&mut p, 16);
    }
}

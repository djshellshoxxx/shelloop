use crate::{
    CompiledPattern, EngineCommand, LockBoundary, ParameterLock, Pattern, PatternEvent,
    PatternScheduler,
};

const EVENT_BUFFER_CAPACITY: usize = 4096;
const PENDING_NOTE_OFF_CAPACITY: usize = 8192;
const CACHE_FRAMES: u32 = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingNoteOff {
    frame: u64,
    channel: u8,
    note: u8,
}

#[derive(Debug, Clone)]
pub struct LiveSequencer {
    scheduler: PatternScheduler,
    pattern: CompiledPattern,
    position_frame: u64,
    playing: bool,
    cache_start: u64,
    cache_end: u64,
    event_buffer: Vec<PatternEvent>,
    event_index: usize,
    pending_note_offs: Vec<PendingNoteOff>,
    boundary_buffer: Vec<LockBoundary>,
    boundary_index: usize,
}

impl LiveSequencer {
    pub const MAX_COMMANDS_PER_FRAME: usize = EVENT_BUFFER_CAPACITY + PENDING_NOTE_OFF_CAPACITY;

    pub fn new(
        sample_rate: u32,
        bpm: f64,
        steps_per_beat: u32,
        project_seed: u64,
        pattern: Pattern,
    ) -> Result<Self, String> {
        let pattern = CompiledPattern::from_pattern(&pattern)?;
        Ok(Self {
            scheduler: PatternScheduler::new(sample_rate, bpm, steps_per_beat, project_seed)?,
            pattern,
            position_frame: 0,
            playing: true,
            cache_start: 0,
            cache_end: 0,
            event_buffer: Vec::with_capacity(EVENT_BUFFER_CAPACITY),
            event_index: 0,
            pending_note_offs: Vec::with_capacity(PENDING_NOTE_OFF_CAPACITY),
            boundary_buffer: Vec::with_capacity(EVENT_BUFFER_CAPACITY),
            boundary_index: 0,
        })
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn position_frame(&self) -> u64 {
        self.position_frame
    }

    pub fn set_playing(&mut self, playing: bool) {
        if self.playing && !playing {
            self.pending_note_offs.clear();
        }
        self.playing = playing;
    }

    pub fn toggle_playing(&mut self) -> bool {
        self.set_playing(!self.playing);
        self.playing
    }

    /// Restart at beat zero while retaining the current tempo.
    pub fn restart(&mut self) {
        let mut clock = self.scheduler.clock();
        clock.restart();
        self.scheduler.set_clock(clock);
        self.position_frame = 0;
        self.playing = true;
        self.invalidate_cache();
    }

    pub fn replace_compiled_pattern(&mut self, pattern: CompiledPattern) {
        self.pattern = pattern;
        self.invalidate_cache();
    }

    pub fn fill_commands(&mut self, output: &mut Vec<EngineCommand>) {
        self.fill_commands_with_locks(output, &mut None);
    }

    /// Like [`fill_commands`](Self::fill_commands), also reporting the last
    /// parameter-lock step boundary that falls on this frame. Callers apply
    /// lock changes before handling the returned note commands, so locks
    /// always precede note-on at the same frame.
    pub fn fill_commands_with_locks(
        &mut self,
        output: &mut Vec<EngineCommand>,
        boundary: &mut Option<LockBoundary>,
    ) {
        output.clear();
        *boundary = None;
        if !self.playing {
            return;
        }

        self.ensure_cache();
        while let Some(next) = self.boundary_buffer.get(self.boundary_index) {
            if next.absolute_frame != self.position_frame {
                break;
            }
            *boundary = Some(*next);
            self.boundary_index += 1;
        }
        self.emit_note_offs(output);
        self.emit_note_ons(output);
        self.position_frame = self.position_frame.saturating_add(1);
    }

    /// Hand every scheduled note-off to `release` now and forget them, so a
    /// pattern swap releases sounding notes (with their envelopes) instead
    /// of cutting them.
    pub fn release_pending(&mut self, mut release: impl FnMut(EngineCommand)) {
        for pending in self.pending_note_offs.drain(..) {
            release(EngineCommand::NoteOff {
                channel: pending.channel,
                note: pending.note,
            });
        }
    }

    pub fn pattern(&self) -> &CompiledPattern {
        &self.pattern
    }

    /// Compiled locks for a zero-based step of the active pattern.
    pub fn step_locks(&self, step: usize) -> &[ParameterLock] {
        self.pattern.step_locks(step)
    }

    /// Move the playhead without emitting anything (used when a track joins
    /// a running engine).
    pub fn seek(&mut self, frame: u64) {
        self.position_frame = frame;
        self.invalidate_cache();
    }

    pub fn set_tempo(&mut self, bpm: f64) -> Result<(), String> {
        let mut clock = self.scheduler.clock();
        clock.set_bpm_at(bpm, self.position_frame)?;
        self.set_clock(clock);
        Ok(())
    }

    pub(crate) fn set_clock(&mut self, clock: crate::TempoClock) {
        let old = self.scheduler.clock();
        for pending in &mut self.pending_note_offs {
            pending.frame = clock
                .frame_at_beat(old.beat_at_frame(pending.frame))
                .max(self.position_frame);
        }
        self.scheduler.set_clock(clock);
        self.cache_start = 0;
        self.cache_end = 0;
        self.event_buffer.clear();
        self.event_index = 0;
        self.boundary_buffer.clear();
        self.boundary_index = 0;
    }

    pub fn frames_per_step(&self) -> f64 {
        self.scheduler.frames_per_step()
    }

    /// Beat index under the playhead, or `None` before the tempo origin.
    pub fn beat_index(&self) -> Option<u64> {
        self.scheduler.beat_index_at(self.position_frame)
    }

    /// Re-anchor the grid at `bpm` from `at_frame`. Pending note-offs are
    /// kept so no sounding note is stranded; only the lookahead cache is
    /// rebuilt. Events before `at_frame` are never re-emitted.
    pub fn retime(&mut self, bpm: f64, at_frame: u64) -> Result<(), String> {
        self.scheduler = self.scheduler.retimed(bpm, at_frame)?;
        self.cache_start = 0;
        self.cache_end = 0;
        self.event_buffer.clear();
        self.event_index = 0;
        self.boundary_buffer.clear();
        self.boundary_index = 0;
        Ok(())
    }

    fn invalidate_cache(&mut self) {
        self.cache_start = 0;
        self.cache_end = 0;
        self.event_buffer.clear();
        self.event_index = 0;
        self.boundary_buffer.clear();
        self.boundary_index = 0;
        self.pending_note_offs.clear();
    }

    fn ensure_cache(&mut self) {
        if self.position_frame >= self.cache_start && self.position_frame < self.cache_end {
            return;
        }

        self.cache_start =
            (self.position_frame / u64::from(CACHE_FRAMES)) * u64::from(CACHE_FRAMES);
        self.cache_end = self.cache_start.saturating_add(u64::from(CACHE_FRAMES));
        self.scheduler.schedule_compiled_block_into(
            &self.pattern,
            self.cache_start,
            CACHE_FRAMES,
            &mut self.event_buffer,
        );
        self.event_index = self
            .event_buffer
            .partition_point(|event| event.absolute_frame < self.position_frame);
        self.scheduler.schedule_lock_boundaries_into(
            &self.pattern,
            self.cache_start,
            CACHE_FRAMES,
            &mut self.boundary_buffer,
        );
        self.boundary_index = self
            .boundary_buffer
            .partition_point(|boundary| boundary.absolute_frame < self.position_frame);
    }

    fn emit_note_offs(&mut self, output: &mut Vec<EngineCommand>) {
        let mut index = self.pending_note_offs.len();
        while index > 0 {
            index -= 1;
            let pending = self.pending_note_offs[index];
            // An overdue release stays queued until a command slot is free;
            // dropping it could leave a synthesizer voice held forever.
            if pending.frame <= self.position_frame && output.len() < Self::MAX_COMMANDS_PER_FRAME {
                output.push(EngineCommand::NoteOff {
                    channel: pending.channel,
                    note: pending.note,
                });
                self.pending_note_offs.swap_remove(index);
            }
        }
    }

    fn emit_note_ons(&mut self, output: &mut Vec<EngineCommand>) {
        while let Some(event) = self.event_buffer.get(self.event_index) {
            if event.absolute_frame != self.position_frame {
                break;
            }

            // Never create an orphan note-off for a note-on that was dropped.
            // Likewise, do not start a note if its eventual release cannot
            // be tracked by the bounded pending-note-off queue.
            if output.len() < Self::MAX_COMMANDS_PER_FRAME
                && self.pending_note_offs.len() < PENDING_NOTE_OFF_CAPACITY
            {
                output.push(EngineCommand::NoteOn {
                    channel: event.channel,
                    note: event.note,
                    velocity: event.velocity,
                });
                self.pending_note_offs.push(PendingNoteOff {
                    frame: event
                        .absolute_frame
                        .saturating_add(u64::from(event.duration_frames)),
                    channel: event.channel,
                    note: event.note,
                });
            }
            self.event_index += 1;
        }
    }
}

#[cfg(test)]
mod capacity_regressions {
    use super::*;

    fn rig() -> LiveSequencer {
        let pattern = Pattern::new("capacity", 1, 0.0, 0, vec![None]).unwrap();
        LiveSequencer::new(48_000, 120.0, 4, 1, pattern).unwrap()
    }

    #[test]
    fn full_command_buffer_keeps_pending_note_off() {
        let mut seq = rig();
        seq.pending_note_offs.push(PendingNoteOff {
            frame: 0,
            channel: 0,
            note: 60,
        });
        let mut output = vec![
            EngineCommand::NoteOff {
                channel: 0,
                note: 1
            };
            LiveSequencer::MAX_COMMANDS_PER_FRAME
        ];
        seq.emit_note_offs(&mut output);
        assert_eq!(seq.pending_note_offs.len(), 1);
        output.clear();
        seq.emit_note_offs(&mut output);
        assert_eq!(seq.pending_note_offs.len(), 0);
        assert!(matches!(
            output.as_slice(),
            [EngineCommand::NoteOff { note: 60, .. }]
        ));
    }

    #[test]
    fn full_release_queue_prevents_new_note_on() {
        let mut seq = rig();
        seq.pending_note_offs.resize(
            PENDING_NOTE_OFF_CAPACITY,
            PendingNoteOff {
                frame: 999,
                channel: 0,
                note: 60,
            },
        );
        seq.event_buffer.push(PatternEvent {
            absolute_frame: 0,
            frame_offset: 0,
            channel: 0,
            note: 64,
            velocity: 1.0,
            duration_frames: 100,
            step_index: 0,
            ratchet_index: 0,
        });
        let mut output = Vec::new();
        seq.emit_note_ons(&mut output);
        assert!(output.is_empty());
        assert_eq!(seq.pending_note_offs.len(), PENDING_NOTE_OFF_CAPACITY);
    }
}

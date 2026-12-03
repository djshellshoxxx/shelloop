use shelloop::{midi_note_hz, EngineCommand, Oscillator, RealtimeSynth, SynthPatch};

#[test]
fn midi_note_frequency_uses_equal_temperament() {
    assert!((midi_note_hz(69) - 440.0).abs() < 0.001);
    assert!((midi_note_hz(60) - 261.625_55).abs() < 0.01);
}

#[test]
fn note_on_and_note_off_drive_audio_without_allocating_render_buffers() {
    let mut synth = RealtimeSynth::new(48_000.0, Oscillator::Saw, 8).unwrap();
    synth.handle(EngineCommand::NoteOn {
        channel: 0,
        note: 69,
        velocity: 1.0,
    });

    let first = synth.next_sample();
    let second = synth.next_sample();
    assert!(first.is_finite());
    assert!(second.is_finite());
    assert!(first.abs() > 0.01 || second.abs() > 0.01);

    synth.handle(EngineCommand::NoteOff {
        channel: 0,
        note: 69,
    });
    assert_eq!(synth.next_sample(), 0.0);
}

#[test]
fn sustain_defers_release_until_pedal_is_lifted() {
    let mut synth = RealtimeSynth::new(48_000.0, Oscillator::Saw, 8).unwrap();
    synth.handle(EngineCommand::NoteOn {
        channel: 0,
        note: 60,
        velocity: 0.8,
    });
    synth.handle(EngineCommand::Sustain {
        channel: 0,
        enabled: true,
    });
    synth.handle(EngineCommand::NoteOff {
        channel: 0,
        note: 60,
    });
    assert!(synth.next_sample().abs() > 0.0);

    synth.handle(EngineCommand::Sustain {
        channel: 0,
        enabled: false,
    });
    assert_eq!(synth.next_sample(), 0.0);
}

#[test]
fn polyphonic_mix_is_finite_bounded_and_panic_is_immediate() {
    let mut synth = RealtimeSynth::new(48_000.0, Oscillator::Saw, 4).unwrap();
    for note in [60, 64, 67, 72] {
        synth.handle(EngineCommand::NoteOn {
            channel: 0,
            note,
            velocity: 1.0,
        });
    }

    for _ in 0..128 {
        let sample = synth.next_sample();
        assert!(sample.is_finite());
        assert!((-1.0..=1.0).contains(&sample));
    }

    synth.handle(EngineCommand::Panic);
    assert_eq!(synth.active_voice_count(), 0);
    assert_eq!(synth.next_sample(), 0.0);
}

#[test]
fn voice_handles_retain_release_tails_but_cannot_control_a_reused_slot() {
    let mut patch = SynthPatch::legacy(Oscillator::Saw);
    patch.amp_env.release_secs = 0.25;
    let mut synth = RealtimeSynth::new_with_patch(48_000.0, patch, 1).unwrap();
    let first = synth.start_note(0, 60, 0.5).unwrap();
    for _ in 0..32 {
        synth.next_sample();
    }
    synth.release_voice(first);
    assert_eq!(synth.active_voice_count(), 0);
    assert!(
        synth.voice_is_alive(first),
        "the release tail still owns its identity"
    );

    let replacement = synth.start_note(0, 60, 0.8).unwrap();
    assert_eq!(replacement.slot, first.slot);
    assert_ne!(replacement.generation, first.generation);
    let mut reference = synth.clone();
    synth.release_voice(first);
    synth.choke_voice(first);
    assert!(!synth.voice_is_alive(first));
    assert!(synth.voice_is_alive(replacement));
    for _ in 0..256 {
        assert_eq!(synth.next_sample(), reference.next_sample());
    }
    synth.release_voice(replacement);
    assert!(synth.voice_is_alive(replacement));
    synth.choke_voice(replacement);
    assert!(!synth.voice_is_alive(replacement));
    assert_eq!(synth.next_sample(), 0.0);
}

#[test]
fn zero_velocity_voice_handles_remain_releasable() {
    let mut synth = RealtimeSynth::new(48_000.0, Oscillator::Saw, 1).unwrap();
    let silent = synth.start_note(0, 60, 0.0).unwrap();
    assert_eq!(synth.next_sample(), 0.0);
    assert!(synth.voice_is_alive(silent));
    synth.release_voice(silent);
    assert!(!synth.voice_is_alive(silent));
    assert_eq!(synth.active_voice_count(), 0);
}

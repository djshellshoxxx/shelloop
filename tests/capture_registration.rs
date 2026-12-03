//! Controller-side capture registration is transactional: failed validation
//! must leave the project, editors and callback queue untouched.
use crossbeam_channel::bounded;
use shelloop::{
    apply_audio_message, AudioMessage, DecodedWav, Garbage, LibraryPattern, MultiTrackEngine,
    MultiTrackProject, Pattern, PatternId, PreparedTrack, SampleAssetBank, SampleContext,
    SampleMode, SampleSettings, SessionController, StereoFrame, TrackDefinition, TrackId,
    TrackKind,
};
use std::path::Path;

const RATE: u32 = 48_000;

fn project(id: u16) -> MultiTrackProject {
    MultiTrackProject::new(
        1,
        120.0,
        4,
        vec![TrackDefinition::new(
            TrackId(id),
            "source",
            TrackKind::Synth,
            Pattern::new("source", 1, 0.0, 0, vec![None]).unwrap(),
        )],
    )
}

fn sample_track(id: u16) -> (TrackDefinition, PreparedTrack) {
    let mut definition = TrackDefinition::new(
        TrackId(id),
        "capture",
        TrackKind::Sample,
        Pattern::new("capture", 1, 0.0, 0, vec![None]).unwrap(),
    );
    definition.sample = Some(SampleSettings::new("capture.wav", SampleMode::OneShot));
    let prepared = prepare_sample_track(&definition);
    (definition, prepared)
}

fn prepare_sample_track(definition: &TrackDefinition) -> PreparedTrack {
    let mut bank = SampleAssetBank::new(1_024);
    bank.insert_decoded(
        "capture.wav",
        DecodedWav {
            sample_rate: RATE,
            channels: 2,
            frames: vec![StereoFrame::new(0.25, 0.25); 8],
        },
    )
    .unwrap();
    PreparedTrack::new(
        RATE,
        120.0,
        4,
        1,
        4,
        definition.clone(),
        Some(SampleContext {
            assets: &bank,
            base_dir: Path::new(""),
        }),
    )
    .unwrap()
}

#[test]
fn capture_registration_uses_a_free_id_after_the_largest_track_id() {
    let project = project(u16::MAX);
    let mut engine = MultiTrackEngine::from_project(RATE, 4, &project, None).unwrap();
    let (sender, receiver) = bounded(4);
    let mut controller = SessionController::new(project, None, RATE, sender).unwrap();
    let id = controller.next_track_id();
    assert_ne!(id, TrackId(u16::MAX), "the next track ID must be unused");
    let (definition, prepared) = sample_track(id.0);
    controller.add_sample_track(definition, prepared).unwrap();
    let (garbage, _garbage_receiver) = bounded::<Garbage>(4);
    apply_audio_message(&mut engine, receiver.try_recv().unwrap(), &garbage);
    assert_eq!(engine.track_count(), 2);
    assert!(engine.track_ids().contains(&id));
    assert_eq!(controller.project().tracks.len(), 2);
    controller.project().validate().unwrap();
}

#[test]
fn capture_ids_preserve_normal_sequence_and_skip_occupied_wraparound_ids() {
    for (ids, expected) in [(vec![1, 3], 4), (vec![1, 3, u16::MAX], 2)] {
        let candidate = MultiTrackProject::new(
            1,
            120.0,
            4,
            ids.into_iter().flat_map(|id| project(id).tracks).collect(),
        );
        let (sender, _receiver) = bounded(4);
        let controller = SessionController::new(candidate, None, RATE, sender).unwrap();
        assert_eq!(controller.next_track_id(), TrackId(expected));
    }
}

#[test]
fn capture_registration_preserves_existing_undo_and_edits_library_patterns() {
    let (sender, _receiver) = bounded(16);
    let mut controller = SessionController::new(project(1), None, RATE, sender).unwrap();
    controller.execute("step 1 note 60", 0).unwrap();
    let (mut definition, _) = sample_track(2);
    definition.pattern_library.push(LibraryPattern {
        id: PatternId(7),
        pattern: Pattern::new("alternate", 1, 0.0, 0, vec![None; 4]).unwrap(),
    });
    let prepared = prepare_sample_track(&definition);

    controller.add_sample_track(definition, prepared).unwrap();

    assert_eq!(controller.selected_track(), TrackId(1));
    controller.execute("undo", 0).unwrap();
    assert!(controller.project().tracks[0].pattern.steps[0].is_none());
    controller.execute("track 2", 0).unwrap();
    controller.execute("pattern 7", 0).unwrap();
    controller.execute("step 1 note 72", 0).unwrap();
    assert_eq!(
        controller.project().tracks[1].pattern_library[0]
            .pattern
            .steps[0]
            .unwrap()
            .note,
        72
    );
    controller.execute("undo", 0).unwrap();
    assert!(controller.project().tracks[1].pattern_library[0]
        .pattern
        .steps[0]
        .is_none());
    controller.project().validate().unwrap();
}

fn assert_rejected_unchanged(definition: TrackDefinition, prepared: PreparedTrack) {
    let original = project(1);
    let (sender, receiver) = bounded::<AudioMessage>(4);
    let mut controller = SessionController::new(original.clone(), None, RATE, sender).unwrap();
    assert!(controller.add_sample_track(definition, prepared).is_err());
    assert!(
        receiver.is_empty(),
        "a rejected capture must not reach audio"
    );
    assert_eq!(controller.project(), &original);
    assert!(!controller.is_dirty());

    // A rejected attempt must not occupy a pattern-editor slot either.
    let (definition, prepared) = sample_track(2);
    controller.add_sample_track(definition, prepared).unwrap();
    assert_eq!(receiver.len(), 1);
    controller.execute("track 2", 0).unwrap();
}

#[test]
fn invalid_capture_definition_is_rejected_before_audio_handoff() {
    let (mut definition, prepared) = sample_track(2);
    definition.pattern.steps.clear();
    assert_rejected_unchanged(definition, prepared);
}

#[test]
fn duplicate_capture_track_is_rejected_before_audio_handoff() {
    let (definition, prepared) = sample_track(1);
    assert_rejected_unchanged(definition, prepared);
}

#[test]
fn mismatched_capture_track_id_is_rejected_before_audio_handoff() {
    let (mut definition, prepared) = sample_track(2);
    definition.id = TrackId(3);
    assert_rejected_unchanged(definition, prepared);
}

#[test]
fn full_audio_queue_keeps_capture_registration_retryable() {
    let original = project(1);
    let (sender, receiver) = bounded::<AudioMessage>(1);
    sender.try_send(AudioMessage::Panic).unwrap();
    let mut controller = SessionController::new(original.clone(), None, RATE, sender).unwrap();
    let (definition, prepared) = sample_track(2);
    assert!(controller.add_sample_track(definition, prepared).is_err());
    assert_eq!(controller.project(), &original);
    assert!(!controller.is_dirty());
    assert!(matches!(receiver.try_recv().unwrap(), AudioMessage::Panic));
    let (definition, prepared) = sample_track(2);
    controller.add_sample_track(definition, prepared).unwrap();
    controller.execute("track 2", 0).unwrap();
    assert_eq!(controller.project().tracks.len(), 2);
}

#[cfg(unix)]
#[test]
fn save_as_preserves_literal_backslashes_in_relative_sample_paths() {
    let directory = tempfile::tempdir().unwrap();
    let original_dir = directory.path().join("project");
    let capture_dir = original_dir.join(r"captures\live");
    std::fs::create_dir_all(&capture_dir).unwrap();
    let capture_path = capture_dir.join("capture.wav");
    let mut writer = hound::WavWriter::create(
        &capture_path,
        hound::WavSpec {
            channels: 2,
            sample_rate: RATE,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for _ in 0..8 {
        writer.write_sample(0.25_f32).unwrap();
        writer.write_sample(0.5_f32).unwrap();
    }
    writer.finalize().unwrap();
    let mut definition = TrackDefinition::new(
        TrackId(1),
        "capture",
        TrackKind::Sample,
        Pattern::new("capture", 1, 0.0, 0, vec![None]).unwrap(),
    );
    definition.sample = Some(SampleSettings::new(
        r"captures\live/capture.wav",
        SampleMode::OneShot,
    ));
    let project = MultiTrackProject::new(1, 120.0, 4, vec![definition]);
    let original_path = original_dir.join("song.json");
    project.save_atomic(&original_path).unwrap();
    let (sender, _receiver) = bounded(4);
    let mut controller =
        SessionController::new(project, Some(original_path), RATE, sender).unwrap();
    let moved_path = directory.path().join("moved.json");

    controller.save(Some(moved_path.clone())).unwrap();

    let loaded = MultiTrackProject::load(&moved_path).unwrap();
    let sample = loaded.tracks[0].sample.as_ref().unwrap();
    assert_eq!(sample.path, r"project/captures\live/capture.wav");
    assert_eq!(
        sample
            .resolve_path(directory.path())
            .canonicalize()
            .unwrap(),
        capture_path.canonicalize().unwrap()
    );
    loaded
        .load_sample_assets(directory.path(), shelloop::DEFAULT_SAMPLE_MEMORY_BUDGET)
        .expect("saved project must reload the same captured audio");
}

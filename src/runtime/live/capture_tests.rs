use super::*;
use crate::{CaptureId, RecordingSummary};

const RATE: u32 = 48_000;
const CAPTURE_BYTES: usize = 64 * crate::sample::BYTES_PER_FRAME;

struct Rig {
    services: Services,
    sender: Sender<AudioMessage>,
    messages: Receiver<AudioMessage>,
    garbage: Sender<Garbage>,
    engine: MultiTrackEngine,
    project_path: PathBuf,
}

impl Rig {
    fn new(project_path: PathBuf, sample: Option<PathBuf>) -> Self {
        Self::with_budget(project_path, sample, DEFAULT_SAMPLE_MEMORY_BUDGET)
    }

    fn with_budget(project_path: PathBuf, sample: Option<PathBuf>, budget: usize) -> Self {
        Self::from_project(project_path, Self::project(sample), budget)
    }

    fn project(sample: Option<PathBuf>) -> MultiTrackProject {
        let pattern = Pattern::new(
            "capture",
            1,
            0.0,
            0,
            vec![Some(PatternStep {
                note: 60,
                velocity: 1.0,
                gate: 1.0,
                probability: 1.0,
                ratchets: 1,
                microtiming_frames: 0,
            })],
        )
        .unwrap();
        let kind = if sample.is_some() {
            TrackKind::Sample
        } else {
            TrackKind::Synth
        };
        let mut track = TrackDefinition::new(TrackId(1), "source", kind, pattern);
        if let Some(path) = sample {
            track.sample = Some(SampleSettings::new(
                path.to_string_lossy(),
                SampleMode::OneShot,
            ));
        }
        MultiTrackProject::new(1, 120.0, 4, vec![track])
    }

    fn from_project(project_path: PathBuf, project: MultiTrackProject, budget: usize) -> Self {
        project.save_atomic(&project_path).unwrap();
        let base = project_path.parent().unwrap();
        let bank = project.load_sample_assets(base, budget).unwrap();
        let engine = MultiTrackEngine::from_project(
            RATE,
            4,
            &project,
            Some(SampleContext {
                assets: &bank,
                base_dir: base,
            }),
        )
        .unwrap();
        let (sender, messages) = bounded(8);
        let (garbage, garbage_receiver) = bounded(8);
        let controller =
            SessionController::new(project, Some(project_path.clone()), RATE, sender.clone())
                .unwrap();
        Self {
            services: Services {
                controller: Some(controller),
                sample_memory: ResidentSampleBudget::new(budget, Some(&bank)),
                resampler: None,
                resample_normalize: false,
                resample_destination: DestinationSpec::AssetOnly,
                black_box: None,
                garbage: garbage_receiver,
                telemetry: Arc::new(EngineTelemetry::default()),
                output_frame: Arc::new(AtomicU64::new(0)),
                sample_rate: RATE,
                polyphony: 4,
                started: Instant::now(),
            },
            sender,
            messages,
            garbage,
            engine,
            project_path,
        }
    }

    fn register_and_reload(&mut self, finished: FinishedCapture, expected_track: TrackId) {
        let expected_path = finished.path.canonicalize().unwrap();
        self.services.register_capture(finished).unwrap();
        while let Ok(message) = self.messages.try_recv() {
            apply_audio_message(&mut self.engine, message, &self.garbage);
        }
        self.engine.next_stereo_frame();
        let output = self.engine.track_output(expected_track).unwrap();
        assert!(
            output.0.abs() > 0.0,
            "registered sample must render immediately"
        );

        self.services
            .controller
            .as_mut()
            .unwrap()
            .save(None)
            .unwrap();
        let loaded = MultiTrackProject::load(&self.project_path).unwrap();
        let base = self.project_path.parent().unwrap();
        let settings = loaded
            .tracks
            .iter()
            .find(|track| track.id == expected_track)
            .unwrap()
            .sample
            .as_ref()
            .unwrap();
        assert_eq!(
            settings.resolve_path(base).canonicalize().unwrap(),
            expected_path,
            "saved samples must still refer to the finalized capture"
        );
        let bank = loaded
            .load_sample_assets(base, DEFAULT_SAMPLE_MEMORY_BUDGET)
            .unwrap();
        let mut reloaded = MultiTrackEngine::from_project(
            RATE,
            4,
            &loaded,
            Some(SampleContext {
                assets: &bank,
                base_dir: base,
            }),
        )
        .unwrap();
        reloaded.next_stereo_frame();
        assert!(reloaded.track_output(expected_track).unwrap().0.abs() > 0.0);
    }

    fn reject_without_changes(&mut self, finished: FinishedCapture, expected_error: &str) {
        let controller = self.services.controller.as_ref().unwrap();
        let project = controller.project().clone();
        let dirty = controller.is_dirty();
        let editors = controller.editors().track_ids();
        let selected = (controller.selected_track(), controller.selected_step());
        let queued = self.messages.len();
        let engine_tracks = self.engine.track_ids();
        let engine_frame = self.engine.position_frame();
        let saved_project = fs::read(&self.project_path).unwrap();
        let path = finished.path.clone();
        let saved_capture = fs::read(&path).unwrap();

        let error = self.services.register_capture(finished).unwrap_err();
        assert!(error.contains(expected_error), "{error}");
        assert!(error.contains("resample kept as asset"), "{error}");
        let controller = self.services.controller.as_ref().unwrap();
        assert_eq!(controller.project(), &project);
        assert_eq!(controller.is_dirty(), dirty);
        assert_eq!(controller.editors().track_ids(), editors);
        assert_eq!(
            (controller.selected_track(), controller.selected_step()),
            selected
        );
        assert_eq!(self.messages.len(), queued);
        assert_eq!(self.engine.track_ids(), engine_tracks);
        assert_eq!(self.engine.position_frame(), engine_frame);
        assert_eq!(fs::read(&self.project_path).unwrap(), saved_project);
        assert_eq!(fs::read(path).unwrap(), saved_capture);
    }

    fn apply_messages(&mut self) {
        while let Ok(message) = self.messages.try_recv() {
            apply_audio_message(&mut self.engine, message, &self.garbage);
        }
    }
}

fn capture(path: PathBuf, destination: ResampleDestination) -> FinishedCapture {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for _ in 0..64 {
        writer.write_sample(0.25_f32).unwrap();
        writer.write_sample(0.5_f32).unwrap();
    }
    writer.finalize().unwrap();
    let decoded = crate::decode_wav_file(&path, DEFAULT_SAMPLE_MEMORY_BUDGET).unwrap();
    FinishedCapture {
        capture_id: CaptureId(1),
        path,
        request: ResampleRequest {
            source: ResampleSource::Master,
            start_boundary: QuantizeBoundary::Immediate,
            stop: ResampleStop::Seconds(64.0 / RATE as f32),
            normalize: false,
            destination,
        },
        decoded,
        summary: RecordingSummary {
            sample_rate: RATE,
            channels: 2,
            frames_written: 64,
            samples_written: 128,
            dropped_blocks: 0,
            rejected_blocks: 0,
        },
        degraded: false,
        silent: false,
    }
}

/// Keep the process working directory fixed: tests run in parallel, with
/// independently owned fixture directories and paths relative to the same cwd.
fn relative_fixture() -> (tempfile::TempDir, PathBuf) {
    let cwd = std::env::current_dir().unwrap();
    let directory = tempfile::tempdir_in(&cwd).unwrap();
    let relative = directory.path().strip_prefix(cwd).unwrap().to_path_buf();
    (directory, relative)
}

#[test]
fn new_capture_track_works_with_default_relative_project_directory() {
    let (_directory, relative) = relative_fixture();
    let project_dir = relative.join("projects");
    let mut rig = Rig::new(project_dir.join("song.json"), None);
    let finished = capture(
        project_dir.join("captures/Resample-0001.wav"),
        ResampleDestination::NewSampleTrack,
    );
    rig.register_and_reload(finished, TrackId(2));
    assert_eq!(
        rig.services.controller.as_ref().unwrap().project().tracks[1]
            .sample
            .as_ref()
            .unwrap()
            .path,
        "captures/Resample-0001.wav"
    );
}

#[test]
fn new_capture_track_works_with_relative_external_capture_directory() {
    let (_directory, relative) = relative_fixture();
    let mut rig = Rig::new(relative.join("projects/song.json"), None);
    let finished = capture(
        relative.join("shared-captures/Resample-0001.wav"),
        ResampleDestination::NewSampleTrack,
    );
    rig.register_and_reload(finished, TrackId(2));
}

#[cfg(unix)]
#[test]
fn capture_registration_preserves_literal_backslashes_in_unix_paths() {
    let (_directory, relative) = relative_fixture();
    let project_dir = relative.join("projects");
    let mut rig = Rig::new(project_dir.join("song.json"), None);
    let finished = capture(
        project_dir.join(r"captures\live").join("Resample-0001.wav"),
        ResampleDestination::NewSampleTrack,
    );
    rig.register_and_reload(finished, TrackId(2));
    assert_eq!(
        rig.services.controller.as_ref().unwrap().project().tracks[1]
            .sample
            .as_ref()
            .unwrap()
            .path,
        r"captures\live/Resample-0001.wav"
    );
}

#[test]
fn capture_registration_works_with_a_bare_project_filename() {
    let (_directory, relative) = relative_fixture();
    let project_file = tempfile::Builder::new()
        .suffix(".json")
        .tempfile_in(std::env::current_dir().unwrap())
        .unwrap()
        .into_temp_path();
    let project_path = PathBuf::from(project_file.file_name().unwrap());
    assert!(project_path.parent().unwrap().as_os_str().is_empty());
    let mut rig = Rig::new(project_path, None);
    let finished = capture(
        relative.join("captures/Resample-0001.wav"),
        ResampleDestination::NewSampleTrack,
    );
    rig.register_and_reload(finished, TrackId(2));
}

#[test]
fn replacing_sample_from_relative_external_capture_directory_survives_reload() {
    let (_directory, relative) = relative_fixture();
    let project_dir = relative.join("projects");
    let _original = capture(
        project_dir.join("original.wav"),
        ResampleDestination::AssetOnly,
    );
    let mut rig = Rig::new(project_dir.join("song.json"), Some("original.wav".into()));
    let finished = capture(
        relative.join("shared-captures/Resample-0001.wav"),
        ResampleDestination::ReplaceTrackAsset { track: TrackId(1) },
    );
    rig.register_and_reload(finished, TrackId(1));
}

#[test]
fn capture_track_budget_counts_resident_audio_after_source_file_disappears() {
    let directory = tempfile::tempdir().unwrap();
    let original = directory.path().join("original.wav");
    drop(capture(original.clone(), ResampleDestination::AssetOnly));
    let mut rig = Rig::with_budget(
        directory.path().join("song.json"),
        Some("original.wav".into()),
        CAPTURE_BYTES,
    );
    fs::remove_file(original).unwrap();
    let finished = capture(
        directory.path().join("capture.wav"),
        ResampleDestination::NewSampleTrack,
    );
    rig.reject_without_changes(finished, "sample memory budget");
    assert_eq!(rig.services.sample_memory.used_bytes(), CAPTURE_BYTES);
    rig.engine.next_stereo_frame();
    assert!(rig.engine.track_output(TrackId(1)).unwrap().0 > 0.0);
}

#[test]
fn capture_replacement_does_not_credit_a_still_playing_sample() {
    let directory = tempfile::tempdir().unwrap();
    drop(capture(
        directory.path().join("original.wav"),
        ResampleDestination::AssetOnly,
    ));
    let mut rig = Rig::with_budget(
        directory.path().join("song.json"),
        Some("original.wav".into()),
        CAPTURE_BYTES,
    );
    rig.engine.next_stereo_frame();
    assert!(rig.engine.track_output(TrackId(1)).unwrap().0 > 0.0);
    let finished = capture(
        directory.path().join("replacement.wav"),
        ResampleDestination::ReplaceTrackAsset { track: TrackId(1) },
    );
    rig.reject_without_changes(finished, "sample memory budget");
    rig.engine.next_stereo_frame();
    assert!(rig.engine.track_output(TrackId(1)).unwrap().0 > 0.0);
}

#[test]
fn queued_capture_tracks_consume_budget_before_audio_applies_them() {
    let directory = tempfile::tempdir().unwrap();
    let mut rig = Rig::with_budget(directory.path().join("song.json"), None, CAPTURE_BYTES);
    rig.services
        .register_capture(capture(
            directory.path().join("first.wav"),
            ResampleDestination::NewSampleTrack,
        ))
        .unwrap();
    assert_eq!(rig.messages.len(), 1);
    assert_eq!(rig.engine.track_count(), 1);

    let second = capture(
        directory.path().join("second.wav"),
        ResampleDestination::NewSampleTrack,
    );
    rig.reject_without_changes(second, "sample memory budget");
    assert_eq!(rig.services.sample_memory.used_bytes(), CAPTURE_BYTES);
    rig.apply_messages();
    rig.engine.next_stereo_frame();
    assert!(rig.engine.track_output(TrackId(2)).unwrap().0 > 0.0);
}

#[test]
fn capture_replacement_budget_waits_for_audio_and_garbage_release() {
    let directory = tempfile::tempdir().unwrap();
    drop(capture(
        directory.path().join("original.wav"),
        ResampleDestination::AssetOnly,
    ));
    let mut rig = Rig::with_budget(
        directory.path().join("song.json"),
        Some("original.wav".into()),
        2 * CAPTURE_BYTES,
    );
    rig.services
        .register_capture(capture(
            directory.path().join("first.wav"),
            ResampleDestination::ReplaceTrackAsset { track: TrackId(1) },
        ))
        .unwrap();
    let second = capture(
        directory.path().join("second.wav"),
        ResampleDestination::ReplaceTrackAsset { track: TrackId(1) },
    );

    // Both the currently playing and queued replacement buffers are resident.
    rig.reject_without_changes(second.clone(), "sample memory budget");
    rig.apply_messages();
    assert_eq!(rig.services.garbage.len(), 1);
    // Applying the replacement transfers the old owner to Garbage; it does
    // not release the old decoded allocation until the control thread drains.
    rig.reject_without_changes(second.clone(), "sample memory budget");
    assert_eq!(rig.services.sample_memory.used_bytes(), 2 * CAPTURE_BYTES);
    assert!(rig.services.poll().is_empty());
    assert_eq!(rig.services.sample_memory.used_bytes(), CAPTURE_BYTES);

    rig.services.register_capture(second).unwrap();
    assert_eq!(rig.services.sample_memory.used_bytes(), 2 * CAPTURE_BYTES);
    rig.apply_messages();
    assert!(rig.services.poll().is_empty());
    assert_eq!(rig.services.sample_memory.used_bytes(), CAPTURE_BYTES);
}

fn shared_sample_project() -> MultiTrackProject {
    let mut project = Rig::project(Some("original.wav".into()));
    let mut second = project.tracks[0].clone();
    second.id = TrackId(2);
    project.tracks.push(second);
    project
}

#[test]
fn capture_budget_counts_sample_data_shared_by_initial_tracks_once() {
    let directory = tempfile::tempdir().unwrap();
    drop(capture(
        directory.path().join("original.wav"),
        ResampleDestination::AssetOnly,
    ));
    let mut rig = Rig::from_project(
        directory.path().join("song.json"),
        shared_sample_project(),
        2 * CAPTURE_BYTES,
    );
    assert_eq!(rig.services.sample_memory.used_bytes(), CAPTURE_BYTES);
    let finished = capture(
        directory.path().join("capture.wav"),
        ResampleDestination::NewSampleTrack,
    );
    rig.register_and_reload(finished, TrackId(3));
    assert_eq!(rig.services.sample_memory.used_bytes(), 2 * CAPTURE_BYTES);
}

#[test]
fn capture_replacement_cannot_reclaim_a_buffer_used_by_another_track() {
    let directory = tempfile::tempdir().unwrap();
    drop(capture(
        directory.path().join("original.wav"),
        ResampleDestination::AssetOnly,
    ));
    let mut rig = Rig::from_project(
        directory.path().join("song.json"),
        shared_sample_project(),
        2 * CAPTURE_BYTES,
    );
    rig.services
        .register_capture(capture(
            directory.path().join("first.wav"),
            ResampleDestination::ReplaceTrackAsset { track: TrackId(1) },
        ))
        .unwrap();
    rig.apply_messages();
    assert!(rig.services.poll().is_empty());
    let second = capture(
        directory.path().join("second.wav"),
        ResampleDestination::ReplaceTrackAsset { track: TrackId(2) },
    );
    rig.reject_without_changes(second, "sample memory budget");
    rig.engine.next_stereo_frame();
    assert!(rig.engine.track_output(TrackId(2)).unwrap().0 > 0.0);
}

#[test]
fn capture_budget_allows_retry_after_full_audio_queue_for_both_destinations() {
    for replace in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let (sample, used, destination) = if replace {
            drop(capture(
                directory.path().join("original.wav"),
                ResampleDestination::AssetOnly,
            ));
            (
                Some("original.wav".into()),
                CAPTURE_BYTES,
                ResampleDestination::ReplaceTrackAsset { track: TrackId(1) },
            )
        } else {
            (None, 0, ResampleDestination::NewSampleTrack)
        };
        let mut rig = Rig::with_budget(
            directory.path().join("song.json"),
            sample,
            used + CAPTURE_BYTES,
        );
        for _ in 0..rig.messages.capacity().unwrap() {
            assert!(rig.sender.try_send(AudioMessage::Panic).is_ok());
        }
        let finished = capture(directory.path().join("capture.wav"), destination);
        rig.reject_without_changes(finished.clone(), "audio control queue is full");
        assert_eq!(rig.services.sample_memory.used_bytes(), used);
        rig.apply_messages();

        rig.services.register_capture(finished).unwrap();
        assert_eq!(rig.messages.len(), 1);
        assert_eq!(
            rig.services.sample_memory.used_bytes(),
            used + CAPTURE_BYTES
        );
    }
}

#[test]
fn asset_only_capture_remains_available_when_registered_sample_budget_is_full() {
    let directory = tempfile::tempdir().unwrap();
    drop(capture(
        directory.path().join("original.wav"),
        ResampleDestination::AssetOnly,
    ));
    let mut rig = Rig::with_budget(
        directory.path().join("song.json"),
        Some("original.wav".into()),
        CAPTURE_BYTES,
    );
    let project = rig.services.controller.as_ref().unwrap().project().clone();
    let finished = capture(
        directory.path().join("asset-only.wav"),
        ResampleDestination::AssetOnly,
    );
    let path = finished.path.clone();
    let message = rig.services.register_capture(finished).unwrap();
    assert!(message.contains("resample ready"), "{message}");
    assert!(path.exists());
    assert_eq!(rig.services.sample_memory.used_bytes(), CAPTURE_BYTES);
    assert_eq!(
        rig.services.controller.as_ref().unwrap().project(),
        &project
    );
    assert!(!rig.services.controller.as_ref().unwrap().is_dirty());
    assert!(rig.messages.is_empty());
}

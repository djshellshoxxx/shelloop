use super::*;

#[test]
fn shutdown_preserves_a_capture_owned_by_an_existing_finalizer() {
    let directory = tempfile::tempdir().unwrap();
    let (control, mut tap, returns) = capture_channel();
    let mut resampler = Resampler::new(directory.path().to_path_buf(), 48_000, control, returns);
    resampler
        .arm(
            ResampleRequest {
                source: ResampleSource::Master,
                start_boundary: QuantizeBoundary::Immediate,
                stop: ResampleStop::Seconds(1.0 / 48_000.0),
                normalize: false,
                destination: ResampleDestination::AssetOnly,
            },
            0,
            CaptureClock {
                sample_rate: 48_000,
                bpm: 120.0,
                steps_per_beat: 4,
                beats_per_bar: 4,
            },
        )
        .unwrap();
    tap.poll_control();
    tap.process_frame(0, (0.25, 0.5), None);
    tap.process_frame(1, (0.0, 0.0), None);
    assert!(!tap.is_capturing());

    // Exercise the same handoff as poll(), without immediately consuming its
    // result. This deterministically enters the already-Finalizing branch,
    // regardless of whether the writer finishes before this thread resumes.
    let returned = resampler.returns.try_recv().unwrap();
    resampler.begin_finalize(returned);
    assert!(matches!(
        resampler.state(),
        ResampleState::Finalizing { .. }
    ));
    resampler.shutdown();

    let path = directory.path().join("Resample-0001.wav");
    let reader = hound::WavReader::open(path).unwrap();
    assert_eq!(reader.duration(), 1);
    assert_eq!(reader.spec().channels, 2);
    let samples: Vec<_> = reader.into_samples::<f32>().map(Result::unwrap).collect();
    assert_eq!(samples, [0.25, 0.5]);
    assert!(!directory.path().join("Resample-0001.wav.part").exists());
}

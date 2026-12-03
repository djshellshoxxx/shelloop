//! Device loss can stop callbacks while a capture producer is still owned by
//! the stream. Shutdown must return before that stream can be dropped.
use shelloop::{
    capture_channel, CaptureClock, QuantizeBoundary, ResampleDestination, ResampleRequest,
    ResampleSource, ResampleStop, Resampler,
};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn shutdown_without_callbacks(started: bool, late_cancel_ack: bool) {
    let directory = tempfile::tempdir().unwrap();
    let (control, mut tap, returns) = capture_channel();
    let mut resampler = Resampler::new(directory.path().to_path_buf(), 48_000, control, returns);
    resampler
        .arm(
            ResampleRequest {
                source: ResampleSource::Master,
                start_boundary: QuantizeBoundary::Immediate,
                stop: ResampleStop::Manual {
                    boundary: QuantizeBoundary::Immediate,
                },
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
    if started {
        tap.poll_control();
        tap.process_frame(0, (0.25, 0.25), None);
    }

    let (done, finished) = mpsc::channel();
    let shutdown = std::thread::spawn(move || {
        resampler.shutdown();
        done.send(()).unwrap();
    });
    // Shutdown's documented grace period is two seconds; allow scheduling
    // slack while keeping the regression bounded even on broken code.
    let returned = finished.recv_timeout(Duration::from_secs(5)).is_ok();
    if late_cancel_ack && returned {
        // A callback may resume just after shutdown returned. The cleanup
        // owner must still receive the producer, not leak it on a closed queue.
        tap.poll_control();
    }
    drop(tap);
    if !returned {
        finished
            .recv_timeout(Duration::from_secs(5))
            .expect("dropping the stopped stream must release its writer");
    }
    shutdown.join().unwrap();
    assert!(
        returned,
        "resampler shutdown waited indefinitely for a stopped callback"
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let has_files = std::fs::read_dir(directory.path())
            .unwrap()
            .next()
            .is_some();
        if !has_files {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "cancelled capture left a partial WAV behind"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn shutdown_returns_when_capture_start_is_still_queued() {
    shutdown_without_callbacks(false, false);
}

#[test]
fn shutdown_returns_when_active_capture_callback_stops() {
    shutdown_without_callbacks(true, false);
}

#[test]
fn late_cancel_after_shutdown_still_reclaims_the_producer() {
    shutdown_without_callbacks(true, true);
}

#[test]
fn shutdown_preserves_a_capture_that_finished_before_the_last_control_poll() {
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

    resampler.shutdown();

    let path = directory.path().join("Resample-0001.wav");
    let reader = hound::WavReader::open(path).unwrap();
    assert_eq!(reader.duration(), 1);
    assert_eq!(reader.spec().channels, 2);
    let samples: Vec<_> = reader.into_samples::<f32>().map(Result::unwrap).collect();
    assert_eq!(samples, [0.25, 0.5]);
    assert!(!directory.path().join("Resample-0001.wav.part").exists());
}

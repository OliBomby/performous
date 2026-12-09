use performous::audio::{AudioClock, PitchTracker};
use std::time::Duration;

#[test]
fn shared_clock_tracks_sample_position_and_seek() {
    let mut clock = AudioClock::new(48_000);
    clock.advance(48_000);
    assert_eq!(clock.position(), Duration::from_secs(1));
    clock.reset(Duration::from_secs_f64(12.5));
    assert_eq!(clock.position(), Duration::from_millis(12_500));
}

#[test]
fn pitch_tracker_returns_fractional_midi_note_for_a4() {
    let sample_rate = 48_000;
    let samples: Vec<f32> = (0..4096)
        .map(|index| (std::f32::consts::TAU * 440.0 * index as f32 / sample_rate as f32).sin())
        .collect();
    let pitch = PitchTracker::new(80.0, 1000.0)
        .push_samples(&samples, sample_rate)
        .expect("A4 should produce a pitch estimate");
    assert!((pitch.hz - 440.0).abs() < 2.0);
    assert!((pitch.note - 69.0).abs() < 0.1);
    assert!(pitch.confidence > 0.8);
}

#[test]
fn pitch_tracker_ignores_silence() {
    let samples = vec![0.0; 2048];
    assert!(
        PitchTracker::new(80.0, 1000.0)
            .push_samples(&samples, 48_000)
            .is_none()
    );
}

#[test]
fn decodes_the_bundled_opus_menu_music() {
    let music =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/themes/default/menu.ogg");
    let audio = performous::audio::decode_file(music).expect("bundled Opus menu music");
    assert!(audio.duration().as_secs() > 5);
    assert!(audio.samples.iter().any(|sample| sample.abs() > 0.1));
}

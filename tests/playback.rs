use performous_core::playback::{
    self,
    ffi::{Action, Guide},
};

#[test]
fn short_reads_gain_wrap_and_seek() {
    let mut buffer = playback::stream(8, 4);
    buffer.configure(10.0, 0.5);
    assert!(!buffer.prepare(0));
    buffer.write(&[32767, -32767, 16384, -16384, 100, 200], 0);
    assert!(buffer.prepare(0));
    let mut out = [1.0; 4];
    assert!(buffer.read(&mut out, 0, 0.5));
    assert_eq!(
        out,
        [1.25, 0.75, 1.0 + 4096.0 / 32767.0, 1.0 - 4096.0 / 32767.0]
    );
    assert_eq!(buffer.write(&[300, 400, 500, 600], 6), 6);
    let mut wrapped = [0.0; 6];
    assert!(buffer.read(&mut wrapped, 4, 1.0));
    assert_eq!(
        wrapped,
        [50., 100., 150., 200., 250., 300.].map(|s| s / 32767.0)
    );
    assert!(buffer.read(&mut out, 2, 1.0));
    assert_eq!(out, [0.0; 4]);
    let request = buffer.request(false);
    assert_eq!(request.action, Action::Seek);
    assert_eq!(request.seconds, 0.75);
    assert!(!buffer.read(&mut out, 76, 1.0));
}

#[test]
fn oversized_decoder_frames_wrap_without_overwriting_other_memory() {
    let buffer = playback::stream(4, 4);
    buffer.write(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], 0);
    let mut out = [0.0; 2];
    buffer.preview(&mut out, 0.5);
    assert_eq!(
        out,
        [
            9.0 / 32767.0 + 10.0 / 32767.0,
            11.0 / 32767.0 + 12.0 / 32767.0
        ]
    );
    assert!(!buffer.read(&mut out, i64::MAX, 1.0));
    assert!(buffer.read(&mut out, i64::MIN, 1.0));
    assert_eq!(out, [0.0; 2]);
}

#[test]
fn stop_releases_a_blocked_producer_and_a_decoder_at_eof() {
    let buffer = playback::stream(8, 4);
    buffer.write(&[1; 6], 0);
    std::thread::scope(|s| {
        let producer = s.spawn(|| buffer.write(&[2; 4], 6));
        let waiting = s.spawn(|| buffer.request(true).action);
        buffer.stop();
        assert_eq!(producer.join().unwrap(), 6);
        assert_eq!(waiting.join().unwrap(), Action::Stop);
    });
    assert!(!buffer.read(&mut [0.0; 2], 0, 1.0));
}

#[test]
fn seek_wakes_a_decoder_waiting_at_eof() {
    let buffer = playback::stream(16, 4);
    buffer.write(&[1; 8], 0);
    assert!(buffer.read(&mut [0.0; 4], 0, 1.0));
    std::thread::scope(|s| {
        let request = s.spawn(|| buffer.request(true));
        assert!(buffer.read(&mut [0.0; 2], 0, 1.0));
        let seek = request.join().unwrap();
        assert_eq!(seek.action, Action::Seek);
        assert_eq!(seek.seconds, 0.25);
    });
}

#[test]
fn fades_change_per_stereo_frame_and_stop_before_suppression() {
    let mut out = [0.0; 6];
    let mut level = 0.25;
    let mut rate = 0.5;
    assert!(playback::fade(
        &mut out,
        &[1., 0.5, 2., 0.5, 3., 0.5],
        &mut level,
        &mut rate,
        1.0,
        true
    ));
    assert_eq!(out, [0.375, 0.375, 1.5, 1.5, 2.5, 2.5]);
    assert_eq!((level, rate), (1., 0.));
    rate = -0.5;
    assert!(!playback::fade(
        &mut out,
        &[1., 0., 1., 0., 1., 0.],
        &mut level,
        &mut rate,
        1.0,
        true
    ));
    assert_eq!(out, [0.875, 0.375, 1.5, 1.5, 2.5, 2.5]);
}

#[test]
fn synth_phase_is_continuous_across_buffers_and_resets_on_breaks() {
    let notes = [
        Guide {
            begin: 0.0,
            end: 1.0,
            note: 69.0,
            sleep: false,
        },
        Guide {
            begin: 1.0,
            end: 1.5,
            note: 0.0,
            sleep: true,
        },
    ];
    let mut split = [1.0; 1024];
    let mut complete = split;
    let mut phase = 0.0;
    for block in split.chunks_mut(256) {
        playback::synth(block, &notes, 0.25, &mut phase, 48000.0);
    }
    playback::synth(&mut complete, &notes, 0.25, &mut 0.0, 48000.0);
    assert_eq!(complete, split);
    assert_ne!(phase, 0.0);
    assert!(split.as_chunks::<2>().0.iter().all(|s| s[0] == s[1]));
    let mut silence = [1.0; 2];
    playback::synth(&mut silence, &notes, 1.25, &mut phase, 48000.0);
    assert_eq!(silence, [0.3; 2]);
    assert_eq!(phase, 0.0);
}

//! Characterize the safe compressed-preview path before enabling it in the
//! transport: decode from the beginning, then discard to the absolute start.
//! Requires an FFmpeg binary with the `libmp3lame` and `libvorbis` encoders.
//! The test skips when either encoder is unavailable. Reproduce with
//! `PERFORMOUS_FFMPEG=/path/to/ffmpeg cargo test --test audio_compressed_preview_characterization -- --nocapture`.
//! With the available encoders, ffprobe declares 2.5 seconds (120,000 mix
//! frames) for both fixtures, while Symphonia reports 111,744 MP3 and 111,168
//! Vorbis source frames at 44.1 kHz with default format options. Those decode
//! to 121,626 and 120,999 mix frames. With `enable_gapless`, both report and
//! decode 110,250 source frames (120,000 mix frames), but the trimmed first
//! and last decoded sample bits differ by codec. All lengths and boundaries
//! are reported for characterization, not asserted as preview eligibility.

use performous::audio::{
    MIX_RATE, decode_file,
    preview_ring::{PREVIEW_RING_SAMPLES, ReadResult, spsc_ring},
    stream_pcm_preview,
};
use std::{
    fs::File,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::Duration,
    time::{SystemTime, UNIX_EPOCH},
};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error as SymphoniaError,
    formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
};

fn ffmpeg() -> Option<PathBuf> {
    std::env::var_os("PERFORMOUS_FFMPEG")
        .map(PathBuf::from)
        .or_else(|| {
            ["ffmpeg", "/tmp/performous-ffmpeg-root/usr/bin/ffmpeg"]
                .into_iter()
                .find_map(|candidate| {
                    Command::new(candidate)
                        .args(["-hide_banner", "-encoders"])
                        .output()
                        .ok()
                        .filter(|output| {
                            if !output.status.success() {
                                return false;
                            }
                            let encoders = format!(
                                "{}{}",
                                String::from_utf8_lossy(&output.stdout),
                                String::from_utf8_lossy(&output.stderr)
                            );
                            encoders.contains("libmp3lame") && encoders.contains("libvorbis")
                        })
                        .map(|_| PathBuf::from(candidate))
                })
        })
}

fn temporary_path(extension: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("performous-compressed-preview-{nonce}.{extension}"))
}

struct TemporaryFixture(PathBuf);

impl Drop for TemporaryFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn generate(ffmpeg: &Path, path: &Path, codec: &str) {
    let output = Command::new(ffmpeg)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=997:sample_rate=44100:duration=2.5",
            "-ac",
            "2",
            "-c:a",
            codec,
        ])
        .arg(path)
        .output()
        .expect("run FFmpeg fixture generator");
    assert!(
        output.status.success(),
        "FFmpeg failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn container_duration(ffmpeg: &Path, path: &Path) -> Option<String> {
    let output = Command::new(ffmpeg.with_file_name("ffprobe"))
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn metadata_frames(path: &Path) -> Option<(u64, u32)> {
    let file = File::open(path).ok()?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(path.extension()?.to_str()?);
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;
    let track = probed
        .format
        .tracks()
        .iter()
        .find(|track| track.codec_params.channels.is_some())?;
    Some((
        track.codec_params.n_frames?,
        track.codec_params.sample_rate?,
    ))
}

struct GaplessDecodeObservation {
    n_frames: Option<u64>,
    sample_rate: Option<u32>,
    delay: Option<u32>,
    padding: Option<u32>,
    packet_trim_start: u64,
    packet_trim_end: u64,
    decoded_source_frames: u64,
    first_sample_bits: Option<u32>,
    last_sample_bits: Option<u32>,
    packet_extent: Option<(u64, u64)>,
}

fn gapless_decode_observation(path: &Path) -> GaplessDecodeObservation {
    let file = File::open(path).expect("open gapless fixture");
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(path.extension().unwrap().to_str().unwrap());
    let options = FormatOptions {
        enable_gapless: true,
        ..FormatOptions::default()
    };
    let probed = symphonia::default::get_probe()
        .format(&hint, source, &options, &MetadataOptions::default())
        .expect("probe gapless fixture");
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|track| track.codec_params.channels.is_some())
        .expect("audio track");
    let track_id = track.id;
    let n_frames = track.codec_params.n_frames;
    let sample_rate = track.codec_params.sample_rate;
    let delay = track.codec_params.delay;
    let padding = track.codec_params.padding;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .expect("gapless decoder");
    let mut decoded_frames = 0_u64;
    let mut trims = (0_u64, 0_u64);
    let mut first_sample_bits = None;
    let mut last_sample_bits = None;
    let mut first_packet_ts = None;
    let mut last_packet_end = None;
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error))
                if error.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(error) => panic!("gapless packet read failed: {error}"),
        };
        if packet.track_id() != track_id {
            continue;
        }
        first_packet_ts.get_or_insert(packet.ts());
        last_packet_end = Some(packet.ts() + packet.dur);
        trims.0 += u64::from(packet.trim_start());
        trims.1 += u64::from(packet.trim_end());
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(error) => panic!("gapless packet decode failed: {error}"),
        };
        let frames = decoded.frames();
        if frames > 0 {
            let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
            buffer.copy_interleaved_ref(decoded);
            first_sample_bits.get_or_insert(buffer.samples()[0].to_bits());
            last_sample_bits = buffer.samples().last().map(|sample| sample.to_bits());
        }
        decoded_frames += frames as u64;
    }
    GaplessDecodeObservation {
        n_frames,
        sample_rate,
        delay,
        padding,
        packet_trim_start: trims.0,
        packet_trim_end: trims.1,
        decoded_source_frames: decoded_frames,
        first_sample_bits,
        last_sample_bits,
        packet_extent: first_packet_ts.zip(last_packet_end),
    }
}

fn characterize(ffmpeg: &Path, extension: &str, codec: &str) {
    let fixture = TemporaryFixture(temporary_path(extension));
    let path = &fixture.0;
    generate(ffmpeg, &path, codec);
    let full = decode_file(&path).expect("full decode");
    let frames = full.frames();
    let metadata = metadata_frames(path);
    let gapless = gapless_decode_observation(path);
    let container_duration = container_duration(ffmpeg, path);
    let preview_frame = (0.4 * f64::from(MIX_RATE)) as usize;
    let start_sample = preview_frame * 2;

    // A small ring forces concurrent production and consumption, so this
    // exercises the production bounded stream path without storing a full
    // compressed decode in the ring.
    let ring_capacity = 131_072;
    assert!(ring_capacity < PREVIEW_RING_SAMPLES);
    let (mut producer, mut consumer) = spsc_ring(ring_capacity, full.duration().as_secs_f64(), 1);
    let cancelled = Arc::new(AtomicBool::new(false));
    let worker_path = path.clone();
    let worker_cancelled = cancelled.clone();
    let worker = thread::spawn(move || {
        stream_pcm_preview(&worker_path, 0, &mut producer, &worker_cancelled)
    });

    // Consume every output sample from zero, discarding the exact requested
    // prefix. This avoids approximate compressed packet seeks and priming.
    let compare_samples = full.samples.len().saturating_sub(start_sample + 2);
    let wanted_end = start_sample + compare_samples;
    let mut streamed = Vec::with_capacity(compare_samples);
    let mut cursor = 0_usize;
    let mut first_ready_after_start_samples = None;
    let mut transfer = vec![0.0; 8192];
    while cursor < wanted_end {
        let count = transfer.len().min(wanted_end - cursor);
        transfer[..count].fill(0.0);
        let result = consumer.read_add(&mut transfer[..count], cursor as i64, 1.0);
        if result == ReadResult::NotReady {
            thread::sleep(Duration::from_millis(1));
            continue;
        }
        assert_eq!(
            result,
            ReadResult::Read,
            "unexpected ring state at {cursor}"
        );
        let end = cursor + count;
        if end > start_sample {
            let begin_in_chunk = start_sample.saturating_sub(cursor);
            streamed.extend_from_slice(&transfer[begin_in_chunk..count]);
        }
        cursor = end;
        if cursor >= start_sample
            && first_ready_after_start_samples.is_none()
            && consumer.prepare(cursor as i64)
                == performous::audio::preview_ring::PrepareResult::Ready
        {
            first_ready_after_start_samples = Some(cursor - start_sample);
        }
    }
    let stream_result = worker.join().expect("stream worker panicked");
    stream_result.expect("from-zero streaming decode");
    let expected = &full.samples[start_sample..start_sample + compare_samples];
    let mismatch_count = streamed
        .iter()
        .zip(expected)
        .filter(|(actual, expected)| actual.to_bits() != expected.to_bits())
        .count();
    assert_eq!(
        mismatch_count,
        0,
        "streamed {extension} output differs after absolute preview start; compared={} samples, first mismatch={:?}",
        streamed.len(),
        streamed
            .iter()
            .zip(expected)
            .position(|(actual, expected)| actual.to_bits() != expected.to_bits())
    );
    eprintln!(
        "{extension}: FFmpeg container duration={container_duration:?}, Symphonia default codec n_frames/rate={metadata:?}, decoded={frames} mix frames, codec-frame mix estimate={:?}, default first/last output sample bits={:?}..{:?}, gapless n_frames/rate/delay/padding={:?}/{:?}/{:?}/{:?}, trims={}/{}, decoded source frames={}, first/last sample bits={:?}..{:?}, packet extent={:?}, start={preview_frame}, compared={} samples bit-exact, readiness watermark observed after {:?} samples",
        metadata.map(|(source_frames, source_rate)| {
            (u128::from(source_frames) * u128::from(MIX_RATE) / u128::from(source_rate)) as usize
        }),
        full.samples.first().map(|sample| sample.to_bits()),
        full.samples.last().map(|sample| sample.to_bits()),
        gapless.n_frames,
        gapless.sample_rate,
        gapless.delay,
        gapless.padding,
        gapless.packet_trim_start,
        gapless.packet_trim_end,
        gapless.decoded_source_frames,
        gapless.first_sample_bits,
        gapless.last_sample_bits,
        gapless.packet_extent,
        streamed.len(),
        first_ready_after_start_samples
    );
}

#[test]
fn compressed_preview_from_zero_matches_full_decode_after_discard() {
    let Some(ffmpeg) = ffmpeg() else {
        eprintln!("skipped: FFmpeg with libmp3lame and libvorbis unavailable");
        return;
    };
    characterize(&ffmpeg, "mp3", "libmp3lame");
    characterize(&ffmpeg, "ogg", "libvorbis");
}

use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Seek},
    ops::ControlFlow,
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use opus_pure::{MAX_PACKET_SAMPLES, OggOpusReader, OggPacket, Trim};

use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error as SymphoniaError,
    formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
};

pub const MIX_RATE: u32 = 48_000;
pub const MIX_CHANNELS: usize = 2;

/// Return source duration only for the exact bounded preview format. Other
/// formats are left to the existing complete-file decoder.
pub fn pcm_s16le_wav_duration(path: &Path) -> Result<Option<f64>, DecodeError> {
    let is_wav = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav") || ext.eq_ignore_ascii_case("wave"));
    if !is_wav {
        return Ok(None);
    }
    let file = File::open(path).map_err(DecodeError::Open)?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("wav");
    let Ok(probed) = symphonia::default::get_probe().format(
        &hint,
        source,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ) else {
        return Ok(None);
    };
    let track = probed
        .format
        .tracks()
        .iter()
        .find(|track| track.codec_params.channels.is_some());
    let Some(track) = track else { return Ok(None) };
    if track.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_PCM_S16LE {
        return Ok(None);
    }
    let (Some(frames), Some(rate)) = (track.codec_params.n_frames, track.codec_params.sample_rate)
    else {
        return Ok(None);
    };
    if rate == 0 {
        return Ok(None);
    }
    let duration = frames as f64 / f64::from(rate);
    Ok(duration.is_finite().then_some(duration))
}

/// Return a bounded duration for the compressed preview codecs whose packet
/// timestamps and gapless trim metadata Symphonia can use reliably.
pub fn compressed_preview_duration(path: &Path) -> Result<Option<f64>, DecodeError> {
    let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
        return Ok(None);
    };
    let extension = extension.to_ascii_lowercase();
    let codec = match extension.as_str() {
        "mp3" => symphonia::core::codecs::CODEC_TYPE_MP3,
        "ogg" => symphonia::core::codecs::CODEC_TYPE_VORBIS,
        _ => return Ok(None),
    };
    let file = File::open(path).map_err(DecodeError::Open)?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(&extension);
    let options = FormatOptions {
        enable_gapless: true,
        ..FormatOptions::default()
    };
    let Ok(probed) = symphonia::default::get_probe().format(
        &hint,
        source,
        &options,
        &MetadataOptions::default(),
    ) else {
        return Ok(None);
    };
    let Some(track) = probed
        .format
        .tracks()
        .iter()
        .find(|track| track.codec_params.channels.is_some())
    else {
        return Ok(None);
    };
    if track.codec_params.codec != codec {
        return Ok(None);
    }
    let (Some(frames), Some(rate), Some(_time_base)) = (
        track.codec_params.n_frames,
        track.codec_params.sample_rate,
        track.codec_params.time_base,
    ) else {
        return Ok(None);
    };
    if frames == 0 || rate == 0 {
        return Ok(None);
    }
    let duration = frames as f64 / f64::from(rate);
    Ok(duration.is_finite().then_some(duration))
}

/// Stream an eligible preview from an absolute mix-rate frame into its ring.
/// Backpressure sleeps only on this decode worker; the audio callback remains
/// nonblocking. A canceled generation stops at the next emitted chunk.
pub fn stream_pcm_preview(
    path: &Path,
    start_frame: usize,
    producer: &mut super::preview_ring::Producer,
    cancelled: &Arc<AtomicBool>,
) -> Result<(), DecodeError> {
    let start_sample = start_frame.saturating_mul(MIX_CHANNELS);
    let mut source_position = 0_usize;
    let mut position = start_sample as i64;
    let compressed_from_zero = start_frame > 0
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp3") || ext.eq_ignore_ascii_case("ogg"));
    let decode_start = if compressed_from_zero { 0 } else { start_frame };
    let result = decode_symphonia_chunks_from(path, decode_start, true, |chunk| {
        let skip = if compressed_from_zero {
            start_sample
                .saturating_sub(source_position)
                .min(chunk.len())
        } else {
            0
        };
        source_position += chunk.len();
        let chunk = &chunk[skip..];
        if chunk.is_empty() {
            return Ok(ControlFlow::Continue(()));
        }
        loop {
            if cancelled.load(Ordering::Acquire) {
                return Ok(ControlFlow::Break(()));
            }
            if producer.is_closed() {
                return Ok(ControlFlow::Break(()));
            }
            if !producer.want_more() {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            match producer.write(chunk, position) {
                Ok(()) => {
                    position += chunk.len() as i64;
                    return Ok(ControlFlow::Continue(()));
                }
                Err(super::preview_ring::WriteError::Backpressure) => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(super::preview_ring::WriteError::Closed) => {
                    return Ok(ControlFlow::Break(()));
                }
                Err(super::preview_ring::WriteError::InvalidPosition) => {
                    return Err(DecodeError::InvalidAudio(
                        "preview ring rejected chunk position".into(),
                    ));
                }
            }
        }
    })?;
    if matches!(result, ControlFlow::Continue(())) {
        producer.set_eof(position);
    }
    Ok(())
}

/// Interleaved stereo floating point PCM at the mixer's fixed sample rate.
#[derive(Clone, Debug)]
pub struct DecodedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl DecodedAudio {
    pub fn duration(&self) -> Duration {
        if self.sample_rate == 0 {
            return Duration::ZERO;
        }
        Duration::from_secs_f64(self.samples.len() as f64 / (f64::from(self.sample_rate) * 2.0))
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / MIX_CHANNELS
    }
}

#[derive(Debug)]
pub enum DecodeError {
    Open(std::io::Error),
    Unsupported(String),
    InvalidAudio(String),
    FfmpegUnavailable(String),
    Ffmpeg(String),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open(error) => write!(f, "could not open audio file: {error}"),
            Self::Unsupported(error) => write!(f, "unsupported audio: {error}"),
            Self::InvalidAudio(error) => write!(f, "invalid audio: {error}"),
            Self::FfmpegUnavailable(error) => {
                write!(f, "FFmpeg audio fallback unavailable: {error}")
            }
            Self::Ffmpeg(error) => write!(f, "FFmpeg audio decode failed: {error}"),
        }
    }
}
impl std::error::Error for DecodeError {}

/// Decode the first audio stream in a file and resample it to 48 kHz stereo.
///
/// Symphonia decodes common formats in process. When it cannot decode a file,
/// an optional `ffmpeg` subprocess provides broader legacy format support.
/// The Opus path remains implemented with the safe `opus-pure` decoder.
pub fn decode_file(path: impl AsRef<Path>) -> Result<DecodedAudio, DecodeError> {
    let path = path.as_ref();
    let mut file = BufReader::new(File::open(path).map_err(DecodeError::Open)?);
    let is_opus = {
        let prefix = file.fill_buf().map_err(DecodeError::Open)?;
        prefix.starts_with(b"OggS")
            && prefix.get(26).is_some_and(|segments| {
                let start = 27 + usize::from(*segments);
                prefix.get(start..start + 8) == Some(b"OpusHead")
            })
    };
    if is_opus {
        return decode_opus(file);
    }
    drop(file);
    match decode_symphonia(path) {
        Ok(audio) => Ok(audio),
        Err(symphonia_error) => match decode_ffmpeg(path) {
            Ok(audio) => Ok(audio),
            Err(DecodeError::FfmpegUnavailable(ffmpeg_error)) => {
                Err(DecodeError::Unsupported(format!(
                    "Symphonia: {symphonia_error}; FFmpeg fallback is unavailable: {ffmpeg_error}"
                )))
            }
            Err(ffmpeg_error) => Err(DecodeError::InvalidAudio(format!(
                "Symphonia: {symphonia_error}; {ffmpeg_error}"
            ))),
        },
    }
}

/// Decode a compressed preview with Symphonia gapless trims enabled.
pub fn decode_gapless_preview_reference(
    path: impl AsRef<Path>,
) -> Result<DecodedAudio, DecodeError> {
    decode_symphonia_mode(path.as_ref(), true)
}

/// Decode audio and apply a file's track ReplayGain/R128 metadata when enabled.
/// The metadata lookup is opt-in to match `audio/normalize_songs` and avoid
/// adding a probe subprocess to ordinary playback.
pub fn decode_file_with_normalization(
    path: impl AsRef<Path>,
    enabled: bool,
) -> Result<DecodedAudio, DecodeError> {
    let path = path.as_ref();
    let mut decoded = decode_file(path)?;
    if enabled && let Some(gain_db) = read_track_gain_db(path) {
        let gain = 10.0_f32.powf(gain_db / 20.0);
        for sample in &mut decoded.samples {
            *sample *= gain;
        }
    }
    Ok(decoded)
}

fn read_track_gain_db(path: &Path) -> Option<f32> {
    const MAX_GAIN_TAG_OUTPUT: usize = 64 * 1024;
    let mut command = Command::new(crate::video::resolve_tool("ffprobe", "PERFORMOUS_FFPROBE"));
    command
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream_tags=R128_TRACK_GAIN,REPLAYGAIN_TRACK_GAIN:format_tags=R128_TRACK_GAIN,REPLAYGAIN_TRACK_GAIN",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(path)
        .stdin(Stdio::null());
    let output =
        crate::video::run_bounded_probe(&mut command, MAX_GAIN_TAG_OUTPUT, Duration::from_secs(5))
            .ok()?;
    if !output.status.success() {
        return None;
    }
    let tags = String::from_utf8_lossy(&output.stdout);
    parse_track_gain_db(&tags)
}

fn parse_track_gain_db(tags: &str) -> Option<f32> {
    let mut replay_gain = None;
    let mut r128_gain = None;
    for line in tags.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_start_matches("TAG:").to_ascii_uppercase();
        let value = value.trim().trim_matches('"');
        match key.as_str() {
            "REPLAYGAIN_TRACK_GAIN" => {
                replay_gain = value
                    .trim_end_matches(['d', 'D', 'b', 'B'])
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|gain| gain.is_finite());
            }
            "R128_TRACK_GAIN" => {
                r128_gain = value
                    .parse::<f32>()
                    .ok()
                    .filter(|gain| gain.is_finite())
                    .map(|gain| gain / 256.0 + 5.0);
            }
            _ => {}
        }
    }
    r128_gain.or(replay_gain)
}

const DECODE_CHUNK_FRAMES: usize = 4096;

fn decode_symphonia_chunks_mode(
    path: &Path,
    gapless: bool,
    mut emit: impl FnMut(&[f32]) -> Result<(), DecodeError>,
) -> Result<(), DecodeError> {
    decode_symphonia_chunks_from(path, 0, gapless, |chunk| {
        emit(chunk)?;
        Ok(ControlFlow::Continue(()))
    })
    .map(|_| ())
}

/// Decode chunks beginning at an absolute output frame. The callback can stop
/// decoding after any emitted chunk; chunk positions are `start_frame` plus
/// the frame counts of earlier chunks. Seeking is deliberately limited to PCM
/// WAV, whose packet timestamps and decoder reset behavior have been checked
/// against full-file decoding.
fn decode_symphonia_chunks_from(
    path: &Path,
    start_frame: usize,
    enable_gapless: bool,
    mut emit: impl FnMut(&[f32]) -> Result<ControlFlow<(), ()>, DecodeError>,
) -> Result<ControlFlow<(), ()>, DecodeError> {
    let mut file = File::open(path).map_err(DecodeError::Open)?;
    file.rewind().map_err(DecodeError::Open)?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|ext| ext.to_str()) {
        hint.with_extension(extension);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            source,
            &FormatOptions {
                enable_gapless,
                ..FormatOptions::default()
            },
            &MetadataOptions::default(),
        )
        .map_err(|error| DecodeError::Unsupported(error.to_string()))?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|track| track.codec_params.channels.is_some())
        .ok_or_else(|| DecodeError::InvalidAudio("no decodable audio track".into()))?;
    let track_id = track.id;
    let codec = track.codec_params.codec;
    let params = track.codec_params.clone();
    let is_wav = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav") || ext.eq_ignore_ascii_case("wave"));
    let is_compressed_preview = matches!(
        codec,
        symphonia::core::codecs::CODEC_TYPE_MP3 | symphonia::core::codecs::CODEC_TYPE_VORBIS
    );
    let can_seek = is_wav && codec == symphonia::core::codecs::CODEC_TYPE_PCM_S16LE;
    if start_frame > 0 && !can_seek && !is_compressed_preview {
        return Err(DecodeError::Unsupported(
            "seeked Symphonia decode currently supports PCM S16LE WAV only".into(),
        ));
    }
    if start_frame > 0
        && let (Some(source_frames), Some(rate)) = (params.n_frames, params.sample_rate)
    {
        let output_frames =
            usize::try_from(u128::from(source_frames) * u128::from(MIX_RATE) / u128::from(rate))
                .map_err(|_| DecodeError::InvalidAudio("decoded audio is too large".into()))?;
        if start_frame >= output_frames {
            return Ok(ControlFlow::Continue(()));
        }
    }
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|error| DecodeError::Unsupported(error.to_string()))?;
    let mut source = Vec::<f32>::new();
    let mut channels = None;
    let mut source_rate = None;
    let mut source_base_frame = 0_usize;
    let mut source_frames = 0_usize;
    let mut output_frame = start_frame;
    let mut output = Vec::with_capacity(DECODE_CHUNK_FRAMES * MIX_CHANNELS);
    if start_frame > 0 && can_seek {
        let target_seconds = start_frame as f64 / f64::from(MIX_RATE);
        let whole_seconds = target_seconds.floor() as u64;
        let seeked = format
            .seek(
                symphonia::core::formats::SeekMode::Accurate,
                symphonia::core::formats::SeekTo::Time {
                    time: symphonia::core::units::Time::new(
                        whole_seconds,
                        target_seconds - whole_seconds as f64,
                    ),
                    track_id: Some(track_id),
                },
            )
            .map_err(|error| DecodeError::Unsupported(format!("PCM WAV seek failed: {error}")))?;
        source_base_frame = usize::try_from(seeked.actual_ts)
            .map_err(|_| DecodeError::InvalidAudio("PCM WAV seek timestamp is too large".into()))?;
        source_frames = source_base_frame;
        decoder.reset();
    }
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error))
                if error.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                return Err(DecodeError::InvalidAudio("decoder reset required".into()));
            }
            Err(error) => return Err(DecodeError::InvalidAudio(error.to_string())),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(error) => return Err(DecodeError::InvalidAudio(error.to_string())),
        };
        if start_frame > 0 && can_seek && source.is_empty() {
            source_base_frame = usize::try_from(packet.ts()).map_err(|_| {
                DecodeError::InvalidAudio("PCM WAV packet timestamp is too large".into())
            })?;
            source_frames = source_base_frame;
        }
        let spec = *decoded.spec();
        let count = spec.channels.count();
        if count == 0 || count > 64 || spec.rate == 0 {
            return Err(DecodeError::InvalidAudio(format!(
                "invalid stream format: {count} channels at {} Hz",
                spec.rate
            )));
        }
        if channels.is_some_and(|previous| previous != count)
            || source_rate.is_some_and(|previous| previous != spec.rate)
        {
            return Err(DecodeError::InvalidAudio(
                "audio stream changes channel count or sample rate".into(),
            ));
        }
        channels = Some(count);
        source_rate = Some(spec.rate);
        let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buffer.copy_interleaved_ref(decoded);
        source
            .try_reserve(buffer.samples().len())
            .map_err(|error| {
                DecodeError::InvalidAudio(format!("cannot reserve decoded audio: {error}"))
            })?;
        source.extend_from_slice(buffer.samples());
        source_frames += buffer.samples().len() / count;
        if let ControlFlow::Break(()) = emit_resampled_available(
            &mut source,
            &mut source_base_frame,
            source_frames,
            &mut output_frame,
            count,
            spec.rate,
            false,
            &mut output,
            &mut emit,
        )? {
            return Ok(ControlFlow::Break(()));
        }
    }
    let channels = channels
        .ok_or_else(|| DecodeError::InvalidAudio("audio stream contains no samples".into()))?;
    let rate = source_rate.ok_or_else(|| {
        DecodeError::InvalidAudio("audio stream contains no valid sample rate".into())
    })?;
    if source_frames == 0 {
        return Err(DecodeError::InvalidAudio(
            "audio stream contains no samples".into(),
        ));
    }
    if let ControlFlow::Break(()) = emit_resampled_available(
        &mut source,
        &mut source_base_frame,
        source_frames,
        &mut output_frame,
        channels,
        rate,
        true,
        &mut output,
        &mut emit,
    )? {
        return Ok(ControlFlow::Break(()));
    }
    if !output.is_empty() {
        if let ControlFlow::Break(()) = emit(&output)? {
            return Ok(ControlFlow::Break(()));
        }
    }
    Ok(ControlFlow::Continue(()))
}

fn decode_symphonia(path: &Path) -> Result<DecodedAudio, DecodeError> {
    decode_symphonia_mode(path, false)
}

fn decode_symphonia_mode(path: &Path, gapless: bool) -> Result<DecodedAudio, DecodeError> {
    let mut samples = Vec::new();
    decode_symphonia_chunks_mode(path, gapless, |chunk| {
        samples.try_reserve(chunk.len()).map_err(|error| {
            DecodeError::InvalidAudio(format!("cannot reserve resampled audio: {error}"))
        })?;
        samples.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(DecodedAudio {
        samples,
        sample_rate: MIX_RATE,
    })
}

#[allow(clippy::too_many_arguments)]
fn emit_resampled_available(
    source: &mut Vec<f32>,
    source_base_frame: &mut usize,
    source_frames: usize,
    output_frame: &mut usize,
    channels: usize,
    rate: u32,
    eof: bool,
    output: &mut Vec<f32>,
    emit: &mut impl FnMut(&[f32]) -> Result<ControlFlow<(), ()>, DecodeError>,
) -> Result<ControlFlow<(), ()>, DecodeError> {
    let output_limit = if eof {
        usize::try_from((source_frames as u128 * u128::from(MIX_RATE)) / u128::from(rate))
            .map_err(|_| DecodeError::InvalidAudio("decoded audio is too large".into()))?
    } else {
        usize::MAX
    };
    while *output_frame < output_limit {
        let src = *output_frame as f64 * f64::from(rate) / f64::from(MIX_RATE);
        let source_low = src.floor() as usize;
        if !eof && source_low + 1 >= source_frames {
            break;
        }
        let low = source_low.min(source_frames - 1);
        let high = (low + 1).min(source_frames - 1);
        let local_low = low - *source_base_frame;
        let local_high = high - *source_base_frame;
        let blend = (src - low as f64) as f32;
        let left = interpolate_channel(source, channels, local_low, local_high, blend, 0);
        let right = if channels == 1 {
            left
        } else {
            interpolate_channel(source, channels, local_low, local_high, blend, 1)
        };
        output.extend([left, right]);
        *output_frame += 1;
        if output.len() == DECODE_CHUNK_FRAMES * MIX_CHANNELS {
            if let ControlFlow::Break(()) = emit(output)? {
                return Ok(ControlFlow::Break(()));
            }
            output.clear();
        }
    }
    if !eof && *output_frame > 0 {
        let next_src = *output_frame as f64 * f64::from(rate) / f64::from(MIX_RATE);
        let retain_from = next_src.floor() as usize;
        if retain_from > *source_base_frame {
            let discard_frames = retain_from - *source_base_frame;
            source.drain(..discard_frames * channels);
            *source_base_frame = retain_from;
        }
    }
    Ok(ControlFlow::Continue(()))
}

/// Decode through a child process to keep FFmpeg's native codecs isolated.
/// The pipe is consumed in bounded chunks and converted directly into the
/// final interleaved sample vector, avoiding an extra full-size output buffer.
fn decode_ffmpeg(path: &Path) -> Result<DecodedAudio, DecodeError> {
    let mut child = Command::new(crate::video::resolve_tool("ffmpeg", "PERFORMOUS_FFMPEG"))
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args([
            "-map",
            "0:a:0",
            "-vn",
            "-sn",
            "-dn",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "f32le",
            "-acodec",
            "pcm_f32le",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                DecodeError::FfmpegUnavailable(error.to_string())
            } else {
                DecodeError::Ffmpeg(error.to_string())
            }
        })?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| DecodeError::Ffmpeg("stdout was not piped".into()))?;
    let mut reader = BufReader::new(stdout);
    let mut samples = Vec::new();
    let mut bytes = [0_u8; 16 * 1024];
    let mut partial = [0_u8; 4];
    let mut partial_len = 0;
    let read_result = (|| -> Result<(), DecodeError> {
        loop {
            let count = reader
                .read(&mut bytes)
                .map_err(|error| DecodeError::Ffmpeg(error.to_string()))?;
            if count == 0 {
                break;
            }
            let incoming_samples = (count + partial_len)
                .checked_div(4)
                .and_then(|count| count.checked_add(1))
                .ok_or_else(|| DecodeError::Ffmpeg("audio stream is too large".into()))?;
            samples.try_reserve(incoming_samples).map_err(|error| {
                DecodeError::InvalidAudio(format!("cannot reserve FFmpeg audio: {error}"))
            })?;
            let mut offset = 0;
            if partial_len > 0 {
                let needed = 4 - partial_len;
                let copied = needed.min(count);
                partial[partial_len..partial_len + copied].copy_from_slice(&bytes[..copied]);
                partial_len += copied;
                offset += copied;
                if partial_len == 4 {
                    samples.push(sanitize_sample(f32::from_le_bytes(partial)));
                    partial_len = 0;
                }
            }
            let aligned_end = offset + (count - offset) / 4 * 4;
            for sample in bytes[offset..aligned_end].as_chunks::<4>().0 {
                samples.push(sanitize_sample(f32::from_le_bytes(*sample)));
            }
            let remaining = count - aligned_end;
            if remaining > 0 {
                partial[..remaining].copy_from_slice(&bytes[aligned_end..count]);
                partial_len = remaining;
            }
        }
        if partial_len != 0 {
            return Err(DecodeError::Ffmpeg(
                "truncated float sample from output pipe".into(),
            ));
        }
        Ok(())
    })();
    if let Err(error) = read_result {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    let status = child
        .wait()
        .map_err(|error| DecodeError::Ffmpeg(error.to_string()))?;
    if !status.success() {
        return Err(DecodeError::Ffmpeg(format!("process exited with {status}")));
    }
    if samples.len() < MIX_CHANNELS || samples.len() % MIX_CHANNELS != 0 {
        return Err(DecodeError::InvalidAudio(
            "FFmpeg stream contains no complete stereo frames".into(),
        ));
    }
    Ok(DecodedAudio {
        samples,
        sample_rate: MIX_RATE,
    })
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn decode_opus(file: BufReader<File>) -> Result<DecodedAudio, DecodeError> {
    let bad_audio = |error: opus_pure::Error| DecodeError::InvalidAudio(error.to_string());
    let mut reader = OggOpusReader::new(file).map_err(bad_audio)?;
    let channels = usize::from(reader.head().channel_count);
    if channels == 0 || channels > 2 {
        return Err(DecodeError::InvalidAudio(format!(
            "unsupported Opus channel count: {channels}"
        )));
    }
    let mut decoder = reader.head().decoder(MIX_RATE as i32).map_err(bad_audio)?;
    let mut trim = Trim::new(reader.head(), MIX_RATE as i32, channels).map_err(bad_audio)?;
    let block_samples = MAX_PACKET_SAMPLES
        .checked_mul(channels)
        .ok_or_else(|| DecodeError::InvalidAudio("Opus packet is too large".into()))?;
    let mut block = Vec::new();
    block.try_reserve_exact(block_samples).map_err(|error| {
        DecodeError::InvalidAudio(format!("cannot reserve Opus packet: {error}"))
    })?;
    block.resize(block_samples, 0.0);
    let mut packet = OggPacket::default();
    let mut samples = Vec::new();
    while reader.read_packet_into(&mut packet).map_err(bad_audio)? {
        let count = decoder
            .decode(&packet.data, MAX_PACKET_SAMPLES, &mut block)
            .map_err(bad_audio)?;
        let decoded_samples = count
            .checked_mul(channels)
            .filter(|&count| count <= block.len())
            .ok_or_else(|| DecodeError::InvalidAudio("invalid Opus packet size".into()))?;
        let decoded = trim.keep(&packet, &block[..decoded_samples]);
        let output_samples = decoded
            .len()
            .checked_mul(if channels == 1 { MIX_CHANNELS } else { 1 })
            .ok_or_else(|| DecodeError::InvalidAudio("Opus stream is too large".into()))?;
        samples.try_reserve(output_samples).map_err(|error| {
            DecodeError::InvalidAudio(format!("cannot reserve Opus audio: {error}"))
        })?;
        if channels == 1 {
            samples.extend(decoded.iter().flat_map(|sample| [*sample; 2]));
        } else {
            samples.extend_from_slice(decoded);
        }
    }
    if samples.is_empty() {
        return Err(DecodeError::InvalidAudio(
            "Opus stream contains no samples".into(),
        ));
    }
    Ok(DecodedAudio {
        samples,
        sample_rate: MIX_RATE,
    })
}

fn interpolate_channel(
    samples: &[f32],
    channels: usize,
    low: usize,
    high: usize,
    blend: f32,
    channel: usize,
) -> f32 {
    let source_channel = channel.min(channels - 1);
    let a = samples[low * channels + source_channel];
    let b = samples[high * channels + source_channel];
    (a + (b - a) * blend).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_sample_rate_has_zero_duration_without_panicking() {
        let audio = DecodedAudio {
            samples: vec![0.0, 0.0],
            sample_rate: 0,
        };
        assert_eq!(audio.duration(), Duration::ZERO);
    }

    #[test]
    fn chunked_resampler_matches_whole_buffer_samples_and_length() {
        for (rate, channels, packet_frames) in [(44_100, 2, 137), (96_000, 1, 251), (48_000, 2, 64)]
        {
            let frames = 10_003;
            let source = (0..frames * channels)
                .map(|index| ((index * 37 % 2001) as f32 - 1000.0) / 1000.0)
                .collect::<Vec<_>>();
            let expected_frames =
                (frames as u128 * u128::from(MIX_RATE) / u128::from(rate)) as usize;
            let mut expected = Vec::with_capacity(expected_frames * MIX_CHANNELS);
            for frame in 0..expected_frames {
                let src = frame as f64 * f64::from(rate) / f64::from(MIX_RATE);
                let low = (src.floor() as usize).min(frames - 1);
                let high = (low + 1).min(frames - 1);
                let blend = (src - low as f64) as f32;
                let left = interpolate_channel(&source, channels, low, high, blend, 0);
                let right = if channels == 1 {
                    left
                } else {
                    interpolate_channel(&source, channels, low, high, blend, 1)
                };
                expected.extend([left, right]);
            }

            let mut buffered = Vec::new();
            let mut base = 0;
            let mut output_frame = 0;
            let mut output_chunk = Vec::new();
            let mut actual = Vec::new();
            for packet in source.chunks(packet_frames * channels) {
                buffered.extend_from_slice(packet);
                let available_frames = base + buffered.len() / channels;
                assert!(matches!(
                    emit_resampled_available(
                        &mut buffered,
                        &mut base,
                        available_frames,
                        &mut output_frame,
                        channels,
                        rate,
                        false,
                        &mut output_chunk,
                        &mut |chunk| {
                            assert!(chunk.len() <= DECODE_CHUNK_FRAMES * MIX_CHANNELS);
                            actual.extend_from_slice(chunk);
                            Ok(ControlFlow::Continue(()))
                        },
                    )
                    .unwrap(),
                    ControlFlow::Continue(())
                ));
            }
            assert!(matches!(
                emit_resampled_available(
                    &mut buffered,
                    &mut base,
                    frames,
                    &mut output_frame,
                    channels,
                    rate,
                    true,
                    &mut output_chunk,
                    &mut |chunk| {
                        assert!(chunk.len() <= DECODE_CHUNK_FRAMES * MIX_CHANNELS);
                        actual.extend_from_slice(chunk);
                        Ok(ControlFlow::Continue(()))
                    },
                )
                .unwrap(),
                ControlFlow::Continue(())
            ));
            actual.extend_from_slice(&output_chunk);
            assert_eq!(actual, expected, "rate={rate}, channels={channels}");
        }
    }

    #[test]
    fn seeked_wav_decode_preserves_absolute_resampling_phase() {
        for (rate, channels, frames) in [(44_100, 2, 53_117), (22_050, 1, 25_019)] {
            let path = write_test_wav(rate, channels, frames);
            let whole = decode_symphonia(&path).expect("full WAV decode");
            let total_frames = whole.frames();
            // Deliberately move backward after the first seek, then restart
            // after having reached a later position.
            let seeks = [
                17_777_usize,
                137,
                4_099,
                total_frames - 23,
                total_frames / 2,
            ];

            for output_frame in seeks {
                let expected_end = (output_frame + 257).min(total_frames);
                let actual = decode_seeked_slice(&path, output_frame, expected_end)
                    .expect("seeked WAV decode");
                let expected =
                    &whole.samples[output_frame * MIX_CHANNELS..expected_end * MIX_CHANNELS];
                assert_eq!(
                    actual.len(),
                    expected.len(),
                    "rate={rate}, seek={output_frame}"
                );
                for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
                    assert!(
                        (got - want).abs() <= 1.0e-6,
                        "rate={rate}, channels={channels}, seek={output_frame}, sample={index}: {got} != {want}"
                    );
                }
            }
            // A second backward seek is performed by opening a new reader, which
            // also proves restart semantics without reusing stale decoder state.
            let back = decode_seeked_slice(&path, 113, 401).expect("backward restart");
            assert_eq!(back, whole.samples[113 * MIX_CHANNELS..401 * MIX_CHANNELS]);
            let eof = decode_seeked_slice(&path, total_frames, total_frames + 1)
                .expect("seek exactly to EOF");
            assert!(eof.is_empty());
            let past_eof = decode_seeked_slice(&path, total_frames + 1_000, total_frames + 1_001)
                .expect("seek beyond EOF");
            assert!(past_eof.is_empty());
            std::fs::remove_file(path).expect("remove generated WAV");
        }
    }

    #[test]
    fn chunk_decode_stops_after_cancel_with_absolute_positions() {
        // Use a rate distinct from the seeked-WAV tests.
        let path = write_test_wav(32_000, 2, 160_000);
        let whole = decode_symphonia(&path).expect("full WAV decode");
        for start_frame in [0, 17_777] {
            let mut observed = Vec::new();
            let result = decode_symphonia_chunks_from(&path, start_frame, false, |chunk| {
                let chunk_start = start_frame
                    + observed
                        .iter()
                        .map(|(_, samples): &(usize, Vec<f32>)| samples.len() / MIX_CHANNELS)
                        .sum::<usize>();
                observed.push((chunk_start, chunk.to_vec()));
                Ok(ControlFlow::Break(()))
            })
            .expect("cancelled WAV decode");
            assert!(matches!(result, ControlFlow::Break(())));
            assert_eq!(observed.len(), 1, "decoder should stop at the first chunk");
            let (chunk_start, chunk) = &observed[0];
            assert_eq!(*chunk_start, start_frame);
            let end = start_frame + chunk.len() / MIX_CHANNELS;
            assert_eq!(
                chunk.as_slice(),
                &whole.samples[start_frame * MIX_CHANNELS..end * MIX_CHANNELS]
            );
        }
        std::fs::remove_file(path).expect("remove generated WAV");
    }

    #[test]
    fn streamed_preview_output_matches_seeked_full_decode_across_rates_and_generations() {
        use super::super::preview_ring::{
            PREVIEW_RING_SAMPLES, PrepareResult, ReadResult, spsc_ring_at,
        };
        use std::sync::{Arc, atomic::AtomicBool};

        let path = write_test_wav(37_000, 2, 160_000);
        let full = decode_symphonia(&path).expect("full PCM WAV decode");
        let start = 17_777_usize;
        let duration = full.duration().as_secs_f64();
        // Verify the exact frame positions a device callback requests at both
        // sides of the 48 kHz mix rate, including 44.1 kHz skips and 96 kHz repeats.
        for output_rate in [44_100_u32, 96_000_u32] {
            let (mut producer, mut consumer) = spsc_ring_at(
                PREVIEW_RING_SAMPLES,
                duration,
                u64::from(output_rate),
                (start * 2) as i64,
            );
            stream_pcm_preview(
                &path,
                start,
                &mut producer,
                &Arc::new(AtomicBool::new(false)),
            )
            .expect("stream rate generation");
            assert_eq!(consumer.prepare((start * 2) as i64), PrepareResult::Ready);
            for output_frame in 0..2_000_usize {
                let source_frame = start
                    + (output_frame as f64 * f64::from(MIX_RATE) / f64::from(output_rate)).floor()
                        as usize;
                let got = consumer
                    .read_frame_at(source_frame as i64)
                    .expect("frame available");
                let index = source_frame * MIX_CHANNELS;
                assert_eq!(got, (full.samples[index], full.samples[index + 1]));
            }
        }

        // A fresh generation is the supported backward seek/reset path. Two
        // independent stems at the same seek position mix without sharing cursors.
        let seek = 113_usize;
        let (mut first_writer, mut first_reader) =
            spsc_ring_at(PREVIEW_RING_SAMPLES, duration, 2, (seek * 2) as i64);
        let (mut second_writer, mut second_reader) =
            spsc_ring_at(PREVIEW_RING_SAMPLES, duration, 2, (seek * 2) as i64);
        let cancelled = Arc::new(AtomicBool::new(false));
        stream_pcm_preview(&path, seek, &mut first_writer, &cancelled).expect("first stem");
        stream_pcm_preview(&path, seek, &mut second_writer, &cancelled).expect("second stem");
        let index = seek * MIX_CHANNELS;
        let expected = (full.samples[index], full.samples[index + 1]);
        let first = first_reader
            .read_frame_at(seek as i64)
            .expect("first stem frame");
        let second = second_reader
            .read_frame_at(seek as i64)
            .expect("second stem frame");
        assert_eq!(first, expected);
        assert_eq!(second, expected);
        assert_eq!(
            (first.0 + second.0, first.1 + second.1),
            (full.samples[index] * 2.0, full.samples[index + 1] * 2.0)
        );
        let end = full.frames() as i64;
        assert_eq!(
            first_reader.read_frame_at(end),
            Err(ReadResult::EndOfStream)
        );
        std::fs::remove_file(path).expect("remove generated WAV");
    }

    fn decode_seeked_slice(
        path: &Path,
        output_start: usize,
        output_end: usize,
    ) -> Result<Vec<f32>, DecodeError> {
        let mut result = Vec::new();
        let control = decode_symphonia_chunks_from(path, output_start, false, |chunk| {
            let remaining = output_end.saturating_sub(output_start) * MIX_CHANNELS;
            result.extend_from_slice(
                &chunk[..chunk.len().min(remaining.saturating_sub(result.len()))],
            );
            Ok(ControlFlow::Continue(()))
        })?;
        assert!(matches!(control, ControlFlow::Continue(())));
        Ok(result)
    }

    fn write_test_wav(rate: u32, channels: usize, frames: usize) -> std::path::PathBuf {
        use std::io::Write;

        static NEXT_WAV_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let id = NEXT_WAV_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "performous-seek-parity-{}-{id}-{rate}-{channels}.wav",
            std::process::id()
        ));
        let channel_count = channels as u16;
        let data_bytes = (frames * channels * 2) as u32;
        let mut file = File::create(&path).expect("create WAV");
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16_u32.to_le_bytes()).unwrap();
        file.write_all(&1_u16.to_le_bytes()).unwrap();
        file.write_all(&channel_count.to_le_bytes()).unwrap();
        file.write_all(&rate.to_le_bytes()).unwrap();
        file.write_all(&(rate * u32::from(channel_count) * 2).to_le_bytes())
            .unwrap();
        file.write_all(&(channel_count * 2).to_le_bytes()).unwrap();
        file.write_all(&16_u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data_bytes.to_le_bytes()).unwrap();
        let mut pcm = Vec::with_capacity(data_bytes as usize);
        for frame in 0..frames {
            for channel in 0..channels {
                let value = (((frame * 97 + channel * 313) % 60_001) as i32 - 30_000) as i16;
                pcm.extend_from_slice(&value.to_le_bytes());
            }
        }
        file.write_all(&pcm).unwrap();
        path
    }

    #[test]
    fn ffmpeg_subprocess_fallback_decodes_wma_when_available() {
        if !Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
        {
            return;
        }
        let path = std::env::temp_dir().join(format!(
            "performous-audio-fallback-{}.wma",
            std::process::id()
        ));
        let status = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=0.25",
                "-c:a",
                "wmav2",
                "-y",
            ])
            .arg(&path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("run installed FFmpeg to build WMA fixture");
        if !status.success() {
            let _ = std::fs::remove_file(path);
            return;
        }
        assert!(
            decode_symphonia(&path).is_err(),
            "WMA fixture should exercise the fallback"
        );
        let decoded = decode_file(&path).expect("fallback should decode WMA");
        assert_eq!(decoded.sample_rate, MIX_RATE);
        assert!(decoded.frames() >= 10_000);
        assert!(decoded.samples.iter().all(|sample| sample.is_finite()));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn r128_metadata_precedes_replaygain_metadata() {
        assert_eq!(
            parse_track_gain_db("TAG:REPLAYGAIN_TRACK_GAIN=3.0 dB\n"),
            Some(3.0)
        );
        assert_eq!(
            parse_track_gain_db("TAG:REPLAYGAIN_TRACK_GAIN=3.0 dB\nTAG:R128_TRACK_GAIN=256\n"),
            Some(6.0)
        );
        assert_eq!(parse_track_gain_db("REPLAYGAIN_TRACK_GAIN=invalid\n"), None);
    }

    #[test]
    fn replaygain_normalization_applies_track_metadata_when_tools_are_available() {
        for tool in ["ffmpeg", "ffprobe"] {
            if !Command::new(tool)
                .arg("-version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
            {
                return;
            }
        }
        let path =
            std::env::temp_dir().join(format!("performous-replaygain-{}.ogg", std::process::id()));
        let status = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=0.1",
                "-metadata",
                "REPLAYGAIN_TRACK_GAIN=-6.0 dB",
                "-c:a",
                "libvorbis",
                "-y",
            ])
            .arg(&path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("run installed FFmpeg to build ReplayGain fixture");
        if !status.success() {
            let _ = std::fs::remove_file(path);
            return;
        }
        let original = decode_file(&path).expect("decode Vorbis fixture");
        let normalized = decode_file_with_normalization(&path, true).expect("normalize fixture");
        let index = original
            .samples
            .iter()
            .position(|sample| sample.abs() > 0.01)
            .expect("fixture has audible samples");
        let ratio = normalized.samples[index] / original.samples[index];
        assert!((ratio - 10.0_f32.powf(-6.0 / 20.0)).abs() < 0.01);
        let _ = std::fs::remove_file(path);
    }
}

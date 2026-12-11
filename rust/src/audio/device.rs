use std::{
    collections::HashMap,
    collections::VecDeque,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use cpal::{
    BufferSize, FromSample, Sample, SizedSample, SupportedBufferSize,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use super::{
    AudioClock, Stem,
    decode::{DecodedAudio, MIX_CHANNELS, MIX_RATE, decode_file},
    preview_ring::{Consumer as PreviewConsumer, ReadResult as PreviewReadResult},
};

#[derive(Debug)]
pub enum AudioError {
    NoOutputDevice,
    NoInputDevice,
    Backend(String),
    Decode(super::DecodeError),
    InvalidInputChannel { requested: usize, available: usize },
}
impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoOutputDevice => write!(f, "no default audio output device"),
            Self::NoInputDevice => write!(f, "no default microphone input device"),
            Self::Backend(error) => write!(f, "audio backend: {error}"),
            Self::Decode(error) => write!(f, "{error}"),
            Self::InvalidInputChannel {
                requested,
                available,
            } => write!(
                f,
                "input channel {requested} is unavailable; this stream has {available} channel(s)"
            ),
        }
    }
}
impl std::error::Error for AudioError {}

fn validate_stream_config(channels: usize, sample_rate: u32) -> Result<(), AudioError> {
    if !(1..=64).contains(&channels) {
        return Err(AudioError::Backend(format!(
            "unsupported audio channel count: {channels}"
        )));
    }
    if !(1..=768_000).contains(&sample_rate) {
        return Err(AudioError::Backend(format!(
            "unsupported audio sample rate: {sample_rate} Hz"
        )));
    }
    Ok(())
}
impl From<super::DecodeError> for AudioError {
    fn from(value: super::DecodeError) -> Self {
        Self::Decode(value)
    }
}

fn preview_fade_step(output_rate: u32) -> f32 {
    (f64::from(MIX_RATE) / f64::from(output_rate) / f64::from(MIX_RATE)) as f32
}

struct PlayingStem {
    name: String,
    audio: AudioSource,
    gain: f32,
    one_shot: bool,
    start_frame: f64,
}

/// Audio samples exposed to the callback through one concrete playback seam.
/// The current source owns the same contiguous decoded PCM as before; keeping
/// frame access here lets other bounded sources be added without changing the
/// mixer or its timing rules.
enum AudioSource {
    Contiguous(DecodedAudio),
    PreviewRing(PreviewConsumer),
}

impl AudioSource {
    fn frames(&self) -> usize {
        match self {
            Self::Contiguous(audio) => audio.frames(),
            Self::PreviewRing(ring) => (ring.duration() * f64::from(MIX_RATE)) as usize,
        }
    }

    fn duration(&self) -> Duration {
        match self {
            Self::Contiguous(audio) => audio.duration(),
            Self::PreviewRing(ring) => Duration::from_secs_f64(ring.duration()),
        }
    }

    fn frame(&mut self, frame: usize) -> Option<(f32, f32)> {
        match self {
            Self::Contiguous(audio) => {
                let index = frame.checked_mul(MIX_CHANNELS)?;
                Some((*audio.samples.get(index)?, *audio.samples.get(index + 1)?))
            }
            Self::PreviewRing(ring) => match ring.read_frame_at(frame as i64) {
                Ok(pair) => Some(pair),
                Err(PreviewReadResult::NotReady | PreviewReadResult::EndOfStream) => None,
                Err(PreviewReadResult::SeekRequired | PreviewReadResult::Read) => None,
            },
        }
    }
}
struct Playback {
    stems: Vec<PlayingStem>,
    preview_gain: f32,
    fading_previews: Vec<FadingPreview>,
    frame: f64,
    song_end_frame: Option<usize>,
    paused: bool,
    looping: bool,
    preview: bool,
    volume: f32,
    suppress_center_channel: bool,
    guide_tone: Option<super::synth::GuideTone>,
    pass_through: Vec<Arc<Mutex<MicrophoneQueue>>>,
    pass_through_enabled: bool,
    pass_through_ratio: f32,
    clock: AudioClock,
}

/// A browser preview kept audible while the next decoded preview fades in.
struct FadingPreview {
    stems: Vec<PlayingStem>,
    frame: f64,
    gain: f32,
    looping: bool,
    end_frame: Option<usize>,
}

/// Cross-platform output with one callback and one timeline for all stems.
pub struct AudioEngine {
    _stream: cpal::Stream,
    state: Arc<Mutex<Playback>>,
    sample_gains: HashMap<String, DecodedAudio>,
    sample_rate: u32,
}

/// A default-host device and its usable input/output channel counts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioDeviceInfo {
    pub name: String,
    /// Zero when the host cannot provide a default input configuration.
    pub input_channels: usize,
    /// Zero when the host cannot provide a default output configuration.
    pub output_channels: usize,
}

impl AudioEngine {
    pub fn new() -> Result<Self, AudioError> {
        Self::from_device(output_device(None)?, None)
    }

    /// Open the default output with a best-effort requested latency in seconds.
    /// Unsupported requests retain the host's default buffer configuration.
    pub fn new_with_latency(latency_seconds: f64) -> Result<Self, AudioError> {
        Self::from_device(output_device(None)?, Some(latency_seconds))
    }

    /// Open an output device whose host-reported name exactly matches `name`.
    pub fn with_device(name: &str) -> Result<Self, AudioError> {
        Self::from_device(output_device(Some(name))?, None)
    }

    /// Open a named output with a best-effort requested latency in seconds.
    pub fn with_device_and_latency(name: &str, latency_seconds: f64) -> Result<Self, AudioError> {
        Self::from_device(output_device(Some(name))?, Some(latency_seconds))
    }

    pub fn list_devices() -> Result<Vec<String>, AudioError> {
        Ok(cpal::default_host()
            .output_devices()
            .map_err(|error| AudioError::Backend(error.to_string()))?
            .filter_map(|device| device.name().ok())
            .collect())
    }

    /// Enumerate default-host devices with the channel counts each direction supports by default.
    pub fn list_devices_with_channels() -> Result<Vec<AudioDeviceInfo>, AudioError> {
        Ok(cpal::default_host()
            .devices()
            .map_err(|error| AudioError::Backend(error.to_string()))?
            .filter_map(|device| {
                let name = device.name().ok()?;
                let input_channels = device
                    .supported_input_configs()
                    .ok()
                    .into_iter()
                    .flatten()
                    .filter(|config| is_supported_capture_format(config.sample_format()))
                    .map(|config| usize::from(config.channels()))
                    .max()
                    .unwrap_or_else(|| {
                        device
                            .default_input_config()
                            .ok()
                            .map_or(0, |c| usize::from(c.channels()))
                    })
                    .min(11);
                let output_channels = device
                    .default_output_config()
                    .ok()
                    .map_or(0, |config| usize::from(config.channels()));
                (input_channels > 0 || output_channels > 0).then_some(AudioDeviceInfo {
                    name,
                    input_channels,
                    output_channels,
                })
            })
            .collect())
    }

    fn from_device(
        device: cpal::Device,
        requested_latency: Option<f64>,
    ) -> Result<Self, AudioError> {
        let supported = device
            .default_output_config()
            .map_err(|error| AudioError::Backend(error.to_string()))?;
        let config = supported.config();
        let channels = usize::from(config.channels);
        let sample_rate = config.sample_rate.0;
        validate_stream_config(channels, sample_rate)?;
        let state = Arc::new(Mutex::new(Playback {
            stems: Vec::new(),
            preview_gain: 1.0,
            fading_previews: Vec::new(),
            frame: 0.0,
            song_end_frame: None,
            paused: false,
            looping: false,
            preview: false,
            volume: 1.0,
            suppress_center_channel: false,
            guide_tone: None,
            pass_through: Vec::new(),
            pass_through_enabled: false,
            pass_through_ratio: 1.0,
            clock: AudioClock::new(sample_rate),
        }));
        let default_config = config.clone();
        let configured_stream = requested_latency
            .and_then(|latency| {
                buffer_size_for_latency(supported.buffer_size(), sample_rate, latency)
            })
            .and_then(|buffer_size| {
                let mut config = config.clone();
                config.buffer_size = buffer_size;
                build_output_stream(
                    &device,
                    &config,
                    supported.sample_format(),
                    channels,
                    sample_rate,
                    &state,
                )
                .ok()
                .and_then(|stream| stream.play().ok().map(|()| stream))
            });
        let stream = match configured_stream {
            Some(stream) => stream,
            None => {
                let stream = build_output_stream(
                    &device,
                    &default_config,
                    supported.sample_format(),
                    channels,
                    sample_rate,
                    &state,
                )?;
                stream
                    .play()
                    .map_err(|error| AudioError::Backend(error.to_string()))?;
                stream
            }
        };
        Ok(Self {
            _stream: stream,
            state,
            sample_gains: HashMap::new(),
            sample_rate,
        })
    }

    /// Replace the output stream only after the requested stream starts successfully.
    /// Playback state and loaded sample data are retained across the device change.
    pub fn replace_output(
        &mut self,
        name: Option<&str>,
        latency_seconds: f64,
    ) -> Result<(), AudioError> {
        let mut replacement = match name {
            Some(name) => Self::with_device_and_latency(name, latency_seconds)?,
            None => Self::new_with_latency(latency_seconds)?,
        };
        {
            let mut current = self
                .state
                .lock()
                .map_err(|_| AudioError::Backend("audio state lock poisoned".into()))?;
            let mut fresh = replacement
                .state
                .lock()
                .map_err(|_| AudioError::Backend("new audio state lock poisoned".into()))?;
            let position = current.clock.position();
            std::mem::swap(&mut *current, &mut *fresh);
            fresh.clock = AudioClock::new(replacement.sample_rate);
            fresh.clock.reset(position);
        }
        std::mem::swap(&mut self._stream, &mut replacement._stream);
        std::mem::swap(&mut self.state, &mut replacement.state);
        std::mem::swap(&mut self.sample_rate, &mut replacement.sample_rate);
        Ok(())
    }

    /// Decode all tracks before replacing current playback, so a failed stem
    /// leaves the currently playing song intact.
    pub fn play_paths<I, P>(&mut self, stems: I, start: Duration) -> Result<(), AudioError>
    where
        I: IntoIterator<Item = (String, P)>,
        P: AsRef<Path>,
    {
        let mut decoded = Vec::new();
        for (name, path) in stems {
            decoded.push(Stem {
                name,
                audio: decode_file(path)?,
            });
        }
        self.play_stems(decoded, start);
        Ok(())
    }

    pub fn play_stems(&mut self, stems: Vec<Stem>, start: Duration) {
        self.play_stems_with_preview(stems, start, false);
    }

    pub fn play_stems_with_preview(&mut self, stems: Vec<Stem>, start: Duration, preview: bool) {
        if let Ok(mut state) = self.state.lock() {
            state.fading_previews.retain(|fading| fading.gain > 0.0);
            if preview && state.preview && !state.stems.is_empty() {
                let old_stems = std::mem::take(&mut state.stems);
                let end_frame = old_stems
                    .iter()
                    .filter(|stem| !stem.one_shot)
                    .map(|stem| stem.audio.frames())
                    .max();
                let frame = state.frame;
                let gain = state.preview_gain;
                let looping = state.looping;
                state.fading_previews.push(FadingPreview {
                    stems: old_stems,
                    frame,
                    gain,
                    looping,
                    end_frame,
                });
            } else if !preview {
                state.fading_previews.clear();
            }
            state.preview_gain = if preview { 0.0 } else { 1.0 };
            state.stems = stems
                .into_iter()
                .map(|stem| PlayingStem {
                    name: stem.name,
                    audio: AudioSource::Contiguous(stem.audio),
                    gain: 1.0,
                    one_shot: false,
                    start_frame: 0.0,
                })
                .collect();
            state.song_end_frame = state
                .stems
                .iter()
                .filter(|stem| !stem.one_shot)
                .map(|stem| stem.audio.frames())
                .max();
            state.frame = start.as_secs_f64() * f64::from(MIX_RATE);
            state.paused = false;
            state.preview = preview;
            state.clock.reset(start);
        }
    }

    /// Activate a finite, pre-buffered browser preview backed by bounded PCM
    /// rings. Callers must wait until every ring reports ready before routing
    /// here, so the existing source remains audible during preparation.
    #[doc(hidden)]
    pub fn play_preview_rings(
        &mut self,
        stems: Vec<(String, PreviewConsumer)>,
        start: Duration,
    ) {
        if let Ok(mut state) = self.state.lock() {
            state.fading_previews.retain(|fading| fading.gain > 0.0);
            if state.preview && !state.stems.is_empty() {
                let old_stems = std::mem::take(&mut state.stems);
                let end_frame = old_stems
                    .iter()
                    .filter(|stem| !stem.one_shot)
                    .map(|stem| stem.audio.frames())
                    .max();
                let frame = state.frame;
                let gain = state.preview_gain;
                let looping = state.looping;
                state.fading_previews.push(FadingPreview {
                    stems: old_stems,
                    frame,
                    gain,
                    looping,
                    end_frame,
                });
            }
            state.preview_gain = 0.0;
            state.stems = stems
                .into_iter()
                .map(|(name, ring)| PlayingStem {
                    name,
                    audio: AudioSource::PreviewRing(ring),
                    gain: 1.0,
                    one_shot: false,
                    start_frame: 0.0,
                })
                .collect();
            state.song_end_frame = state
                .stems
                .iter()
                .map(|stem| stem.audio.frames())
                .max();
            state.frame = start.as_secs_f64() * f64::from(MIX_RATE);
            state.paused = false;
            state.preview = true;
            state.looping = false;
            state.clock.reset(start);
        }
    }

    pub fn load_sample(
        &mut self,
        id: impl Into<String>,
        path: impl AsRef<Path>,
    ) -> Result<(), AudioError> {
        let audio = decode_file(path)?;
        self.sample_gains.insert(id.into(), audio);
        Ok(())
    }

    pub fn play_sample(&self, id: &str) {
        self.play_sample_at_gain(id, 1.0);
    }

    pub fn play_sample_at_gain(&self, id: &str, gain: f32) {
        let Some(audio) = self.sample_gains.get(id) else {
            return;
        };
        if let Ok(mut state) = self.state.lock() {
            let start_frame = state.frame;
            state.stems.push(PlayingStem {
                name: format!("effect:{id}"),
                audio: AudioSource::Contiguous(audio.clone()),
                gain: gain.clamp(0.0, 1.0),
                one_shot: true,
                start_frame,
            });
        }
    }

    pub fn pause(&self, paused: bool) {
        if let Ok(mut state) = self.state.lock() {
            state.paused = paused;
        }
    }
    pub fn set_loop(&self, looping: bool) {
        if let Ok(mut state) = self.state.lock() {
            state.looping = looping;
        }
    }
    pub fn is_paused(&self) -> bool {
        self.state.lock().is_ok_and(|state| state.paused)
    }
    pub fn set_volume(&self, volume: f32) {
        if let Ok(mut state) = self.state.lock() {
            state.volume = volume.clamp(0.0, 1.0);
        }
    }

    pub fn toggle_guide_tone(&self, notes: &[crate::songs::Note]) {
        if let Ok(mut state) = self.state.lock() {
            state.guide_tone = state
                .guide_tone
                .is_none()
                .then(|| super::synth::GuideTone::new(notes));
        }
    }

    /// Apply the original center vocal cancellation to song stems.
    pub fn set_suppress_center_channel(&self, enabled: bool) {
        if let Ok(mut state) = self.state.lock() {
            state.suppress_center_channel = enabled;
        }
    }

    /// Mix an attached microphone into output and attenuate music by `ratio`.
    /// A ratio of 1 leaves music unchanged; larger values lower its level.
    pub fn set_microphone_pass_through(&self, microphone: &Microphone, enabled: bool, ratio: f32) {
        self.set_microphones_pass_through(&[(&microphone, None)], enabled, ratio);
    }

    /// Configure all microphone inputs routed into the output mix.
    pub fn set_microphones_pass_through(
        &self,
        microphones: &[(&Microphone, Option<&[usize]>)],
        enabled: bool,
        ratio: f32,
    ) {
        if let Ok(mut state) = self.state.lock() {
            state.pass_through = microphones
                .iter()
                .map(|(microphone, routing)| {
                    if let Ok(mut queue) = microphone.pass_through.lock() {
                        queue.routing = routing.map(<[usize]>::to_vec);
                    }
                    Arc::clone(&microphone.pass_through)
                })
                .collect();
            for (microphone, _) in microphones {
                microphone
                    .pass_through_enabled
                    .store(enabled, Ordering::Release);
            }
            state.pass_through_enabled = enabled;
            state.pass_through_ratio = ratio.max(1.0);
        }
    }
    pub fn set_stem_gain(&self, name: &str, gain: f32) {
        if let Ok(mut state) = self.state.lock()
            && let Some(stem) = state.stems.iter_mut().find(|stem| stem.name == name)
        {
            stem.gain = gain.clamp(0.0, 1.0);
        }
    }
    pub fn seek(&self, position: Duration) {
        if let Ok(mut state) = self.state.lock() {
            state.frame = position.as_secs_f64() * f64::from(MIX_RATE);
            if let Some(end) = state.song_end_frame {
                state.frame = state.frame.min(end as f64);
            }
            state.clock.reset(position);
        }
    }
    pub fn position(&self) -> Duration {
        self.state
            .lock()
            .map_or(Duration::ZERO, |state| state.clock.position())
    }
    pub fn duration(&self) -> Duration {
        self.state.lock().map_or(Duration::ZERO, |state| {
            state
                .stems
                .iter()
                .filter(|stem| !stem.one_shot)
                .map(|stem| stem.audio.duration())
                .max()
                .unwrap_or_default()
        })
    }
    pub fn is_playing(&self) -> bool {
        self.state.lock().is_ok_and(|state| {
            !state.paused
                && state
                    .stems
                    .iter()
                    .any(|stem| !stem.one_shot && state.frame < stem.audio.frames() as f64)
        })
    }
    pub fn stop(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.stems.clear();
            state.fading_previews.clear();
            state.preview_gain = 1.0;
            state.guide_tone = None;
            state.song_end_frame = None;
            state.frame = 0.0;
            state.clock.reset(Duration::ZERO);
        }
    }
}

fn output_device(name: Option<&str>) -> Result<cpal::Device, AudioError> {
    let host = cpal::default_host();
    if let Some(name) = name {
        return host
            .output_devices()
            .map_err(|error| AudioError::Backend(error.to_string()))?
            .find_map(|device| match device.name() {
                Ok(candidate) if candidate == name => Some(Ok(device)),
                Ok(_) => None,
                Err(error) => Some(Err(AudioError::Backend(error.to_string()))),
            })
            .transpose()?
            .ok_or_else(|| AudioError::Backend(format!("output device not found: {name}")));
    }
    host.default_output_device()
        .ok_or(AudioError::NoOutputDevice)
}

fn buffer_size_for_latency(
    supported: &SupportedBufferSize,
    sample_rate: u32,
    latency_seconds: f64,
) -> Option<BufferSize> {
    if sample_rate == 0 || !latency_seconds.is_finite() || !(0.0..=1.0).contains(&latency_seconds) {
        return None;
    }
    if latency_seconds == 0.0 {
        return None;
    }
    let SupportedBufferSize::Range { min, max } = *supported else {
        return None;
    };
    if min == 0 || min > max {
        return None;
    }
    let desired = latency_seconds * f64::from(sample_rate);
    if !desired.is_finite() || desired > f64::from(u32::MAX) {
        return None;
    }
    let frames = (desired.ceil() as u32).clamp(min, max);
    Some(BufferSize::Fixed(frames))
}

fn build_output_stream(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    sample_format: cpal::SampleFormat,
    channels: usize,
    sample_rate: u32,
    state: &Arc<Mutex<Playback>>,
) -> Result<cpal::Stream, AudioError> {
    let errors = |error| eprintln!("audio output stream error: {error}");
    let stream = match sample_format {
        cpal::SampleFormat::F32 => build_output::<f32>(
            device,
            config,
            channels,
            sample_rate,
            Arc::clone(state),
            errors,
        ),
        cpal::SampleFormat::F64 => build_output::<f64>(
            device,
            config,
            channels,
            sample_rate,
            Arc::clone(state),
            errors,
        ),
        cpal::SampleFormat::I16 => build_output::<i16>(
            device,
            config,
            channels,
            sample_rate,
            Arc::clone(state),
            errors,
        ),
        cpal::SampleFormat::I32 => build_output::<i32>(
            device,
            config,
            channels,
            sample_rate,
            Arc::clone(state),
            errors,
        ),
        cpal::SampleFormat::U16 => build_output::<u16>(
            device,
            config,
            channels,
            sample_rate,
            Arc::clone(state),
            errors,
        ),
        format => {
            return Err(AudioError::Backend(format!(
                "unsupported output sample format {format:?}"
            )));
        }
    };
    stream.map_err(|error| AudioError::Backend(error.to_string()))
}

fn build_output<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    rate: u32,
    state: Arc<Mutex<Playback>>,
    errors: impl FnMut(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample + FromSample<f32> + Send + 'static,
{
    device.build_output_stream(
        config,
        move |out: &mut [T], _| {
            let Ok(mut state) = state.lock() else {
                out.fill(T::from_sample(0.0));
                return;
            };
            if state.paused {
                out.fill(T::from_sample(0.0));
                return;
            }
            let frame_count = out.len() / channels;
            let pass_through = state.pass_through_enabled && !state.pass_through.is_empty();
            let attenuation = if pass_through {
                1.0 / state.pass_through_ratio
            } else {
                1.0
            };
            for frame in 0..frame_count {
                let output_mix_frame =
                    state.frame + frame as f64 * f64::from(MIX_RATE) / f64::from(rate);
                let mut music_left = 0.0;
                let mut music_right = 0.0;
                let mut effect_left = 0.0;
                let mut effect_right = 0.0;
                let looping = state.looping;
                let song_end_frame = state.song_end_frame;
                for stem in &mut state.stems {
                    let source_position = if stem.one_shot {
                        output_mix_frame - stem.start_frame
                    } else if looping {
                        song_end_frame
                            .filter(|end| *end > 0)
                            .map_or(output_mix_frame, |end| output_mix_frame % end as f64)
                    } else {
                        output_mix_frame
                    };
                    if source_position < 0.0 {
                        continue;
                    }
                    let source_frame = source_position.floor() as usize;
                    if let Some((left, right)) = stem.audio.frame(source_frame) {
                        if stem.one_shot {
                            effect_left += left * stem.gain;
                            effect_right += right * stem.gain;
                        } else {
                            music_left += left * stem.gain;
                            music_right += right * stem.gain;
                        }
                    }
                }
                let fade_step = preview_fade_step(rate);
                if state.preview {
                    state.preview_gain = (state.preview_gain + fade_step).min(1.0);
                }
                music_left *= state.preview_gain;
                music_right *= state.preview_gain;
                for fading in &mut state.fading_previews {
                    fading.gain = (fading.gain - fade_step).max(0.0);
                    let source_position = if fading.looping {
                        fading
                            .end_frame
                            .filter(|end| *end > 0)
                            .map_or(fading.frame, |end| fading.frame % end as f64)
                    } else {
                        fading.frame
                    };
                    if source_position >= 0.0 {
                        let source_frame = source_position.floor() as usize;
                        for stem in &mut fading.stems {
                            if let Some((left, right)) = stem.audio.frame(source_frame) {
                                music_left += left * stem.gain * fading.gain;
                                music_right += right * stem.gain * fading.gain;
                            }
                        }
                    }
                    fading.frame += f64::from(MIX_RATE) / f64::from(rate);
                }
                if state.suppress_center_channel && !state.preview {
                    (music_left, music_right) = suppress_center(music_left, music_right);
                }
                if let Some(guide) = &mut state.guide_tone {
                    let sample = guide.sample(output_mix_frame / f64::from(MIX_RATE), rate);
                    music_left = music_left * 0.3 + sample;
                    music_right = music_right * 0.3 + sample;
                }
                music_left *= attenuation;
                music_right *= attenuation;
                let mic = if pass_through {
                    state
                        .pass_through
                        .iter()
                        .filter_map(|queue| queue.try_lock().ok())
                        .map(|mut queue| queue.next_sample(rate))
                        .sum::<f32>()
                } else {
                    0.0
                };
                let left = music_left + effect_left + mic;
                let right = music_right + effect_right + mic;
                for channel in 0..channels {
                    let sample = if channel == 0 {
                        left
                    } else if channel == 1 {
                        right
                    } else {
                        (left + right) * 0.5
                    };
                    out[frame * channels + channel] =
                        T::from_sample((sample * state.volume).clamp(-1.0, 1.0));
                }
            }
            state.fading_previews.retain(|fading| fading.gain > 0.0);
            let previous_frame = state.frame;
            state.frame += frame_count as f64 * f64::from(MIX_RATE) / f64::from(rate);
            let mut clock_frames = if state.song_end_frame.is_some() {
                frame_count
            } else {
                0
            };
            if let Some(end) = state.song_end_frame.filter(|end| *end > 0) {
                if state.looping && state.frame >= end as f64 {
                    let remainder = state.frame % end as f64;
                    let after_wrap_frames =
                        (remainder * f64::from(rate) / f64::from(MIX_RATE)) as usize;
                    state.clock.reset(Duration::ZERO);
                    clock_frames = after_wrap_frames.min(frame_count);
                    state.frame = remainder;
                } else if !state.looping {
                    let frames_before_end = ((end as f64 - previous_frame).max(0.0)
                        * f64::from(rate)
                        / f64::from(MIX_RATE)) as usize;
                    clock_frames = clock_frames.min(frames_before_end);
                }
            }
            state.clock.advance(clock_frames);
            let current_frame = state.frame as usize;
            state
                .stems
                .retain(|stem| !stem.one_shot || current_frame < stem.audio.frames());
        },
        errors,
        None,
    )
}

/// Timestamped mono microphone samples; analyze them outside the device callback.
#[derive(Clone, Debug)]
pub struct AudioFrame {
    /// Mono view selected by the `Microphone` (or a downmix for the default API).
    pub samples: Vec<f32>,
    /// Individually separated input channels for routing multiple singers from one stream.
    pub channels: Vec<Vec<f32>>,
    pub sample_rate: u32,
    pub captured_at: Instant,
}

/// Bounded microphone samples shared by the capture and output callbacks.
struct MicrophoneQueue {
    samples: VecDeque<f32>,
    sample_rate: u32,
    phase: f64,
    max_samples: usize,
    routing: Option<Vec<usize>>,
}

impl MicrophoneQueue {
    fn new(sample_rate: u32) -> Result<Self, AudioError> {
        let max_samples = usize::try_from(sample_rate)
            .ok()
            .and_then(|rate| rate.checked_mul(2))
            .ok_or_else(|| AudioError::Backend("microphone buffer size overflow".into()))?;
        let mut samples = VecDeque::new();
        samples.try_reserve_exact(max_samples).map_err(|error| {
            AudioError::Backend(format!("cannot reserve microphone buffer: {error}"))
        })?;
        Ok(Self {
            samples,
            sample_rate,
            phase: 0.0,
            max_samples,
            routing: None,
        })
    }

    fn push(&mut self, channels: &[Vec<f32>], selected_channel: Option<usize>) {
        let Some(frames) = channels.first().map(Vec::len) else {
            return;
        };
        if self.routing.as_ref().is_some_and(Vec::is_empty) {
            return;
        }
        for frame in 0..frames {
            let sample = if let Some(routing) = &self.routing {
                routing
                    .iter()
                    .filter_map(|&selected| channels.get(selected))
                    .filter_map(|channel| channel.get(frame))
                    .sum::<f32>()
            } else if let Some(selected) = selected_channel {
                channels
                    .get(selected)
                    .and_then(|channel| channel.get(frame))
                    .copied()
                    .unwrap_or_default()
            } else {
                channels
                    .iter()
                    .filter_map(|channel| channel.get(frame))
                    .sum::<f32>()
            };
            self.samples.push_back(sample);
        }
        while self.samples.len() > self.max_samples {
            self.samples.pop_front();
            self.phase = (self.phase - 1.0).max(0.0);
        }
    }

    fn next_sample(&mut self, output_rate: u32) -> f32 {
        let index = self.phase.floor() as usize;
        if index + 1 >= self.samples.len() {
            return 0.0;
        }
        let blend = (self.phase - index as f64) as f32;
        let first = self.samples[index];
        let second = self.samples[index + 1];
        let sample = first + (second - first) * blend;
        self.phase += f64::from(self.sample_rate) / f64::from(output_rate.max(1));
        let consumed = self.phase.floor() as usize;
        if consumed > 0 {
            let count = consumed.min(self.samples.len().saturating_sub(1));
            self.samples.drain(..count);
            self.phase -= count as f64;
        }
        sample
    }
}

impl AudioFrame {
    pub fn channel_samples(&self, channel: usize) -> Option<&[f32]> {
        self.channels.get(channel).map(Vec::as_slice)
    }
}

pub struct Microphone {
    _stream: cpal::Stream,
    rx: mpsc::Receiver<AudioFrame>,
    channel_count: usize,
    selected_channel: Option<usize>,
    pass_through: Arc<Mutex<MicrophoneQueue>>,
    pass_through_enabled: Arc<AtomicBool>,
}
impl Microphone {
    pub fn new() -> Result<Self, AudioError> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(AudioError::NoInputDevice)?;
        Self::from_device(device, None, None)
    }

    /// Return names reported by the active host API's microphone devices.
    pub fn list_devices() -> Result<Vec<String>, AudioError> {
        cpal::default_host()
            .input_devices()
            .map_err(|error| AudioError::Backend(error.to_string()))?
            .map(|device| {
                device
                    .name()
                    .map_err(|error| AudioError::Backend(error.to_string()))
            })
            .collect()
    }

    /// Return the host-reported microphone names and their default input channel counts.
    pub fn list_devices_with_channels() -> Result<Vec<(String, usize)>, AudioError> {
        Ok(cpal::default_host()
            .input_devices()
            .map_err(|error| AudioError::Backend(error.to_string()))?
            .filter_map(|device| {
                let name = device.name().ok()?;
                let channels = device
                    .supported_input_configs()
                    .ok()?
                    .filter(|config| is_supported_capture_format(config.sample_format()))
                    .map(|config| usize::from(config.channels()))
                    .max()
                    .or_else(|| {
                        device
                            .default_input_config()
                            .ok()
                            .map(|config| usize::from(config.channels()))
                    })?;
                Some((name, channels.min(11)))
            })
            .collect())
    }

    /// Open a microphone by its host-reported name.
    pub fn with_device(name: &str) -> Result<Self, AudioError> {
        Self::from_device(find_input_device(name)?, None, None)
    }

    /// Open one channel of a named input device as mono capture.
    pub fn with_device_channel(name: &str, channel: usize) -> Result<Self, AudioError> {
        Self::from_device(find_input_device(name)?, None, Some(channel))
    }

    /// Open exactly the requested input channel span for multi-channel routing.
    pub fn with_device_channels(name: &str, channels: usize) -> Result<Self, AudioError> {
        if channels == 0 || channels > u16::MAX as usize {
            return Err(AudioError::Backend(format!(
                "invalid requested input channel count {channels}"
            )));
        }
        Self::from_device(find_input_device(name)?, Some(channels), None)
    }

    pub fn channel_count(&self) -> usize {
        self.channel_count
    }
    pub fn selected_channel(&self) -> Option<usize> {
        self.selected_channel
    }

    fn from_device(
        device: cpal::Device,
        requested_channels: Option<usize>,
        selected_channel: Option<usize>,
    ) -> Result<Self, AudioError> {
        let default = device
            .default_input_config()
            .map_err(|error| AudioError::Backend(error.to_string()))?;
        let supported = if let Some(requested) = requested_channels {
            if usize::from(default.channels()) == requested {
                default
            } else {
                select_capture_config(
                    device
                        .supported_input_configs()
                        .map_err(|error| AudioError::Backend(error.to_string()))?,
                    requested as u16,
                    default.sample_rate().0,
                )
                .or_else(|| (usize::from(default.channels()) >= requested).then_some(default))
                .ok_or_else(|| {
                    AudioError::Backend(format!(
                        "input device does not support {requested} channels"
                    ))
                })?
            }
        } else {
            default
        };
        let config = supported.config();
        let channels = usize::from(config.channels);
        let rate = config.sample_rate.0;
        validate_stream_config(channels, rate)?;
        if let Some(channel) = selected_channel
            && channel >= channels
        {
            return Err(AudioError::InvalidInputChannel {
                requested: channel,
                available: channels,
            });
        }
        let (tx, rx) = mpsc::sync_channel(8);
        let pass_through = Arc::new(Mutex::new(MicrophoneQueue::new(rate)?));
        let pass_through_enabled = Arc::new(AtomicBool::new(false));
        let errors = |error| eprintln!("microphone stream error: {error}");
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => build_input::<f32>(
                &device,
                &config,
                channels,
                selected_channel,
                rate,
                tx,
                Arc::clone(&pass_through),
                Arc::clone(&pass_through_enabled),
                errors,
            ),
            cpal::SampleFormat::F64 => build_input::<f64>(
                &device,
                &config,
                channels,
                selected_channel,
                rate,
                tx,
                Arc::clone(&pass_through),
                Arc::clone(&pass_through_enabled),
                errors,
            ),
            cpal::SampleFormat::I16 => build_input::<i16>(
                &device,
                &config,
                channels,
                selected_channel,
                rate,
                tx,
                Arc::clone(&pass_through),
                Arc::clone(&pass_through_enabled),
                errors,
            ),
            cpal::SampleFormat::I32 => build_input::<i32>(
                &device,
                &config,
                channels,
                selected_channel,
                rate,
                tx,
                Arc::clone(&pass_through),
                Arc::clone(&pass_through_enabled),
                errors,
            ),
            cpal::SampleFormat::U16 => build_input::<u16>(
                &device,
                &config,
                channels,
                selected_channel,
                rate,
                tx,
                Arc::clone(&pass_through),
                Arc::clone(&pass_through_enabled),
                errors,
            ),
            format => {
                return Err(AudioError::Backend(format!(
                    "unsupported input sample format {format:?}"
                )));
            }
        }
        .map_err(|error| AudioError::Backend(error.to_string()))?;
        stream
            .play()
            .map_err(|error| AudioError::Backend(error.to_string()))?;
        Ok(Self {
            _stream: stream,
            rx,
            channel_count: channels,
            selected_channel,
            pass_through,
            pass_through_enabled,
        })
    }
    pub fn try_frame(&self) -> Option<AudioFrame> {
        self.rx.try_recv().ok()
    }
}

fn is_supported_capture_format(format: cpal::SampleFormat) -> bool {
    matches!(
        format,
        cpal::SampleFormat::F32
            | cpal::SampleFormat::F64
            | cpal::SampleFormat::I16
            | cpal::SampleFormat::I32
            | cpal::SampleFormat::U16
    )
}

fn select_capture_config(
    configs: impl IntoIterator<Item = cpal::SupportedStreamConfigRange>,
    requested_channels: u16,
    preferred_rate: u32,
) -> Option<cpal::SupportedStreamConfig> {
    configs
        .into_iter()
        .filter(|config| {
            config.channels() == requested_channels
                && is_supported_capture_format(config.sample_format())
        })
        .map(|config| {
            let rate = preferred_rate.clamp(config.min_sample_rate().0, config.max_sample_rate().0);
            let rank = match config.sample_format() {
                cpal::SampleFormat::F32 => 0,
                cpal::SampleFormat::F64 => 1,
                cpal::SampleFormat::I16 => 2,
                cpal::SampleFormat::I32 => 3,
                cpal::SampleFormat::U16 => 4,
                _ => u8::MAX,
            };
            (
                rank,
                rate.abs_diff(preferred_rate),
                config.with_sample_rate(cpal::SampleRate(rate)),
            )
        })
        .min_by_key(|(rank, distance, _)| (*rank, *distance))
        .map(|(_, _, config)| config)
}

fn build_input<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    selected_channel: Option<usize>,
    rate: u32,
    tx: mpsc::SyncSender<AudioFrame>,
    pass_through: Arc<Mutex<MicrophoneQueue>>,
    pass_through_enabled: Arc<AtomicBool>,
    errors: impl FnMut(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample + Sample,
    f32: FromSample<T>,
{
    device.build_input_stream(
        config,
        move |input: &[T], _| {
            let separated = interleaved_to_channels(input, channels);
            let samples = channels_to_mono(&separated, selected_channel);
            if pass_through_enabled.load(Ordering::Acquire)
                && let Ok(mut queue) = pass_through.try_lock()
            {
                queue.push(&separated, selected_channel);
            }
            let _ = tx.try_send(AudioFrame {
                samples,
                channels: separated,
                sample_rate: rate,
                captured_at: Instant::now(),
            });
        },
        errors,
        None,
    )
}

fn interleaved_to_channels<T: Sample>(input: &[T], channels: usize) -> Vec<Vec<f32>>
where
    f32: FromSample<T>,
{
    let channels = channels.max(1);
    let frame_count = input.len() / channels;
    let mut separated = (0..channels)
        .map(|_| Vec::with_capacity(frame_count))
        .collect::<Vec<_>>();
    for frame in input.chunks_exact(channels) {
        for (channel, sample) in frame.iter().enumerate() {
            separated[channel].push(f32::from_sample(*sample));
        }
    }
    separated
}

fn channels_to_mono(channels: &[Vec<f32>], selected_channel: Option<usize>) -> Vec<f32> {
    if let Some(channel) = selected_channel {
        return channels.get(channel).cloned().unwrap_or_default();
    }
    let frames = channels.first().map_or(0, Vec::len);
    (0..frames)
        .map(|index| {
            let (sum, count) = channels
                .iter()
                .filter_map(|channel| channel.get(index))
                .fold((0.0, 0usize), |(sum, count), sample| {
                    (sum + sample, count + 1)
                });
            sum / count.max(1) as f32
        })
        .collect()
}

fn suppress_center(left: f32, right: f32) -> (f32, f32) {
    let difference = left - right;
    (difference, difference)
}

fn find_input_device(name: &str) -> Result<cpal::Device, AudioError> {
    cpal::default_host()
        .input_devices()
        .map_err(|error| AudioError::Backend(error.to_string()))?
        .find_map(|device| match device.name() {
            Ok(candidate) if candidate == name => Some(Ok(device)),
            Ok(_) => None,
            Err(error) => Some(Err(AudioError::Backend(error.to_string()))),
        })
        .transpose()?
        .ok_or_else(|| AudioError::Backend(format!("input device not found: {name}")))
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    fn input_config(
        channels: u16,
        rate: u32,
        format: cpal::SampleFormat,
    ) -> cpal::SupportedStreamConfigRange {
        cpal::SupportedStreamConfigRange::new(
            channels,
            cpal::SampleRate(rate),
            cpal::SampleRate(rate),
            cpal::SupportedBufferSize::Unknown,
            format,
        )
    }

    #[test]
    fn capture_config_selects_exact_supported_span_and_rate() {
        let selected = select_capture_config(
            [
                input_config(2, 44_100, cpal::SampleFormat::F32),
                input_config(4, 44_100, cpal::SampleFormat::F32),
            ],
            4,
            44_100,
        )
        .expect("advertised four channel config");
        assert_eq!(selected.channels(), 4);
        assert_eq!(selected.sample_rate().0, 44_100);
        assert_eq!(selected.sample_format(), cpal::SampleFormat::F32);
    }

    #[test]
    fn capture_config_rejects_unavailable_span_and_unsupported_format() {
        assert!(
            select_capture_config(
                [input_config(2, 44_100, cpal::SampleFormat::F32)],
                4,
                44_100
            )
            .is_none()
        );
        assert!(
            select_capture_config([input_config(4, 44_100, cpal::SampleFormat::U8)], 4, 44_100)
                .is_none()
        );
    }

    #[test]
    fn capture_config_selects_exact_one_two_and_four_channel_spans() {
        let configs = [
            input_config(1, 44_100, cpal::SampleFormat::F32),
            input_config(2, 44_100, cpal::SampleFormat::F32),
            input_config(4, 44_100, cpal::SampleFormat::F32),
        ];
        for requested in [1, 2, 4] {
            assert_eq!(
                select_capture_config(configs, requested, 44_100)
                    .unwrap()
                    .channels(),
                requested
            );
        }
    }

    #[test]
    fn contiguous_audio_source_exposes_interleaved_frames_bit_for_bit() {
        let samples = vec![0.25_f32, -0.5, f32::from_bits(0x3f80_0001), -0.0];
        let mut source = AudioSource::Contiguous(DecodedAudio {
            samples: samples.clone(),
            sample_rate: MIX_RATE,
        });

        assert_eq!(source.frames(), 2);
        assert_eq!(
            source.duration(),
            Duration::from_secs_f64(2.0 / f64::from(MIX_RATE))
        );
        for (frame, pair) in samples.chunks_exact(2).enumerate() {
            let (actual_left, actual_right) = source.frame(frame).expect("available frame");
            assert_eq!(actual_left.to_bits(), pair[0].to_bits());
            assert_eq!(actual_right.to_bits(), pair[1].to_bits());
        }
        assert_eq!(source.frame(2), None);
    }

    #[test]
    fn stream_config_rejects_only_out_of_range_values() {
        assert!(validate_stream_config(2, 48_000).is_ok());
        assert!(validate_stream_config(0, 48_000).is_err());
        assert!(validate_stream_config(65, 48_000).is_err());
        assert!(validate_stream_config(2, 0).is_err());
        assert!(validate_stream_config(2, 768_001).is_err());
    }

    #[test]
    fn latency_maps_to_reported_buffer_range_and_unknown_falls_back() {
        let supported = SupportedBufferSize::Range {
            min: 128,
            max: 8192,
        };
        assert_eq!(
            buffer_size_for_latency(&supported, 48_000, 0.075),
            Some(BufferSize::Fixed(3600))
        );
        assert_eq!(
            buffer_size_for_latency(&supported, 48_000, 0.001),
            Some(BufferSize::Fixed(128))
        );
        assert_eq!(
            buffer_size_for_latency(&supported, 48_000, 0.25),
            Some(BufferSize::Fixed(8192))
        );
        assert_eq!(
            buffer_size_for_latency(&SupportedBufferSize::Unknown, 48_000, 0.075),
            None,
            "unknown host ranges must preserve CPAL's default buffer"
        );
        assert_eq!(buffer_size_for_latency(&supported, 48_000, 0.0), None);
        assert_eq!(buffer_size_for_latency(&supported, 48_000, f64::NAN), None);
        assert_eq!(
            buffer_size_for_latency(
                &SupportedBufferSize::Range { min: 100, max: 10 },
                48_000,
                0.075,
            ),
            None
        );
    }

    #[test]
    fn channel_selection_preserves_downmix_default() {
        let input = [0.25_f32, -0.5, 0.75, 1.0];
        let channels = interleaved_to_channels(&input, 2);
        assert_eq!(channels_to_mono(&channels, None), vec![-0.125, 0.875]);
        assert_eq!(channels_to_mono(&channels, Some(0)), vec![0.25, 0.75]);
        assert_eq!(channels_to_mono(&channels, Some(1)), vec![-0.5, 1.0]);
        assert_eq!(channels[1], vec![-0.5, 1.0]);
    }

    #[test]
    fn center_suppression_removes_identical_center_and_preserves_difference() {
        assert_eq!(suppress_center(0.75, 0.75), (0.0, 0.0));
        assert_eq!(suppress_center(0.75, 0.25), (0.5, 0.5));
    }

    #[test]
    fn microphone_queue_resamples_and_bounds_input() {
        let mut queue = MicrophoneQueue::new(24_000).unwrap();
        queue.push(&[vec![0.0, 1.0, 2.0, 3.0]], None);
        let resampled = (0..5)
            .map(|_| queue.next_sample(48_000))
            .collect::<Vec<_>>();
        assert_eq!(resampled, vec![0.0, 0.5, 1.0, 1.5, 2.0]);

        let mut bounded = MicrophoneQueue::new(4).unwrap();
        bounded.push(&[vec![0.0; 20]], None);
        assert_eq!(bounded.samples.len(), bounded.max_samples);
    }

    #[test]
    fn pass_through_channel_selection_keeps_singers_separate() {
        let mut queue = MicrophoneQueue::new(48_000).unwrap();
        queue.push(&[vec![0.25, 0.5], vec![-0.25, -0.5]], Some(1));
        assert_eq!(
            queue.samples.iter().copied().collect::<Vec<_>>(),
            vec![-0.25, -0.5]
        );
    }

    #[test]
    fn browser_preview_crossfade_matches_source_envelope_and_repeated_switches() {
        // Pinned C++ audio.cc sets fadeRate to 1/srate/fadeTime in
        // Audio::playMusic; callbackUpdate gives the previous stream its
        // negative. Music::operator() steps before mixing, and callback visits
        // new before old. screen_songs.cc requests fadeTime=1.0. Its stop path
        // uses fadeTime=0 with an empty stream, ending the old stream at once;
        // AudioEngine::stop likewise clears current and retiring previews.
        let step = preview_fade_step(48_000);
        let mut old = 1.0_f32;
        let mut new = 0.0_f32;
        for _ in 0..24_000 {
            old = (old - step).max(0.0);
            new = (new + step).min(1.0);
        }
        assert!((old - 0.5).abs() < 0.001);
        assert!((new - 0.5).abs() < 0.001);
        for _ in 24_000..48_000 {
            old = (old - step).max(0.0);
            new = (new + step).min(1.0);
        }
        assert!(old < 0.000001);
        assert_eq!(new, 1.0);

        // A later selection gives the active preview a fresh one-second fade;
        // already-retiring previews continue their original fade.
        let mut first = 1.0_f32;
        let mut second = 0.0_f32;
        for _ in 0..12_000 {
            first = (first - step).max(0.0);
            second = (second + step).min(1.0);
        }
        let mut third = 0.0_f32;
        for _ in 12_000..24_000 {
            first = (first - step).max(0.0);
            second = (second - step).max(0.0);
            third = (third + step).min(1.0);
        }
        assert!((first - 0.5).abs() < 0.001);
        assert!(second < 0.000001);
        assert!((third - 0.25).abs() < 0.001);
        assert!((preview_fade_step(44_100) * 44_100.0 - 1.0).abs() < 0.0001);
    }
}

//! Decoded audio and video. Audio positions count interleaved samples.
mod callback;
pub use callback::{Capture, Inputs, capture, inputs};
mod clock;
mod decoder;
mod reader;
use reader::{AudioReader, VideoReader, audio_reader, chart_video, video_reader};
mod mixer;
mod output;
mod preview;
mod queue;
mod singers;
mod stems;
mod tempo;
use queue::{Music, Queue, music, queue};
pub use singers::{Singers, singers};
use singers::{mic_color, mic_names};
use stems::open_audio;
pub(crate) use stems::read_music;
pub(crate) const MIX_RATE: u32 = 48_000;
mod video;
use crate::audio::Microphone;
use crate::vocals::note_to_frequency;
pub use clock::{AudioClock, audio_clock};
use decoder::track_gain;
pub use decoder::{Gain, GainSource, Timeline, gain, seek_timestamp, timeline, timestamp_mode};
pub use mixer::{Effect, Mixer, Transport, effect, mixer, transport};
pub use output::{Output, Ticket, output};
pub use preview::{Preview, preview_beats};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
pub use video::{Video, rgb_frame, video_queue};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "playback")]
pub mod ffi {
    #[repr(u8)]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum Packet {
        Other,
        Predictive,
        Keyframe,
        End,
    }
    #[repr(u8)]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum Status {
        Ready,
        Again,
        End,
    }
    #[repr(u8)]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum TimestampMode {
        Normal,
        AviH264,
        Transport,
    }
    struct EncodedPacket {
        kind: Packet,
        dts: i64,
    }
    struct VideoFrame {
        status: Status,
        width: i32,
        height: i32,
        pts: i64,
        start: i64,
        time_base: f64,
    }
    struct AudioFrame {
        status: Status,
        input: i32,
        pts: i64,
        start: i64,
        time_base: f64,
        rate: i32,
    }
    #[repr(u8)]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum Conversion {
        Ready,
        Empty,
        Changed,
    }
    struct AudioBlock<'a> {
        conversion: Conversion,
        samples: &'a [i16],
    }
    struct AudioInfo {
        duration: f64,
        gain: f32,
    }
    struct Beat {
        hit: bool,
        time: f64,
        period: f64,
    }

    // SAFETY: The worker creates and drops its own tempo detector. detect
    // borrows exactly one hop and never retains the sample slice.
    unsafe extern "C++" {
        include!("tempo.hh");
        type Tempo;
        fn make_tempo(rate: u32, hop: u32) -> Result<UniquePtr<Tempo>>;
        fn detect(self: Pin<&mut Tempo>, samples: &mut [f32]) -> Result<Beat>;
    }

    // SAFETY: make_codec copies the filename into an owned decoder. Native
    // conversion returns only initialized stereo samples backed by the
    // decoder until the next mutation. No decoder or frame pointer leaves
    // its creating thread. CXX translates exceptions into Results.
    unsafe extern "C++" {
        include!("codec.hh");
        type Codec;
        fn make_codec(filename: &[u8]) -> Result<UniquePtr<Codec>>;
        fn open_audio(self: Pin<&mut Codec>, rate: u32) -> Result<AudioInfo>;
        fn open_video(self: Pin<&mut Codec>) -> Result<TimestampMode>;
        fn seek(self: Pin<&mut Codec>, timestamp: i64) -> Result<()>;
        fn read_packet(self: Pin<&mut Codec>) -> Result<EncodedPacket>;
        fn send_packet(self: Pin<&mut Codec>, retry: bool, drain: bool) -> Result<Status>;
        fn receive_audio(self: Pin<&mut Codec>) -> Result<AudioFrame>;
        fn convert_audio(self: Pin<&mut Codec>, retry: bool) -> Result<AudioBlock<'_>>;
        fn audio_log(self: &Codec, warning: bool, message: &str) -> Result<()>;
        fn receive_video(self: Pin<&mut Codec>) -> Result<VideoFrame>;
        fn convert_video(self: Pin<&mut Codec>, pixels: &mut [u8], stride: u32) -> Result<()>;
        fn report(self: &Codec, message: &str) -> Result<()>;
    }

    #[derive(PartialEq, Eq, Debug)]
    enum Action {
        Decode,
        Seek,
        Stop,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Preparation {
        Waiting,
        Ready,
        Analyze,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Poll {
        Idle,
        Preview,
        Started,
    }
    struct Request {
        action: Action,
        seconds: f64,
    }
    struct Guide {
        begin: f64,
        end: f64,
        note: f32,
        sleep: bool,
    }
    extern "C++" {
        include!("performous-core/src/library.rs.h");
        #[namespace = "library"]
        #[cxx_name = "Music"]
        type SongFiles = crate::library::ffi::Music;
        #[namespace = "library"]
        type Chart = crate::library::ffi::Chart;
        include!("performous-core/src/sing.rs.h");
        #[namespace = "sing"]
        type Stage = crate::sing::Stage;
        #[namespace = "sing"]
        type Voices = crate::sing::ffi::Voices;
        #[namespace = "sing"]
        type Shortcut = crate::sing::ffi::Shortcut;
        include!("performous-core/src/textures.rs.h");
        #[namespace = "textures"]
        type Raster = crate::textures::ffi::Raster;
        include!("performous-core/src/audio.rs.h");
        #[namespace = "microphone"]
        type Practice = crate::audio::ffi::Practice;
        include!("performous-core/src/devices.rs.h");
        #[namespace = "devices"]
        type Session = crate::devices::Session;
        #[namespace = "devices"]
        type Route = crate::devices::ffi::Route;
        include!("performous-core/src/vocals.rs.h");
        include!("performous-core/src/charts.rs.h");
        #[namespace = "vocals"]
        type StarColor = crate::vocals::ffi::StarColor;
        #[namespace = "charts"]
        type VocalParts = crate::charts::ffi::VocalParts;
        include!("performous-core/src/graph.rs.h");
        #[namespace = "notegraph"]
        type Pitch = crate::graph::ffi::Pitch;
        #[namespace = "notegraph"]
        type SingerPosition = crate::graph::ffi::SingerPosition;
        #[namespace = "notegraph"]
        type ScoreLayout = crate::graph::ffi::ScoreLayout;
    }
    #[namespace = "vocals"]
    struct ScoreRow {
        slot: usize,
        color: StarColor,
        text: String,
        layout: ScoreLayout,
    }
    #[namespace = "vocals"]
    struct Wave {
        name: String,
        color: StarColor,
        pitch: Vec<Pitch>,
    }
    #[namespace = "vocals"]
    extern "Rust" {
        #[derive(ExternType)]
        type Singers;
        fn singers() -> Box<Singers>;
        fn clear(self: &mut Singers);
        fn select_parts(self: &mut Singers, stage: &mut Stage, vocals: &VocalParts) -> Voices;
        fn update_scoring(self: &mut Singers, vocals: &mut VocalParts, finish: bool);
        fn wave_order(self: &Singers) -> &[usize];
        fn wave(self: &Singers, player: usize) -> &Wave;
        fn prepare_scores(self: &mut Singers, name: &str, position: SingerPosition);
        fn score_rows(self: &Singers) -> &[ScoreRow];
    }
    #[namespace = "microphone"]
    extern "Rust" {
        #[derive(ExternType)]
        type Inputs;
        fn stream_inputs(session: &Session) -> &Inputs;
        fn playback(self: &Inputs) -> bool;
        fn count(self: &Inputs) -> usize;
        fn routes(self: &Inputs) -> &[Route];
        fn name(self: &Inputs, index: usize) -> &str;
        fn mic(self: &Inputs, index: usize) -> &Microphone;

        type Microphone;
        fn practice(self: &Microphone, index: usize, frame: &mut Practice);

        fn mic_names() -> Vec<String>;
        fn mic_color(name: &str) -> StarColor;
    }
    // SAFETY: noexcept, accepts and returns only a scalar. The legacy game
    // shares its C random number sequence across audio and visual effects.
    unsafe extern "C++" {
        include!("chrono.hh");
        fn dither(length: f64) -> f64;
    }
    // SAFETY: The native containers copy keys on insertion, return owned
    // order vectors, and never retain a reference to the song or a decoder.
    unsafe extern "C++" {
        include!("mixorder.hh");
        type SampleOrder;
        fn native_order(files: &SongFiles) -> Result<Vec<usize>>;
        fn sample_order() -> Result<UniquePtr<SampleOrder>>;
        fn insert(self: Pin<&mut SampleOrder>, name: &str) -> Result<Vec<String>>;
        fn erase(self: Pin<&mut SampleOrder>, name: &str) -> Result<()>;
    }
    extern "Rust" {
        type AudioReader;
        type VideoReader;
        fn audio_reader(filename: &[u8], capacity: usize, rate: u32) -> Result<Box<AudioReader>>;
        fn open_audio(filename: &[u8], rate: u32) -> Result<Box<AudioReader>>;
        fn read_music(
            files: &SongFiles,
            rate: u32,
            preview: bool,
            suppress: bool,
            fade: f64,
            start: f64,
        ) -> Result<Box<Music>>;
        fn samples(self: &AudioReader) -> &Stream;
        fn chart_video(chart: &Chart) -> Result<Box<VideoReader>>;
        fn video_reader(filename: &[u8], gap: f64) -> Result<Box<VideoReader>>;
        fn frames(self: &VideoReader) -> &Video;
        fn track_gain(r128: f64, replay: &[u8]) -> f32;
        fn timestamp_mode(format: &str, video: bool, h264: bool) -> TimestampMode;
        #[derive(ExternType)]
        type Output;
        fn output() -> Box<Output>;
        fn stream_output(session: &Session) -> &Output;
        type Music;
        fn music(rate: u32, preview: bool, suppress: bool, fade: f64, start: f64) -> Box<Music>;
        fn attach(self: &mut Music, name: String, reader: Box<AudioReader>);
        fn analyze_preview(self: &mut Music, preview: &Preview, rate: u32);
        fn play_music(self: &Output, song: Box<Music>);
        fn play_files(
            self: &Output,
            files: &SongFiles,
            preview: bool,
            suppress: bool,
            fade: f64,
            start: f64,
        ) -> Result<()>;
        fn play_file(
            self: &Output,
            file: &[u8],
            preview: bool,
            suppress: bool,
            fade: f64,
            start: f64,
        ) -> Result<()>;
        fn fade_to_silence(self: &Output, fade: f64, suppress: bool) -> Result<()>;
        fn render_block(self: &Output, output: &mut [f32], rate: f64);
        type Queue;
        fn queue() -> Box<Queue>;
        fn enqueue(self: &mut Queue, output: &Output, song: Box<Music>);
        fn poll(self: &mut Queue, output: &Output, analyze: bool) -> Poll;
        fn preview_pcm(self: &Queue) -> Vec<f32>;
        fn position(self: &Output) -> f64;
        fn duration(self: &Output) -> f64;
        fn playing(self: &Output) -> bool;
        fn ended(self: &Output) -> bool;
        fn pause(self: &Output, state: bool);
        fn paused(self: &Output) -> bool;
        fn seek_all(self: &Output, seconds: f64, relative: bool);
        fn toggle_center(self: &Output);
        fn track_level(self: &Output, track: String, level: f64);
        fn mix_stage(self: &Output, stage: &mut Stage, chart: &mut Chart, mute: bool);
        fn fade_out(self: &Output, rate: f64, duration: f64);
        fn trigger(self: &Output, name: String);
        fn load_sample(self: &Output, name: String, reader: Box<AudioReader>, order: Vec<String>);
        fn remove_sample(self: &Output, name: &str);
        fn stop_synth(self: &Output);
        fn playback_shortcut(self: &Output, chart: &Chart, key: Shortcut, rate: f64) -> bool;
        fn music(self: &Output, output: &mut [f32]) -> bool;

        type Preview;
        fn preview_beats(start: f64, has_beats: bool) -> Box<Preview>;
        fn publish(self: &Preview, detected: &[f64], first_period: f64);
        fn take_beats(self: &Preview) -> Vec<f64>;

        type Video;
        fn take(self: &Video, time: f64) -> Raster;
        fn uploaded(self: &mut VideoReader, frame: Raster);
        fn opacity(self: &mut VideoReader, time: f64) -> f32;

        type Stream;
        fn preview(self: &Stream, output: &mut [f32], volume: f32);
    }
}
fn stream_output(session: &crate::devices::Session) -> &Output {
    &session.output
}

fn stream_inputs(session: &crate::devices::Session) -> &Inputs {
    &session.inputs
}

use ffi::{Action, Guide, Request};

struct Buffer {
    data: Box<[i16]>,
    write: i64,
    read: i64,
    eof: Option<i64>,
    format_changed: bool,
    seek: bool,
    quit: bool,
}

impl Buffer {
    fn writer_blocked(&self) -> bool {
        !self.quit
            && !self.seek
            && self.write >= self.read.saturating_add((self.data.len() / 2) as i64)
    }

    /// The decoder sleeps at half capacity or at EOF. A normal read can only
    /// let a producer continue by crossing below the half-capacity threshold.
    fn consume_to(&mut self, position: i64) -> bool {
        let blocked = self.writer_blocked();
        self.read = position;
        self.seek || (blocked && !self.writer_blocked())
    }
}

struct Shared {
    state: Mutex<Buffer>,
    changed: Condvar,
}

#[derive(Clone)]
pub struct Stream {
    shared: Arc<Shared>,
    samples_per_second: f64,
    container_duration: f64,
    duration: Arc<AtomicU64>,
    gain: f32,
}

pub fn stream(capacity: usize, rate: u32) -> Box<Stream> {
    Box::new(Stream {
        shared: Arc::new(Shared {
            state: Mutex::new(Buffer {
                data: vec![0; capacity].into_boxed_slice(),
                write: 0,
                read: 0,
                eof: None,
                format_changed: false,
                seek: false,
                quit: false,
            }),
            changed: Condvar::new(),
        }),
        samples_per_second: f64::from(rate) * 2.0,
        container_duration: f64::INFINITY,
        duration: Arc::new(AtomicU64::new(f64::INFINITY.to_bits())),
        gain: 1.0,
    })
}

fn sample(value: i16) -> f32 {
    f32::from(value) / 32767.0
}

impl Stream {
    pub fn configure(&mut self, duration: f64, gain: f32) {
        self.container_duration = duration;
        self.duration.store(duration.to_bits(), Ordering::Relaxed);
        self.gain = gain;
    }

    /// A file containing different sample rates can outlast the demuxer's
    /// estimate. Keep the original duration for uninterrupted formats.
    pub fn format_changed(&self) {
        self.lock().format_changed = true;
    }

    fn duration(&self) -> f64 {
        f64::from_bits(self.duration.load(Ordering::Relaxed))
    }

    fn lock(&self) -> MutexGuard<'_, Buffer> {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn stop(&self) {
        self.lock().quit = true;
        self.shared.changed.notify_all();
    }

    /// The decoder sleeps at EOF until playback requests a seek or shutdown.
    pub fn request(&self, eof: bool) -> Request {
        let mut b = self.lock();
        if eof {
            b.eof = Some(b.write);
            b = self
                .shared
                .changed
                .wait_while(b, |b| !b.quit && !b.seek)
                .unwrap_or_else(|e| e.into_inner());
        }
        let action = if b.quit {
            Action::Stop
        } else if b.seek {
            b.seek = false;
            b.eof = None;
            b.write = b.read;
            Action::Seek
        } else {
            Action::Decode
        };
        Request {
            action,
            seconds: b.read as f64 / self.samples_per_second,
        }
    }

    /// Report an unexpected position for the host's gap log. Drop obsolete
    /// frames if a consumer has moved on while the decoder was asleep.
    pub fn write(&self, samples: &[i16], position: i64) -> i64 {
        let b = self.lock();
        let size = b.data.len();
        if position < b.read || size == 0 {
            return position;
        }
        let mut b = self
            .shared
            .changed
            .wait_while(b, |b| b.writer_blocked())
            .unwrap_or_else(|e| e.into_inner());
        if b.quit || b.seek || position < b.read {
            return position;
        }
        let expected = b.write;
        let mut offset = (position % size as i64) as usize;
        // A decoded frame can be larger than the ring. Never copy past a wrap.
        for chunk in samples.chunks(size) {
            let first = chunk.len().min(size - offset);
            b.data[offset..offset + first].copy_from_slice(&chunk[..first]);
            b.data[..chunk.len() - first].copy_from_slice(&chunk[first..]);
            offset = (offset + chunk.len()) % size;
        }
        b.write = position.saturating_add(samples.len() as i64);
        if b.format_changed {
            let decoded = b.write as f64 / self.samples_per_second;
            if decoded.is_finite() && decoded > self.duration() {
                self.duration.store(decoded.to_bits(), Ordering::Relaxed);
            }
        }
        expected
    }

    pub fn prepare(&self, position: i64) -> bool {
        if !self.read(&mut [], position, 1.0) {
            return true;
        }
        let b = self.lock();
        let buffered = b.write - b.read;
        let size = b.data.len() as i64;
        // A short clip (or a preview close to the end of a song) can never
        // reach the normal watermark once the decoder is waiting at EOF.
        (buffered > size / 16 && buffered <= size) || (!b.seek && b.eof.is_some())
    }

    pub fn read(&self, output: &mut [f32], position: i64, volume: f32) -> bool {
        let mut count = output.len();
        if position < 0 {
            let skipped = position.unsigned_abs().min(count as u64) as usize;
            output[..skipped].fill(0.0);
            count -= skipped;
            if count == 0 {
                return true;
            }
            // The original mixes a block crossing zero at offset zero.
        }
        let pos = position.max(0);
        let Some(end) = pos.checked_add(count as i64) else {
            return false;
        };
        let mut b = self.lock();
        if b.quit
            || b.eof.is_some_and(|p| end >= p)
            || end as f64 / self.samples_per_second >= self.duration()
        {
            return false;
        }
        let size = b.data.len();
        if size == 0 {
            return false;
        }
        count = count.min(size);
        let output = &mut output[..count];
        if pos < b.read || pos - b.read >= (size - count) as i64 {
            output.fill(0.0);
            b.seek = true;
            b.data.fill(0);
        } else {
            let start = (b.read % size as i64) as usize;
            let (before, after) = b.data.split_at(start);
            let gain = volume * self.gain;
            let (first, rest) = output.split_at_mut(count.min(after.len()));
            for (dest, src) in first.iter_mut().zip(after) {
                *dest += gain * sample(*src);
            }
            for (dest, src) in rest.iter_mut().zip(before) {
                *dest += gain * sample(*src);
            }
        }
        let wake = b.consume_to(pos + count as i64);
        drop(b);
        if wake {
            self.shared.changed.notify_all();
        }
        true
    }

    pub fn preview(&self, output: &mut [f32], volume: f32) {
        let b = self.lock();
        tempo::downmix(&b.data, output, volume);
    }
}

pub fn fade(
    output: &mut [f32],
    samples: &[f32],
    level: &mut f64,
    rate: &mut f64,
    volume: f32,
    suppress: bool,
) -> bool {
    for (out, input) in output.chunks_mut(2).zip(samples.chunks(2)) {
        *level += *rate;
        if *level <= 0.0 {
            return false;
        }
        if *level > 1.0 {
            *level = 1.0;
            *rate = 0.0;
        }
        for (dest, src) in out.iter_mut().zip(input) {
            *dest += (f64::from(*src) * *level * f64::from(volume)) as f32;
        }
    }
    if suppress {
        for [left, right] in output.as_chunks_mut::<2>().0 {
            *left -= *right;
            *right = *left;
        }
    }
    true
}

pub fn add(output: &mut [f32], samples: &[f32], volume: f32) {
    for (dest, src) in output.iter_mut().zip(samples) {
        *dest += src * volume;
    }
}

pub fn synth(output: &mut [f32], notes: &[Guide], position: f64, phase: &mut f64, rate: f64) {
    if output.is_empty() {
        return;
    }
    for s in output.iter_mut() {
        *s *= 0.3;
    }
    let Some(n) = notes
        .iter()
        .find(|n| n.end >= position || n.end.is_nan() || position.is_nan())
    else {
        *phase = 0.0;
        return;
    };
    if n.sleep || n.begin > position {
        *phase = 0.0;
        return;
    }
    let note = f64::from(n.note % 12.0);
    let d = (note + 1.0) / 13.0;
    let freq = note_to_frequency(note + 48.0, 440.0);
    let increment = std::f64::consts::TAU * freq / rate;
    for frame in output.chunks_mut(2) {
        let value = d * 0.2 * phase.sin()
            + 0.2 * (2.0 * *phase).sin()
            + (1.0 - d) * 0.2 * (4.0 * *phase).sin();
        *phase += increment;
        for s in frame {
            *s += value as f32;
        }
    }
}

#[cfg(test)]
mod buffer_tests {
    use super::*;
    #[test]
    fn ordinary_reads_only_signal_when_a_writer_can_continue() {
        let stream = stream(16, 8);
        let mut b = stream.lock();
        b.write = 12;
        assert!(!b.consume_to(4));
        assert!(b.consume_to(5));
        assert!(!b.consume_to(6));
        b.eof = Some(12);
        assert!(!b.consume_to(7));
        b.seek = true;
        assert!(b.consume_to(0));
    }
}

use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};
use std::thread;
use std::time::{Duration, Instant};

use performous::audio::preview_ring::{
    Consumer as PreviewConsumer, PREVIEW_RING_SAMPLES, PrepareResult, spsc_ring_at,
};
use performous::audio::{
    AudioEngine, AudioError, MIX_RATE, Stem, compressed_preview_duration,
    decode_file_with_normalization, pcm_s16le_wav_duration, stream_pcm_preview,
};
use performous::songs::{SongFormat, preview_start};

use crate::{performance::PitchInput, settings::Settings};

struct Request {
    sequence: u64,
    tracks: Vec<(String, PathBuf)>,
    start: f64,
    looping: bool,
    preview: bool,
    normalize: bool,
    preview_ini: Option<bool>,
}

struct Loaded {
    request: Request,
    result: Result<Vec<Stem>, String>,
}

struct PreviewLoaded {
    sequence: u64,
    start: f64,
    stems: Vec<(String, PreviewConsumer)>,
    cancelled: Arc<AtomicBool>,
}

struct PreparedSongEntry {
    tracks: Vec<(String, PathBuf)>,
    start: f64,
    normalize: bool,
}

impl PreparedSongEntry {
    fn matches(&self, tracks: &[(String, PathBuf)], start: f64, normalize: bool) -> bool {
        self.tracks == tracks && self.start == start && self.normalize == normalize
    }
}

fn can_activate_song_entry(prepared: Option<&PreparedSongEntry>, position: f64) -> bool {
    prepared.is_none() && position >= 0.0
}

fn is_current_request(request_sequence: u64, current_sequence: u64) -> bool {
    request_sequence == current_sequence
}

fn playback_start(queued: Option<&Loaded>, current_position: f64) -> f64 {
    queued.map_or(current_position, |loaded| {
        if loaded.request.preview {
            loaded.request.start
        } else {
            current_position
        }
    })
}

fn automatic_preview_start(is_ini: bool, background_duration: f64) -> f64 {
    preview_start(
        None,
        if is_ini {
            SongFormat::FretsOnFire
        } else {
            SongFormat::Unknown
        },
        background_duration,
    )
}

pub struct Transport {
    pub engine: Option<AudioEngine>,
    requests: Sender<Request>,
    results: Receiver<Loaded>,
    loaded_sender: Sender<Loaded>,
    preview_sender: Sender<PreviewLoaded>,
    preview_results: Receiver<PreviewLoaded>,
    preview_errors: Receiver<(u64, String)>,
    preview_error_sender: Sender<(u64, String)>,
    sequence: u64,
    waiting: bool,
    started: Option<Instant>,
    position: f64,
    queued: Option<Loaded>,
    prepared_song_entry: Option<PreparedSongEntry>,
    released_prepared_song: bool,
    queued_preview: Option<PreviewLoaded>,
    pending_preview_cancel: Option<Arc<AtomicBool>>,
    active_preview_cancel: Option<Arc<AtomicBool>>,
    paused: bool,
    output_latency_seconds: f64,
    audio_config: Option<(bool, bool, u32)>,
    microphone_ids: Vec<(u64, u64)>,
    normalize_songs: bool,
}

impl Transport {
    /// Construct transport with a best-effort output latency setting in seconds.
    pub fn with_latency(output: Option<&str>, latency_seconds: f64) -> Self {
        Self::new_inner(output, latency_seconds)
    }

    fn new_inner(output: Option<&str>, latency_seconds: f64) -> Self {
        let (requests, pending) = mpsc::channel::<Request>();
        let (loaded, results) = mpsc::channel();
        let loaded_sender = loaded.clone();
        let (preview_sender, preview_results) = mpsc::channel();
        let (preview_error_sender, preview_errors) = mpsc::channel();
        thread::spawn(move || {
            while let Ok(mut request) = pending.recv() {
                while let Ok(newest) = pending.try_recv() {
                    request = newest;
                }
                let normalize = request.normalize;
                let result = request
                    .tracks
                    .iter()
                    .map(|(name, path)| {
                        decode_file_with_normalization(path, normalize)
                            .map(|audio| Stem {
                                name: name.clone(),
                                audio,
                            })
                            .map_err(|error| format!("{}: {error}", path.display()))
                    })
                    .collect::<Result<Vec<_>, _>>();
                let result = result.map(|stems| {
                    if let Some(is_ini) = request.preview_ini {
                        let duration = stems
                            .iter()
                            .find(|stem| stem.name.eq_ignore_ascii_case("background"))
                            .map_or(0.0, |stem| stem.audio.duration().as_secs_f64());
                        request.start = automatic_preview_start(is_ini, duration);
                    }
                    stems
                });
                if loaded.send(Loaded { request, result }).is_err() {
                    break;
                }
            }
        });
        let engine = match output {
            Some(output) => AudioEngine::with_device_and_latency(output, latency_seconds),
            None => AudioEngine::new_with_latency(latency_seconds),
        }
        .map_err(|error| eprintln!("{error}"))
        .ok();
        Self {
            engine,
            requests,
            results,
            loaded_sender,
            preview_sender,
            preview_results,
            preview_errors,
            preview_error_sender,
            sequence: 0,
            waiting: false,
            started: None,
            position: 0.0,
            queued: None,
            prepared_song_entry: None,
            released_prepared_song: false,
            queued_preview: None,
            pending_preview_cancel: None,
            active_preview_cancel: None,
            paused: false,
            output_latency_seconds: latency_seconds,
            audio_config: None,
            microphone_ids: Vec::new(),
            normalize_songs: false,
        }
    }

    /// Activate a new output device, keeping the current engine if opening fails.
    pub fn replace_output(&mut self, device_name: Option<&str>) -> Result<(), AudioError> {
        if let Some(engine) = &mut self.engine {
            return engine.replace_output(device_name, self.output_latency_seconds);
        }
        let engine = match device_name {
            Some(name) => AudioEngine::with_device_and_latency(name, self.output_latency_seconds)?,
            None => AudioEngine::new_with_latency(self.output_latency_seconds)?,
        };
        self.engine = Some(engine);
        // Audio settings may have been cached while no output engine existed.
        self.audio_config = None;
        Ok(())
    }

    /// Apply audio settings and current mic routes. Safe to call from the app
    /// update loop; device state is changed only when a value or route changes.
    pub fn configure_audio(&mut self, settings: &Settings, inputs: &[PitchInput]) {
        let suppress_center = settings.enabled("audio/suppress_center_channel");
        let pass_through = settings.enabled("audio/pass-through");
        let ratio = settings.number("audio/pass-through_ratio").max(1.0) as f32;
        self.normalize_songs = settings.enabled("audio/normalize_songs");
        let mic_changed = inputs.len() != self.microphone_ids.len()
            || inputs
                .iter()
                .zip(&self.microphone_ids)
                .any(|(input, id)| (input.capture_id(), input.route_version()) != *id);
        let new_config = (suppress_center, pass_through, ratio.to_bits());
        if self.audio_config == Some(new_config) && !mic_changed {
            return;
        }
        if let Some(engine) = &self.engine {
            engine.set_suppress_center_channel(suppress_center);
            let routes = inputs
                .iter()
                .map(PitchInput::pass_through_channels)
                .collect::<Vec<_>>();
            let microphones = inputs
                .iter()
                .zip(&routes)
                .map(|(input, route)| (input.microphone(), route.as_deref()))
                .collect::<Vec<_>>();
            engine.set_microphones_pass_through(&microphones, pass_through, ratio);
        }
        self.audio_config = Some(new_config);
        self.microphone_ids = inputs
            .iter()
            .map(|input| (input.capture_id(), input.route_version()))
            .collect();
    }

    pub fn play(
        &mut self,
        tracks: Vec<(String, PathBuf)>,
        start: f64,
        looping: bool,
        preview: bool,
    ) {
        self.stop();
        self.request_play(tracks, start, looping, preview, None);
    }

    /// Decode a gameplay song while holding it paused for the vocal setup menu.
    pub fn prepare_song_entry(&mut self, tracks: Vec<(String, PathBuf)>, start: f64) -> bool {
        if self.engine.is_none() || tracks.is_empty() {
            return false;
        }
        self.stop();
        self.paused = true;
        if let Some(engine) = &self.engine {
            engine.pause(true);
        }
        self.prepared_song_entry = Some(PreparedSongEntry {
            tracks: tracks.clone(),
            start,
            normalize: self.normalize_songs,
        });
        self.request_play(tracks, start, false, false, None);
        true
    }

    /// Release a matching prepared song when the chooser starts gameplay.
    pub fn start_prepared_song(&mut self, tracks: &[(String, PathBuf)], start: f64) -> bool {
        let matches = self
            .prepared_song_entry
            .as_ref()
            .is_some_and(|prepared| prepared.matches(tracks, start, self.normalize_songs));
        self.prepared_song_entry = None;
        if matches {
            self.position = self
                .queued
                .as_ref()
                .map_or(start, |loaded| loaded.request.start);
            self.started = Some(Instant::now());
            self.released_prepared_song = true;
            self.paused = false;
            if let Some(engine) = &self.engine {
                engine.pause(false);
            }
        }
        matches
    }

    /// Queue a browser preview without interrupting the preview currently
    /// audible. The replacement takes over only after its tracks decode.
    pub fn play_preview(
        &mut self,
        tracks: Vec<(String, PathBuf)>,
        start: f64,
        looping: bool,
        stream_pcm: bool,
        preview_ini: Option<bool>,
    ) {
        if tracks.is_empty() {
            self.stop();
            return;
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.waiting = false;
        self.started = None;
        self.position = 0.0;
        self.queued = None;
        self.prepared_song_entry = None;
        self.released_prepared_song = false;
        self.queued_preview = None;
        self.paused = false;
        if let Some(cancelled) = self.pending_preview_cancel.take() {
            cancelled.store(true, Ordering::Release);
        }
        if stream_pcm
            && !looping
            && start >= 0.0
            && Duration::try_from_secs_f64(start).is_ok()
            && !self.normalize_songs
            && tracks.iter().all(|(_, path)| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("wav")
                            || ext.eq_ignore_ascii_case("wave")
                            || ext.eq_ignore_ascii_case("mp3")
                            || ext.eq_ignore_ascii_case("ogg")
                    })
            })
            && self.engine.is_some()
            && !tracks.is_empty()
        {
            self.request_pcm_preview(tracks, start, preview_ini);
            return;
        }
        self.request_play(tracks, start, looping, true, preview_ini);
    }

    fn request_pcm_preview(
        &mut self,
        tracks: Vec<(String, PathBuf)>,
        start: f64,
        preview_ini: Option<bool>,
    ) {
        let sequence = self.sequence;
        let requested_start = if start.is_finite() {
            start.max(0.0)
        } else {
            0.0
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        self.pending_preview_cancel = Some(cancelled.clone());
        self.waiting = true;
        let sender = self.preview_sender.clone();
        let error_sender = self.preview_error_sender.clone();
        let loaded_sender = self.loaded_sender.clone();
        let normalize = self.normalize_songs;
        let mut request = Request {
            sequence,
            tracks,
            start: requested_start,
            looping: false,
            preview: true,
            normalize,
            preview_ini,
        };
        thread::spawn(move || {
            let durations = request
                .tracks
                .iter()
                .map(|(_, path)| {
                    pcm_s16le_wav_duration(path).and_then(|duration| match duration {
                        Some(duration) => Ok(Some(duration)),
                        None => compressed_preview_duration(path),
                    })
                })
                .collect::<Result<Vec<_>, _>>()
                .unwrap_or_else(|_| vec![None; request.tracks.len()]);
            if durations.iter().any(Option::is_none) {
                let result = request
                    .tracks
                    .iter()
                    .map(|(name, path)| {
                        decode_file_with_normalization(path, request.normalize)
                            .map(|audio| Stem {
                                name: name.clone(),
                                audio,
                            })
                            .map_err(|error| format!("{}: {error}", path.display()))
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(|stems| {
                        if let Some(is_ini) = request.preview_ini {
                            let duration = stems
                                .iter()
                                .find(|stem| stem.name.eq_ignore_ascii_case("background"))
                                .map_or(0.0, |stem| stem.audio.duration().as_secs_f64());
                            request.start = automatic_preview_start(is_ini, duration);
                        }
                        stems
                    });
                let _ = loaded_sender.send(Loaded { request, result });
                return;
            }
            let durations = durations.into_iter().flatten().collect::<Vec<_>>();
            let duration = request
                .tracks
                .iter()
                .zip(&durations)
                .find(|((name, _), _)| name.eq_ignore_ascii_case("background"))
                .map_or(0.0, |(_, duration)| *duration);
            let start = request.preview_ini.map_or(requested_start, |is_ini| {
                automatic_preview_start(is_ini, duration)
            });
            let end = durations.iter().copied().fold(0.0_f64, f64::max);
            let start = if request.preview_ini.is_none() && requested_start >= end {
                5.0_f64.min(end * 0.5)
            } else {
                start
            };
            let start_frame = (start * f64::from(MIX_RATE)) as usize;
            let start_sample = (start_frame as i64) * 2;
            let mut producers = Vec::with_capacity(request.tracks.len());
            let mut consumers = Vec::with_capacity(request.tracks.len());
            for ((name, path), duration) in request.tracks.into_iter().zip(durations) {
                let (producer, consumer) =
                    spsc_ring_at(PREVIEW_RING_SAMPLES, duration, sequence, start_sample);
                producers.push((path, producer));
                consumers.push((name, consumer));
            }
            if cancelled.load(Ordering::Acquire) {
                for (_, producer) in &producers {
                    producer.cancel();
                }
                return;
            }
            if sender
                .send(PreviewLoaded {
                    sequence,
                    start,
                    stems: consumers,
                    cancelled: cancelled.clone(),
                })
                .is_err()
            {
                return;
            }
            for (path, mut producer) in producers {
                let cancelled = cancelled.clone();
                let error_sender = error_sender.clone();
                thread::spawn(move || {
                    if let Err(error) =
                        stream_pcm_preview(&path, start_frame, &mut producer, &cancelled)
                    {
                        let _ =
                            error_sender.send((sequence, format!("{}: {error}", path.display())));
                    }
                });
            }
        });
    }

    fn request_play(
        &mut self,
        tracks: Vec<(String, PathBuf)>,
        start: f64,
        looping: bool,
        preview: bool,
        preview_ini: Option<bool>,
    ) {
        let start = if start.is_finite() { start } else { 0.0 };
        if self.engine.is_some() && !tracks.is_empty() {
            let request = Request {
                sequence: self.sequence,
                tracks,
                start,
                looping,
                preview,
                normalize: self.normalize_songs,
                preview_ini,
            };
            self.waiting = self.requests.send(request).is_ok();
        }
        if !self.waiting {
            self.position = start;
            self.started = Some(Instant::now());
        }
    }

    pub fn poll(&mut self, music_volume: f32, preview_volume: f32) -> Option<String> {
        while let Ok((sequence, error)) = self.preview_errors.try_recv() {
            if sequence == self.sequence {
                self.queued_preview = None;
                if let Some(cancelled) = self.pending_preview_cancel.take() {
                    cancelled.store(true, Ordering::Release);
                }
                return Some(error);
            }
        }
        while let Ok(loaded) = self.preview_results.try_recv() {
            if loaded.sequence != self.sequence || loaded.cancelled.load(Ordering::Acquire) {
                continue;
            }
            self.waiting = false;
            self.queued_preview = Some(loaded);
        }
        while let Ok(loaded) = self.results.try_recv() {
            if !is_current_request(loaded.request.sequence, self.sequence) {
                continue;
            }
            self.waiting = false;
            self.position = loaded.request.start;
            self.started = Some(Instant::now());
            self.queued = Some(loaded);
        }
        // A pending browser replacement leaves the old engine running, so
        // start the decoded replacement at its own requested preview offset.
        let position = playback_start(self.queued.as_ref(), self.position());
        if can_activate_song_entry(self.prepared_song_entry.as_ref(), position)
            && let Some(loaded) = self.queued.take()
        {
            match loaded.result {
                Ok(stems) => {
                    if let Some(cancelled) = self.pending_preview_cancel.take() {
                        cancelled.store(true, Ordering::Release);
                    }
                    let end = stems
                        .iter()
                        .map(|stem| stem.audio.duration())
                        .max()
                        .unwrap_or_default();
                    let position = if loaded.request.preview && position >= end.as_secs_f64() {
                        5.0_f64.min(end.as_secs_f64() * 0.5)
                    } else {
                        position
                    };
                    let start = Duration::try_from_secs_f64(position).unwrap_or_default();
                    if let Some(engine) = &mut self.engine {
                        engine.play_stems_with_preview(stems, start, loaded.request.preview);
                        engine.set_loop(loaded.request.looping);
                        engine.set_volume(if loaded.request.preview {
                            preview_volume
                        } else {
                            music_volume
                        });
                        engine.pause(self.paused);
                    }
                    if loaded.request.preview {
                        // The old ring consumer is now in its fade. Dropping
                        // this handle leaves its producer running until that
                        // consumer is retired by the callback.
                        self.active_preview_cancel = None;
                    }
                    self.released_prepared_song = false;
                }
                Err(error) => {
                    if let Some(cancelled) = self.pending_preview_cancel.take() {
                        cancelled.store(true, Ordering::Release);
                    }
                    return Some(error);
                }
            }
        }
        if let Some(loaded) = &self.queued_preview {
            let start_sample = (loaded.start * f64::from(MIX_RATE) * 2.0) as i64;
            let readiness = loaded
                .stems
                .iter()
                .map(|(_, consumer)| consumer.prepare(start_sample))
                .collect::<Vec<_>>();
            if readiness
                .iter()
                .all(|result| matches!(result, PrepareResult::Ready | PrepareResult::EndOfStream))
            {
                let Some(loaded) = self.queued_preview.take() else {
                    return None;
                };
                let start = Duration::try_from_secs_f64(loaded.start).unwrap_or_default();
                if let Some(engine) = &mut self.engine {
                    engine.play_preview_rings(loaded.stems, start);
                    engine.set_volume(preview_volume);
                    engine.pause(self.paused);
                }
                self.active_preview_cancel = Some(loaded.cancelled);
                self.pending_preview_cancel = None;
            }
        }
        None
    }

    pub fn stop(&mut self) {
        if let Some(engine) = &self.engine {
            engine.stop();
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.waiting = false;
        self.paused = false;
        self.started = None;
        self.position = 0.0;
        self.queued = None;
        self.prepared_song_entry = None;
        self.released_prepared_song = false;
        self.queued_preview = None;
        if let Some(cancelled) = self.pending_preview_cancel.take() {
            cancelled.store(true, Ordering::Release);
        }
        if let Some(cancelled) = self.active_preview_cancel.take() {
            cancelled.store(true, Ordering::Release);
        }
    }

    pub fn position(&self) -> f64 {
        if self.waiting {
            return 0.0;
        }
        if !self.released_prepared_song
            && let Some(engine) = &self.engine
            && !engine.duration().is_zero()
        {
            return engine.position().as_secs_f64();
        }
        let elapsed = if self.paused {
            0.0
        } else {
            self.started
                .map_or(0.0, |start| start.elapsed().as_secs_f64())
        };
        self.position + elapsed
    }

    pub fn duration(&self) -> Option<f64> {
        let duration = self.engine.as_ref()?.duration();
        (!duration.is_zero()).then_some(duration.as_secs_f64())
    }

    /// Whether a browser preview is stopped or has passed its finite end.
    /// Pending preparation counts as playing so auto-advance cannot race the
    /// asynchronous decoder.
    pub fn preview_finished_or_stopped(&self) -> bool {
        if self.waiting
            || self.pending_preview_cancel.is_some()
            || self.queued.is_some()
            || self.queued_preview.is_some()
            || self.paused
        {
            return false;
        }
        let Some(engine) = &self.engine else {
            return true;
        };
        let duration = engine.duration().as_secs_f64();
        duration == 0.0 || !engine.is_playing() || engine.position().as_secs_f64() > duration
    }

    pub fn pause(&mut self, paused: bool) {
        if paused == self.paused {
            return;
        }
        self.position = self.position();
        self.started = Some(Instant::now());
        self.paused = paused;
        if let Some(engine) = &self.engine {
            engine.pause(paused);
        }
    }

    pub fn seek(&mut self, time: f64) {
        let time = time.clamp(0.0, self.duration().unwrap_or(f64::MAX));
        let Ok(position) = Duration::try_from_secs_f64(time) else {
            return;
        };
        self.position = time;
        self.started = Some(Instant::now());
        if let Some(engine) = &self.engine {
            engine.seek(position);
        }
    }

    pub fn paused(&self) -> bool {
        self.paused
    }
    pub fn loading(&self) -> bool {
        self.waiting
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Loaded, PreparedSongEntry, Request, automatic_preview_start, can_activate_song_entry,
        is_current_request, playback_start,
    };
    use std::path::PathBuf;

    #[test]
    fn superseded_preview_decode_is_discarded() {
        let first = 41;
        let replacement = 42;

        assert!(!is_current_request(first, replacement));
        assert!(is_current_request(replacement, replacement));
    }

    #[test]
    fn replacement_uses_its_requested_preview_offset_not_old_position() {
        let queued = Loaded {
            request: Request {
                sequence: 42,
                tracks: vec![("MAIN".into(), PathBuf::from("short.ogg"))],
                start: 5.0,
                looping: true,
                preview: true,
                normalize: false,
                preview_ini: None,
            },
            result: Err("test fixture".into()),
        };

        assert_eq!(playback_start(Some(&queued), 27.5), 5.0);
        assert_eq!(playback_start(None, 27.5), 27.5);
    }

    #[test]
    fn gameplay_lead_in_uses_elapsed_transport_position_after_decode() {
        for requested_start in [-1.0, -5.0] {
            let queued = Loaded {
                request: Request {
                    sequence: 42,
                    tracks: vec![("MAIN".into(), PathBuf::from("song.ogg"))],
                    start: requested_start,
                    looping: false,
                    preview: false,
                    normalize: false,
                    preview_ini: None,
                },
                result: Err("test fixture".into()),
            };

            assert_eq!(
                playback_start(Some(&queued), requested_start + 0.5),
                requested_start + 0.5
            );
            assert!(playback_start(Some(&queued), 0.0) >= 0.0);
        }
    }

    #[test]
    fn preview_worker_uses_background_duration_threshold_and_ini_rule() {
        assert_eq!(automatic_preview_start(false, 0.0), 5.0);
        assert_eq!(automatic_preview_start(false, 49.999), 5.0);
        assert_eq!(automatic_preview_start(false, 50.0), 30.0);
        assert_eq!(automatic_preview_start(false, 120.0), 30.0);
        assert_eq!(automatic_preview_start(true, 120.0), 5.0);
    }

    #[test]
    fn prepared_entry_stays_queued_until_chooser_releases_it() {
        let tracks = vec![("background".into(), PathBuf::from("song.ogg"))];
        let prepared = PreparedSongEntry {
            tracks: tracks.clone(),
            start: -1.0,
            normalize: false,
        };

        assert!(!can_activate_song_entry(Some(&prepared), 12.0));
        assert!(prepared.matches(&tracks, -1.0, false));
        assert!(!prepared.matches(&tracks, -1.0, true));
        assert!(!can_activate_song_entry(None, -0.5));
        assert!(can_activate_song_entry(None, 0.0));
    }
}

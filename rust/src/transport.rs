use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use performous::audio::{AudioEngine, AudioError, Stem, decode_file_with_normalization};

use crate::{performance::PitchInput, settings::Settings};

struct Request {
    sequence: u64,
    tracks: Vec<(String, PathBuf)>,
    start: f64,
    looping: bool,
    preview: bool,
    normalize: bool,
}

struct Loaded {
    request: Request,
    result: Result<Vec<Stem>, String>,
}

fn is_current_request(request_sequence: u64, current_sequence: u64) -> bool {
    request_sequence == current_sequence
}

fn playback_start(queued: Option<&Loaded>, current_position: f64) -> f64 {
    queued.map_or(current_position, |loaded| loaded.request.start)
}

pub struct Transport {
    pub engine: Option<AudioEngine>,
    requests: Sender<Request>,
    results: Receiver<Loaded>,
    sequence: u64,
    waiting: bool,
    started: Option<Instant>,
    position: f64,
    queued: Option<Loaded>,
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
                    .collect();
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
            sequence: 0,
            waiting: false,
            started: None,
            position: 0.0,
            queued: None,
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
        self.request_play(tracks, start, looping, preview);
    }

    /// Queue a browser preview without interrupting the preview currently
    /// audible. The replacement takes over only after its tracks decode.
    pub fn play_preview(&mut self, tracks: Vec<(String, PathBuf)>, start: f64, looping: bool) {
        if tracks.is_empty() {
            self.stop();
            return;
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.waiting = false;
        self.started = None;
        self.position = 0.0;
        self.queued = None;
        self.paused = false;
        self.request_play(tracks, start, looping, true);
    }

    /// Discard a pending browser decode while leaving the audible preview alone.
    pub fn invalidate_preview_request(&mut self) {
        self.sequence = self.sequence.wrapping_add(1);
        self.waiting = false;
        self.queued = None;
    }

    fn request_play(
        &mut self,
        tracks: Vec<(String, PathBuf)>,
        start: f64,
        looping: bool,
        preview: bool,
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
            };
            self.waiting = self.requests.send(request).is_ok();
        }
        if !self.waiting {
            self.position = start;
            self.started = Some(Instant::now());
        }
    }

    pub fn poll(&mut self, music_volume: f32, preview_volume: f32) -> Option<String> {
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
        if position >= 0.0
            && let Some(loaded) = self.queued.take()
        {
            match loaded.result {
                Ok(stems) => {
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
                }
                Err(error) => return Some(error),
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
    }

    pub fn position(&self) -> f64 {
        if self.waiting {
            return 0.0;
        }
        if let Some(engine) = &self.engine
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
    use super::{Loaded, Request, is_current_request, playback_start};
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
            },
            result: Err("test fixture".into()),
        };

        assert_eq!(playback_start(Some(&queued), 27.5), 5.0);
        assert_eq!(playback_start(None, 27.5), 27.5);
    }
}

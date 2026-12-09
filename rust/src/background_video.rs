use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};

use crate::desktop::render::{FilterMode, Texture2D};
use performous::video::{VideoDecoder, VideoFrame};

pub struct BackgroundVideo {
    requests: SyncSender<(PathBuf, f64)>,
    results: Receiver<(PathBuf, VideoFrame)>,
    target: Option<PathBuf>,
    timestamp: Option<f64>,
    texture: Option<Texture2D>,
}

impl BackgroundVideo {
    pub fn new() -> Self {
        let (requests, commands) = mpsc::sync_channel::<(PathBuf, f64)>(1);
        let (frames, results) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut active = None;
            let mut decoder = None;
            let mut last_time = None;
            while let Ok((path, time)) = commands.recv() {
                if active.as_ref() != Some(&path) {
                    decoder = VideoDecoder::open(&path)
                        .map_err(|error| {
                            eprintln!("{}: {error}", path.display());
                        })
                        .ok();
                    active = Some(path.clone());
                    last_time = None;
                }
                let Some(video) = decoder.as_mut() else {
                    continue;
                };
                match video.frame_at(time) {
                    Ok(Some(frame)) if last_time != Some(frame.timestamp) => {
                        match frames.try_send((path, frame.clone())) {
                            Ok(()) => last_time = Some(frame.timestamp),
                            Err(TrySendError::Full(_)) => {}
                            Err(TrySendError::Disconnected(_)) => break,
                        }
                    }
                    Ok(_) => {}
                    Err(error) => {
                        eprintln!("{}: {error}", path.display());
                        decoder = None;
                    }
                }
            }
        });
        Self {
            requests,
            results,
            target: None,
            timestamp: None,
            texture: None,
        }
    }

    pub fn update(&mut self, target: Option<&Path>, time: f64) {
        if self.target.as_deref() != target {
            self.target = target.map(Path::to_owned);
            self.texture = None;
            self.timestamp = None;
        }
        while let Ok((path, frame)) = self.results.try_recv() {
            if Some(path.as_path()) != target {
                continue;
            }
            let (Ok(width), Ok(height)) = (u16::try_from(frame.width), u16::try_from(frame.height))
            else {
                continue;
            };
            if let Some(texture) = self.texture.as_ref().filter(|texture| {
                texture.width() == f32::from(width) && texture.height() == f32::from(height)
            }) {
                texture.update_from_bytes(u32::from(width), u32::from(height), &frame.rgba);
            } else {
                let texture = Texture2D::from_rgba8(width, height, &frame.rgba);
                texture.set_filter(FilterMode::Linear);
                self.texture = Some(texture);
            }
            self.timestamp = Some(frame.timestamp);
        }
        if let Some(path) = target
            && time.is_finite()
            && time >= 0.0
        {
            let _ = self.requests.try_send((path.to_owned(), time));
        }
    }

    pub fn picture(&self, time: f64) -> Option<&Texture2D> {
        self.texture.as_ref().filter(|_| {
            self.timestamp
                .is_some_and(|timestamp| (timestamp - time).abs() < 0.4)
        })
    }
}

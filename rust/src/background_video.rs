use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};

use crate::desktop::render::{FilterMode, Texture2D};
use crate::video_alpha::VideoAlpha;
use performous::video::{VideoDecoder, VideoFrame};

pub struct BackgroundVideo {
    requests: SyncSender<(u64, PathBuf, f64)>,
    results: Receiver<(u64, PathBuf, VideoFrame)>,
    target: Option<PathBuf>,
    generation: u64,
    timestamp: Option<f64>,
    texture: Option<Texture2D>,
    alpha: VideoAlpha,
}

impl BackgroundVideo {
    pub fn new() -> Self {
        let (requests, commands) = mpsc::sync_channel::<(u64, PathBuf, f64)>(1);
        let (frames, results) = mpsc::sync_channel::<(u64, PathBuf, VideoFrame)>(1);
        std::thread::spawn(move || {
            let mut active = None;
            let mut decoder = None;
            let mut last_time = None;
            let mut active_generation = None;
            while let Ok((generation, path, time)) = commands.recv() {
                if active_generation != Some(generation) {
                    active_generation = Some(generation);
                    last_time = None;
                }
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
                        match frames.try_send((generation, path, frame.clone())) {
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
            generation: 0,
            timestamp: None,
            texture: None,
            alpha: VideoAlpha::new(),
        }
    }

    pub fn update(&mut self, target: Option<&Path>, time: f64, animate: bool) {
        if self.target.as_deref() != target {
            self.target = target.map(Path::to_owned);
            self.reset_instance();
        }
        while let Ok((generation, path, frame)) = self.results.try_recv() {
            if !is_current_generation(generation, self.generation)
                || Some(path.as_path()) != target
            {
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
            let _ = self
                .requests
                .try_send((self.generation, path.to_owned(), time));
        }
        if target.is_some() && animate {
            // C++ starts with m_textureTime == 0 even before the first upload.
            // The render target is `time` after the caller applies video gap.
            self.alpha.sample(self.timestamp.unwrap_or(0.0), time);
        }
    }

    /// The last uploaded frame and its C++-compatible current alpha.
    ///
    /// Unlike `picture`, this retains the texture through stale intervals so
    /// callers can draw the fade-out rather than abruptly hiding the image.
    pub fn render_target(&self) -> Option<(&Texture2D, f32)> {
        self.texture
            .as_ref()
            .map(|texture| (texture, self.alpha.opacity()))
    }

    /// Whether a video path is selected, including while its first frame is
    /// still decoding. C++ suppresses the browser's song-art layer whenever a
    /// `Video` object exists, even before its first texture upload.
    pub fn is_selected(&self) -> bool {
        self.target.is_some()
    }

    /// Begin a C++-equivalent `Video` instance while retaining the shared decoder worker.
    pub fn new_instance(&mut self) {
        self.reset_instance();
    }

    fn reset_instance(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.texture = None;
        self.timestamp = None;
        self.alpha = VideoAlpha::new();
    }
}

fn is_current_generation(result_generation: u64, current_generation: u64) -> bool {
    result_generation == current_generation
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{BackgroundVideo, is_current_generation};

    #[test]
    fn same_path_new_video_instance_resets_upload_and_rejects_old_generation() {
        let mut video = BackgroundVideo::new();
        let path = PathBuf::from("same-video.mp4");
        video.target = Some(path.clone());
        video.timestamp = Some(0.5);
        video.alpha.step(1.0, 0.0, 0.0);
        assert_eq!(video.alpha.opacity(), 1.0);

        let old_generation = video.generation;
        video.new_instance();

        assert_eq!(video.target.as_deref(), Some(path.as_path()));
        assert_eq!(video.timestamp, None);
        assert!(video.texture.is_none());
        assert_eq!(video.alpha.opacity(), 0.0);
        assert_ne!(video.generation, old_generation);
        assert!(!is_current_generation(old_generation, video.generation));
        assert!(is_current_generation(video.generation, video.generation));
    }
}

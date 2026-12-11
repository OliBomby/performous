use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Condvar, Mutex};

use crate::desktop::render::{FilterMode, Texture2D};
use crate::video_alpha::VideoAlpha;
use crate::video_queue::{Timestamped, VideoFrameQueue};
use performous::video::{VideoDecoder, VideoFrame};

impl Timestamped for VideoFrame {
    fn timestamp(&self) -> f64 {
        self.timestamp
    }
}

struct DecodeCommand {
    generation: u64,
    path: PathBuf,
    seek: Option<f64>,
}

pub struct BackgroundVideo {
    requests: Option<Sender<DecodeCommand>>,
    results: Receiver<(u64, PathBuf, VideoFrame)>,
    wake: Arc<(Mutex<()>, Condvar)>,
    queue: VideoFrameQueue<VideoFrame>,
    target: Option<PathBuf>,
    generation: u64,
    timestamp: Option<f64>,
    texture: Option<Texture2D>,
    alpha: VideoAlpha,
}

impl BackgroundVideo {
    pub fn new() -> Self {
        let (requests, commands) = mpsc::channel::<DecodeCommand>();
        // One frame can be in transit in addition to the 20-frame C++ FIFO.
        let (frames, results) = mpsc::sync_channel::<(u64, PathBuf, VideoFrame)>(1);
        let wake = Arc::new((Mutex::new(()), Condvar::new()));
        std::thread::spawn({
            let wake = Arc::clone(&wake);
            move || decode_worker(commands, frames, wake)
        });
        Self {
            requests: Some(requests),
            results,
            wake,
            queue: VideoFrameQueue::new(),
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
            if let Some(path) = self.target.clone() {
                self.request(path, None);
            }
        }
        let frame = {
            let _guard = self
                .wake
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            while !self.queue.is_full() {
                let Ok((generation, path, frame)) = self.results.try_recv() else {
                    break;
                };
                if is_current_generation(generation, self.generation)
                    && Some(path.as_path()) == target
                {
                    let _ = self.queue.push(frame);
                }
            }
            self.queue.try_pop(time)
        };
        {
            let _guard = self
                .wake
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            self.wake.1.notify_one();
        }
        if let Some(frame) = frame {
            let (Ok(width), Ok(height)) = (u16::try_from(frame.width), u16::try_from(frame.height))
            else {
                return;
            };
            if let Some(texture) = self
                .texture
                .as_ref()
                .filter(|t| t.width() == f32::from(width) && t.height() == f32::from(height))
            {
                texture.update_from_bytes(u32::from(width), u32::from(height), &frame.rgba);
            } else {
                let texture = Texture2D::from_rgba8(width, height, &frame.rgba);
                texture.set_filter(FilterMode::Linear);
                self.texture = Some(texture);
            }
            self.timestamp = Some(frame.timestamp);
        }
        if let Some(seek) = self.queue.take_seek()
            && let Some(path) = self.target.clone()
        {
            // A seek starts a new decode stream; reject any already-buffered
            // frame from the old sequential position while retaining texture.
            self.generation = self.generation.wrapping_add(1);
            self.request(path, Some(seek));
        }
        if target.is_some() && animate {
            self.alpha.sample(self.timestamp.unwrap_or(0.0), time);
        }
    }

    pub fn render_target(&self) -> Option<(&Texture2D, f32)> {
        self.texture
            .as_ref()
            .map(|texture| (texture, self.alpha.opacity()))
    }

    pub fn is_selected(&self) -> bool {
        self.target.is_some()
    }

    pub fn new_instance(&mut self) {
        self.reset_instance();
        if let Some(path) = self.target.clone() {
            self.request(path, None);
        }
    }

    fn request(&self, path: PathBuf, seek: Option<f64>) {
        let Some(requests) = self.requests.as_ref() else {
            return;
        };
        let _ = requests.send(DecodeCommand {
            generation: self.generation,
            path,
            seek,
        });
        let _guard = self
            .wake
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.wake.1.notify_one();
    }

    fn reset_instance(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.queue = VideoFrameQueue::new();
        self.texture = None;
        self.timestamp = None;
        self.alpha = VideoAlpha::new();
    }
}

impl Drop for BackgroundVideo {
    fn drop(&mut self) {
        drop(self.requests.take());
        let _guard = self
            .wake
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.wake.1.notify_one();
    }
}

fn decode_worker(
    commands: Receiver<DecodeCommand>,
    frames: SyncSender<(u64, PathBuf, VideoFrame)>,
    wake: Arc<(Mutex<()>, Condvar)>,
) {
    let mut active: Option<(u64, PathBuf)> = None;
    let mut decoder: Option<VideoDecoder> = None;
    let mut pending = None;
    loop {
        match commands.try_recv() {
            Ok(command) => {
                if active.as_ref().is_none_or(|(generation, path)| {
                    *generation != command.generation || path != &command.path
                }) {
                    active = Some((command.generation, command.path.clone()));
                    decoder = VideoDecoder::open(&command.path).ok();
                    pending = None;
                }
                if let Some(timestamp) = command.seek {
                    if let Some(video) = decoder.as_mut() {
                        let _ = video.seek(timestamp);
                    }
                    pending = None;
                }
            }
            Err(TryRecvError::Disconnected) => return,
            Err(TryRecvError::Empty) => {}
        }
        let Some((generation, path)) = active.as_ref() else {
            match commands.recv() {
                Ok(command) => {
                    active = Some((command.generation, command.path.clone()));
                    decoder = VideoDecoder::open(&command.path).ok();
                }
                Err(_) => return,
            }
            continue;
        };
        if decoder.is_none() {
            match commands.recv() {
                Ok(command) => {
                    active = Some((command.generation, command.path.clone()));
                    decoder = VideoDecoder::open(&command.path).ok();
                    pending = None;
                }
                Err(_) => return,
            }
            continue;
        }
        if pending.is_none() {
            match decoder.as_mut().map(VideoDecoder::next_frame) {
                Some(Ok(Some(frame))) => pending = Some(frame),
                Some(Ok(None) | Err(_)) | None => {
                    decoder = None;
                    continue;
                }
            }
        }
        let frame = pending.take().unwrap();
        let guard = wake
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match frames.try_send((*generation, path.clone(), frame)) {
            Ok(()) => {}
            Err(TrySendError::Full((_generation, _path, frame))) => {
                pending = Some(frame);
                drop(
                    wake.1
                        .wait(guard)
                        .unwrap_or_else(|poisoned| poisoned.into_inner()),
                );
            }
            Err(TrySendError::Disconnected(_)) => return,
        }
    }
}

fn is_current_generation(result_generation: u64, current_generation: u64) -> bool {
    result_generation == current_generation
}

#[cfg(test)]
mod tests {
    use super::{BackgroundVideo, is_current_generation};
    use std::path::PathBuf;
    #[test]
    fn same_path_new_video_instance_resets_upload_and_rejects_old_generation() {
        let mut video = BackgroundVideo::new();
        let path = PathBuf::from("same-video.mp4");
        video.target = Some(path.clone());
        video.timestamp = Some(0.5);
        video.alpha.step(1.0, 0.0, 0.0);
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

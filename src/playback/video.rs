//! Single decoder, single renderer. A seek or shutdown cancels a blocked
//! producer, including a decoder that is sleeping at the end of the stream.
use super::ffi::{Action, Request, VideoFrame};
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};

const MAX_FRAMES: usize = 20;
const MAX_BYTES: usize = 512 * 1024 * 1024;
const MAX_DIMENSION: i32 = 16384; // Bitmap::maxDimension

pub fn rgb_frame(width: i32, height: i32, timestamp: f64) -> Result<VideoFrame, &'static str> {
    if !(1..=MAX_DIMENSION).contains(&width) || !(1..=MAX_DIMENSION).contains(&height) {
        return Err("Invalid video dimensions");
    }
    if !timestamp.is_finite() {
        return Err("Invalid video timestamp");
    }
    // Preserve the texture's padded aspect ratio and 16-pixel row alignment.
    let width = (width as u32).next_multiple_of(16);
    let height = height as u32;
    let size = width as usize * height as usize * 3;
    if size > MAX_BYTES {
        return Err("Video frame too large");
    }
    // Allow room for the converter's last SIMD store past the last pixel.
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(size + 64)
        .map_err(|_| "Cannot allocate video frame")?;
    pixels.resize(size + 64, 0);
    Ok(VideoFrame {
        timestamp,
        width,
        height,
        pixels,
    })
}

#[derive(Default)]
struct State {
    frames: VecDeque<VideoFrame>,
    bytes: usize,
    position: f64,
    seek: bool,
    quit: bool,
}

impl State {
    fn pop(&mut self) -> Option<VideoFrame> {
        let frame = self.frames.pop_front()?;
        self.bytes -= frame.pixels.len();
        Some(frame)
    }
}

pub struct Video {
    gap: f64,
    state: Mutex<State>,
    changed: Condvar,
}

pub fn video_queue(gap: f64) -> Box<Video> {
    Box::new(Video {
        gap,
        state: Mutex::default(),
        changed: Condvar::new(),
    })
}

impl Video {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn stop(&self) {
        self.lock().quit = true;
        self.changed.notify_all();
    }

    pub fn request(&self, eof: bool) -> Request {
        let mut state = self.lock();
        if eof {
            state = self
                .changed
                .wait_while(state, |s| !s.quit && !s.seek)
                .unwrap_or_else(|e| e.into_inner());
        }
        let action = if state.quit {
            Action::Stop
        } else if state.seek {
            state.seek = false;
            state.frames.clear();
            state.bytes = 0;
            Action::Seek
        } else {
            Action::Decode
        };
        Request {
            action,
            seconds: state.position,
        }
    }

    pub fn push(&self, frame: VideoFrame) {
        let size = frame.pixels.len();
        let mut state = self
            .changed
            .wait_while(self.lock(), |s| {
                !s.quit
                    && !s.seek
                    && (s.frames.len() >= MAX_FRAMES
                        || (!s.frames.is_empty() && s.bytes.saturating_add(size) > MAX_BYTES))
            })
            .unwrap_or_else(|e| e.into_inner());
        if !state.quit && !state.seek {
            state.bytes += size;
            state.frames.push_back(frame);
        }
    }

    pub fn take(&self, time: f64) -> VideoFrame {
        let position = time + self.gap;
        if !position.is_finite() {
            return VideoFrame::default();
        }
        let mut s = self.lock();
        s.seek |= position > s.position + 4.0 || position < s.position;
        s.position = position;
        if s.seek || !s.frames.is_empty() {
            self.changed.notify_one();
        }
        if s.seek {
            return VideoFrame::default();
        }
        // At an exact timestamp the previous frame is still eligible. Keep
        // the strict comparison used by the desktop renderer, including EOF.
        while s
            .frames
            .get(1)
            .is_some_and(|next| next.timestamp < position)
        {
            s.pop();
        }
        if s.frames.front().is_some_and(|f| f.timestamp <= position) {
            return s.pop().unwrap_or_default();
        }
        VideoFrame::default()
    }

    pub fn fade_target(&self, time: f64, texture_time: f64) -> f32 {
        if (texture_time - (time + self.gap)).abs() < 0.4 {
            1.2
        } else {
            -0.5
        }
    }
}

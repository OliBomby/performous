//! The latest camera frame wins. The capture thread and renderer exchange
//! owned buffers so that neither retains a view into the other's pixels.
use super::{Format, Raster, resize_pixels};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

#[derive(Default)]
struct State {
    running: bool,
    shutdown: bool,
    latest: Raster,
    spare: Vec<u8>,
}

#[derive(Default)]
pub struct Camera {
    state: Mutex<State>,
    wake: Condvar,
}

pub fn camera() -> Box<Camera> {
    Box::default()
}

impl Camera {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn pause(&self, paused: bool) {
        let mut state = self.lock();
        state.running = !paused && !state.shutdown;
        state.latest.width = 0;
    }

    pub fn running(&self) -> bool {
        self.lock().running
    }

    pub fn submit(
        &self,
        width: u32,
        height: u32,
        stride: usize,
        pixels: &[u8],
    ) -> Result<(), &'static str> {
        if width == 0 || height == 0 || width > 16384 || height > 16384 {
            return Err("Invalid webcam frame dimensions");
        }
        let row = width as usize * 3;
        let rows = height as usize;
        if stride < row || pixels.len() < row || (pixels.len() - row) / stride < rows - 1 {
            return Err("Truncated webcam frame");
        }
        let mut state = self.lock();
        if !state.running {
            return Ok(());
        }
        state.latest.width = 0;
        let mut dst = std::mem::take(&mut state.latest.pixels);
        if dst.is_empty() {
            dst = std::mem::take(&mut state.spare);
        }
        // OpenGL uses four-byte row alignment even for three-channel data.
        let pitch = row.next_multiple_of(4);
        resize_pixels(&mut dst, pitch * rows)?;
        if stride == row && pitch == row {
            dst.copy_from_slice(&pixels[..row * rows]);
        } else {
            for y in 0..rows {
                dst[y * pitch..y * pitch + row]
                    .copy_from_slice(&pixels[y * stride..y * stride + row]);
            }
        }
        state.latest = Raster {
            width,
            height,
            aspect: width as f32 / height as f32,
            pixels: dst,
            format: Format::Bgr,
            ..Default::default()
        };
        Ok(())
    }

    pub fn take(&self) -> Raster {
        let mut state = self.lock();
        if state.latest.width == 0 {
            Raster::default()
        } else {
            std::mem::take(&mut state.latest)
        }
    }

    pub fn recycle(&self, pixels: Vec<u8>) {
        self.lock().spare = pixels;
    }

    pub fn sleep(&self) -> bool {
        let state = self.lock();
        let duration = Duration::from_millis(if state.running { 10 } else { 500 });
        let (state, _) = self
            .wake
            .wait_timeout_while(state, duration, |state| !state.shutdown)
            .unwrap_or_else(|e| e.into_inner());
        !state.shutdown
    }

    pub fn shutdown(&self) {
        let mut state = self.lock();
        state.running = false;
        state.shutdown = true;
        state.latest = Raster::default();
        self.wake.notify_all();
    }
}

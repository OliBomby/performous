//! One decoder serves ordered texture requests. A cancelled request can never
//! deliver its pixels to a later texture, including one with the same filename.
mod camera;
mod capture;
pub use capture::{Capture, open_camera};
mod geometry;
pub use geometry::{solid, song_icon};
mod mesh;
mod upload;
mod worker;
pub use camera::{Camera, camera};
use ffi::{Format, Load, Raster};
pub use mesh::load_obj;
use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex, MutexGuard};
pub use upload::{text_raster, video_levels};
pub use worker::{Worker, worker};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "textures")]
pub mod ffi {
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum Anchor {
        Center,
        Start,
        End,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum Sizing {
        Width,
        Height,
        Inside,
        Outside,
        Stretch,
    }
    #[derive(Debug, Copy, Clone)]
    struct Layout {
        aspect: f32,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        horizontal: Anchor,
        vertical: Anchor,
        screen: Anchor,
    }
    #[derive(Debug, Copy, Clone)]
    struct Uv {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Direction {
        #[cxx_name = "HORIZONTAL"]
        Horizontal,
        #[cxx_name = "VERTICAL"]
        Vertical,
        #[cxx_name = "CIRCULAR"]
        Circular,
    }
    #[derive(Debug, Copy, Clone)]
    struct Gauge {
        direction: Direction,
        begin: f32,
        end: f32,
        sliding: bool,
    }
    struct Fill {
        x: f32,
        y: f32,
        uv: Uv,
    }
    #[derive(Debug, Copy, Clone, Default)]
    struct Vertex {
        position: [f32; 3],
        uv: [f32; 2],
        normal: [f32; 3],
        color: [f32; 4],
    }
    #[derive(Debug)]
    struct Quad {
        vertices: [Vertex; 4],
        repeating: bool,
    }

    #[namespace = "pix"]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum Format {
        #[cxx_name = "INT_ARGB"]
        Argb,
        #[cxx_name = "CHAR_RGBA"]
        Rgba,
        #[cxx_name = "RGB"]
        Rgb,
        #[cxx_name = "BGR"]
        Bgr,
    }
    #[derive(Debug, Default)]
    struct Storage {
        width: u32,
        height: u32,
        premultiplied: bool,
        levels: u8,
    }
    struct Transfer {
        channels: u32,
        element: u32,
        swap: bool,
        reuse: bool,
        configure: bool,
        min_filter: i32,
        mag_filter: i32,
    }

    #[derive(Debug, Default)]
    struct Load {
        ticket: u64,
        path: Vec<u8>,
    }
    #[derive(Debug, Default)]
    struct Raster {
        ticket: u64,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
        aspect: f32,
        timestamp: f64,
        format: Format,
    }
    struct Captured<'a> {
        width: u32,
        height: u32,
        stride: usize,
        pixels: &'a [u8],
    }
    // SAFETY: the device and borrowed BGR image stay on one worker.
    // The source holds the contiguous data until its next mutable call.
    unsafe extern "C++" {
        include!("capture.hh");
        type FrameSource;
        fn open_device(id: i32) -> Result<UniquePtr<FrameSource>>;
        fn width(self: &FrameSource) -> Result<f64>;
        fn height(self: &FrameSource) -> Result<f64>;
        fn set_size(self: Pin<&mut FrameSource>, width: i32, height: i32) -> Result<()>;
        fn start_recording(self: Pin<&mut FrameSource>) -> Result<bool>;
        fn read_image(self: Pin<&mut FrameSource>) -> Result<Captured<'_>>;
    }

    // SAFETY: the decoder is synchronous and retains neither the path
    // nor the raster. The worker exclusively owns the raster during I/O.
    unsafe extern "C++" {
        include!("texturedecode.hh");
        fn decode_texture(path: &[u8], frame: &mut Raster) -> Result<()>;
    }

    extern "Rust" {
        fn video_levels(width: u32, screen_width: f32, stereo: bool) -> u8;
        fn upload(
            self: &mut Storage,
            width: u32,
            height: u32,
            format: Format,
            premultiplied: bool,
            levels: u8,
        ) -> Result<Transfer>;
        fn extend_levels(self: &mut Storage, levels: u8) -> bool;
        fn fill(self: &Gauge, value: f32, width: f32, height: f32) -> Result<Fill>;
        fn resize(self: &mut Layout, sizing: Sizing, width: f32, height: f32);
        fn left(self: &Layout) -> f32;
        fn top(self: &Layout, virtual_height: f32) -> f32;
        fn solid(left: f32, top: f32, right: f32, bottom: f32) -> Quad;
        fn song_icon(sprite: u8, left: f32, top: f32, right: f32, bottom: f32) -> Quad;
        fn quad(self: &Layout, virtual_height: f32, uv: Uv, cropped: bool, matrix: &[f32]) -> Quad;

        fn load_obj(filename: &[u8], scale: f32, out: &mut Vec<Vertex>) -> Result<()>;
        type Camera;
        type Capture;
        fn open_camera(id: i32, enabled: bool) -> Result<Box<Capture>>;
        fn frames(self: &Capture) -> &Camera;
        fn pause(self: &Camera, paused: bool);
        fn running(self: &Camera) -> bool;
        fn take(self: &Camera) -> Raster;
        fn recycle(self: &Camera, pixels: Vec<u8>);

        type Jobs;
        type Worker;
        fn worker() -> Result<Box<Worker>>;
        fn jobs(self: &Worker) -> &Jobs;
        fn enqueue(self: &Jobs, path: &[u8]) -> Result<u64>;
        fn cancel(self: &Jobs, ticket: u64);
        fn take_ready(self: &Jobs) -> Vec<Raster>;
        fn resize(self: &mut Raster, width: u32, height: u32) -> Result<()>;
        fn text_raster(width: f64, height: f64) -> Result<Raster>;
    }
}

impl Default for Format {
    fn default() -> Self {
        Self::Rgba
    }
}

// BTreeMap::pop_first keeps work in ticket order even after removals. A
// single in-flight slot suffices because the host uses one decoder thread.
#[derive(Default)]
struct State {
    last: u64,
    pending: BTreeMap<u64, Vec<u8>>,
    decoding: Option<u64>,
    ready: BTreeMap<u64, Raster>,
    stopped: bool,
}

#[derive(Default)]
pub struct Jobs {
    state: Mutex<State>,
    wake: Condvar,
}

pub fn new_jobs() -> Box<Jobs> {
    Box::default()
}

impl Jobs {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn enqueue(&self, path: &[u8]) -> Result<u64, &'static str> {
        let mut state = self.lock();
        if state.stopped {
            return Err("Texture loader has stopped");
        }
        let ticket = state
            .last
            .checked_add(1)
            .ok_or("Texture tickets exhausted")?;
        state.last = ticket;
        if path.is_empty() {
            // The host treats an empty path as an already completed bitmap.
            state.ready.insert(
                ticket,
                Raster {
                    ticket,
                    ..Raster::default()
                },
            );
        } else {
            state.pending.insert(ticket, path.to_vec());
            self.wake.notify_one();
        }
        Ok(ticket)
    }

    pub fn cancel(&self, ticket: u64) {
        let mut state = self.lock();
        if state.decoding == Some(ticket) {
            state.decoding = None;
        }
        state.pending.remove(&ticket);
        state.ready.remove(&ticket);
    }

    /// The zero ticket wakes the decoder at shutdown without loading any
    /// further files. No lock is held during I/O or texture uploads.
    pub fn wait(&self) -> Load {
        let mut state = self
            .wake
            .wait_while(self.lock(), |state| {
                !state.stopped && state.pending.is_empty()
            })
            .unwrap_or_else(|e| e.into_inner());
        if !state.stopped
            && let Some((ticket, path)) = state.pending.pop_first()
        {
            state.decoding = Some(ticket);
            return Load { ticket, path };
        }
        Load::default()
    }

    pub fn finish(&self, raster: Raster) {
        let mut state = self.lock();
        if state.decoding == Some(raster.ticket) {
            state.decoding = None;
            state.ready.insert(raster.ticket, raster);
        }
    }

    /// One display update applies exactly the set completed at frame start.
    pub fn take_ready(&self) -> Vec<Raster> {
        let ready = std::mem::take(&mut self.lock().ready);
        ready.into_values().collect()
    }

    pub fn stop(&self) {
        let mut state = self.lock();
        state.stopped = true;
        state.decoding = None;
        state.pending.clear();
        state.ready.clear();
        self.wake.notify_all();
    }
}

/// Grow with zero fill, preserving earlier pixels when reusing an allocation.
pub fn resize_pixels(pixels: &mut Vec<u8>, size: usize) -> Result<(), &'static str> {
    pixels
        .try_reserve_exact(size.saturating_sub(pixels.len()))
        .map_err(|_| "Cannot allocate pixel buffer")?;
    pixels.resize(size, 0);
    Ok(())
}

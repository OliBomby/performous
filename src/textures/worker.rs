//! The decoder owns one native raster at a time. Delivery and OpenGL
//! callbacks remain on the desktop thread.
use super::{Jobs, ffi};
use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

pub struct Worker {
    jobs: Arc<Jobs>,
    thread: Option<JoinHandle<()>>,
}

pub fn worker() -> io::Result<Box<Worker>> {
    let jobs = Arc::new(Jobs::default());
    let queue = Arc::clone(&jobs);
    let thread = thread::Builder::new()
        .name("texture loader".into())
        .spawn(move || {
            loop {
                let request = queue.wait();
                if request.ticket == 0 {
                    break;
                }
                let mut frame = ffi::Raster::default();
                if ffi::decode_texture(&request.path, &mut frame).is_err() {
                    frame = ffi::Raster::default();
                }
                frame.ticket = request.ticket;
                queue.finish(frame);
            }
        })?;
    Ok(Box::new(Worker {
        jobs,
        thread: Some(thread),
    }))
}

impl Worker {
    pub fn jobs(&self) -> &Jobs {
        &self.jobs
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.jobs.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Worker {
    pub fn prefetch(&self, path: &[u8]) -> Result<Box<super::Prefetch>, &'static str> {
        self.jobs.prefetch(path)
    }
}

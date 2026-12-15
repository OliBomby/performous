//! The decoder owns one native raster at a time. Delivery and OpenGL
//! callbacks remain on the desktop thread.
use super::{Jobs, Prefetch, artwork, ffi::Upload};
use cxx::UniquePtr;
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard};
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
                let mut frame = artwork::load(&request.path);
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

type Targets = BTreeMap<u64, UniquePtr<Upload>>;

/// The decoder only sees Jobs. Join it before dropping the desktop targets.
pub struct Loader {
    worker: Box<Worker>,
    targets: Mutex<Targets>,
}

pub fn loader() -> io::Result<Box<Loader>> {
    Ok(Box::new(Loader {
        worker: worker()?,
        targets: Mutex::default(),
    }))
}

impl Loader {
    fn targets(&self) -> MutexGuard<'_, Targets> {
        self.targets.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn prefetch(&self, path: &[u8]) -> Result<Box<Prefetch>, &'static str> {
        self.worker.prefetch(path)
    }

    pub fn push(&self, path: &[u8], upload: UniquePtr<Upload>) -> Result<u64, &'static str> {
        if upload.is_null() {
            return Err("Missing texture upload");
        }
        let mut targets = self.targets();
        let ticket = self.worker.jobs.enqueue(path)?;
        targets.insert(ticket, upload);
        Ok(ticket)
    }

    pub fn remove(&self, ticket: u64) {
        let mut targets = self.targets();
        self.worker.jobs.cancel(ticket);
        targets.remove(&ticket);
    }

    pub fn apply(&self) -> UniquePtr<Upload> {
        // Keep removal excluded across dispatch. take_ready releases the
        // decoder lock before the first OpenGL call, so I/O can continue.
        let mut targets = self.targets();
        let mut failure = UniquePtr::<Upload>::null();
        for mut frame in self.worker.jobs.take_ready() {
            let Some(mut upload) = targets.remove(&frame.ticket) else {
                continue;
            };
            if !upload.pin_mut().invoke(&mut frame) && failure.is_null() {
                failure = upload;
            }
        }
        failure
    }
}

//! Open, use and close the capture device on the same thread. Initialization
//! is synchronous for the caller so the screen can handle device failures.
use super::{Camera, ffi};
use crate::logging::{
    self,
    ffi::{Level, System},
};
use std::{
    sync::{Arc, mpsc},
    thread::{self, JoinHandle},
};

/// Both the playlist and singing screen can continue without video input.
pub(crate) fn camera_available(result: Result<bool, impl std::fmt::Display>) -> bool {
    result.unwrap_or_else(|error| {
        logging::record(
            System::WEBCAM,
            Level::Error,
            format!("Exception={error}").as_bytes(),
        );
        false
    })
}

pub struct Capture {
    frames: Arc<Camera>,
    worker: Option<JoinHandle<()>>,
}

impl Capture {
    pub fn frames(&self) -> &Camera {
        &self.frames
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.frames.shutdown();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub fn open_camera(id: i32, enabled: bool) -> Result<Box<Capture>, String> {
    let frames = Arc::new(Camera::default());
    if !enabled {
        frames.shutdown();
        return Ok(Box::new(Capture {
            frames,
            worker: None,
        }));
    }
    let queue = Arc::clone(&frames);
    let (sender, ready) = mpsc::sync_channel(1);
    let worker = thread::Builder::new()
        .name("webcam".into())
        .spawn(move || {
            let mut source = match connect(id) {
                Ok(source) => source,
                Err(error) => {
                    let _ = sender.send(Err(error));
                    return;
                }
            };
            queue.pause(false);
            if sender.send(Ok(())).is_err() {
                return;
            }
            loop {
                if queue.running() {
                    let capture = source
                        .pin_mut()
                        .read_image()
                        .map_err(|e| e.to_string())
                        .and_then(|image| {
                            queue
                                .submit(image.width, image.height, image.stride, image.pixels)
                                .map_err(String::from)
                        });
                    if let Err(error) = capture {
                        warn(&format!("Error capturing frame. Exception={error}"));
                    }
                }
                if !queue.sleep() {
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    let capture = Box::new(Capture {
        frames,
        worker: Some(worker),
    });
    ready.recv().map_err(|e| e.to_string())??;
    Ok(capture)
}

fn warn(message: &str) {
    logging::record(System::WEBCAM, Level::Warning, message.as_bytes());
}

fn connect(id: i32) -> Result<cxx::UniquePtr<ffi::FrameSource>, String> {
    let open = |id| ffi::open_device(id).map_err(|e| e.to_string());
    let mut device = open(id)?;
    if device.is_null() && id != 0 {
        warn(&format!(
            "Failed opening webcam id={id}. Trying autoddection..."
        ));
        device = open(0)?;
    }
    if device.is_null() {
        return Err("Could not initialize webcam capturing!".into());
    }
    configure(&mut device).map_err(|e| e.to_string())?;
    Ok(device)
}

fn configure(device: &mut cxx::UniquePtr<ffi::FrameSource>) -> Result<(), cxx::Exception> {
    if device.width()? < 640. || device.height()? < 480. {
        device.pin_mut().set_size(640, 480)?;
    }
    let size = format!("Frame dimensions={}x{}", device.width()?, device.height()?);
    logging::record(System::WEBCAM, Level::Info, size.as_bytes());
    if !device.pin_mut().start_recording()? {
        warn("Could not initialize saving of webcam video.");
    }
    Ok(())
}

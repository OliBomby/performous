use std::sync::mpsc::{self, Receiver};

use crate::desktop::render::{FilterMode, Texture2D};
use performous::webcam::{Webcam, WebcamError};

#[derive(Default)]
pub struct CameraBackground {
    index: Option<usize>,
    camera: Option<Webcam>,
    opening: Option<Receiver<Result<Webcam, WebcamError>>>,
    picture: Option<Texture2D>,
}

impl CameraBackground {
    pub fn update(&mut self, camera: Option<usize>, paused: bool) {
        if camera != self.index {
            self.camera = None;
            self.picture = None;
            self.opening = None;
            self.index = camera;
            if let Some(camera) = camera {
                let (ready, opening) = mpsc::channel();
                std::thread::spawn(move || {
                    let result = Webcam::open(camera).or_else(|error| {
                        if camera == 0 {
                            Err(error)
                        } else {
                            Webcam::open(0)
                        }
                    });
                    let _ = ready.send(result);
                });
                self.opening = Some(opening);
            }
        }
        if let Some(opening) = &self.opening {
            match opening.try_recv() {
                Ok(Ok(camera)) => {
                    self.camera = Some(camera);
                    self.opening = None;
                }
                Ok(Err(error)) => {
                    eprintln!("{error}");
                    self.opening = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.opening = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let Some(camera) = &mut self.camera else {
            return;
        };
        camera.pause(paused);
        if paused || !camera.is_open() {
            self.picture = None;
            return;
        }
        if let Some(frame) = camera.try_frame()
            && let (Ok(width), Ok(height)) =
                (u16::try_from(frame.width), u16::try_from(frame.height))
        {
            if let Some(picture) = &self.picture
                && picture.width() == frame.width as f32
                && picture.height() == frame.height as f32
            {
                picture.update_from_bytes(frame.width, frame.height, &frame.rgba);
            } else {
                let picture = Texture2D::from_rgba8(width, height, &frame.rgba);
                picture.set_filter(FilterMode::Linear);
                self.picture = Some(picture);
            }
        }
    }

    pub fn picture(&self) -> Option<&Texture2D> {
        self.picture.as_ref()
    }
}

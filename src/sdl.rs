//! SDL is owned by the display thread. The window drops its GL resources,
//! context and native handle before releasing these subsystem references.
use crate::logging::{
    ffi::{Level, System as Log},
    record,
};
use sdl2::{JoystickSubsystem, VideoSubsystem, joystick::Joystick};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "desktop_sdl")]
mod ffi {
    extern "Rust" {
        type System;
        fn initialize() -> Result<Box<System>>;
        fn enable_joysticks(self: &System);
    }
}

pub struct System {
    joysticks: JoystickSubsystem,
    _video: VideoSubsystem,
}

pub fn initialize() -> Result<Box<System>, String> {
    let open = || -> Result<_, String> {
        let sdl = sdl2::init()?;
        let video = sdl.video()?;
        let joysticks = sdl.joystick()?;
        Ok(Box::new(System {
            joysticks,
            _video: video,
        }))
    };
    open().map_err(|error| format!("SDL_Init failed: {error}"))
}

impl System {
    pub fn enable_joysticks(&self) {
        self.joysticks.set_event_state(true);
    }
}

pub(crate) fn open_joysticks() -> Result<Vec<Joystick>, String> {
    // The Rust SDL binding shares the window's initialized subsystem and
    // releases each joystick with the controller state that opened it.
    let subsystem = sdl2::init()?.joystick()?;
    let mut handles = Vec::new();
    let mut id = 0;
    while id < subsystem.num_joysticks().unwrap_or(0) {
        match subsystem.open(id) {
            Ok(joystick) => {
                let name = joystick.name();
                let label = if name.is_empty() {
                    "Unknown joystick"
                } else {
                    &name
                };
                record(
                    Log::CONTROLLERS,
                    Level::Info,
                    format!(
                        "Joystick {id} opened: {label} ({} buttons, {} axes, {} hats, {} balls.)",
                        joystick.num_buttons(),
                        joystick.num_axes(),
                        joystick.num_hats(),
                        joystick.num_balls()
                    )
                    .as_bytes(),
                );
                handles.push(joystick);
            }
            Err(error) => {
                let reason = match error {
                    sdl2::IntegerOrSdlError::SdlError(message) => message,
                    other => other.to_string(),
                };
                record(
                    Log::CONTROLLERS,
                    Level::Warning,
                    format!("Joystick {id} could not be opened: {reason}").as_bytes(),
                );
            }
        }
        id += 1;
    }
    Ok(handles)
}

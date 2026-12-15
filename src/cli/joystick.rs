//! Keep the device tester on the SDL main thread. Drain the queue before
//! swapping, and remember the last raw axis sample across frame boundaries.
use super::{button, ffi::*, hat, keycode};
use crate::input::ffi::JoyKind;
use std::{pin::Pin, time::Duration};

impl JoystickTest {
    pub fn joystick(&mut self, input: JoyEvent) -> String {
        let JoyEvent {
            kind,
            instance,
            index,
            value,
        } = input;
        match kind {
            JoyKind::Press => button(instance, index, value as u8),
            JoyKind::Axis => self.motion(instance, index, value),
            JoyKind::Hat => hat(instance, index, value as u8),
            _ => String::new(),
        }
    }
}

pub(super) fn run(mut app: Pin<&mut Application>) -> Result<(), Box<dyn std::error::Error>> {
    app.settings()
        .setting("graphic/fullscreen")
        .edit()
        .set_flag(false)?;
    app.settings()
        .setting("graphic/window_width")
        .edit()
        .set_integer(640)?;
    app.settings()
        .setting("graphic/window_height")
        .edit()
        .set_integer(360)?;
    let mut window = app.as_mut().joystick_test()?;
    let Some(mut window) = window.as_mut() else {
        return Ok(());
    };
    // SDL must be initialized before opening devices. Drop the ports
    // before tearing down the window on Escape, close or a polling error.
    let mut controls = window.as_mut().open_controllers()?;
    controls.router().enable_devices(true);
    let mut tester = JoystickTest::default();
    loop {
        let event = window.as_mut().poll()?;
        let mut line = match event.kind {
            TestKind::Close => break,
            TestKind::Key if event.code == 41 => break, // SDL_SCANCODE_ESCAPE
            TestKind::Key => keycode(event.code, &event.label, event.mods),
            TestKind::Joystick => tester.joystick(event.joystick),
            TestKind::Idle => {
                window.as_mut().blank()?;
                window.as_mut().swap()?;
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            _ => continue,
        };
        if !line.is_empty() {
            line.push('\n');
            app.as_mut().print(false, line.as_bytes());
        }
    }
    Ok(())
}

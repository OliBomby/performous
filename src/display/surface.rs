//! Window creation and resize sequencing on the SDL thread.
use super::{context, drawable, ffi::*, window_placement};
use crate::logging::{
    ffi::{Level, System},
    record,
};

fn log(level: Level, message: String) {
    record(System::OPENGL, level, message.as_bytes());
}

fn with_attributes<T>(
    setup: &Context,
    mut set: impl FnMut(GlAttribute) -> bool,
    create: impl FnOnce() -> T,
    mut get: impl FnMut(u32, &mut i32) -> bool,
) -> T {
    for attr in setup.attributes {
        if !set(attr) {
            log(
                Level::Warning,
                format!("Error setting GLattr {}", attr.label),
            );
        }
    }
    let result = create();
    // Check attributes after creating the context, including failure paths.
    for attr in setup.attributes.iter().rev() {
        let mut actual = 0;
        if !get(attr.id, &mut actual) || actual != attr.value {
            log(
                Level::Warning,
                format!(
                    "Error setting GLattr {}. Value requested={}, Value received={actual}",
                    attr.label, attr.value
                ),
            );
        }
    }
    result
}

fn dimensions((w, h): (i32, i32), (nw, nh): (i32, i32), canvas: Extent) -> String {
    let extra = if w != nw {
        format!(" (HiDPI {nw}x{nh})")
    } else {
        String::new()
    };
    format!(
        "Window size={w}x{h}{extra}, rendering in={}x{}.",
        canvas.width, canvas.height
    )
}

fn create(surface: &Surface, setup: &Context) -> Result<(), String> {
    let requested = surface.window_settings().map_err(|e| e.to_string())?;
    let count = surface.display_count();
    let error = || surface.last_error().unwrap_or_else(|e| e.to_string());
    if count <= 0 {
        return Err(format!(
            "video/error: SDL_GetNumVideoDisplays failed: {}",
            error()
        ));
    }
    let mut monitors = Vec::new();
    for index in 0..count {
        let mut rect = Rect::default();
        if !surface.display_bounds(index, &mut rect) {
            return Err(format!(
                "video/error: SDL_GetDisplayBounds failed: {}",
                error()
            ));
        }
        monitors.push(rect);
    }
    let placement = window_placement(&monitors, requested)?;
    let win = placement.window;
    if placement.moved {
        log(
            Level::Info,
            format!(
                "Previous window position outside of current display set-up; resetting origin to: {},{}",
                placement.origin_x, placement.origin_y
            ),
        );
    }
    if placement.resized {
        log(
            Level::Info,
            format!(
                "Previous window size larger than current display set-up; resetting to: {}x{}",
                win.width, win.height
            ),
        );
    }
    log(
        Level::Notice,
        format!(
            "Creating window, dimensions={}x{} on screen coordinates={},{}",
            win.width, win.height, win.x, win.y
        ),
    );
    if !surface.create_window(&win, setup.flags) {
        return Err(format!("SDL_CreateWindow failed: {}", error()));
    }
    if !surface.create_gl().map_err(|e| e.to_string())? {
        return Err(format!(
            "SDL_GL_CreateContext failed with error: {}",
            error()
        ));
    }
    if surface.gl_version() < setup.version {
        return Err("Performous needs at least OpenGL 3.3+ Core profile to run.".into());
    }
    surface.init_buffers().map_err(|e| e.to_string())
}

impl WindowState {
    pub fn open(&mut self, surface: &Surface, high_dpi: bool) -> Result<(), String> {
        let setup = context(high_dpi);
        surface.dpi_hint(false);
        with_attributes(
            &setup,
            |attr| surface.set_attribute(attr.id, attr.value),
            || {
                if !high_dpi {
                    surface.dpi_hint(true);
                }
                create(surface, &setup)
            },
            |id, value| surface.get_attribute(id, value),
        )?;
        surface.set_minimum(setup.min_width, setup.min_height);
        surface.get_position(&mut self.x, &mut self.y);

        // These are driver strings. Preserve their bytes in the log.
        let mut info = Vec::new();
        for (field, label) in [
            (0x1f00, "GL_VENDOR"),
            (0x1f02, "GL_VERSION"),
            (0x1f01, "GL_RENDERER"),
        ] {
            info.extend_from_slice(format!("\n             └---{label}: ").as_bytes());
            info.extend(surface.gl_info(field).map_err(|e| e.to_string())?);
            info.push(b'.');
        }
        record(System::OPENGL, Level::Info, &info);
        Ok(())
    }

    pub fn apply_mode(
        &mut self,
        surface: &Surface,
        fullscreen: bool,
    ) -> Result<(), cxx::Exception> {
        let plan = self.resize(fullscreen);
        if plan.toggle {
            let mode = if fullscreen {
                "FULL SCREEN"
            } else {
                "WINDOWED"
            };
            log(Level::Info, format!("Toggle into {mode} MODE"));
            let code = surface.switch_mode(fullscreen);
            if code < 0 {
                log(
                    Level::Error,
                    format!("SDL_SetWindowFullscreen error code={code}"),
                );
            }
        }
        if plan.restore {
            let mut win = surface.window_settings()?;
            win.x = self.x;
            win.y = self.y;
            log(
                Level::Debug,
                format!(
                    "Restoring window size={}x{} at position={},{}",
                    win.width, win.height, win.x, win.y
                ),
            );
            surface.restore(&win);
        }
        if !plan.update {
            return Ok(());
        }
        let (mut width, mut height) = (0, 0);
        surface.get_size(&mut width, &mut height);
        surface.show_cursor(!fullscreen);
        surface.allow_screensaver(!fullscreen);
        if !fullscreen {
            surface.save_size(width, height)?;
            surface.get_position(&mut self.x, &mut self.y);
        }
        let (mut nw, mut nh) = (0, 0);
        surface.native_size(&mut nw, &mut nh);
        let canvas = drawable(nw, nh);
        log(Level::Info, dimensions((width, height), (nw, nh), canvas));
        surface.set_canvas(canvas)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn checks_context_attributes_in_reverse_even_after_creation_fails() {
        let calls = RefCell::new(Vec::new());
        let setup = crate::display::context(true);
        let result = with_attributes(
            &setup,
            |attr| {
                calls.borrow_mut().push(attr.id);
                attr.id != 17
            },
            || {
                calls.borrow_mut().push(99);
                Err::<(), _>("SDL error")
            },
            |id, actual| {
                calls.borrow_mut().push(id);
                *actual = 0;
                id != 3
            },
        );
        assert_eq!(result, Err("SDL error"));
        let ids = setup.attributes.map(|attr| attr.id);
        assert_eq!(
            *calls.borrow(),
            ids.into_iter()
                .chain([99])
                .chain(ids.into_iter().rev())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn reports_hidpi_only_when_width_changes_and_keeps_cropped_size() {
        let size = crate::display::drawable(3000, 1200);
        assert_eq!(
            dimensions((1500, 600), (3000, 1200), size),
            "Window size=1500x600 (HiDPI 3000x1200), rendering in=2143x1200."
        );
        assert_eq!(
            dimensions((3000, 600), (3000, 1200), size),
            "Window size=3000x600, rendering in=2143x1200."
        );
    }
}

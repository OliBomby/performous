//! Draw the scene exactly once. Anaglyph modes render the two views into
//! a shared buffer before combining them on the drawable surface.
use super::{composite_eye, ffi::RenderTarget, stereo};
use std::{cell::Cell, pin::Pin};

pub fn render(
    mut target: Pin<&mut RenderTarget>,
    requested: bool,
    supported: bool,
    mode: u32,
    fullscreen: bool,
) -> Result<(), cxx::Exception> {
    thread_local! {
        static WARNED: Cell<bool> = const { Cell::new(false) };
    }
    // A loading callback can draw another frame. Publish the warning
    // state before entering any native callbacks.
    let mut warned = WARNED.get();
    let pass = stereo(requested, supported, mode, fullscreen, &mut warned);
    WARNED.set(warned);
    if pass.warn {
        crate::logging::record(
            crate::logging::ffi::System::OPENGL,
            crate::logging::ffi::Level::Warning,
            b"Your GPU does not support Stereo3D mode (OpenGL extension ARB_viewport_array is required)",
        );
        target
            .as_mut()
            .notice("Your GPU does not support Stereo3D mode")?;
    }
    target.as_mut().setup(pass.enabled)?;
    if !pass.composite {
        return target.direct(pass.enabled);
    }
    target.as_mut().render_buffer()?;
    let size = target.as_mut().composite()?;
    for right in [false, true] {
        let eye = composite_eye(mode, right, size);
        target.as_mut().draw_eye(&eye)?;
    }
    Ok(())
}

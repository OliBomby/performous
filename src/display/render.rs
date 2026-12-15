//! Draw the scene exactly once. Anaglyph modes render the two views into
//! a shared buffer before combining them on the drawable surface.
use super::{
    composite_eye,
    ffi::{Item, Layer, Matrix, Registry, RenderTarget, Surface},
    stereo,
};
use std::{cell::Cell, pin::Pin};

struct Scope<'a> {
    target: Pin<&'a mut RenderTarget>,
    layer: Layer,
    composite: bool,
}

impl<'a> Scope<'a> {
    fn push(mut target: Pin<&'a mut RenderTarget>, layer: Layer, matrix: &Matrix) -> Self {
        if target.as_mut().layers().push(layer, matrix) {
            target.as_mut().sync_layers(layer == Layer::Color);
        }
        Self {
            target,
            layer,
            composite: false,
        }
    }
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        // Release the framebuffer texture after the last eye's color has
        // been restored and before restoring the outer projection.
        if self.composite {
            self.target.as_mut().release_texture();
        }
        if self.target.as_mut().layers().pop(self.layer) {
            self.target.as_mut().sync_layers(self.layer == Layer::Color);
        }
    }
}

pub fn render(
    target: Pin<&mut RenderTarget>,
    requested: bool,
    supported: bool,
    mode: u32,
    fullscreen: bool,
) -> Result<(), cxx::Exception> {
    thread_local! {
        static WARNED: Cell<bool> = const { Cell::new(false) };
    }
    let projection = super::projection(target.screen_height(), 0., 0., 1.);
    let mut frame = Scope::push(target, Layer::Frustum, &projection);
    let mut target = frame.target.as_mut();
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
    frame.composite = true;
    let size = target.as_mut().composite()?;
    for right in [false, true] {
        let eye = composite_eye(mode, right, size);
        let mut color = Scope::push(target.as_mut(), Layer::Color, &eye.matrix);
        color.target.as_mut().draw_eye(&eye)?;
    }
    Ok(())
}

fn check_stereo(flag: &mut Item, supported: impl FnOnce() -> bool) -> Result<bool, String> {
    if !flag.flag()? {
        return Ok(false);
    }
    if supported() {
        return Ok(true);
    }
    crate::logging::record(
        crate::logging::ffi::System::OPENGL,
        crate::logging::ffi::Level::Warning,
        b"Stereo3D was enabled but the 'GL_ARB_viewport_array' extension is unsupported; will now disable Stereo3D.",
    );
    flag.set_flag(false)?;
    Ok(false)
}

pub fn shader_stereo(flag: &mut Item, surface: &Surface) -> Result<bool, String> {
    check_stereo(flag, || surface.viewport_array())
}

pub fn configured_separation(settings: &Registry) -> Result<f32, String> {
    let enabled = settings.read("graphic/stereo3d", Item::flag)?;
    let value = settings.read("graphic/stereo3dseparation", Item::decimal)?;
    Ok(super::separation(enabled, value))
}

pub fn configured_background(settings: &Registry) -> Result<Matrix, String> {
    Ok(super::background(configured_separation(settings)?))
}

pub fn render_window(
    target: Pin<&mut RenderTarget>,
    surface: &Surface,
    fullscreen: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let requested = surface.settings().read("graphic/stereo3d", Item::flag)?;
    let mode = surface
        .settings()
        .read("graphic/stereo3dtype", Item::count)?;
    render(
        target,
        requested,
        requested && surface.viewport_array(),
        u32::from(mode),
        fullscreen,
    )?;
    Ok(())
}

#[test]
fn disabling_unsupported_stereo_updates_the_saved_flag_once() {
    let mut option = crate::settings::blank_item("bool");
    option.set_flag(true).unwrap();
    assert!(check_stereo(&mut option, || true).unwrap());
    assert!(option.flag().unwrap());
    assert!(!check_stereo(&mut option, || false).unwrap());
    assert!(!option.flag().unwrap());
    assert!(!check_stereo(&mut option, || panic!("disabled stereo queried the driver")).unwrap());
}

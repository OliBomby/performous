//! Draw the scene exactly once. Anaglyph modes render the two views into
//! a shared buffer before combining them on the drawable surface.
use super::{
    composite_eye,
    ffi::{
        Attachment, Extent, Item, Layer, Matrix, Registry, RenderTarget, SceneLayer, StereoBuffer,
        Surface,
    },
    stereo,
};
use std::{cell::Cell, pin::Pin};

impl StereoBuffer {
    /// Allocate both images before binding the target. An allocation
    /// failure leaves the drawable selected and needs no unbind.
    pub(super) fn allocate(&mut self) -> Result<(), cxx::Exception> {
        let mut frame = self.resource.pin_mut();
        for part in [Attachment::Color, Attachment::Depth] {
            frame
                .as_mut()
                .allocate(part, self.size, self.texture_program)?;
        }
        frame.bind();
        frame.attach(Attachment::Color);
        frame.attach(Attachment::Depth);
        frame.unbind();
        Ok(())
    }
}

impl Extent {
    pub fn stereo_buffer(&self) -> Self {
        Self {
            width: self.width,
            height: 2. * self.height,
        }
    }
}

enum Binding {
    None,
    Framebuffer,
    Texture,
}

struct Scope<'a> {
    target: Pin<&'a mut RenderTarget>,
    layer: Layer,
    binding: Binding,
}

impl<'a> Scope<'a> {
    fn push(mut target: Pin<&'a mut RenderTarget>, layer: Layer, matrix: &Matrix) -> Self {
        if target.as_mut().layers().push(layer, matrix) {
            target.as_mut().sync_layers(layer == Layer::Color);
        }
        Self {
            target,
            layer,
            binding: Binding::None,
        }
    }
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        // Release the framebuffer texture after the last eye's color has
        // been restored and before restoring the outer projection.
        match self.binding {
            Binding::Framebuffer => self.target.as_mut().unbind_buffer(),
            Binding::Texture => self.target.as_mut().release_texture(),
            Binding::None => (),
        }
        if self.target.as_mut().layers().pop(self.layer) {
            self.target.as_mut().sync_layers(self.layer == Layer::Color);
        }
    }
}

// A screen callback can start a nested loading frame. Only the outer
// frame draws the active screen, while both draw their own overlays.
fn draw_scene(mut target: Pin<&mut RenderTarget>, layer: SceneLayer) -> Result<(), cxx::Exception> {
    if layer == SceneLayer::Screen {
        target.as_mut().draw_screen()?;
    }
    target.draw_banners(layer)
}

pub fn render_window(
    mut target: Pin<&mut RenderTarget>,
    layer: SceneLayer,
) -> Result<(), Box<dyn std::error::Error>> {
    let fullscreen = target.as_mut().begin_draw()?;
    render_scene(target.as_mut(), layer, fullscreen)?;
    // A loading pass runs outside the frame loop. Present only after both
    // eyes have finished and the projection and texture scopes are gone.
    if layer == SceneLayer::Loading {
        target.present()?;
    }
    Ok(())
}

fn render_scene(
    target: Pin<&mut RenderTarget>,
    layer: SceneLayer,
    fullscreen: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let (requested, mode) = target.settings().read_group(
        ["graphic/stereo3d", "graphic/stereo3dtype"],
        |[enabled, kind]| Ok((enabled.flag()?, u32::from(kind.count()?))),
    )?;
    let supported = requested && target.viewport_array();
    thread_local! {
        static WARNED: Cell<bool> = const { Cell::new(false) };
    }
    let projection = super::projection(canvas().virtual_height(), 0., 0., 1.);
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
    let separation = if pass.enabled {
        let percent = target
            .settings()
            .read("graphic/stereo3dseparation", Item::decimal)?;
        super::separation(true, percent)
    } else {
        0.
    };
    target
        .as_mut()
        .setup(&super::stereo_params(separation), pass.composite)?;
    if !pass.composite {
        target.as_mut().direct(pass.enabled)?;
        return Ok(draw_scene(target, layer)?);
    }
    // Publish only a fully allocated pair of color and depth textures.
    // The slot belongs to the window and survives nested loading frames.
    if target.as_mut().buffer().resource.is_null() {
        let mut buffer = target.as_mut().make_buffer(canvas().stereo_buffer())?;
        if buffer.resource.is_null() {
            return Err("Missing stereo framebuffer".into());
        }
        buffer.allocate()?;
        *target.as_mut().buffer() = buffer;
    }
    let buffer = target.as_mut().buffer();
    buffer.resource.bind();
    let mut eye = buffer.size;
    frame.binding = Binding::Framebuffer;
    eye.height *= 0.5;
    target.as_mut().render_buffer(eye)?;
    draw_scene(target.as_mut(), layer)?;
    target.as_mut().unbind_buffer();
    frame.binding = Binding::Texture;
    // A nested loading draw may have resized the canvas. Read its current
    // extent from the framebuffer again before positioning the two eyes.
    target.as_mut().composite(&super::stereo_params(0.))?;
    let size = target.as_mut().buffer().size;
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

fn configured_separation(settings: &Registry) -> Result<f32, String> {
    let enabled = settings.read("graphic/stereo3d", Item::flag)?;
    let value = settings.read("graphic/stereo3dseparation", Item::decimal)?;
    Ok(super::separation(enabled, value))
}

pub fn configured_background(settings: &Registry) -> Result<Matrix, String> {
    Ok(super::background(configured_separation(settings)?))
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

// The active GL context and its nested loading frames share one canvas on
// the render thread. Copy the extent so a draw never holds a borrow across
// a screen callback, resize or shader reset.
thread_local! {
    static CANVAS: Cell<Extent> = const { Cell::new(Extent { width: 0., height: 0. }) };
}

pub(crate) fn canvas() -> Extent {
    CANVAS.get()
}

#[cfg(any(feature = "desktop-sdl", test))]
pub(super) fn set_canvas(extent: Extent) {
    CANVAS.set(extent);
}

#[cfg(any(feature = "desktop-sdl", test))]
pub(crate) fn select_viewports(width: i32, height: i32, split: bool) -> super::Viewports {
    let views = super::viewports(width, height, canvas(), split);
    set_canvas(views.canvas);
    views
}

impl Extent {
    pub(crate) fn virtual_height(self) -> f32 {
        self.height / self.width
    }
}

#[cfg(test)]
mod canvas_tests {
    use super::*;
    #[test]
    fn frame_packing_changes_the_active_canvas_until_resize() {
        set_canvas(super::super::drawable(1280, 1470));
        let packed = select_viewports(1280, 1470, true);
        assert_eq!(canvas(), packed.eye);
        assert_eq!(canvas().virtual_height(), 720. / 1280.);
        assert_eq!(select_viewports(1280, 1470, false).eye, packed.eye);
        set_canvas(super::super::drawable(800, 600));
        let split = select_viewports(800, 600, true);
        assert_eq!(split.eye.height, 300.);
        assert_eq!(canvas().virtual_height(), 0.75);
        assert_eq!(canvas().stereo_buffer().height, 1200.);
    }
}

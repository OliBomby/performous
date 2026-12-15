//! Keep nested color and model transforms balanced across drawing errors.
use super::ffi::{Painter, Window};
use crate::display::ffi::{Layer, Matrix};
use std::pin::Pin;

struct Scope<'a> {
    painter: &'a Painter,
    window: Pin<&'a mut Window>,
    layer: Layer,
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        if self.painter.layers(self.window.as_mut()).pop(self.layer) {
            self.painter
                .sync_layers(self.window.as_mut(), self.layer == Layer::Color);
        }
    }
}

impl Painter {
    pub(crate) fn transformed<R>(
        &self,
        mut window: Pin<&mut Window>,
        layer: Layer,
        matrix: &Matrix,
        draw: impl FnOnce(Pin<&mut Window>) -> R,
    ) -> R {
        if self.layers(window.as_mut()).push(layer, matrix) {
            self.sync_layers(window.as_mut(), layer == Layer::Color);
        }
        let mut scope = Scope {
            painter: self,
            window,
            layer,
        };
        draw(scope.window.as_mut())
    }
}

impl Painter {
    pub(crate) fn alpha<R>(
        &self,
        window: Pin<&mut Window>,
        alpha: f32,
        draw: impl FnOnce(Pin<&mut Window>) -> R,
    ) -> R {
        self.transformed(
            window,
            Layer::Color,
            &crate::display::diagonal(alpha, alpha, alpha, alpha),
            draw,
        )
    }

    pub(crate) fn tinted<R>(
        &self,
        window: Pin<&mut Window>,
        color: crate::vocals::ffi::StarColor,
        draw: impl FnOnce(Pin<&mut Window>) -> R,
    ) -> R {
        let a = color.a;
        let tint = crate::display::diagonal(a * color.r, a * color.g, a * color.b, a);
        self.transformed(window, Layer::Color, &tint, draw)
    }
}

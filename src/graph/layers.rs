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

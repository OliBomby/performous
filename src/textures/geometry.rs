//! Layout in virtual screen units and the four vertices uploaded for each
//! textured triangle strip. Preserve the order of the original f32 operations.
use super::ffi::{Anchor, Layout, Quad, Sizing, Uv, Vertex};

impl Layout {
    pub fn resize(&mut self, sizing: Sizing, width: f32, height: f32) {
        let by_height = match sizing {
            Sizing::Height => true,
            Sizing::Inside => width / height > self.aspect,
            Sizing::Outside => {
                (width / height).partial_cmp(&self.aspect) != Some(std::cmp::Ordering::Greater)
            }
            Sizing::Stretch => {
                self.aspect = width / height;
                self.width = width;
                self.height = height;
                return;
            }
            _ => false,
        };
        if by_height {
            self.width = height * self.aspect;
            self.height = height;
        } else {
            self.width = width;
            self.height = width / self.aspect;
        }
    }

    pub fn left(&self) -> f32 {
        match self.horizontal {
            Anchor::Start => self.x,
            Anchor::End => self.x - self.width,
            _ => self.x - 0.5 * self.width,
        }
    }

    pub fn top(&self, virtual_height: f32) -> f32 {
        let screen = match self.screen {
            Anchor::Start => -0.5 * virtual_height,
            Anchor::End => 0.5 * virtual_height,
            _ => 0.,
        };
        let y = screen + self.y;
        match self.vertical {
            Anchor::Start => y,
            Anchor::End => y - self.height,
            _ => y - 0.5 * self.height,
        }
    }

    pub fn quad(&self, virtual_height: f32, uv: Uv, cropped: bool, matrix: &[f32]) -> Quad {
        let mut x = self.left();
        let mut y = self.top(virtual_height);
        let mut width = self.width;
        let mut height = self.height;
        if cropped {
            x += uv.left * width;
            y += uv.top * height;
            width *= uv.right - uv.left;
            height *= uv.bottom - uv.top;
        }
        let vertex = |x: f32, y: f32, u: f32, v: f32| {
            let position = if let [a, b, c, d, e, f, g, h, i] = matrix {
                [a * x + d * y + g, b * x + e * y + h, c * x + f * y + i]
            } else {
                [x, y, 0.]
            };
            Vertex {
                position,
                uv: [u, v],
                normal: [0.; 3],
                color: [1.; 4],
            }
        };
        let right = x + width;
        let bottom = y + height;
        Quad {
            vertices: [
                vertex(x, y, uv.left, uv.top),
                vertex(right, y, uv.right, uv.top),
                vertex(x, bottom, uv.left, uv.bottom),
                vertex(right, bottom, uv.right, uv.bottom),
            ],
            repeating: [uv.left, uv.top, uv.right, uv.bottom]
                .iter()
                .any(|&v| v < 0. || v > 1.),
        }
    }
}

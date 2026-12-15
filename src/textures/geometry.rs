//! Layout in virtual screen units and the four vertices uploaded for each
//! textured triangle strip. Preserve the order of the original f32 operations.
use super::ffi::{Anchor, Direction, Fill, Gauge, Layout, Quad, Sizing, Uv, Vertex};

/// Expand independent four-vertex strips into one triangle list. The second
/// triangle reverses the shared edge and keeps the final provoking vertex.
pub(crate) fn append_quad(out: &mut Vec<Vertex>, [a, b, c, d]: [Vertex; 4]) {
    out.extend_from_slice(&[a, b, c, c, b, d]);
}

impl Vertex {
    pub(crate) fn flat(x: f32, y: f32, u: f32, v: f32) -> Self {
        Self {
            position: [x, y, 0.],
            uv: [u, v],
            normal: [0.; 3],
            color: [1.; 4],
        }
    }
}

/// Solid fills sample a single texel. The loading bar passes its lower
/// edge first, which also preserves the winding of the original strip.
pub fn solid(left: f32, top: f32, right: f32, bottom: f32) -> Quad {
    Quad {
        vertices: [
            Vertex::flat(left, top, 0., 0.),
            Vertex::flat(right, top, 0., 0.),
            Vertex::flat(left, bottom, 0., 0.),
            Vertex::flat(right, bottom, 0., 0.),
        ],
        repeating: false,
    }
}

/// The eight song icons share a horizontal atlas and use column-first strips.
pub fn song_icon(sprite: u8, left: f32, top: f32, right: f32, bottom: f32) -> Quad {
    let u = (f32::from(sprite) - 1.) / 8.;
    let end = f32::from(sprite) / 8.;
    Quad {
        vertices: [
            Vertex::flat(left, top, u, 0.),
            Vertex::flat(left, bottom, u, 1.),
            Vertex::flat(right, top, end, 0.),
            Vertex::flat(right, bottom, end, 1.),
        ],
        repeating: false,
    }
}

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

impl Gauge {
    pub fn fill(&self, value: f32, width: f32, height: f32) -> Result<Fill, &'static str> {
        let value = value.clamp(0.0, 1.0);
        let scale = 1.0 - self.begin - self.end;
        let offset = (1.0 - value) * scale;
        let mut fill = Fill {
            x: 0.,
            y: 0.,
            uv: Uv {
                left: 0.,
                top: 0.,
                right: 1.,
                bottom: 1.,
            },
        };
        match self.direction {
            Direction::Horizontal if self.sliding => {
                fill.x = -offset * width;
                fill.uv.left = self.begin + offset;
            }
            Direction::Horizontal => {
                fill.uv.left = self.begin;
                fill.uv.right = self.begin + value * scale;
            }
            Direction::Vertical if self.sliding => {
                fill.y = offset * height;
                fill.uv.bottom = 1.0 - self.begin - offset;
            }
            Direction::Vertical => {
                fill.uv.bottom = 1.0 - self.begin;
                fill.uv.top = fill.uv.bottom - value * scale;
            }
            Direction::Circular => return Err("ProgressBar::draw(): CIRCULAR not implemented yet"),
            _ => return Err("ProgressBar::draw(): unknown m_mode value"),
        }
        Ok(fill)
    }
}

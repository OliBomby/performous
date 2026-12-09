//! Software rasterizer for textured instrument-neck meshes.

use glam::{Vec2, Vec3, Vec4};

use super::{Framebuffer, Texture2D, TextureData, blend_pixel, frame};

/// A pre-projected mesh vertex. Positions are framebuffer pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: Vec3,
    pub uv: Vec2,
    /// RGBA modulation color.
    pub color: [u8; 4],
    /// Retained for parity with GPU meshes; current 2D meshes do not light normals.
    pub normal: Vec4,
}

/// Indexed triangle mesh drawn into the active desktop framebuffer.
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    pub texture: Option<Texture2D>,
}

/// Rasterize all indexed triangles at pixel centers, with bilinear texture sampling.
pub fn draw_mesh(mesh: &Mesh) {
    if let Some(texture) = &mesh.texture {
        texture.with_pixels(|texture_data| {
            frame(|target| rasterize_mesh(target, mesh, Some(texture_data)));
        });
    } else {
        frame(|target| rasterize_mesh(target, mesh, None));
    }
}

fn rasterize_mesh(target: &mut Framebuffer, mesh: &Mesh, texture: Option<&TextureData>) {
    for triangle in mesh.indices.chunks_exact(3) {
        let [a, b, c] = triangle else { continue };
        let Some(a) = mesh.vertices.get(usize::from(*a)).copied() else {
            continue;
        };
        let Some(b) = mesh.vertices.get(usize::from(*b)).copied() else {
            continue;
        };
        let Some(c) = mesh.vertices.get(usize::from(*c)).copied() else {
            continue;
        };
        rasterize_triangle(target, [a, b, c], texture);
    }
}

fn rasterize_triangle(
    target: &mut Framebuffer,
    [a, b, c]: [Vertex; 3],
    texture: Option<&TextureData>,
) {
    let points = [
        a.position.truncate(),
        b.position.truncate(),
        c.position.truncate(),
    ];
    if !points.iter().all(|point| point.is_finite()) {
        return;
    }
    let area = edge(points[0], points[1], points[2]);
    if !area.is_finite() || area.abs() < f32::EPSILON {
        return;
    }

    let min_x = points
        .iter()
        .map(|point| point.x)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as usize;
    let min_y = points
        .iter()
        .map(|point| point.y)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as usize;
    let max_x = points
        .iter()
        .map(|point| point.x)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min(target.width as f32) as usize;
    let max_y = points
        .iter()
        .map(|point| point.y)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min(target.height as f32) as usize;
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let inverse_area = area.recip();
    for y in min_y..max_y {
        for x in min_x..max_x {
            let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let weights = [
                edge(points[1], points[2], point) * inverse_area,
                edge(points[2], points[0], point) * inverse_area,
                edge(points[0], points[1], point) * inverse_area,
            ];
            // Dividing by signed area makes the test independent of winding.
            if weights.iter().any(|weight| *weight < -1e-6) {
                continue;
            }
            let uv = a.uv * weights[0] + b.uv * weights[1] + c.uv * weights[2];
            let color = interpolate_color([a.color, b.color, c.color], weights);
            let source = if let Some(texture) = texture {
                let texel =
                    texture.sample(uv.x * texture.width as f32, uv.y * texture.height as f32);
                modulate(texel, color)
            } else {
                color
            };
            let index = y * target.width + x;
            if let Some(pixel) = target.pixels.get_mut(index) {
                blend_pixel(pixel, source);
            }
        }
    }
}

fn edge(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    (p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)
}

fn interpolate_color(colors: [[u8; 4]; 3], weights: [f32; 3]) -> [u8; 4] {
    let mut result = [0; 4];
    for channel in 0..4 {
        let value = f32::from(colors[0][channel]) * weights[0]
            + f32::from(colors[1][channel]) * weights[1]
            + f32::from(colors[2][channel]) * weights[2];
        result[channel] = value.round().clamp(0.0, 255.0) as u8;
    }
    result
}

fn modulate(texel: [u8; 4], tint: [u8; 4]) -> [u8; 4] {
    std::array::from_fn(|channel| {
        ((u16::from(texel[channel]) * u16::from(tint[channel]) + 127) / 255) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex(x: f32, y: f32, color: [u8; 4]) -> Vertex {
        Vertex {
            position: Vec3::new(x, y, 0.0),
            uv: Vec2::ZERO,
            color,
            normal: Vec4::Z,
        }
    }

    #[test]
    fn triangle_accepts_both_windings_and_clips_to_frame() {
        let mut frame = Framebuffer {
            width: 3,
            height: 3,
            pixels: vec![0; 9],
        };
        let triangle = [
            vertex(-2.0, -2.0, [255, 0, 0, 255]),
            vertex(4.0, -2.0, [255, 0, 0, 255]),
            vertex(-2.0, 4.0, [255, 0, 0, 255]),
        ];
        rasterize_triangle(&mut frame, triangle, None);
        let forward = frame.pixels.clone();
        frame.pixels.fill(0);
        rasterize_triangle(&mut frame, [triangle[0], triangle[2], triangle[1]], None);
        assert_eq!(frame.pixels, forward);
        assert!(frame.pixels.iter().any(|pixel| *pixel != 0));
    }

    #[test]
    fn zero_area_and_non_finite_triangles_draw_nothing() {
        let mut frame = Framebuffer {
            width: 2,
            height: 2,
            pixels: vec![0; 4],
        };
        let same_line = [
            vertex(0.0, 0.0, [255; 4]),
            vertex(1.0, 1.0, [255; 4]),
            vertex(2.0, 2.0, [255; 4]),
        ];
        rasterize_triangle(&mut frame, same_line, None);
        let invalid = [
            vertex(f32::NAN, 0.0, [255; 4]),
            vertex(1.0, 0.0, [255; 4]),
            vertex(0.0, 1.0, [255; 4]),
        ];
        rasterize_triangle(&mut frame, invalid, None);
        assert_eq!(frame.pixels, vec![0; 4]);
    }

    #[test]
    fn interpolates_vertex_color_at_pixel_centers() {
        let mut frame = Framebuffer {
            width: 2,
            height: 2,
            pixels: vec![0; 4],
        };
        let triangle = [
            vertex(0.0, 0.0, [255, 0, 0, 255]),
            vertex(2.0, 0.0, [0, 255, 0, 255]),
            vertex(0.0, 2.0, [0, 0, 255, 255]),
        ];
        rasterize_triangle(&mut frame, triangle, None);
        assert_eq!(frame.pixels[0], 0x0080_4040);
    }

    #[test]
    fn color_modulation_multiplies_all_channels() {
        assert_eq!(
            modulate([200, 100, 50, 255], [128, 255, 0, 128]),
            [100, 100, 0, 128]
        );
    }
}

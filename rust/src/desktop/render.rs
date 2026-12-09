use std::cell::RefCell;
use std::rc::Rc;

mod mesh;
mod text;
pub use glam::{Vec2, vec2, vec3, vec4};
pub use mesh::{Mesh, Vertex, draw_mesh};
pub use text::{Font, TextParams, draw_text, draw_text_ex, load_ttf_font_from_bytes, measure_text};

#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::new(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        )
    }
}

impl From<Color> for [u8; 4] {
    fn from(color: Color) -> Self {
        [color.r, color.g, color.b, color.a].map(|component| (component * 255.0).round() as u8)
    }
}

pub const BLACK: Color = Color::from_rgba(0, 0, 0, 255);
pub const BLANK: Color = Color::from_rgba(0, 0, 0, 0);
pub const BLUE: Color = Color::from_rgba(0, 121, 241, 255);
pub const GREEN: Color = Color::from_rgba(0, 228, 48, 255);
pub const ORANGE: Color = Color::from_rgba(255, 161, 0, 255);
pub const RED: Color = Color::from_rgba(230, 41, 55, 255);
pub const WHITE: Color = Color::from_rgba(255, 255, 255, 255);
pub const YELLOW: Color = Color::from_rgba(253, 249, 0, 255);

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

struct Framebuffer {
    width: usize,
    height: usize,
    pixels: Vec<u32>,
}

thread_local! {
    static FRAMEBUFFER: RefCell<Framebuffer> = const {
        RefCell::new(Framebuffer { width: 0, height: 0, pixels: Vec::new() })
    };
}

fn frame<T>(action: impl FnOnce(&mut Framebuffer) -> T) -> T {
    FRAMEBUFFER.with(|frame| action(&mut frame.borrow_mut()))
}

pub fn resize_framebuffer(width: u32, height: u32) -> Result<(), String> {
    let (width, height) = (width as usize, height as usize);
    let len = width
        .checked_mul(height)
        .ok_or("Window size exceeds address space")?;
    frame(|frame| {
        if let Some(additional) = len.checked_sub(frame.pixels.len()) {
            frame
                .pixels
                .try_reserve_exact(additional)
                .map_err(|error| error.to_string())?;
        }
        frame.pixels.resize(len, 0);
        frame.width = width;
        frame.height = height;
        Ok(())
    })
}

pub fn with_framebuffer<T>(action: impl FnOnce(&[u32]) -> T) -> T {
    FRAMEBUFFER.with(|frame| action(&frame.borrow().pixels))
}

pub fn screen_width() -> f32 {
    FRAMEBUFFER.with(|frame| frame.borrow().width as f32)
}

pub fn screen_height() -> f32 {
    FRAMEBUFFER.with(|frame| frame.borrow().height as f32)
}

#[inline]
fn pack(r: u8, g: u8, b: u8) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

#[inline]
fn lerp(from: u8, to: u8, weight: u8) -> u8 {
    let weight = u32::from(weight);
    ((u32::from(from) * (255 - weight) + u32::from(to) * weight + 127) / 255) as u8
}

#[inline]
fn blend_pixel(dst: &mut u32, [r, g, b, a]: [u8; 4]) {
    match a {
        0 => {}
        255 => *dst = pack(r, g, b),
        _ => {
            let [_, old_r, old_g, old_b] = dst.to_be_bytes();
            *dst = pack(lerp(old_r, r, a), lerp(old_g, g, a), lerp(old_b, b, a));
        }
    }
}

struct PixelBounds {
    x: std::ops::Range<usize>,
    y: std::ops::Range<usize>,
}

fn clip(frame: &Framebuffer, rect: Rect) -> PixelBounds {
    let edge = |coord: f32, limit: usize| ((coord - 0.5).ceil() as usize).min(limit);
    PixelBounds {
        x: edge(rect.x, frame.width)..edge(rect.x + rect.w, frame.width),
        y: edge(rect.y, frame.height)..edge(rect.y + rect.h, frame.height),
    }
}

pub fn clear_background(color: Color) {
    let [r, g, b, _] = color.into();
    frame(|frame| frame.pixels.fill(pack(r, g, b)));
}

pub fn draw_rectangle(x: f32, y: f32, w: f32, h: f32, color: Color) {
    frame(|frame| {
        let bounds = clip(frame, Rect::new(x, y, w, h));
        let color: [u8; 4] = color.into();
        if bounds.x.is_empty() {
            return;
        }
        for y in bounds.y {
            let offset = y * frame.width;
            let row = &mut frame.pixels[offset + bounds.x.start..offset + bounds.x.end];
            if color[3] == 255 {
                row.fill(pack(color[0], color[1], color[2]));
            } else {
                for pixel in row {
                    blend_pixel(pixel, color);
                }
            }
        }
    });
}

pub fn draw_line(x0: f32, y0: f32, x1: f32, y1: f32, thickness: f32, color: Color) {
    let start = vec2(x0, y0);
    let end = vec2(x1, y1);
    let direction = end - start;
    let length = direction.length();
    if length <= f32::EPSILON || thickness <= 0.0 {
        return;
    }
    let direction = direction / length;
    let radius = thickness * 0.5;
    let min = start.min(end) - Vec2::splat(radius);
    let max = start.max(end) + Vec2::splat(radius);
    let color = color.into();
    frame(|frame| {
        let bounds = clip(frame, Rect::new(min.x, min.y, max.x - min.x, max.y - min.y));
        for y in bounds.y {
            for x in bounds.x.clone() {
                let relative = vec2(x as f32 + 0.5, y as f32 + 0.5) - start;
                let along = relative.dot(direction);
                if (0.0..length).contains(&along) && relative.perp_dot(direction).abs() <= radius {
                    blend_pixel(&mut frame.pixels[y * frame.width + x], color);
                }
            }
        }
    });
}

#[derive(Clone, Copy)]
pub enum FilterMode {
    Linear,
}

struct TextureData {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl TextureData {
    fn sample(&self, x: f32, y: f32) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [0; 4];
        }
        let x = (x - 0.5).clamp(0.0, (self.width - 1) as f32);
        let y = (y - 0.5).clamp(0.0, (self.height - 1) as f32);
        let x0 = x as usize;
        let y0 = y as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let xf = ((x - x0 as f32) * 255.0).round() as u8;
        let yf = ((y - y0 as f32) * 255.0).round() as u8;
        let top_left = self.pixels[y0 * self.width + x0];
        let top_right = self.pixels[y0 * self.width + x1];
        let bottom_left = self.pixels[y1 * self.width + x0];
        let bottom_right = self.pixels[y1 * self.width + x1];
        std::array::from_fn(|i| {
            lerp(
                lerp(top_left[i], top_right[i], xf),
                lerp(bottom_left[i], bottom_right[i], xf),
                yf,
            )
        })
    }
}

#[derive(Clone)]
pub struct Texture2D(Rc<RefCell<TextureData>>);

impl Texture2D {
    pub fn from_rgba8(width: u16, height: u16, bytes: &[u8]) -> Self {
        let texture = Self(Rc::new(RefCell::new(TextureData {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        })));
        texture.update_from_bytes(u32::from(width), u32::from(height), bytes);
        texture
    }

    pub fn update_from_bytes(&self, width: u32, height: u32, bytes: &[u8]) {
        let (width, height) = (width as usize, height as usize);
        let (pixels, remainder) = bytes.as_chunks::<4>();
        if width.checked_mul(height) != Some(pixels.len()) || !remainder.is_empty() {
            return;
        }
        let mut data = self.0.borrow_mut();
        let data = &mut *data;
        data.pixels.clear();
        data.pixels.extend_from_slice(pixels);
        data.width = width;
        data.height = height;
    }

    pub fn set_filter(&self, _filter: FilterMode) {
        // This backend always uses linear filtering.
    }

    pub fn width(&self) -> f32 {
        self.0.borrow().width as f32
    }

    pub fn height(&self) -> f32 {
        self.0.borrow().height as f32
    }

    fn with_pixels<T>(&self, action: impl FnOnce(&TextureData) -> T) -> T {
        action(&self.0.borrow())
    }
}

#[derive(Default)]
pub struct DrawTextureParams {
    pub dest_size: Option<Vec2>,
    pub source: Option<Rect>,
    pub flip_x: bool,
    pub flip_y: bool,
}

#[inline]
fn multiply(a: u8, b: u8) -> u8 {
    ((u32::from(a) * u32::from(b) + 127) / 255) as u8
}

pub fn draw_texture_ex(
    texture: &Texture2D,
    x: f32,
    y: f32,
    tint: Color,
    params: DrawTextureParams,
) {
    let source = params
        .source
        .unwrap_or_else(|| Rect::new(0.0, 0.0, texture.width(), texture.height()));
    let size = params.dest_size.unwrap_or(vec2(source.w, source.h));
    if !(size.x > 0.0 && size.y > 0.0) {
        return;
    }
    let tint: [u8; 4] = tint.into();
    if tint[3] == 0 {
        return;
    }
    let (sx, sw) = if params.flip_x {
        (source.x + source.w, -source.w)
    } else {
        (source.x, source.w)
    };
    let (sy, sh) = if params.flip_y {
        (source.y + source.h, -source.h)
    } else {
        (source.y, source.h)
    };
    let x_step = sw / size.x;
    let y_step = sh / size.y;
    let apply_tint = tint != [255; 4];
    texture.with_pixels(|data| {
        frame(|frame| {
            let bounds = clip(frame, Rect::new(x, y, size.x, size.y));
            for dst_y in bounds.y {
                let src_y = sy + (dst_y as f32 + 0.5 - y) * y_step;
                for dst_x in bounds.x.clone() {
                    let src_x = sx + (dst_x as f32 + 0.5 - x) * x_step;
                    let mut color = data.sample(src_x, src_y);
                    if apply_tint {
                        for (value, tint) in color.iter_mut().zip(tint) {
                            *value = multiply(*value, tint);
                        }
                    }
                    blend_pixel(&mut frame.pixels[dst_y * frame.width + dst_x], color);
                }
            }
        })
    });
}

pub fn save_screenshot(directory: &std::path::Path) -> Result<std::path::PathBuf, String> {
    use image::ImageEncoder;
    use std::fs::OpenOptions;

    let (path, file) = (1_u32..)
        .find_map(|number| {
            let path = directory.join(format!("Performous_{number}.png"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => Some(Ok((path, file))),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(error) => Some(Err(error.to_string())),
            }
        })
        .ok_or("No available screenshot filename")??;
    let result = FRAMEBUFFER.with(|frame| {
        let frame = frame.borrow();
        let data = frame
            .pixels
            .iter()
            .flat_map(|pixel| {
                let [_, r, g, b] = pixel.to_be_bytes();
                [r, g, b]
            })
            .collect::<Vec<_>>();
        image::codecs::png::PngEncoder::new(file).write_image(
            &data,
            frame.width as u32,
            frame.height as u32,
            image::ColorType::Rgb8,
        )
    });
    if let Err(error) = result {
        let _ = std::fs::remove_file(&path);
        return Err(error.to_string());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composites_clipped_texture_regions_with_flip_and_alpha() {
        resize_framebuffer(3, 2).unwrap();
        clear_background(Color::from_rgba(0, 0, 255, 255));
        let texture = Texture2D::from_rgba8(2, 1, &[255, 0, 0, 128, 0, 255, 0, 255]);
        draw_texture_ex(
            &texture,
            1.0,
            0.0,
            WHITE,
            DrawTextureParams {
                flip_x: true,
                ..Default::default()
            },
        );
        draw_rectangle(-1.0, 1.0, 2.0, 1.0, BLACK);
        with_framebuffer(|pixels| {
            assert_eq!(
                pixels,
                &[0x0000ff, 0x00ff00, 0x80007f, 0, 0x0000ff, 0x0000ff]
            )
        });
    }
}

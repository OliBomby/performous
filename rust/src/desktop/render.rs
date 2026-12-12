use std::cell::RefCell;
use std::rc::{Rc, Weak};

mod mesh;
mod stereo;
mod text;
pub use glam::{Vec2, vec2, vec3, vec4};
pub use mesh::{Mesh, Vertex, draw_mesh};
pub use stereo::{
    FramePackedLayout, StereoMode, StereoSceneDepth, StereoSettings,
    compose_frame_packed_over_under_in_place, compose_identical_anaglyph_in_place,
    compose_in_place, far_plane_transform, frame_packed_over_under_layout, render_frame,
    world_z_disparity_pixels,
};
pub use text::{
    Font, TextInkBounds, TextParams, draw_text, draw_text_ex, load_ttf_font_from_bytes,
    lyric_texture_size, measure_text, measure_text_ink_bounds, measure_text_with_device_rounding,
    round_text_ink_bounds,
};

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

/// Mutably access the pixels of the current framebuffer for in-place composition.
pub fn with_framebuffer_pixels_mut<T>(action: impl FnOnce(&mut [u32]) -> T) -> T {
    FRAMEBUFFER.with(|frame| action(&mut frame.borrow_mut().pixels))
}

/// Copy the current framebuffer into reusable caller-owned storage.
pub fn snapshot_framebuffer_into(snapshot: &mut Vec<u32>) {
    FRAMEBUFFER.with(|frame| {
        snapshot.clear();
        snapshot.extend_from_slice(&frame.borrow().pixels);
    });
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
    opaque: bool,
    revision: u64,
}

#[derive(Clone, Copy)]
struct AxisSample {
    low: usize,
    high: usize,
    weight: u8,
}

thread_local! {
    static TEXTURE_X_SAMPLES: RefCell<Vec<AxisSample>> = const { RefCell::new(Vec::new()) };
    static TEXTURE_DRAW_CACHE: RefCell<Vec<TextureDrawCacheEntry>> = const { RefCell::new(Vec::new()) };
}

const TEXTURE_DRAW_CACHE_LIMIT_BYTES: usize = 48 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
struct TextureDrawCacheKey {
    texture: usize,
    revision: u64,
    framebuffer_width: usize,
    framebuffer_height: usize,
    x: u32,
    y: u32,
    source_x: u32,
    source_y: u32,
    source_width: u32,
    source_height: u32,
    dest_width: u32,
    dest_height: u32,
    flip_x: bool,
    flip_y: bool,
}

struct TextureDrawCacheEntry {
    key: TextureDrawCacheKey,
    texture: Weak<RefCell<TextureData>>,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    samples: CachedTextureSamples,
}

enum CachedTextureSamples {
    Raw(Vec<[u8; 4]>),
    Palette {
        colors: Vec<[u8; 4]>,
        indices: Vec<u16>,
        transformed: Vec<[u8; 4]>,
    },
}

impl CachedTextureSamples {
    fn retained_bytes(&self) -> usize {
        match self {
            Self::Raw(samples) => samples.capacity().saturating_mul(4),
            Self::Palette {
                colors,
                indices,
                transformed,
            } => colors
                .capacity()
                .saturating_add(transformed.capacity())
                .saturating_mul(4)
                .saturating_add(indices.capacity().saturating_mul(2)),
        }
    }
}

fn compact_sample_palette(samples: Vec<[u8; 4]>) -> CachedTextureSamples {
    use std::collections::HashMap;

    const MAX_COLORS: usize = 16_384;
    if samples.len() < 32 {
        return CachedTextureSamples::Raw(samples);
    }
    let mut lookup = HashMap::<u32, u16>::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    if lookup.try_reserve(8).is_err()
        || colors.try_reserve(8).is_err()
        || indices.try_reserve_exact(samples.len()).is_err()
    {
        return CachedTextureSamples::Raw(samples);
    }
    for color in samples.iter().copied() {
        let key = u32::from_be_bytes(color);
        let index = if let Some(&index) = lookup.get(&key) {
            index
        } else {
            if colors.len() == MAX_COLORS {
                return CachedTextureSamples::Raw(samples);
            }
            if colors.len() == colors.capacity()
                && (colors.try_reserve(1).is_err() || lookup.try_reserve(1).is_err())
            {
                return CachedTextureSamples::Raw(samples);
            }
            let index = colors.len() as u16;
            colors.push(color);
            lookup.insert(key, index);
            index
        };
        indices.push(index);
    }
    let palette_bytes = indices.capacity().saturating_mul(2) + colors.capacity().saturating_mul(8);
    let raw_bytes = samples.capacity().saturating_mul(4);
    if palette_bytes >= raw_bytes {
        return CachedTextureSamples::Raw(samples);
    }
    let mut transformed = Vec::new();
    if transformed.try_reserve_exact(colors.len()).is_err() {
        return CachedTextureSamples::Raw(samples);
    }
    transformed.resize(colors.len(), [0; 4]);
    CachedTextureSamples::Palette {
        colors,
        indices,
        transformed,
    }
}

#[inline]
fn prepare_texture_axis<const REPEAT: bool>(coordinate: f32, extent: usize) -> AxisSample {
    if REPEAT {
        prepare_axis_repeat(coordinate, extent)
    } else {
        prepare_axis(coordinate, extent)
    }
}

#[inline]
fn prepare_axis_repeat(coordinate: f32, extent: usize) -> AxisSample {
    let position = coordinate - 0.5;
    let base = position.floor();
    let low = base.rem_euclid(extent as f32) as usize;
    let high = (low + 1) % extent;
    AxisSample {
        low,
        high,
        weight: ((position - base) * 255.0).round() as u8,
    }
}

#[inline]
fn prepare_axis(coordinate: f32, extent: usize) -> AxisSample {
    let coordinate = (coordinate - 0.5).clamp(0.0, (extent - 1) as f32);
    let low = coordinate as usize;
    AxisSample {
        low,
        high: (low + 1).min(extent - 1),
        weight: ((coordinate - low as f32) * 255.0).round() as u8,
    }
}

const CHANNEL_LANES: u64 = 0x00ff_00ff_00ff_00ff;
const CHANNEL_ONES: u64 = 0x0001_0001_0001_0001;

#[inline]
fn expand_channels(rgba: [u8; 4]) -> u64 {
    let rgba = u64::from(u32::from_le_bytes(rgba));
    let pairs = (rgba | rgba << 16) & 0x0000_ffff_0000_ffff;
    (pairs | pairs << 8) & CHANNEL_LANES
}

#[inline]
fn collect_channels(lanes: u64) -> [u8; 4] {
    let pairs = (lanes | lanes >> 8) & 0x0000_ffff_0000_ffff;
    ((pairs | pairs >> 16) as u32).to_le_bytes()
}

// Bilinear sampling uses three RGB(A) lerps per pixel. Use four 16-bit
// lanes so the byte weights, rounding, and division run once per lerp.
#[inline]
fn lerp_channels(from: u64, to: u64, weight: u8) -> u64 {
    let weight = u64::from(weight);
    let sum = from * (255 - weight) + to * weight + CHANNEL_ONES * 127;
    // Each lane is at most 65152. This divides by 255 exactly without carry
    // into the neighboring lane.
    ((sum + CHANNEL_ONES + ((sum >> 8) & CHANNEL_LANES)) >> 8) & CHANNEL_LANES
}

#[inline]
fn sample_prepared(texture: &TextureData, x: AxisSample, y: AxisSample) -> [u8; 4] {
    let top = y.low * texture.width;
    let bottom = y.high * texture.width;
    let top = lerp_channels(
        expand_channels(texture.pixels[top + x.low]),
        expand_channels(texture.pixels[top + x.high]),
        x.weight,
    );
    let bottom = lerp_channels(
        expand_channels(texture.pixels[bottom + x.low]),
        expand_channels(texture.pixels[bottom + x.high]),
        x.weight,
    );
    collect_channels(lerp_channels(top, bottom, y.weight))
}

impl TextureData {
    fn sample(&self, x: f32, y: f32) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [0; 4];
        }
        sample_prepared(
            self,
            prepare_axis(x, self.width),
            prepare_axis(y, self.height),
        )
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
            opaque: false,
            revision: 0,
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
        data.opaque = pixels.iter().all(|pixel| pixel[3] == 255);
        data.width = width;
        data.height = height;
        data.revision = data.revision.wrapping_add(1);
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

#[derive(Clone, Copy, Default)]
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
    draw_texture_transformed::<false, false, false>(
        texture,
        x,
        y,
        tint,
        params,
        glam::Mat4::IDENTITY,
    );
}

/// Draw a texture with OpenGL-style repeated UVs and bilinear edge taps.
pub fn draw_texture_repeat(
    texture: &Texture2D,
    x: f32,
    y: f32,
    tint: Color,
    params: DrawTextureParams,
) {
    draw_texture_transformed::<false, false, true>(
        texture,
        x,
        y,
        tint,
        params,
        glam::Mat4::IDENTITY,
    );
}

/// Draw a texture with a bounded cache of its uncomposited resampled pixels.
///
/// The cache key includes the source revision, clipping geometry, and current
/// framebuffer size. Tint and blending are applied on every draw.
pub fn draw_texture_cached(
    texture: &Texture2D,
    x: f32,
    y: f32,
    tint: Color,
    params: DrawTextureParams,
) {
    draw_texture_transformed::<false, true, false>(
        texture,
        x,
        y,
        tint,
        params,
        glam::Mat4::IDENTITY,
    );
}

/// Draw a texture through a color matrix after applying its tint.
///
/// This is intended for infrequent whole-texture effects such as the intro
/// background; ordinary texture draws retain the optimized identity path.
pub fn draw_texture_matrix(
    texture: &Texture2D,
    x: f32,
    y: f32,
    tint: Color,
    params: DrawTextureParams,
    matrix: glam::Mat4,
) {
    draw_texture_transformed::<true, false, false>(texture, x, y, tint, params, matrix);
}

/// Draw a color-matrix texture while reusing its bounded uncomposited sample cache.
pub fn draw_texture_matrix_cached(
    texture: &Texture2D,
    x: f32,
    y: f32,
    tint: Color,
    params: DrawTextureParams,
    matrix: glam::Mat4,
) {
    draw_texture_transformed::<true, true, false>(texture, x, y, tint, params, matrix);
}

fn draw_texture_transformed<const APPLY_MATRIX: bool, const USE_CACHE: bool, const REPEAT: bool>(
    texture: &Texture2D,
    x: f32,
    y: f32,
    tint: Color,
    params: DrawTextureParams,
    matrix: glam::Mat4,
) {
    if USE_CACHE && draw_cached_texture::<APPLY_MATRIX>(texture, x, y, tint, params, matrix) {
        return;
    }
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
            if data.width == 0 || data.height == 0 {
                return;
            }
            let bounds = clip(frame, Rect::new(x, y, size.x, size.y));
            if bounds.x.is_empty() || bounds.y.is_empty() {
                return;
            }
            let aligned = !params.flip_x
                && !params.flip_y
                && x.is_finite()
                && y.is_finite()
                && x >= 0.0
                && y >= 0.0
                && x.fract() == 0.0
                && y.fract() == 0.0
                && sx.is_finite()
                && sy.is_finite()
                && sx >= 0.0
                && sy >= 0.0
                && sx.fract() == 0.0
                && sy.fract() == 0.0
                && x_step == 1.0
                && y_step == 1.0
                && sx + size.x <= data.width as f32
                && sy + size.y <= data.height as f32;
            if aligned {
                let dst_x = x as usize;
                let dst_y = y as usize;
                let src_x = sx as usize;
                let src_y = sy as usize;
                for row in bounds.y {
                    let source_y = src_y + row - dst_y;
                    let source_start = source_y * data.width + src_x + bounds.x.start - dst_x;
                    let source_end = source_start + bounds.x.len();
                    let destination_start = row * frame.width + bounds.x.start;
                    let destination_end = destination_start + bounds.x.len();
                    let source = &data.pixels[source_start..source_end];
                    let destination = &mut frame.pixels[destination_start..destination_end];
                    if !APPLY_MATRIX && tint == [255; 4] && data.opaque {
                        for (pixel, source) in destination.iter_mut().zip(source) {
                            *pixel = pack(source[0], source[1], source[2]);
                        }
                    } else {
                        for (pixel, source) in destination.iter_mut().zip(source) {
                            let color = if apply_tint {
                                std::array::from_fn(|channel| {
                                    multiply(source[channel], tint[channel])
                                })
                            } else {
                                *source
                            };
                            blend_pixel(pixel, apply_color_matrix::<APPLY_MATRIX>(color, matrix));
                        }
                    }
                }
                return;
            }
            TEXTURE_X_SAMPLES.with_borrow_mut(|x_samples| {
                x_samples.clear();
                for dst_x in bounds.x.clone() {
                    let src_x = sx + (dst_x as f32 + 0.5 - x) * x_step;
                    x_samples.push(prepare_texture_axis::<REPEAT>(src_x, data.width));
                }
                for dst_y in bounds.y {
                    let src_y = sy + (dst_y as f32 + 0.5 - y) * y_step;
                    let y_sample = prepare_texture_axis::<REPEAT>(src_y, data.height);
                    let start = dst_y * frame.width + bounds.x.start;
                    let end = start + x_samples.len();
                    let row = &mut frame.pixels[start..end];
                    if !APPLY_MATRIX && data.opaque && !apply_tint {
                        for (pixel, &x_sample) in row.iter_mut().zip(x_samples.iter()) {
                            let [red, green, blue, _] = sample_prepared(data, x_sample, y_sample);
                            *pixel = pack(red, green, blue);
                        }
                    } else {
                        for (pixel, &x_sample) in row.iter_mut().zip(x_samples.iter()) {
                            let mut color = sample_prepared(data, x_sample, y_sample);
                            if apply_tint {
                                for (value, tint) in color.iter_mut().zip(tint) {
                                    *value = multiply(*value, tint);
                                }
                            }
                            blend_pixel(pixel, apply_color_matrix::<APPLY_MATRIX>(color, matrix));
                        }
                    }
                }
            });
        })
    });
}

#[inline]
fn apply_color_matrix<const APPLY_MATRIX: bool>(color: [u8; 4], matrix: glam::Mat4) -> [u8; 4] {
    if APPLY_MATRIX {
        let value = matrix * glam::Vec4::from_array(color.map(|channel| channel as f32 / 255.0));
        value
            .to_array()
            .map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8)
    } else {
        color
    }
}

fn draw_cached_texture<const APPLY_MATRIX: bool>(
    texture: &Texture2D,
    x: f32,
    y: f32,
    tint: Color,
    params: DrawTextureParams,
    matrix: glam::Mat4,
) -> bool {
    let color_tint = tint;
    let source = params
        .source
        .unwrap_or_else(|| Rect::new(0.0, 0.0, texture.width(), texture.height()));
    let size = params.dest_size.unwrap_or(vec2(source.w, source.h));
    if !(size.x > 0.0 && size.y > 0.0) {
        return true;
    }
    let tint: [u8; 4] = tint.into();
    if tint[3] == 0 {
        return true;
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
    let key_geometry = [
        x.to_bits(),
        y.to_bits(),
        source.x.to_bits(),
        source.y.to_bits(),
        source.w.to_bits(),
        source.h.to_bits(),
        size.x.to_bits(),
        size.y.to_bits(),
    ];
    let texture_address = Rc::as_ptr(&texture.0) as usize;
    let texture_weak = Rc::downgrade(&texture.0);

    let cached = texture.with_pixels(|data| {
        frame(|frame| {
            if data.width == 0 || data.height == 0 {
                return true;
            }
            let bounds = clip(frame, Rect::new(x, y, size.x, size.y));
            if bounds.x.is_empty() || bounds.y.is_empty() {
                return true;
            }
            let key = TextureDrawCacheKey {
                texture: texture_address,
                revision: data.revision,
                framebuffer_width: frame.width,
                framebuffer_height: frame.height,
                x: key_geometry[0],
                y: key_geometry[1],
                source_x: key_geometry[2],
                source_y: key_geometry[3],
                source_width: key_geometry[4],
                source_height: key_geometry[5],
                dest_width: key_geometry[6],
                dest_height: key_geometry[7],
                flip_x: params.flip_x,
                flip_y: params.flip_y,
            };
            TEXTURE_DRAW_CACHE.with_borrow_mut(|cache| {
                if let Some(index) = cache.iter().position(|entry| {
                    entry.key == key && Weak::ptr_eq(&entry.texture, &texture_weak)
                }) {
                    let mut entry = cache.remove(index);
                    blend_cached_texture::<APPLY_MATRIX>(frame, &mut entry, tint, matrix);
                    cache.push(entry);
                    return true;
                }

                let width = bounds.x.len();
                let height = bounds.y.len();
                let Some(sample_count) = width.checked_mul(height) else {
                    return false;
                };
                let Some(byte_count) = sample_count.checked_mul(std::mem::size_of::<[u8; 4]>())
                else {
                    return false;
                };
                if byte_count > TEXTURE_DRAW_CACHE_LIMIT_BYTES {
                    return false;
                }
                let mut samples = Vec::new();
                if samples.try_reserve_exact(sample_count).is_err() {
                    return false;
                }
                for dst_y in bounds.y.clone() {
                    let src_y = sy + (dst_y as f32 + 0.5 - y) * y_step;
                    let y_sample = prepare_axis(src_y, data.height);
                    for dst_x in bounds.x.clone() {
                        let src_x = sx + (dst_x as f32 + 0.5 - x) * x_step;
                        samples.push(sample_prepared(
                            data,
                            prepare_axis(src_x, data.width),
                            y_sample,
                        ));
                    }
                }
                let samples = if APPLY_MATRIX {
                    compact_sample_palette(samples)
                } else {
                    CachedTextureSamples::Raw(samples)
                };
                let mut entry = TextureDrawCacheEntry {
                    key,
                    texture: texture_weak.clone(),
                    x: bounds.x.start,
                    y: bounds.y.start,
                    width,
                    height,
                    samples,
                };
                blend_cached_texture::<APPLY_MATRIX>(frame, &mut entry, tint, matrix);

                let entry_bytes = entry.samples.retained_bytes();

                let mut retained_bytes = cache.iter().fold(0_usize, |total, cached| {
                    total.saturating_add(cached.samples.retained_bytes())
                });
                while retained_bytes.saturating_add(entry_bytes) > TEXTURE_DRAW_CACHE_LIMIT_BYTES
                    || cache.len() >= 16
                {
                    let Some(evicted) = cache.first() else {
                        break;
                    };
                    retained_bytes =
                        retained_bytes.saturating_sub(evicted.samples.retained_bytes());
                    cache.remove(0);
                }
                cache.push(entry);
                true
            })
        })
    });
    if !cached {
        draw_texture_transformed::<APPLY_MATRIX, false, false>(
            texture, x, y, color_tint, params, matrix,
        );
    }
    cached
}

fn blend_cached_texture<const APPLY_MATRIX: bool>(
    frame: &mut Framebuffer,
    entry: &mut TextureDrawCacheEntry,
    tint: [u8; 4],
    matrix: glam::Mat4,
) {
    if APPLY_MATRIX {
        if let CachedTextureSamples::Palette {
            colors,
            transformed,
            ..
        } = &mut entry.samples
        {
            for (output, &color) in transformed.iter_mut().zip(colors.iter()) {
                let color = if tint == [255; 4] {
                    color
                } else {
                    std::array::from_fn(|channel| multiply(color[channel], tint[channel]))
                };
                *output = apply_color_matrix::<true>(color, matrix);
            }
        }
    }
    for row in 0..entry.height {
        let destination_start = (entry.y + row) * frame.width + entry.x;
        let destination = &mut frame.pixels[destination_start..destination_start + entry.width];
        let sample_start = row * entry.width;
        match &entry.samples {
            CachedTextureSamples::Raw(samples) => {
                for (pixel, &sample) in destination
                    .iter_mut()
                    .zip(&samples[sample_start..sample_start + entry.width])
                {
                    let color = if tint == [255; 4] {
                        sample
                    } else {
                        std::array::from_fn(|channel| multiply(sample[channel], tint[channel]))
                    };
                    blend_pixel(pixel, apply_color_matrix::<APPLY_MATRIX>(color, matrix));
                }
            }
            CachedTextureSamples::Palette {
                indices,
                transformed,
                ..
            } => {
                for (pixel, &index) in destination
                    .iter_mut()
                    .zip(&indices[sample_start..sample_start + entry.width])
                {
                    blend_pixel(pixel, transformed[usize::from(index)]);
                }
            }
        }
    }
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
    fn repeated_uv_seam_uses_wrapped_bilinear_taps() {
        let pixels = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 0, 255],
            [255, 0, 255, 255],
            [0, 255, 255, 255],
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [96, 64, 32, 255],
        ];
        let data = TextureData {
            width: 3,
            height: 3,
            pixels: pixels.to_vec(),
            opaque: true,
            revision: 0,
        };
        let seam = sample_prepared(
            &data,
            prepare_axis_repeat(3.0, data.width),
            prepare_axis_repeat(3.0, data.height),
        );
        assert_eq!(seam, [152, 80, 135, 255]);

        // The small-art C++ branch supplies UV x=[phase, phase+5], y=[0,5].
        let phase = 0.1_f32;
        let source = Rect::new(phase * 3.0, 0.0, 5.0 * 3.0, 5.0 * 3.0);
        assert_eq!(
            [
                source.x / 3.0,
                source.y / 3.0,
                source.w / 3.0,
                source.h / 3.0
            ],
            [0.1, 0.0, 5.0, 5.0]
        );
    }

    fn legacy_sample(data: &TextureData, x: f32, y: f32) -> [u8; 4] {
        let x = (x - 0.5).clamp(0.0, (data.width - 1) as f32);
        let y = (y - 0.5).clamp(0.0, (data.height - 1) as f32);
        let x0 = x as usize;
        let y0 = y as usize;
        let x1 = (x0 + 1).min(data.width - 1);
        let y1 = (y0 + 1).min(data.height - 1);
        let xf = ((x - x0 as f32) * 255.0).round() as u8;
        let yf = ((y - y0 as f32) * 255.0).round() as u8;
        let top_left = data.pixels[y0 * data.width + x0];
        let top_right = data.pixels[y0 * data.width + x1];
        let bottom_left = data.pixels[y1 * data.width + x0];
        let bottom_right = data.pixels[y1 * data.width + x1];
        std::array::from_fn(|channel| {
            lerp(
                lerp(top_left[channel], top_right[channel], xf),
                lerp(bottom_left[channel], bottom_right[channel], xf),
                yf,
            )
        })
    }

    #[test]
    #[ignore = "manual release-mode renderer benchmark"]
    fn renderer_release_benchmark() {
        use std::{hint::black_box, time::Instant};

        const WIDTH: usize = 1366;
        const HEIGHT: usize = 768;
        const FRAMES: usize = 6;
        resize_framebuffer(WIDTH as u32, HEIGHT as u32).unwrap();
        let rgba = |width: usize, height: usize, alpha: u8, phase: u8| {
            let mut bytes = Vec::with_capacity(width * height * 4);
            for index in 0..width * height {
                let value = (index as u8).wrapping_add(phase);
                bytes.extend_from_slice(&[
                    value,
                    value.wrapping_mul(3),
                    value.wrapping_mul(7),
                    alpha,
                ]);
            }
            bytes
        };
        let layers = [
            Texture2D::from_rgba8(WIDTH as u16, HEIGHT as u16, &rgba(WIDTH, HEIGHT, 255, 0)),
            Texture2D::from_rgba8(WIDTH as u16, HEIGHT as u16, &rgba(WIDTH, HEIGHT, 96, 41)),
            Texture2D::from_rgba8(WIDTH as u16, HEIGHT as u16, &rgba(WIDTH, HEIGHT, 180, 107)),
        ];
        const TEXTURE_WIDTH: usize = 2048;
        const TEXTURE_HEIGHT: usize = 1152;
        let scaled_layers = [
            Texture2D::from_rgba8(
                TEXTURE_WIDTH as u16,
                TEXTURE_HEIGHT as u16,
                &rgba(TEXTURE_WIDTH, TEXTURE_HEIGHT, 255, 13),
            ),
            Texture2D::from_rgba8(
                TEXTURE_WIDTH as u16,
                TEXTURE_HEIGHT as u16,
                &rgba(TEXTURE_WIDTH, TEXTURE_HEIGHT, 96, 57),
            ),
            Texture2D::from_rgba8(
                TEXTURE_WIDTH as u16,
                TEXTURE_HEIGHT as u16,
                &rgba(TEXTURE_WIDTH, TEXTURE_HEIGHT, 180, 111),
            ),
        ];
        let font =
            load_ttf_font_from_bytes(include_bytes!("../../../data/fonts/FreeSans.ttf")).unwrap();
        let labels = (0..96)
            .map(|index| format!("Singer {index:02}  1234 points"))
            .collect::<Vec<_>>();
        let checksum = || {
            with_framebuffer(|pixels| {
                pixels
                    .iter()
                    .step_by(97)
                    .fold(0_u64, |sum, pixel| sum.wrapping_add(u64::from(*pixel)))
            })
        };
        let texture_start = Instant::now();
        for _ in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            for texture in &layers {
                draw_texture_ex(texture, 0.0, 0.0, WHITE, DrawTextureParams::default());
            }
            black_box(checksum());
        }
        let texture_elapsed = texture_start.elapsed();

        let scaled_start = Instant::now();
        for _ in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            for texture in &scaled_layers {
                draw_texture_ex(
                    texture,
                    0.0,
                    0.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(WIDTH as f32, HEIGHT as f32)),
                        ..Default::default()
                    },
                );
            }
            black_box(checksum());
        }
        let scaled_elapsed = scaled_start.elapsed();

        let cached_scaled_start = Instant::now();
        for _ in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            for texture in &scaled_layers {
                draw_texture_cached(
                    texture,
                    0.0,
                    0.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(WIDTH as f32, HEIGHT as f32)),
                        ..Default::default()
                    },
                );
            }
            black_box(checksum());
        }
        let cached_scaled_elapsed = cached_scaled_start.elapsed();

        let matrix_start = Instant::now();
        for frame_index in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            draw_texture_matrix_cached(
                &scaled_layers[0],
                0.0,
                0.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(WIDTH as f32, HEIGHT as f32)),
                    ..Default::default()
                },
                glam::Mat4::from_axis_angle(
                    glam::Vec3::ONE.normalize(),
                    0.35 + frame_index as f32 * 0.01,
                ),
            );
            black_box(checksum());
        }
        let matrix_elapsed = matrix_start.elapsed();

        let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data");
        let mut theme = crate::theme::Theme::new(vec![data], "default".into(), 1.5, 1.5);
        let intro_start = Instant::now();
        for frame_index in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            theme.background_matrix(
                "intro_bg.svg",
                glam::Mat4::from_axis_angle(
                    glam::Vec3::ONE.normalize(),
                    0.35 + frame_index as f32 * 0.01,
                ),
            );
            black_box(checksum());
        }
        let intro_elapsed = intro_start.elapsed();

        let overlay_start = Instant::now();
        for _ in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            draw_texture_cached(
                &scaled_layers[1],
                0.0,
                0.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(WIDTH as f32, HEIGHT as f32)),
                    ..Default::default()
                },
            );
            black_box(checksum());
        }
        let overlay_elapsed = overlay_start.elapsed();

        let text_start = Instant::now();
        for _ in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            for (index, label) in labels.iter().enumerate() {
                draw_text_ex(
                    label,
                    16.0,
                    24.0 + index as f32 * 7.0,
                    TextParams {
                        font: Some(&font),
                        font_size: 16,
                        ..Default::default()
                    },
                );
            }
            black_box(checksum());
        }
        let text_elapsed = text_start.elapsed();

        let mut combined_checksum = 0;
        let combined_start = Instant::now();
        for _ in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            for texture in &layers {
                draw_texture_ex(texture, 0.0, 0.0, WHITE, DrawTextureParams::default());
            }
            for (index, label) in labels.iter().enumerate() {
                draw_text_ex(
                    label,
                    16.0,
                    24.0 + index as f32 * 7.0,
                    TextParams {
                        font: Some(&font),
                        font_size: 16,
                        ..Default::default()
                    },
                );
            }
            combined_checksum = checksum();
            black_box(combined_checksum);
        }
        let combined_elapsed = combined_start.elapsed();
        println!(
            "renderer benchmark ({FRAMES} frames each): 3 aligned texture layers {:.3} ms/frame; 3 scaled texture layers {:.3} ms/frame; 3 cached scaled layers {:.3} ms/frame; synthetic matrix layer {:.3} ms/frame; Intro SVG matrix {:.3} ms/frame; alpha overlay {:.3} ms/frame; 96 labels {:.3} ms/frame; combined {:.3} ms/frame; checksum={combined_checksum:016x}",
            texture_elapsed.as_secs_f64() * 1000.0 / FRAMES as f64,
            scaled_elapsed.as_secs_f64() * 1000.0 / FRAMES as f64,
            cached_scaled_elapsed.as_secs_f64() * 1000.0 / FRAMES as f64,
            matrix_elapsed.as_secs_f64() * 1000.0 / FRAMES as f64,
            intro_elapsed.as_secs_f64() * 1000.0 / FRAMES as f64,
            overlay_elapsed.as_secs_f64() * 1000.0 / FRAMES as f64,
            text_elapsed.as_secs_f64() * 1000.0 / FRAMES as f64,
            combined_elapsed.as_secs_f64() * 1000.0 / FRAMES as f64,
        );
    }

    #[test]
    #[ignore = "manual release-mode intro raster cardinality measurement"]
    fn intro_background_sample_cardinality() {
        use std::{collections::HashSet, path::PathBuf};

        resize_framebuffer(1366, 768).unwrap();
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data");
        let mut theme = crate::theme::Theme::new(vec![data], "default".into(), 1.5, 1.5);
        theme.background_matrix(
            "intro_bg.svg",
            glam::Mat4::from_axis_angle(glam::Vec3::ONE.normalize(), 0.71),
        );
        TEXTURE_DRAW_CACHE.with_borrow(|cache| {
            let entry = cache.last().expect("intro matrix draw should be cached");
            let (pixel_count, unique) = match &entry.samples {
                CachedTextureSamples::Raw(samples) => {
                    (samples.len(), samples.iter().copied().collect::<HashSet<_>>().len())
                }
                CachedTextureSamples::Palette { colors, indices, .. } => (indices.len(), colors.len()),
            };
            println!(
                "intro background samples: {} pixels, {unique} distinct RGBA values ({:.1}% unique)",
                pixel_count,
                unique as f64 * 100.0 / pixel_count as f64,
            );
        });
    }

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

    #[test]
    fn pixel_aligned_texture_path_matches_bilinear_reference() {
        resize_framebuffer(4, 3).unwrap();
        let texture = Texture2D::from_rgba8(
            3,
            2,
            &[
                250, 10, 20, 255, 40, 220, 30, 96, 7, 17, 240, 181, 90, 50, 180, 203, 5, 245, 65,
                137, 120, 35, 18, 74,
            ],
        );
        let background = Color::from_rgba(12, 16, 24, 255);
        let tint = Color::from_rgba(190, 220, 170, 230);
        clear_background(background);
        draw_texture_ex(&texture, 1.0, 1.0, tint, DrawTextureParams::default());
        let rendered = with_framebuffer(<[u32]>::to_vec);

        let [r, g, b, _] = background.into();
        let mut expected = vec![pack(r, g, b); 12];
        let tint: [u8; 4] = tint.into();
        texture.with_pixels(|data| {
            for y in 1..3 {
                for x in 1..4 {
                    let mut source = legacy_sample(data, x as f32 - 0.5, y as f32 - 0.5);
                    for channel in 0..4 {
                        source[channel] = multiply(source[channel], tint[channel]);
                    }
                    blend_pixel(&mut expected[y * 4 + x], source);
                }
            }
        });
        assert_eq!(rendered, expected);
    }

    #[test]
    fn packed_interpolation_matches_byte_rounding_across_the_channel_range() {
        for from in 0..=u8::MAX {
            for to in [0_u8, 1, 63, 127, 128, 191, 254, 255] {
                let left = [from, to, u8::MAX - from, u8::MAX - to];
                let right = [to, u8::MAX - to, from, u8::MAX - from];
                for weight in 0..=u8::MAX {
                    let actual = collect_channels(lerp_channels(
                        expand_channels(left),
                        expand_channels(right),
                        weight,
                    ));
                    let expected = std::array::from_fn(|i| lerp(left[i], right[i], weight));
                    assert_eq!(actual, expected);
                }
            }
        }
    }

    #[test]
    fn scaled_sampler_matches_legacy_reference_with_flip_and_clipping() {
        resize_framebuffer(7, 5).unwrap();
        let texture = Texture2D::from_rgba8(
            3,
            2,
            &[
                250, 10, 20, 255, 40, 220, 30, 96, 7, 17, 240, 181, 90, 50, 180, 203, 5, 245, 65,
                137, 120, 35, 18, 74,
            ],
        );
        let params = DrawTextureParams {
            source: Some(Rect::new(0.25, 0.0, 2.5, 2.0)),
            dest_size: Some(vec2(5.5, 4.0)),
            flip_x: true,
            ..Default::default()
        };
        let dest_size = params.dest_size.unwrap();
        let tint = Color::from_rgba(187, 211, 170, 223);
        let background = Color::from_rgba(12, 16, 24, 255);
        clear_background(background);
        draw_texture_ex(&texture, -0.5, 0.25, tint, params);
        let rendered = with_framebuffer(<[u32]>::to_vec);

        let [red, green, blue, _] = background.into();
        let mut expected = vec![pack(red, green, blue); 35];
        let source = params.source.unwrap();
        let tint: [u8; 4] = tint.into();
        let (sx, sw) = (source.x + source.w, -source.w);
        let (sy, sh) = (source.y, source.h);
        let step_x = sw / dest_size.x;
        let step_y = sh / dest_size.y;
        for dst_y in 0..5 {
            let center_y = dst_y as f32 + 0.5;
            if center_y < 0.25 || center_y >= 4.25 {
                continue;
            }
            let src_y = sy + (center_y - 0.25) * step_y;
            for dst_x in 0..7 {
                let center_x = dst_x as f32 + 0.5;
                if center_x < -0.5 || center_x >= 5.0 {
                    continue;
                }
                let src_x = sx + (center_x + 0.5) * step_x;
                let mut color = legacy_sample(&texture.0.borrow(), src_x, src_y);
                for (value, tint) in color.iter_mut().zip(tint) {
                    *value = multiply(*value, tint);
                }
                blend_pixel(&mut expected[dst_y * 7 + dst_x], color);
            }
        }
        assert_eq!(rendered, expected);
    }

    #[test]
    fn matrix_texture_draw_applies_color_transform_after_tint() {
        resize_framebuffer(1, 1).unwrap();
        clear_background(BLACK);
        let texture = Texture2D::from_rgba8(1, 1, &[200, 80, 40, 255]);
        let matrix = glam::Mat4::from_cols(
            glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 0.0, 1.0, 0.0),
            glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
            glam::Vec4::W,
        );
        draw_texture_matrix(
            &texture,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams::default(),
            matrix,
        );
        with_framebuffer(|pixels| assert_eq!(pixels, &[pack(40, 200, 80)]));
    }

    #[test]
    fn cached_draw_matches_uncached_pixels_after_tint_matrix_and_source_update() {
        resize_framebuffer(7, 5).unwrap();
        let texture = Texture2D::from_rgba8(
            3,
            2,
            &[
                250, 10, 20, 255, 40, 220, 30, 96, 7, 17, 240, 181, 90, 50, 180, 203, 5, 245, 65,
                137, 120, 35, 18, 74,
            ],
        );
        let params = DrawTextureParams {
            source: Some(Rect::new(0.25, 0.0, 2.5, 2.0)),
            dest_size: Some(vec2(5.5, 4.0)),
            flip_x: true,
            ..Default::default()
        };
        let background = Color::from_rgba(12, 16, 24, 255);
        let tint = Color::from_rgba(187, 211, 170, 223);
        let capture = || with_framebuffer(<[u32]>::to_vec);

        clear_background(background);
        draw_texture_ex(&texture, -0.5, 0.25, tint, params);
        let uncached = capture();
        clear_background(background);
        draw_texture_cached(&texture, -0.5, 0.25, tint, params);
        assert_eq!(capture(), uncached);

        let tint = Color::from_rgba(241, 97, 173, 151);
        clear_background(background);
        draw_texture_ex(&texture, -0.5, 0.25, tint, params);
        let differently_tinted = capture();
        clear_background(background);
        draw_texture_cached(&texture, -0.5, 0.25, tint, params);
        assert_eq!(capture(), differently_tinted);

        let matrix = glam::Mat4::from_axis_angle(glam::Vec3::ONE.normalize(), 0.71);
        clear_background(background);
        draw_texture_matrix(&texture, -0.5, 0.25, tint, params, matrix);
        let uncached_matrix = capture();
        clear_background(background);
        draw_texture_matrix_cached(&texture, -0.5, 0.25, tint, params, matrix);
        assert_eq!(capture(), uncached_matrix);

        texture.update_from_bytes(3, 2, &[1_u8, 200, 30, 55].repeat(6).as_slice());
        clear_background(background);
        draw_texture_ex(&texture, -0.5, 0.25, tint, params);
        let updated_source = capture();
        clear_background(background);
        draw_texture_cached(&texture, -0.5, 0.25, tint, params);
        assert_eq!(capture(), updated_source);

        resize_framebuffer(4, 4).unwrap();
        clear_background(background);
        draw_texture_ex(&texture, -0.5, 0.25, tint, params);
        let resized_uncached = capture();
        clear_background(background);
        draw_texture_cached(&texture, -0.5, 0.25, tint, params);
        assert_eq!(capture(), resized_uncached);
    }

    #[test]
    fn palette_cached_matrix_draw_matches_uncached_tint_and_matrix() {
        resize_framebuffer(8, 8).unwrap();
        let pixels = (0..64)
            .flat_map(|index| {
                let color = match index % 4 {
                    0 => [240, 32, 90, 255],
                    1 => [18, 220, 100, 177],
                    2 => [80, 14, 240, 92],
                    _ => [240, 32, 90, 255],
                };
                color
            })
            .collect::<Vec<_>>();
        let texture = Texture2D::from_rgba8(8, 8, &pixels);
        let matrix = glam::Mat4::from_axis_angle(glam::Vec3::ONE.normalize(), 0.71);
        let tint = Color::from_rgba(187, 211, 170, 223);
        let params = DrawTextureParams {
            dest_size: Some(vec2(8.0, 8.0)),
            ..Default::default()
        };
        let capture = || with_framebuffer(<[u32]>::to_vec);

        clear_background(Color::from_rgba(12, 16, 24, 255));
        draw_texture_matrix(&texture, 0.0, 0.0, tint, params, matrix);
        let expected = capture();
        clear_background(Color::from_rgba(12, 16, 24, 255));
        draw_texture_matrix_cached(&texture, 0.0, 0.0, tint, params, matrix);
        assert_eq!(capture(), expected);
        TEXTURE_DRAW_CACHE.with_borrow(|cache| {
            assert!(matches!(
                cache.last().unwrap().samples,
                CachedTextureSamples::Palette { .. }
            ));
        });
    }
}

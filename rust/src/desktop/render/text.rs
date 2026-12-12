use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use harfrust::{Buffer, Direction, ShapeOptions, ShaperFont, shape};
use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use skrifa::{DrawMemory, Font as ParsedFont, GlyphId, PathSink, ScalerFont};

use super::{Color, Rect, WHITE, blend_pixel, clip, frame, lerp, multiply};

#[path = "title_embolden.rs"]
mod title_embolden;

const MAX_FONT_BYTES: usize = 64 * 1024 * 1024;
const MAX_GLYPH_DIMENSION: u32 = 512;
const MAX_GLYPH_CACHE_BYTES: usize = 16 * 1024 * 1024;
const MAX_SHAPED_CHARACTERS: usize = 65_536;
const MAX_GLYPH_PATH_COMMANDS: usize = 32_768;

pub struct Font {
    font: ParsedFont,
    glyphs: RefCell<GlyphCache>,
}

#[derive(Default)]
struct GlyphCache {
    entries: HashMap<(u32, u16, u16), Rc<Glyph>>,
    bytes: usize,
}

struct Glyph {
    width: usize,
    height: usize,
    xmin: f32,
    ymin: f32,
    mask: Vec<u8>,
    path: Option<resvg::tiny_skia::Path>,
    strokes: RefCell<HashMap<(u32, u32, u8, u8), Rc<StrokeMask>>>,
}

struct StrokeMask {
    width: usize,
    height: usize,
    xmin: f32,
    ymin: f32,
    pixels: Vec<u8>,
}

impl Font {
    fn glyph(&self, glyph_id: u32, size: u16, hint_ppem: Option<u16>) -> Rc<Glyph> {
        let key = (glyph_id, size, hint_ppem.unwrap_or(0));
        let mut glyphs = self.glyphs.borrow_mut();
        if let Some(glyph) = glyphs.entries.get(&key) {
            return Rc::clone(glyph);
        }
        let glyph = Rc::new(self.rasterize(glyph_id, size, hint_ppem));
        let bytes = glyph.mask.len();
        if bytes == 0 || bytes > MAX_GLYPH_CACHE_BYTES || glyphs.entries.try_reserve(1).is_err() {
            return glyph;
        }
        while glyphs.bytes.saturating_add(bytes) > MAX_GLYPH_CACHE_BYTES {
            let Some(key) = glyphs.entries.keys().next().copied() else {
                break;
            };
            if let Some(removed) = glyphs.entries.remove(&key) {
                glyphs.bytes = glyphs.bytes.saturating_sub(removed.mask.len());
            }
        }
        glyphs.bytes += bytes;
        glyphs.entries.insert(key, Rc::clone(&glyph));
        glyph
    }

    fn rasterize(&self, glyph_id: u32, size: u16, hint_ppem: Option<u16>) -> Glyph {
        let empty = || Glyph {
            width: 0,
            height: 0,
            xmin: 0.0,
            ymin: 0.0,
            mask: Vec::new(),
            path: None,
            strokes: RefCell::new(HashMap::new()),
        };
        if size == 0 || u32::from(size) > MAX_GLYPH_DIMENSION {
            return empty();
        }
        let scaler = if let Some(ppem) = hint_ppem {
            ScalerFont::hinted(
                self.font.clone(),
                f32::from(ppem),
                skrifa::HintOptions::interpreter(),
            )
        } else {
            ScalerFont::unhinted(self.font.clone(), Some(f32::from(size)))
        };
        let Some(outline) = scaler.outline(GlyphId::new(glyph_id)) else {
            return empty();
        };
        let mut sink = TinyPathSink::default();
        let draw_result = if hint_ppem.is_some() {
            outline.draw_with_point_hook(DrawMemory::Scratch, &mut sink, &mut title_embolden::hook)
        } else {
            outline.draw(DrawMemory::Scratch, &mut sink)
        };
        if draw_result.is_err() || sink.exceeded {
            return empty();
        }
        let Some(mut path) = sink.builder.finish() else {
            return empty();
        };
        if let Some(ppem) = hint_ppem {
            let factor = f32::from(ppem) / f32::from(size.max(1));
            if factor > 1.0 {
                let Some(scaled) =
                    path.transform(Transform::from_scale(1.0 / factor, 1.0 / factor))
                else {
                    return empty();
                };
                path = scaled;
            }
        }
        let bounds = path.bounds();
        let xmin = bounds.left().floor();
        let ymin = bounds.top().floor();
        let xmax = bounds.right().ceil();
        let ymax = bounds.bottom().ceil();
        let width = (xmax - xmin).max(0.0) as u32;
        let height = (ymax - ymin).max(0.0) as u32;
        if width == 0 || height == 0 || width > MAX_GLYPH_DIMENSION || height > MAX_GLYPH_DIMENSION
        {
            return empty();
        }
        let Some(mut pixmap) = Pixmap::new(width, height) else {
            return empty();
        };
        let mut paint = Paint::default();
        paint.set_color_rgba8(255, 255, 255, 255);
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::from_translate(-xmin, -ymin),
            None,
        );
        Glyph {
            width: width as usize,
            height: height as usize,
            xmin,
            ymin,
            mask: pixmap
                .data()
                .chunks_exact(4)
                .map(|pixel| pixel[3])
                .collect(),
            path: Some(path),
            strokes: RefCell::new(HashMap::new()),
        }
    }
}

struct TinyPathSink {
    builder: PathBuilder,
    commands: usize,
    exceeded: bool,
}

impl Default for TinyPathSink {
    fn default() -> Self {
        Self {
            builder: PathBuilder::new(),
            commands: 0,
            exceeded: false,
        }
    }
}

impl TinyPathSink {
    fn allow_command(&mut self) -> bool {
        if self.commands == MAX_GLYPH_PATH_COMMANDS {
            self.exceeded = true;
            return false;
        }
        self.commands += 1;
        true
    }
}

impl PathSink for TinyPathSink {
    fn move_to(&mut self, x: f32, y: f32) {
        if self.allow_command() {
            self.builder.move_to(x, -y);
        }
    }

    fn line_to(&mut self, x: f32, y: f32) {
        if self.allow_command() {
            self.builder.line_to(x, -y);
        }
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        if self.allow_command() {
            self.builder.quad_to(cx, -cy, x, -y);
        }
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        if self.allow_command() {
            self.builder.cubic_to(cx0, -cy0, cx1, -cy1, x, -y);
        }
    }

    fn close(&mut self) {
        if self.allow_command() {
            self.builder.close();
        }
    }
}

pub fn load_ttf_font_from_bytes(bytes: &[u8]) -> Result<Font, &'static str> {
    if bytes.len() > MAX_FONT_BYTES {
        return Err("font file exceeds the 64 MiB limit");
    }
    let mut owned_bytes = Vec::new();
    owned_bytes
        .try_reserve_exact(bytes.len())
        .map_err(|_| "not enough memory to load font")?;
    owned_bytes.extend_from_slice(bytes);
    let font = ParsedFont::new(owned_bytes, 0).ok_or("invalid or unsupported font")?;
    Ok(Font {
        font,
        glyphs: RefCell::new(GlyphCache::default()),
    })
}

fn with_font<T>(font: Option<&Font>, action: impl FnOnce(&Font) -> T) -> Option<T> {
    if let Some(font) = font {
        return Some(action(font));
    }
    thread_local! {
        static DEFAULT: OnceCell<Option<Font>> = const { OnceCell::new() };
    }
    DEFAULT.with(|default| {
        default
            .get_or_init(|| {
                load_ttf_font_from_bytes(include_bytes!("../../../../data/fonts/FreeSans.ttf")).ok()
            })
            .as_ref()
            .map(action)
    })
}

#[derive(Default)]
pub struct TextDimensions {
    pub width: f32,
    pub height: f32,
    pub offset_y: f32,
}

/// Outline bounds relative to the shaped text baseline, in layout units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInkBounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// Rounds safe outline bounds outwards on the source renderer's pixel grid.
pub fn round_text_ink_bounds(bounds: TextInkBounds, device_scale: f32) -> TextInkBounds {
    if !device_scale.is_finite() || device_scale <= 0.0 {
        return bounds;
    }
    TextInkBounds {
        left: (bounds.left * device_scale).floor() / device_scale,
        top: (bounds.top * device_scale).floor() / device_scale,
        right: (bounds.right * device_scale).ceil() / device_scale,
        bottom: (bounds.bottom * device_scale).ceil() / device_scale,
    }
}

/// Applies TextRenderer's pixel ink extent plus scaled stroke border formula.
pub fn lyric_texture_size(ink: TextInkBounds, border_pixels: f32, device_scale: f32) -> (f32, f32) {
    if !device_scale.is_finite() || device_scale <= 0.0 {
        return (0.0, 0.0);
    }
    (
        (ink.right - ink.left + border_pixels) / device_scale,
        (ink.bottom - ink.top + border_pixels) / device_scale,
    )
}

/// Collects visible outline extrema through the same safe glyph cache used to draw text.
pub fn measure_text_ink_bounds(
    text: &str,
    font: Option<&Font>,
    font_size: u16,
    device_scale: f32,
) -> Option<TextInkBounds> {
    if text.is_empty() || font_size == 0 {
        return None;
    }
    with_font(font, |font| {
        with_font(None, |fallback| {
            let (mut glyphs, width) = shaped_glyphs(text, font, Some(fallback), font_size);
            round_glyph_advances(&mut glyphs, width, device_scale);
            let mut bounds = TextInkBounds {
                left: f32::INFINITY,
                top: f32::INFINITY,
                right: f32::NEG_INFINITY,
                bottom: f32::NEG_INFINITY,
            };
            for positioned in &glyphs {
                let hint_ppem = (device_scale.is_finite() && device_scale > 1.0).then(|| {
                    (f32::from(font_size) * device_scale)
                        .round()
                        .clamp(1.0, MAX_GLYPH_DIMENSION as f32) as u16
                });
                let glyph = positioned.font.glyph(positioned.id, font_size, hint_ppem);
                if glyph.width == 0 || glyph.height == 0 {
                    continue;
                }
                bounds.left = bounds.left.min(positioned.x + glyph.xmin);
                bounds.top = bounds.top.min(glyph.ymin - positioned.y);
                bounds.right = bounds
                    .right
                    .max(positioned.x + glyph.xmin + glyph.width as f32);
                bounds.bottom = bounds
                    .bottom
                    .max(glyph.ymin - positioned.y + glyph.height as f32);
            }
            bounds.left.is_finite().then_some(bounds)
        })
    })
    .flatten()
}

struct PositionedGlyph<'a> {
    font: &'a Font,
    id: u32,
    x: f32,
    y: f32,
    advance_x: f32,
    offset_x: f32,
    offset_y: f32,
}

fn shape_run<'a>(
    text: &str,
    font: &'a Font,
    size: u16,
    cursor: &mut f32,
    out: &mut Vec<PositionedGlyph<'a>>,
) {
    if text.is_empty() || size > MAX_GLYPH_DIMENSION as u16 {
        return;
    }
    let shaper = ShaperFont::new(&font.font);
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    if buffer.direction() == Direction::Invalid {
        buffer.set_direction(Direction::LeftToRight);
    }
    if shape(&shaper, &mut buffer, ShapeOptions::default()).is_err() {
        return;
    }
    let units_to_pixels = f32::from(size) / f32::from(font.font.units_per_em().max(1));
    let positions = buffer.glyph_positions();
    let run_advance = positions
        .iter()
        .map(|position| position.x_advance)
        .sum::<i32>();
    let rtl_shift = if run_advance < 0 {
        -(run_advance as f32) * units_to_pixels
    } else {
        0.0
    };
    for (info, position) in buffer.glyph_infos().iter().zip(positions) {
        out.push(PositionedGlyph {
            font,
            id: info.glyph_id,
            x: *cursor + rtl_shift + position.x_offset as f32 * units_to_pixels,
            y: position.y_offset as f32 * units_to_pixels,
            advance_x: position.x_advance as f32 * units_to_pixels,
            offset_x: position.x_offset as f32 * units_to_pixels,
            offset_y: position.y_offset as f32 * units_to_pixels,
        });
        *cursor += position.x_advance as f32 * units_to_pixels;
    }
    if run_advance < 0 {
        *cursor += rtl_shift * 2.0;
    }
}

fn shaped_glyphs<'a>(
    text: &str,
    font: &'a Font,
    fallback: Option<&'a Font>,
    size: u16,
) -> (Vec<PositionedGlyph<'a>>, f32) {
    // Keep an adversarial single line from producing an unbounded glyph vector.
    // This is well above normal UI/chart labels and matches HarfRust's practical
    // per-buffer limit while leaving long-song playback unaffected.
    let text = text.chars().take(MAX_SHAPED_CHARACTERS).collect::<String>();
    let mut result = Vec::new();
    let mut cursor = 0.0;
    let mut selected = font;
    let mut run = String::new();
    for character in text.chars() {
        let target = if font
            .font
            .charmap()
            .map_unicode(character)
            .is_some_and(|glyph| glyph.to_u32() != 0)
        {
            font
        } else {
            fallback.unwrap_or(font)
        };
        if !std::ptr::eq(target, selected) && !run.is_empty() {
            shape_run(&run, selected, size, &mut cursor, &mut result);
            run.clear();
        }
        selected = target;
        run.push(character);
    }
    shape_run(&run, selected, size, &mut cursor, &mut result);
    (result, cursor.max(0.0))
}

pub fn measure_text(
    text: &str,
    font: Option<&Font>,
    font_size: u16,
    font_scale: f32,
) -> TextDimensions {
    measure_text_with_device_rounding(text, font, font_size, font_scale, 0.0)
}

/// Measures text while rounding each shaped advance at the source renderer's
/// offscreen device scale, then converting the positions back to layout units.
pub fn measure_text_with_device_rounding(
    text: &str,
    font: Option<&Font>,
    font_size: u16,
    font_scale: f32,
    device_scale: f32,
) -> TextDimensions {
    if text.is_empty() || font_size == 0 || font_scale <= 0.0 {
        return TextDimensions::default();
    }
    with_font(font, |font| {
        with_font(None, |fallback| {
            let (mut glyphs, width) = shaped_glyphs(text, font, Some(fallback), font_size);
            let width = round_glyph_advances(&mut glyphs, width, device_scale);
            let mut low = f32::INFINITY;
            let mut high = f32::NEG_INFINITY;
            for positioned in &glyphs {
                let glyph = positioned.font.glyph(positioned.id, font_size, None);
                if glyph.width > 0 && glyph.height > 0 {
                    let top = -positioned.y + glyph.ymin;
                    low = low.min(top);
                    high = high.max(top + glyph.height as f32);
                }
            }
            TextDimensions {
                width: width * font_scale,
                height: if low.is_finite() {
                    (high - low) * font_scale
                } else {
                    0.0
                },
                offset_y: if low.is_finite() {
                    -low * font_scale
                } else {
                    0.0
                },
            }
        })
    })
    .flatten()
    .unwrap_or_default()
}

fn round_glyph_advances(glyphs: &mut [PositionedGlyph<'_>], width: f32, scale: f32) -> f32 {
    if !scale.is_finite() || scale <= 0.0 {
        return width;
    }
    let mut cursor = 0.0;
    for glyph in glyphs {
        glyph.x = cursor + pango_pixels(glyph.offset_x * scale) / scale;
        glyph.y = pango_pixels(glyph.offset_y * scale) / scale;
        cursor += pango_pixels(glyph.advance_x * scale) / scale;
    }
    cursor.max(0.0)
}

fn pango_pixels(pixels: f32) -> f32 {
    // PANGO_PIXELS(d) is integer division of (d + PANGO_SCALE / 2) by
    // PANGO_SCALE, which truncates toward zero for negative positions.
    (pixels + 0.5).trunc()
}

#[derive(Clone, Copy)]
pub struct TextParams<'a> {
    pub font: Option<&'a Font>,
    pub font_size: u16,
    pub font_scale: f32,
    pub font_scale_aspect: f32,
    /// Round each glyph advance at this offscreen device scale before drawing.
    pub advance_device_scale: Option<f32>,
    /// Render glyph outlines at this multiple of the layout size, then scale them back.
    pub hint_scale: Option<f32>,
    pub color: Color,
    /// SVG outline color, composited over the glyph fill.
    pub stroke_color: Color,
    /// SVG outline width in the same units as `font_size`.
    pub stroke_width: f32,
    pub stroke_miter_limit: f32,
    pub stroke_line_cap: resvg::tiny_skia::LineCap,
    pub stroke_line_join: resvg::tiny_skia::LineJoin,
}

impl Default for TextParams<'_> {
    fn default() -> Self {
        Self {
            font: None,
            font_size: 20,
            font_scale: 1.0,
            font_scale_aspect: 1.0,
            advance_device_scale: None,
            hint_scale: None,
            color: WHITE,
            stroke_color: super::BLACK,
            stroke_width: 0.0,
            stroke_miter_limit: 4.0,
            stroke_line_cap: resvg::tiny_skia::LineCap::Butt,
            stroke_line_join: resvg::tiny_skia::LineJoin::Miter,
        }
    }
}

pub fn draw_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font_size: size as u16,
            color,
            ..Default::default()
        },
    );
}

pub fn draw_text_ex(text: &str, x: f32, baseline: f32, params: TextParams<'_>) {
    let scale_y = params.font_scale;
    let scale_x = scale_y * params.font_scale_aspect;
    let color: [u8; 4] = params.color.into();
    let stroke_color: [u8; 4] = params.stroke_color.into();
    let stroke_width = params.stroke_width;
    if !(scale_x > 0.0 && scale_y > 0.0 && params.font_size > 0)
        || (color[3] == 0 && (stroke_color[3] == 0 || stroke_width <= 0.0))
    {
        return;
    }
    with_font(params.font, |font| {
        with_font(None, |fallback| {
            let (mut glyphs, width) = shaped_glyphs(text, font, Some(fallback), params.font_size);
            round_glyph_advances(
                &mut glyphs,
                width,
                params.advance_device_scale.unwrap_or(0.0),
            );
            frame(|frame| {
                for positioned in glyphs {
                    let hint_ppem = params
                        .hint_scale
                        .filter(|scale| scale.is_finite() && *scale > 1.0)
                        .map(|scale| {
                            (f32::from(params.font_size) * scale)
                                .round()
                                .clamp(1.0, MAX_GLYPH_DIMENSION as f32)
                                as u16
                        });
                    let glyph = positioned
                        .font
                        .glyph(positioned.id, params.font_size, hint_ppem);
                    if glyph.width == 0 || glyph.height == 0 {
                        continue;
                    }
                    let rect = Rect::new(
                        x + (positioned.x + glyph.xmin) * scale_x,
                        baseline + (glyph.ymin - positioned.y) * scale_y,
                        glyph.width as f32 * scale_x,
                        glyph.height as f32 * scale_y,
                    );
                    let bounds = clip(frame, rect);
                    let stroke_mask = if stroke_color[3] > 0 {
                        glyph.stroke_mask(
                            stroke_width,
                            params.stroke_miter_limit,
                            params.stroke_line_cap,
                            params.stroke_line_join,
                        )
                    } else {
                        None
                    };
                    let stroke_rect = stroke_mask.as_ref().map(|mask| {
                        Rect::new(
                            rect.x + (mask.xmin - glyph.xmin) * scale_x,
                            rect.y + (mask.ymin - glyph.ymin) * scale_y,
                            mask.width as f32 * scale_x,
                            mask.height as f32 * scale_y,
                        )
                    });
                    let stroke_bounds = stroke_rect.map(|rect| clip(frame, rect));
                    for y in bounds.y {
                        let source_y = (y as f32 + 0.5 - rect.y) / scale_y - 0.5;
                        for x in bounds.x.clone() {
                            let source_x = (x as f32 + 0.5 - rect.x) / scale_x - 0.5;
                            let target = &mut frame.pixels[y * frame.width + x];
                            let fill_coverage = glyph.sample(source_x, source_y);
                            if color[3] > 0 {
                                let mut pixel = color;
                                pixel[3] = multiply(pixel[3], fill_coverage);
                                blend_pixel(target, pixel);
                            }
                        }
                    }
                    if let (Some(mask), Some(rect), Some(bounds)) =
                        (&stroke_mask, stroke_rect, stroke_bounds)
                    {
                        for y in bounds.y {
                            let source_y = (y as f32 + 0.5 - rect.y) / scale_y - 0.5;
                            for x in bounds.x.clone() {
                                let source_x = (x as f32 + 0.5 - rect.x) / scale_x - 0.5;
                                let coverage = sample_mask(
                                    &mask.pixels,
                                    mask.width,
                                    mask.height,
                                    source_x,
                                    source_y,
                                );
                                let mut pixel = stroke_color;
                                pixel[3] = multiply(pixel[3], coverage);
                                blend_pixel(&mut frame.pixels[y * frame.width + x], pixel);
                            }
                        }
                    }
                }
            });
        });
    });
}

fn sample_mask(mask: &[u8], width: usize, height: usize, x: f32, y: f32) -> u8 {
    let fetch = |x: i32, y: i32| {
        if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
            0
        } else {
            mask[y as usize * width + x as usize]
        }
    };
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = ((x - x0 as f32) * 255.0).round() as u8;
    let fy = ((y - y0 as f32) * 255.0).round() as u8;
    lerp(
        lerp(fetch(x0, y0), fetch(x0.saturating_add(1), y0), fx),
        lerp(
            fetch(x0, y0.saturating_add(1)),
            fetch(x0.saturating_add(1), y0.saturating_add(1)),
            fx,
        ),
        fy,
    )
}

impl Glyph {
    fn stroke_mask(
        &self,
        width: f32,
        miter_limit: f32,
        line_cap: resvg::tiny_skia::LineCap,
        line_join: resvg::tiny_skia::LineJoin,
    ) -> Option<Rc<StrokeMask>> {
        if !width.is_finite() || width <= 0.0 || !miter_limit.is_finite() || miter_limit <= 0.0 {
            return None;
        }
        let cap = match line_cap {
            resvg::tiny_skia::LineCap::Butt => 0,
            resvg::tiny_skia::LineCap::Round => 1,
            resvg::tiny_skia::LineCap::Square => 2,
        };
        let join = match line_join {
            resvg::tiny_skia::LineJoin::Miter => 0,
            resvg::tiny_skia::LineJoin::MiterClip => 1,
            resvg::tiny_skia::LineJoin::Round => 2,
            resvg::tiny_skia::LineJoin::Bevel => 3,
        };
        let key = (width.to_bits(), miter_limit.to_bits(), cap, join);
        if let Some(mask) = self.strokes.borrow().get(&key) {
            return Some(Rc::clone(mask));
        }
        let path = self.path.as_ref()?;
        let padding = (width * 0.5).ceil();
        let xmin = self.xmin - padding;
        let ymin = self.ymin - padding;
        let xmax = self.xmin + self.width as f32 + padding;
        let ymax = self.ymin + self.height as f32 + padding;
        let mask_width = (xmax - xmin) as u32;
        let mask_height = (ymax - ymin) as u32;
        let mut pixmap = Pixmap::new(mask_width, mask_height)?;
        let mut paint = Paint::default();
        paint.set_color_rgba8(255, 255, 255, 255);
        pixmap.stroke_path(
            path,
            &paint,
            &Stroke {
                width,
                miter_limit,
                line_cap,
                line_join,
                ..Stroke::default()
            },
            Transform::from_translate(-xmin, -ymin),
            None,
        );
        let mask = Rc::new(StrokeMask {
            width: mask_width as usize,
            height: mask_height as usize,
            xmin,
            ymin,
            pixels: pixmap.data().chunks_exact(4).map(|p| p[3]).collect(),
        });
        self.strokes.borrow_mut().insert(key, Rc::clone(&mask));
        Some(mask)
    }

    fn sample(&self, x: f32, y: f32) -> u8 {
        let fetch = |x: i32, y: i32| {
            if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
                0
            } else {
                self.mask[y as usize * self.width + x as usize]
            }
        };
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let fx = ((x - x0 as f32) * 255.0).round() as u8;
        let fy = ((y - y0 as f32) * 255.0).round() as u8;
        lerp(
            lerp(fetch(x0, y0), fetch(x0.saturating_add(1), y0), fx),
            lerp(
                fetch(x0, y0.saturating_add(1)),
                fetch(x0.saturating_add(1), y0.saturating_add(1)),
                fx,
            ),
            fy,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lyric_texture_geometry_matches_captured_cpp_ink_rects() {
        // Pango get_pixel_extents captures from the pinned C++ lyric renderer.
        let captured = [
            ("lyrics", 2.0, 5.0, 515.0, 136.0, 174.666_67, 48.333_332),
            ("Active", -4.0, 5.0, 589.0, 110.0, 199.333_33, 39.666_668),
            ("next", 2.0, 18.0, 403.0, 97.0, 137.333_33, 35.333_332),
            ("gyp", 2.0, 33.0, 319.0, 108.0, 109.333_336, 39.0),
            ("AV To", -4.0, 23.0, 497.0, 93.0, 168.666_67, 34.0),
            ("jazz", -9.0, 4.0, 371.0, 141.0, 126.666_664, 50.0),
        ];
        for (text, x, y, width, height, expected_width, expected_height) in captured {
            let ink = TextInkBounds {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            };
            let size = lyric_texture_size(ink, 9.0, 3.0);
            assert!((size.0 - expected_width).abs() < 0.000_1, "{text} width");
            assert!((size.1 - expected_height).abs() < 0.000_1, "{text} height");
        }
    }

    #[test]
    fn lyric_outline_bounds_round_outward_on_quality_pixel_grid() {
        let bounds = round_text_ink_bounds(
            TextInkBounds {
                left: -1.01,
                top: 0.01,
                right: 4.01,
                bottom: 5.99,
            },
            3.0,
        );
        assert_eq!(bounds.left, -4.0 / 3.0);
        assert_eq!(bounds.top, 0.0);
        assert_eq!(bounds.right, 13.0 / 3.0);
        assert_eq!(bounds.bottom, 6.0);
    }

    #[test]
    fn singing_title_advances_round_at_configured_offscreen_scale() {
        let bytes = include_bytes!("../../../../data/fonts/DroidSansMono.ttf");
        let font = load_ttf_font_from_bytes(bytes).expect("load bundled mono font");
        let title = "Performous - Port Duet Demo";
        let captured_glyph_ids = [
            51, 72, 85, 73, 82, 85, 80, 82, 88, 86, 3, 16, 3, 51, 82, 85, 87, 3, 39, 88, 72, 87, 3,
            39, 72, 80, 82,
        ];
        let captured = measure_text_with_device_rounding(title, Some(&font), 12, 1.0, 3.0);
        assert!((captured.width * 3.0 - 594.0).abs() < 0.01);
        let (mut glyphs, nominal_width) = shaped_glyphs(title, &font, None, 12);
        let width = round_glyph_advances(&mut glyphs, nominal_width, 3.0);
        assert_eq!(glyphs.len(), 27);
        assert_eq!(
            glyphs.iter().map(|glyph| glyph.id).collect::<Vec<_>>(),
            captured_glyph_ids
        );
        assert!((width * 3.0 - 594.0).abs() < 0.01);
        for (index, glyph) in glyphs.iter().enumerate() {
            assert!((glyph.x * 3.0 - index as f32 * 22.0).abs() < 0.01);
        }
        let hinted = font.glyph(51, 12, Some(36));
        assert!(!hinted.mask.is_empty());
        assert!(font.glyphs.borrow().entries.contains_key(&(51, 12, 36)));
        super::super::resize_framebuffer(640, 80).unwrap();
        super::super::clear_background(super::super::BLACK);
        draw_text_ex(
            title,
            4.0,
            50.0,
            TextParams {
                font: Some(&font),
                font_size: 12,
                advance_device_scale: Some(3.0),
                hint_scale: Some(3.0),
                ..Default::default()
            },
        );
        super::super::with_framebuffer(|pixels| {
            assert!(pixels.iter().any(|pixel| *pixel != 0));
        });
    }

    #[test]
    fn bundled_truetype_and_opentype_fonts_shape_measure_and_render() {
        for bytes in [
            include_bytes!("../../../../data/fonts/FreeSans.ttf").as_slice(),
            include_bytes!("../../../../data/fonts/GoblinOne.otf").as_slice(),
        ] {
            let font = load_ttf_font_from_bytes(bytes).expect("load bundled font");
            let measured = measure_text("Performous AV", Some(&font), 30, 1.0);
            assert!(measured.width > 20.0);
            assert!(measured.height > 10.0);

            super::super::resize_framebuffer(320, 100).unwrap();
            super::super::clear_background(super::super::BLACK);
            draw_text_ex(
                "Performous AV",
                8.0,
                64.0,
                TextParams {
                    font: Some(&font),
                    font_size: 30,
                    ..Default::default()
                },
            );
            super::super::with_framebuffer(|pixels| {
                assert!(pixels.iter().any(|pixel| *pixel != 0));
            });
        }
    }

    #[test]
    fn fallback_font_measures_and_renders_unicode() {
        let measured = measure_text("Café Ω", None, 24, 1.0);
        assert!(measured.width > 20.0);
        super::super::resize_framebuffer(200, 80).unwrap();
        super::super::clear_background(super::super::BLACK);
        draw_text("Café Ω", 4.0, 50.0, 24.0, WHITE);
        super::super::with_framebuffer(|pixels| {
            assert!(pixels.iter().any(|pixel| *pixel != 0));
        });
    }

    #[test]
    fn glyph_cache_and_raster_dimensions_have_byte_limits() {
        let font = load_ttf_font_from_bytes(include_bytes!("../../../../data/fonts/FreeSans.ttf"))
            .unwrap();
        let oversized = font.glyph(1, u16::MAX, None);
        assert!(oversized.mask.is_empty());
        for glyph in 0..256 {
            let _ = font.glyph(glyph, 128, None);
        }
        assert!(font.glyphs.borrow().bytes <= MAX_GLYPH_CACHE_BYTES);
    }

    #[test]
    fn shaping_caps_adversarial_single_line_length() {
        let font = load_ttf_font_from_bytes(include_bytes!("../../../../data/fonts/FreeSans.ttf"))
            .unwrap();
        let long = "a".repeat(MAX_SHAPED_CHARACTERS + 1);
        let (glyphs, _) = shaped_glyphs(&long, &font, None, 18);
        assert_eq!(glyphs.len(), MAX_SHAPED_CHARACTERS);
    }
}

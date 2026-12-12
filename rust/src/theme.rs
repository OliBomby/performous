use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};

use crate::desktop::prelude::*;
use crate::desktop::render::{draw_texture_cached, draw_texture_matrix_cached};
use resvg::{tiny_skia, usvg};

use crate::catalog::Catalog;

type DecodedTexture = (u16, u16, Vec<u8>);

struct BrowserTextureLoader {
    requests: SyncSender<PathBuf>,
    finished: Receiver<(PathBuf, Option<DecodedTexture>)>,
    pending: HashSet<PathBuf>,
    ready: BTreeMap<PathBuf, Option<DecodedTexture>>,
    cache: BTreeMap<PathBuf, Option<Texture2D>>,
}

impl BrowserTextureLoader {
    fn new(svg_quality: f32, svg_options: usvg::Options<'static>) -> Self {
        let (request_tx, request_rx) = mpsc::sync_channel::<PathBuf>(16);
        let (finish_tx, finish_rx) = mpsc::sync_channel::<(PathBuf, Option<DecodedTexture>)>(16);
        std::thread::Builder::new()
            .name("browser-artwork-decode".into())
            .spawn(move || {
                while let Ok(path) = request_rx.recv() {
                    let decoded = decode_texture_file(&path, svg_quality, &svg_options);
                    if finish_tx.send((path, decoded)).is_err() {
                        break;
                    }
                }
            })
            .expect("browser artwork worker thread");
        Self {
            requests: request_tx,
            finished: finish_rx,
            pending: HashSet::new(),
            ready: BTreeMap::new(),
            cache: BTreeMap::new(),
        }
    }

    fn texture(&mut self, path: &Path) -> Option<Texture2D> {
        while let Ok((path, decoded)) = self.finished.try_recv() {
            self.pending.remove(&path);
            self.ready.insert(path, decoded);
        }
        if let Some(decoded) = self.ready.remove(path) {
            let texture = decoded.map(|(w, h, rgba)| {
                let texture = Texture2D::from_rgba8(w, h, &rgba);
                texture.set_filter(FilterMode::Linear);
                texture
            });
            self.cache.insert(path.to_owned(), texture);
        }
        while self.cache.len() > 64 {
            let Some(evict) = self
                .cache
                .keys()
                .find(|cached| cached.as_path() != path && !self.pending.contains(*cached))
                .cloned()
            else {
                break;
            };
            self.cache.remove(&evict);
        }
        while self.ready.len() > 16 {
            let Some(evict) = self
                .ready
                .keys()
                .find(|cached| cached.as_path() != path)
                .cloned()
            else {
                break;
            };
            self.ready.remove(&evict);
        }
        if !self.cache.contains_key(path) && !self.pending.contains(path) {
            if self.ready.contains_key(path) {
                return None;
            }
            if self.pending.len() >= 16 {
                return None;
            }
            match self.requests.try_send(path.to_owned()) {
                Ok(()) => {
                    self.pending.insert(path.to_owned());
                    self.cache.insert(
                        path.to_owned(),
                        Some(Texture2D::from_rgba8(1, 1, &[0, 0, 0, 255])),
                    );
                }
                Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => return None,
            }
        }
        self.cache.get(path).cloned().flatten()
    }
}

pub struct Theme {
    paths: Vec<PathBuf>,
    name: String,
    textures: BTreeMap<PathBuf, Option<Texture2D>>,
    browser_textures: BrowserTextureLoader,
    styles: BTreeMap<String, TextStyle>,
    fonts: Fonts,
    svg_options: usvg::Options<'static>,
    svg_quality: f32,
    text_lod: f32,
    backgrounds: Vec<PathBuf>,
    language: Option<usize>,
    catalog: Catalog,
}

struct Fonts {
    regular: Option<Font>,
    bold: Option<Font>,
    oblique: Option<Font>,
    bold_oblique: Option<Font>,
    goblin: Option<Font>,
    mono: Option<Font>,
    rocker: Option<Font>,
}

impl Theme {
    pub fn new(paths: Vec<PathBuf>, name: String, svg_quality: f32, text_lod: f32) -> Self {
        let font = |name| {
            paths.iter().find_map(|path| {
                let bytes = fs::read(path.join("fonts").join(name)).ok()?;
                load_ttf_font_from_bytes(&bytes).ok()
            })
        };
        let fonts = Fonts {
            regular: font("FreeSans.ttf"),
            bold: font("FreeSansBold.ttf"),
            oblique: font("FreeSansOblique.ttf"),
            bold_oblique: font("FreeSansBoldOblique.ttf"),
            goblin: font("GoblinOne.otf"),
            mono: font("DroidSansMono.ttf"),
            rocker: font("NewRocker-Regular.otf"),
        };
        let mut svg_options = usvg::Options::default();
        for path in &paths {
            let Ok(entries) = fs::read_dir(path.join("fonts")) else {
                continue;
            };
            for entry in entries.flatten() {
                if let Ok(bytes) = fs::read(entry.path()) {
                    svg_options.fontdb_mut().load_font_data(bytes);
                }
            }
        }
        let mut browser_svg_options = usvg::Options::default();
        browser_svg_options.fontdb = svg_options.fontdb.clone();
        let backgrounds = discover_backgrounds(&paths);
        Self {
            paths,
            name,
            textures: BTreeMap::new(),
            browser_textures: BrowserTextureLoader::new(svg_quality, browser_svg_options),
            styles: BTreeMap::new(),
            fonts,
            svg_options,
            svg_quality,
            text_lod,
            backgrounds,
            language: None,
            catalog: Catalog::default(),
        }
    }

    pub fn names(paths: &[PathBuf]) -> Vec<String> {
        let mut names = BTreeSet::from(["default".into()]);
        for path in paths {
            if let Ok(entries) = fs::read_dir(path.join("themes")) {
                names.extend(
                    entries
                        .flatten()
                        .filter(|entry| entry.path().is_dir())
                        .filter_map(|entry| entry.file_name().into_string().ok()),
                );
            }
        }
        names.into_iter().collect()
    }

    pub fn select(&mut self, name: String, quality: f32) {
        if self.name != name || quality != self.svg_quality {
            self.name = name;
            if quality != self.svg_quality {
                let mut svg_options = usvg::Options::default();
                svg_options.fontdb = self.svg_options.fontdb.clone();
                self.browser_textures = BrowserTextureLoader::new(quality, svg_options);
            }
            self.svg_quality = quality;
            self.textures.clear();
            self.styles.clear();
        }
    }

    pub fn set_language(&mut self, language: usize) {
        if self.language != Some(language) {
            self.language = Some(language);
            self.catalog = Catalog::from_setting(language);
        }
    }

    pub fn label(&mut self, style: &str, text: &str, point: Option<(f32, f32)>) -> f32 {
        let style = self.style(style);
        self.draw_text(
            style,
            self.catalog.get(text),
            point.unwrap_or(style.point),
            1.0,
            None,
        )
    }

    pub fn label_scaled(
        &mut self,
        style: &str,
        label: &str,
        point: (f32, f32),
        zoom: f32,
        color: Color,
    ) {
        let mut style = self.style(style);
        style.fill = color;
        style.stroke.a *= color.a;
        self.draw_text(style, self.catalog.get(label), point, zoom, None);
    }

    pub fn label_width(&mut self, style: &str, text: &str) -> f32 {
        let style = self.style(style);
        self.measure(style, self.catalog.get(text))
    }

    pub fn file(&self, name: impl AsRef<Path>) -> Option<PathBuf> {
        let name = name.as_ref();
        if name.is_absolute() {
            return name.is_file().then(|| name.to_owned());
        }
        self.paths.iter().find_map(|path| {
            [
                path.join("themes").join(&self.name).join(name),
                path.join("themes/default").join(name),
                path.join(name),
            ]
            .into_iter()
            .find(|candidate| candidate.is_file())
        })
    }

    /// Return the background selected for a song/performance seed.
    pub fn background_for_seed(&self, seed: usize) -> Option<PathBuf> {
        self.backgrounds
            .get(seed % self.backgrounds.len().max(1))
            .cloned()
    }

    pub fn asset(&mut self, name: &str) -> Option<Texture2D> {
        let path = self.file(name)?;
        self.texture(&path)
    }

    pub fn texture(&mut self, path: &Path) -> Option<Texture2D> {
        if let Some(texture) = self.textures.get(path) {
            return texture.clone();
        }
        let texture = self.read_texture(path);
        if self.textures.len() >= 192 {
            self.textures.retain(|path, _| {
                self.paths.iter().any(|base| {
                    path.starts_with(base.join("themes"))
                        || path.starts_with(base.join("backgrounds"))
                })
            });
        }
        self.textures.insert(path.to_owned(), texture.clone());
        texture
    }

    /// Request song artwork asynchronously; decoded pixels are applied on this thread.
    pub fn browser_texture(&mut self, path: &Path) -> Option<Texture2D> {
        self.browser_textures.texture(path)
    }

    fn read_texture(&self, path: &Path) -> Option<Texture2D> {
        let (width, height, rgba) = decode_texture_file(path, self.svg_quality, &self.svg_options)?;
        let texture = Texture2D::from_rgba8(width, height, &rgba);
        texture.set_filter(FilterMode::Linear);
        Some(texture)
    }

    pub fn draw(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        width: f32,
        height: Option<f32>,
        tint: Color,
    ) {
        if let Some(texture) = self.asset(name) {
            let height = height.unwrap_or_else(|| width * texture.height() / texture.width());
            picture(
                &texture,
                Rect::new(x - width / 2.0, y - height / 2.0, width, height),
                tint,
            );
        }
    }

    pub fn aspect(&mut self, name: &str) -> f32 {
        self.asset(name)
            .map_or(1.0, |texture| texture.width() / texture.height())
    }

    pub fn background(&mut self, name: &str, tint: Color) {
        self.background_offset(name, tint, 0.0);
    }

    /// Draw a full-screen background translated vertically in screen units.
    pub fn background_offset(&mut self, name: &str, tint: Color, offset_y: f32) {
        if let Some(texture) = self.asset(name) {
            let width = 1.0;
            let height = width * texture.height() / texture.width();
            let rect = Rect::new(-0.5 * width, -0.5 * height + offset_y, width, height);
            let point = screen_point(rect.x, rect.y);
            draw_texture_cached(
                &texture,
                point.x,
                point.y,
                tint,
                DrawTextureParams {
                    dest_size: Some(vec2(rect.w * screen_width(), rect.h * screen_width())),
                    ..Default::default()
                },
            );
        }
    }

    /// Draw a full-screen background through a color matrix.
    pub fn background_matrix(&mut self, name: &str, matrix: glam::Mat4) {
        if let Some(texture) = self.asset(name) {
            let width = 1.0;
            let height = width * texture.height() / texture.width();
            let rect = Rect::new(-0.5 * width, -0.5 * height, width, height);
            let point = screen_point(rect.x, rect.y);
            draw_texture_matrix_cached(
                &texture,
                point.x,
                point.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(rect.w * screen_width(), rect.h * screen_width())),
                    ..Default::default()
                },
                matrix,
            );
        }
    }

    fn style(&mut self, name: &str) -> TextStyle {
        if let Some(style) = self.styles.get(name) {
            return *style;
        }
        let style = self
            .file(name)
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|raw| TextStyle::parse(&raw))
            .unwrap_or_default();
        self.styles.insert(name.to_owned(), style);
        style
    }

    pub fn text(&mut self, style: &str, text: &str, point: Option<(f32, f32)>) -> f32 {
        let style = self.style(style);
        self.draw_text(style, text, point.unwrap_or(style.point), 1.0, None)
    }

    pub fn text_at_bottom(&mut self, name: &str, text: &str, offset: f32) -> f32 {
        let style = self.style(name);
        let advance_device_scale = if name == "sing-songinfo.svg"
            && style.bold
            && style.font == Typeface::Mono
            && text.is_ascii()
        {
            Some(self.text_lod * 2.0)
        } else {
            None
        };
        self.draw_text(
            style,
            text,
            (style.point.0, bottom() + offset),
            1.0,
            advance_device_scale,
        )
    }

    pub fn text_scaled(&mut self, style: &str, text: &str, point: (f32, f32), scale: f32) -> f32 {
        let style = self.style(style);
        self.draw_text(style, text, point, scale, None)
    }

    /// Draw text with a uniform opacity applied to both its fill and outline.
    pub fn text_scaled_alpha(
        &mut self,
        name: &str,
        text: &str,
        point: (f32, f32),
        scale: f32,
        alpha: f32,
    ) -> f32 {
        let mut style = self.style(name);
        style.fill.a *= alpha;
        style.stroke.a *= alpha;
        self.draw_text(style, text, point, scale, None)
    }

    /// Draw one lyric syllable into a caller supplied texture-sized box.
    /// The box can stretch the measured text independently on each axis, as
    /// `SvgTxtTheme::draw` does when it maps syllable textures to the tallest
    /// texture in their row.
    pub fn text_in_box(
        &mut self,
        name: &str,
        text: &str,
        center: (f32, f32),
        size: (f32, f32),
        alpha: f32,
    ) -> (f32, f32) {
        let mut style = self.style(name);
        style.fill.a *= alpha;
        style.stroke.a *= alpha;
        let font_size = style.size.round().clamp(1.0, 192.0) as u16;
        let (natural_width, natural_height) = self.text_box_metrics(name, text);
        let natural_width_px = (natural_width * 1366.0).max(1.0);
        let natural_height_px = (natural_height * 1366.0).max(1.0);
        let font = self.font(style.font);
        let metrics = crate::desktop::render::measure_text(text, font, font_size, 1.0);
        let scale_y = size.1 * screen_width() / natural_height_px;
        let scale_x = size.0 * screen_width() / natural_width_px;
        let anchor = screen_point(center.0, center.1);
        let baseline = if is_lyric_style(name) {
            let (ascent, _) =
                crate::desktop::render::lyric_logical_metrics(font, font_size, self.text_lod * 2.0);
            anchor.y - 0.5 * natural_height_px * scale_y
                + 0.5 * style.border * scale_y
                + ascent * scale_y
        } else {
            anchor.y + metrics.offset_y * scale_y - 0.5 * natural_height_px * scale_y
        };
        draw_text_ex(
            text,
            anchor.x - 0.5 * natural_width_px * scale_x
                + if is_lyric_style(name) {
                    0.5 * style.border * scale_x
                } else {
                    0.0
                },
            baseline,
            TextParams {
                font,
                font_size,
                font_scale: scale_y,
                font_scale_aspect: scale_x / scale_y.max(f32::MIN_POSITIVE),
                color: style.fill,
                stroke_color: style.stroke,
                stroke_width: style.border * scale_y.recip(),
                stroke_miter_limit: style.stroke_miterlimit,
                stroke_line_cap: style.stroke_linecap,
                stroke_line_join: style.stroke_linejoin,
                ..Default::default()
            },
        );
        (natural_width, natural_height)
    }

    pub fn text_box_metrics(&mut self, name: &str, text: &str) -> (f32, f32) {
        let style = self.style(name);
        let font = self.font(style.font);
        let size = style.size.round().clamp(1.0, 192.0) as u16;
        if is_lyric_style(name) {
            let device_scale = self.text_lod * 2.0;
            let metrics = crate::desktop::render::measure_text_with_device_rounding(
                text,
                font,
                size,
                1.0,
                device_scale,
            );
            let (_, height) =
                crate::desktop::render::lyric_logical_metrics(font, size, device_scale);
            let (width, height) =
                crate::desktop::render::lyric_box_dimensions(metrics.width, height, style.border);
            return (width / 1366.0, height / 1366.0);
        }
        let metrics = crate::desktop::render::measure_text(text, font, size, 1.0);
        (metrics.width / 1366.0, metrics.height / 1366.0)
    }

    pub fn text_width(&mut self, style: &str, text: &str) -> f32 {
        let style = self.style(style);
        self.measure(style, text)
    }

    pub fn text_height(&mut self, style: &str) -> f32 {
        self.style(style).size * 1.12 / 1366.0
    }

    fn measure(&self, style: TextStyle, text: &str) -> f32 {
        let font = self.font(style.font);
        let size = style.size.round().clamp(1.0, 192.0) as u16;
        measure_text(text, font, size, 1.0).width / 1366.0
    }

    fn font(&self, family: Typeface) -> Option<&Font> {
        match family {
            Typeface::Regular => &self.fonts.regular,
            Typeface::Bold => &self.fonts.bold,
            Typeface::Oblique => &self.fonts.oblique,
            Typeface::BoldOblique => &self.fonts.bold_oblique,
            Typeface::Goblin => &self.fonts.goblin,
            Typeface::Mono => &self.fonts.mono,
            Typeface::Rocker => &self.fonts.rocker,
        }
        .as_ref()
        .or(self.fonts.regular.as_ref())
    }

    fn draw_text(
        &self,
        style: TextStyle,
        text: &str,
        point: (f32, f32),
        zoom: f32,
        advance_device_scale: Option<f32>,
    ) -> f32 {
        let font = self.font(style.font);
        let font_size = style.size.round().clamp(1.0, 192.0) as u16;
        let scale = screen_width() / 1366.0 * zoom;
        let anchor = screen_point(point.0, point.1);
        let mut max_width = 0.0_f32;
        let line_count = text.lines().count();
        let line_height = style.size * scale * 1.12;
        for (index, line) in text.lines().enumerate() {
            let measure = crate::desktop::render::measure_text_with_device_rounding(
                line,
                font,
                font_size,
                scale,
                advance_device_scale.unwrap_or(0.0),
            );
            let left = anchor.x - style.anchor * measure.width;
            let available = (screen_width() * 0.98 - left).max(0.0);
            let squeeze = (available / measure.width.max(1.0)).min(1.0);
            let left = anchor.x - style.anchor * measure.width * squeeze;
            let baseline = anchor.y + measure.offset_y - 0.5 * measure.height
                + (index as f32 - 0.5 * line_count.saturating_sub(1) as f32) * line_height;
            let params = TextParams {
                font,
                font_size,
                font_scale: scale,
                font_scale_aspect: squeeze,
                advance_device_scale,
                hint_scale: advance_device_scale,
                color: style.fill,
                stroke_color: style.stroke,
                stroke_width: if zoom > 0.0 { style.border / zoom } else { 0.0 },
                stroke_miter_limit: style.stroke_miterlimit,
                stroke_line_cap: style.stroke_linecap,
                stroke_line_join: style.stroke_linejoin,
                ..Default::default()
            };
            draw_text_ex(line, left, baseline, params);
            max_width = max_width.max(measure.width * squeeze);
        }
        max_width / screen_width().max(1.0)
    }
}

fn is_lyric_style(name: &str) -> bool {
    matches!(
        name,
        "sing_lyricscurrent.svg" | "sing_lyricsnext.svg" | "sing_lyricshighlight.svg"
    )
}

fn decode_texture_file(
    path: &Path,
    svg_quality: f32,
    svg_options: &usvg::Options<'_>,
) -> Option<DecodedTexture> {
    let bytes = fs::read(path).ok()?;
    let (width, height, rgba) = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
    {
        let tree = usvg::Tree::from_data(&bytes, svg_options).ok()?;
        let natural = tree.size();
        let scale = svg_quality.min(3072.0 / natural.width().max(natural.height()));
        let width = (natural.width() * scale).ceil() as u16;
        let height = (natural.height() * scale).ceil() as u16;
        let mut pixmap = tiny_skia::Pixmap::new(u32::from(width), u32::from(height))?;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let mut rgba = pixmap.take();
        for [r, g, b, a] in rgba.as_chunks_mut::<4>().0 {
            let alpha = u32::from(*a);
            if (1..255).contains(&alpha) {
                let straighten = |component: u8| {
                    ((u32::from(component) * 255 + alpha / 2) / alpha).min(255) as u8
                };
                *r = straighten(*r);
                *g = straighten(*g);
                *b = straighten(*b);
            }
        }
        (width, height, rgba)
    } else {
        let mut reader = image::io::Reader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::io::Limits::default();
        limits.max_alloc = Some(256 * 1024 * 1024);
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        reader.limits(limits);
        let image = reader.decode().ok()?;
        let image = if image.width().max(image.height()) > 4096 {
            image.resize(4096, 4096, image::imageops::FilterType::Lanczos3)
        } else {
            image
        };
        (
            u16::try_from(image.width()).ok()?,
            u16::try_from(image.height()).ok()?,
            image.into_rgba8().into_raw(),
        )
    };
    Some((width, height, rgba))
}

pub fn screen_point(x: f32, y: f32) -> Vec2 {
    vec2(
        screen_width() * (0.5 + x),
        screen_height() * 0.5 + screen_width() * y,
    )
}

fn discover_backgrounds(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut backgrounds = BTreeSet::new();
    for path in paths {
        scan_background_directory(&path.join("backgrounds"), 0, &mut backgrounds);
    }
    backgrounds.into_iter().collect()
}

fn scan_background_directory(path: &Path, depth: usize, output: &mut BTreeSet<PathBuf>) {
    if depth >= 20 {
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_background_directory(&path, depth + 1, output);
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                matches!(
                    extension.to_ascii_lowercase().as_str(),
                    "png" | "jpeg" | "jpg" | "webp" | "svg"
                )
            })
        {
            output.insert(path);
        }
    }
}

pub fn bottom() -> f32 {
    0.5 * screen_height() / screen_width().max(1.0)
}

pub fn rectangle(rect: Rect, color: Color) {
    let point = screen_point(rect.x, rect.y);
    let scale = screen_width();
    draw_rectangle(point.x, point.y, rect.w * scale, rect.h * scale, color);
}

pub fn picture(texture: &Texture2D, rect: Rect, tint: Color) {
    picture_region(texture, rect, tint, None, false);
}

pub fn picture_region(
    texture: &Texture2D,
    rect: Rect,
    tint: Color,
    source: Option<Rect>,
    flip_y: bool,
) {
    let point = screen_point(rect.x, rect.y);
    draw_texture_ex(
        texture,
        point.x,
        point.y,
        tint,
        DrawTextureParams {
            dest_size: Some(vec2(rect.w * screen_width(), rect.h * screen_width())),
            source,
            flip_y,
            ..Default::default()
        },
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Typeface {
    Regular,
    Bold,
    Oblique,
    BoldOblique,
    Goblin,
    Mono,
    Rocker,
}

#[derive(Clone, Copy)]
struct TextStyle {
    point: (f32, f32),
    anchor: f32,
    size: f32,
    font: Typeface,
    bold: bool,
    fill: Color,
    stroke: Color,
    border: f32,
    stroke_miterlimit: f32,
    stroke_linecap: tiny_skia::LineCap,
    stroke_linejoin: tiny_skia::LineJoin,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            point: (0.0, 0.0),
            anchor: 0.5,
            size: 15.0,
            font: Typeface::Regular,
            bold: false,
            fill: WHITE,
            stroke: BLACK,
            border: 0.0,
            stroke_miterlimit: 4.0,
            stroke_linecap: tiny_skia::LineCap::Butt,
            stroke_linejoin: tiny_skia::LineJoin::Miter,
        }
    }
}

impl TextStyle {
    fn parse(svg: &str) -> Option<Self> {
        let document = roxmltree::Document::parse(svg).ok()?;
        let root = document.root_element();
        let text = root
            .descendants()
            .find(|node| node.tag_name().name() == "text")?;
        let css: BTreeMap<_, _> = text
            .attribute("style")
            .unwrap_or_default()
            .split(';')
            .filter_map(|part| part.split_once(':'))
            .map(|(key, value)| (key.trim(), value.trim()))
            .collect();
        let prop = |name| css.get(name).copied().or_else(|| text.attribute(name));
        let width = svg_number(root.attribute("width"), 1000.0).max(1.0);
        let height = svg_number(root.attribute("height"), 800.0);
        let x = svg_number(text.attribute("x"), width * 0.5);
        let y = svg_number(text.attribute("y"), height * 0.5);
        let bold = matches!(prop("font-weight"), Some("bold" | "bolder" | "700"));
        let oblique = matches!(prop("font-style"), Some("italic" | "oblique"));
        let font = prop("font-family")
            .unwrap_or_default()
            .split(',')
            .find_map(|name| match name.trim().trim_matches(['\'', '"']) {
                "NewRocker" | "New Rocker" => Some(Typeface::Rocker),
                "Goblin" | "Goblin One" => Some(Typeface::Goblin),
                "Droid Sans Mono" | "DroidSansMono" | "monospace" => Some(Typeface::Mono),
                _ => None,
            })
            .unwrap_or_else(|| match (bold, oblique) {
                (true, true) => Typeface::BoldOblique,
                (true, false) => Typeface::Bold,
                (false, true) => Typeface::Oblique,
                _ => Typeface::Regular,
            });
        Some(Self {
            point: (x / width - 0.5, (y - height * 0.5) / width),
            anchor: match prop("text-anchor") {
                Some("middle" | "center") => 0.5,
                Some("end") => 1.0,
                _ => 0.0,
            },
            size: svg_number(prop("font-size"), 15.0).floor(),
            font,
            bold,
            fill: svg_color(prop("fill"), svg_number(prop("fill-opacity"), 1.0), WHITE),
            stroke: svg_color(
                prop("stroke"),
                svg_number(prop("stroke-opacity"), 1.0),
                BLACK,
            ),
            border: svg_number(prop("stroke-width"), 0.0),
            stroke_miterlimit: svg_number(prop("stroke-miterlimit"), 4.0),
            stroke_linecap: match prop("stroke-linecap") {
                Some("round") => tiny_skia::LineCap::Round,
                Some("square") => tiny_skia::LineCap::Square,
                _ => tiny_skia::LineCap::Butt,
            },
            stroke_linejoin: match prop("stroke-linejoin") {
                Some("round") => tiny_skia::LineJoin::Round,
                Some("bevel") => tiny_skia::LineJoin::Bevel,
                Some("miter-clip") => tiny_skia::LineJoin::MiterClip,
                _ => tiny_skia::LineJoin::Miter,
            },
        })
    }
}

fn svg_number(raw: Option<&str>, fallback: f32) -> f32 {
    raw.and_then(|raw| raw.trim_end_matches("px").parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .unwrap_or(fallback)
}

fn svg_color(raw: Option<&str>, alpha: f32, color: Color) -> Color {
    if raw == Some("none") {
        return BLANK;
    }
    let hex = raw
        .and_then(|value| value.strip_prefix('#'))
        .and_then(|value| {
            let base = u32::from_str_radix(value, 16).ok()?;
            match value.len() {
                6 => Some(base),
                3 => {
                    let red = (base >> 8) * 17;
                    let green = ((base >> 4) & 0xF) * 17;
                    let blue = (base & 0xF) * 17;
                    Some((red << 16) | (green << 8) | blue)
                }
                _ => None,
            }
        });
    let base = hex.map_or(color, |value| {
        Color::from_rgba((value >> 16) as u8, (value >> 8) as u8, value as u8, 255)
    });
    Color::new(base.r, base.g, base.b, alpha.clamp(0.0, 1.0))
}

#[cfg(test)]
mod browser_texture_tests {
    use super::*;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    #[test]
    fn browser_texture_worker_preserves_request_order_and_caches_decode_errors() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("performous-browser-art-{nonce}"));
        fs::create_dir(&directory).unwrap();
        let first = directory.join("01.svg");
        let second = directory.join("02.svg");
        let broken = directory.join("03.svg");
        fs::write(
            &first,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="1"><rect width="2" height="1" fill="#ff0000"/></svg>"##,
        )
        .unwrap();
        fs::write(
            &second,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="3"><rect width="1" height="3" fill="#00ff00"/></svg>"##,
        )
        .unwrap();
        fs::write(&broken, "not an svg").unwrap();
        let mut loader = BrowserTextureLoader::new(1.0, usvg::Options::default());
        for path in [&first, &second, &broken] {
            loader.requests.try_send(path.clone()).unwrap();
            loader.pending.insert(path.clone());
            loader.cache.insert(
                path.clone(),
                Some(Texture2D::from_rgba8(1, 1, &[0, 0, 0, 255])),
            );
            let placeholder = loader.cache.get(path).unwrap().as_ref().unwrap();
            assert_eq!((placeholder.width(), placeholder.height()), (1.0, 1.0));
        }
        let request_order = [first.clone(), second.clone(), broken.clone()];
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut completed_order = Vec::new();
        while completed_order.len() < request_order.len() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(
                !remaining.is_zero(),
                "worker did not complete queued artwork"
            );
            let (path, decoded) = loader.finished.recv_timeout(remaining).unwrap();
            completed_order.push(path.clone());
            loader.pending.remove(&path);
            loader.ready.insert(path, decoded);
        }
        assert_eq!(completed_order, request_order);
        assert!(loader.ready.contains_key(&first));
        assert!(loader.ready.contains_key(&second));
        assert_eq!(loader.ready.get(&broken), Some(&None));

        let second_texture = loader.texture(&second).unwrap();
        assert_eq!(
            (second_texture.width(), second_texture.height()),
            (1.0, 3.0)
        );
        let first_texture = loader.texture(&first).unwrap();
        assert_eq!((first_texture.width(), first_texture.height()), (2.0, 1.0));
        assert!(loader.texture(&broken).is_none());
        assert!(loader.cache.get(&broken).is_some_and(Option::is_none));
        assert!(loader.pending.is_empty());
        assert!(loader.texture(&broken).is_none());
        assert!(loader.pending.is_empty());
        drop(loader);
        fs::remove_dir_all(directory).unwrap();
    }
}

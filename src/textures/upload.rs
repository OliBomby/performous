//! Storage and pixel transfer rules for the OpenGL texture adapter.
use super::ffi::{Format, Storage, Transfer};

// OpenGL pixel formats and element types. The adapter passes the values
// directly to glTexImage2D and glTexSubImage2D.
const RGB: u32 = 0x1907;
const RGBA: u32 = 0x1908;
const BGR: u32 = 0x80e0;
const BGRA: u32 = 0x80e1;
const UNSIGNED_BYTE: u32 = 0x1401;
const UNSIGNED_INT_8_8_8_8: u32 = 0x8035;
const MAX_LEVEL: u8 = 4;

/// Movie quads span the canvas width and keep the padded image aspect.
/// Round the reduction up so the nearest mip selection always has both
/// candidate levels. Stereo can halve the height of each eye's viewport.
pub fn video_levels(width: u32, screen_width: f32, stereo: bool) -> u8 {
    if stereo || !screen_width.is_finite() || screen_width < 1. {
        return MAX_LEVEL;
    }
    let mut span = screen_width.floor();
    let mut level = 0;
    while span < width as f32 && level < MAX_LEVEL {
        span *= 2.;
        level += 1;
    }
    level
}

impl Storage {
    pub fn upload(
        &mut self,
        width: u32,
        height: u32,
        format: Format,
        premultiplied: bool,
        levels: u8,
    ) -> Result<Transfer, &'static str> {
        let (channels, element, swap) = match format {
            Format::Rgb => (RGB, UNSIGNED_BYTE, false),
            Format::Bgr => (BGR, UNSIGNED_BYTE, true),
            Format::Rgba => (RGBA, UNSIGNED_BYTE, false),
            Format::Argb => (BGRA, UNSIGNED_INT_8_8_8_8, true),
            _ => return Err("Unknown pixel format"),
        };
        let reuse = width != 0
            && height != 0
            && self.width == width
            && self.height == height
            && self.premultiplied == premultiplied;
        *self = Self {
            width,
            height,
            premultiplied,
            levels: levels.min(MAX_LEVEL),
        };
        Ok(Transfer {
            channels,
            element,
            swap,
            reuse,
        })
    }

    /// Resizing a window during a pause can require more levels without
    /// another decoded frame. A larger window can use the current chain.
    pub fn extend_levels(&mut self, levels: u8) -> bool {
        let levels = levels.min(MAX_LEVEL);
        if self.width == 0 || self.height == 0 || levels <= self.levels {
            return false;
        }
        self.levels = levels;
        true
    }
}

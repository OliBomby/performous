//! Storage and pixel transfer rules for the OpenGL texture adapter.
use super::ffi::{Format, Raster, Storage, Transfer};
use crate::image::MAX_DIMENSION;

impl Raster {
    pub fn jpeg_rows(&mut self, width: u32, height: u32) -> Result<usize, String> {
        self.resize(width, height)?;
        self.format = Format::Rgb;
        Ok(crate::image::ffi::Size { width, height }.rgb_stride())
    }

    /// JPEG writes padded RGB rows, still images and Cairo need four
    /// bytes per pixel. A failed resize leaves the previous image intact.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(format!("Image too large: {width}x{height}"));
        }
        super::resize_pixels(&mut self.pixels, width as usize * height as usize * 4)?;
        self.width = width;
        self.height = height;
        self.aspect = width as f32 / height as f32;
        Ok(())
    }
}

/// Black RGB texel with the same four-byte row alignment as decoded JPEGs.
pub fn placeholder() -> Raster {
    Raster {
        format: Format::Rgb,
        width: 1,
        height: 1,
        aspect: 1.0,
        pixels: vec![0; 4],
        ..Raster::default()
    }
}

pub fn text_raster(width: f64, height: f64) -> Result<Raster, String> {
    let valid = 0.0..f64::from(MAX_DIMENSION + 1);
    if !valid.contains(&width) || !valid.contains(&height) {
        return Err("Invalid text bitmap dimensions".into());
    }
    let mut image = Raster {
        format: Format::Argb,
        ..Default::default()
    };
    image.resize(width as u32, height as u32)?;
    Ok(image)
}

// OpenGL pixel formats and element types. The adapter passes the values
// directly to glTexImage2D and glTexSubImage2D.
const RGB: u32 = 0x1907;
const RGBA: u32 = 0x1908;
const SRGB_ALPHA: i32 = 0x8c42;
const BGR: u32 = 0x80e0;
const BGRA: u32 = 0x80e1;
const UNSIGNED_BYTE: u32 = 0x1401;
const UNSIGNED_INT_8_8_8_8: u32 = 0x8035;
const NEAREST: i32 = 0x2600;
const LINEAR: i32 = 0x2601;
const LINEAR_MIPMAP_NEAREST: i32 = 0x2701;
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
    /// Use the decoded dimensions for storage and the source aspect for
    /// drawing. A padded row must not stretch the image on screen.
    pub fn transfer(
        &mut self,
        frame: &Raster,
        premultiplied: bool,
        levels: u8,
        dimensions: &mut super::ffi::Layout,
    ) -> Result<Transfer, &'static str> {
        let transfer = self.upload(
            frame.width,
            frame.height,
            frame.format,
            premultiplied,
            levels,
        )?;
        *dimensions = *super::layout(frame.aspect).fixed_width(1.);
        Ok(transfer)
    }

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
        // Filter and mip settings live on the texture, whereas byte order
        // belongs to the individual upload. A resized window may change the
        // mip limit even while we reuse the same base image.
        let levels = if premultiplied {
            0
        } else {
            levels.min(MAX_LEVEL)
        };
        let configure = !reuse || self.levels != levels;
        *self = Self {
            width,
            height,
            premultiplied,
            levels,
        };
        // Only direct Cairo text is premultiplied and linear. Cached SVGs
        // follow the same sRGB path as other queued images and movies.
        Ok(Transfer {
            internal_format: if premultiplied {
                RGBA as i32
            } else {
                SRGB_ALPHA
            },
            set_max_level: configure && !premultiplied,
            channels,
            element,
            swap,
            reuse,
            configure,
            min_filter: if premultiplied {
                LINEAR
            } else {
                LINEAR_MIPMAP_NEAREST
            },
            mag_filter: if premultiplied { NEAREST } else { LINEAR },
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_surface_uses_truncated_dimensions_and_native_cairo_format() {
        let bitmap = text_raster(9.999, 5.).unwrap();
        assert_eq!((bitmap.width, bitmap.height), (9, 5));
        assert_eq!(bitmap.format, Format::Argb);
        assert_eq!(bitmap.aspect, 9. / 5.);
        assert_eq!(bitmap.pixels, vec![0; 180]);
        for bad in [-0.1, f64::NAN, f64::INFINITY, 16385.] {
            assert!(text_raster(bad, 1.).is_err());
            assert!(text_raster(1., bad).is_err());
        }
        assert_eq!(text_raster(16384.9, 0.).unwrap().width, 16384);
    }

    #[test]
    fn jpeg_rows_use_the_gl_rgb_alignment_within_the_raster_allocation() {
        let mut raster = Raster::default();
        for (width, stride) in [(1, 4), (2, 8), (3, 12), (4, 12), (5, 16), (641, 1924)] {
            assert_eq!(raster.jpeg_rows(width, 3).unwrap(), stride);
            assert_eq!(raster.format, Format::Rgb);
            assert_eq!(raster.pixels.len(), width as usize * 3 * 4);
            assert!(stride * 3 <= raster.pixels.len());
        }
    }

    #[test]
    fn growing_a_raster_preserves_pixels_and_rejects_oversize_before_mutation() {
        let mut bitmap = Raster::default();
        bitmap.resize(1, 1).unwrap();
        bitmap.pixels[0] = 45;
        bitmap.resize(2, 1).unwrap();
        assert_eq!(
            bitmap.resize(32768, 32769).unwrap_err(),
            "Image too large: 32768x32769"
        );
        assert_eq!(bitmap.pixels, [45, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(bitmap.aspect, 2.);
    }
}

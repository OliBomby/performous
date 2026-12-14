use performous_core::image::{
    crop,
    ffi::{Area, Kind, Size},
    identify, mime, open_png, rgba_from_bgra, svg_size,
};
use png::{BitDepth, ColorType};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Temp {
        static ID: AtomicUsize = AtomicUsize::new(0);
        Temp(std::env::temp_dir().join(format!(
            "performous-image-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        )))
    }
    fn name(&self) -> &[u8] {
        self.0.as_os_str().as_encoded_bytes()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn signatures_require_twelve_bytes_and_svg_can_span_reads() {
    let file = Temp::new();
    assert_eq!(identify(file.name()), Kind::Unknown);
    for (header, kind) in [
        (b"\xff\xd8".as_slice(), Kind::Jpeg),
        (b"\x89PNG\r\n\x1a\n", Kind::Png),
        (b"RIFF1234WEBP", Kind::Webp),
        (b"RIFF1234WAVE", Kind::Unknown),
        (b"GIF87a", Kind::Gif),
        (b"GIF89a", Kind::Gif),
        (b"BM", Kind::Bmp),
        (&[0, 0, 1, 0], Kind::Icon),
    ] {
        let mut bytes = header.to_vec();
        bytes.resize(12, 0);
        fs::write(&file.0, &bytes).unwrap();
        assert_eq!(identify(file.name()), kind);
        fs::write(&file.0, &bytes[..11]).unwrap();
        assert_eq!(identify(file.name()), Kind::Unknown);
    }
    for pad in [0, 9, 10, 11, 8198, 8200, 8201, 90000] {
        let mut data = vec![b' '; pad];
        data.extend_from_slice(b"<svg width=\"4\"/>");
        fs::write(&file.0, data).unwrap();
        assert_eq!(identify(file.name()), Kind::Svg);
    }
    assert_eq!(mime(Kind::Jpeg), "image/jpg");
    assert_eq!(mime(Kind::Unknown), "application/octet-stream");
}

fn encode(color: ColorType, depth: BitDepth, data: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut result, 3, 1);
        enc.set_color(color);
        enc.set_depth(depth);
        if color == ColorType::Indexed {
            enc.set_palette([9, 8, 7, 6, 5, 4, 3, 2, 1].as_slice());
            enc.set_trns([128, 0].as_slice());
        }
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(data).unwrap();
    }
    result
}

#[test]
fn expands_palette_grayscale_and_rgb_without_premultiplying_and_strips_low_bits() {
    let file = Temp::new();
    for (color, depth, input, expected) in [
        (
            ColorType::Indexed,
            BitDepth::Two,
            [0b00011000].as_slice(),
            [9, 8, 7, 128, 6, 5, 4, 0, 3, 2, 1, 255],
        ),
        (
            ColorType::Grayscale,
            BitDepth::Two,
            &[0b00101100],
            [0, 0, 0, 255, 170, 170, 170, 255, 255, 255, 255, 255],
        ),
        (
            ColorType::GrayscaleAlpha,
            BitDepth::Eight,
            &[1, 2, 3, 4, 5, 6],
            [1, 1, 1, 2, 3, 3, 3, 4, 5, 5, 5, 6],
        ),
        (
            ColorType::Rgb,
            BitDepth::Eight,
            &[1, 2, 3, 4, 5, 6, 7, 8, 9],
            [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255],
        ),
        (
            ColorType::Rgba,
            BitDepth::Sixteen,
            &[
                1, 9, 2, 9, 3, 9, 4, 9, 5, 9, 6, 9, 7, 9, 8, 9, 9, 9, 10, 9, 11, 9, 12, 9,
            ],
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
        ),
    ] {
        fs::write(&file.0, encode(color, depth, input)).unwrap();
        let mut png = open_png(file.name()).unwrap();
        assert_eq!(
            png.size(),
            Size {
                width: 3,
                height: 1
            }
        );
        assert!(png.decode(&mut [0; 11]).is_err());
        let mut pixels = [0; 12];
        png.decode(&mut pixels).unwrap();
        assert_eq!(pixels, expected);
    }
}

#[test]
fn incomplete_png_data_cannot_supply_a_frame() {
    let bytes = encode(
        ColorType::Rgb,
        BitDepth::Eight,
        &[1, 2, 3, 4, 5, 6, 7, 8, 9],
    );
    let file = Temp::new();
    for len in 0..bytes.len() - 17 {
        fs::write(&file.0, &bytes[..len]).unwrap();
        assert!(
            open_png(file.name())
                .and_then(|mut png| png.decode(&mut [0; 12]))
                .is_err()
        );
    }
}

#[test]
fn svg_scaling_and_channel_conversion_match_cairo_layout() {
    let size = svg_size(3., 7., 1.5, true).unwrap();
    assert_eq!(
        size,
        Size {
            width: 5,
            height: 11
        }
    );
    assert_eq!(
        svg_size(3., 7., 1.5, false).unwrap(),
        Size {
            width: 4,
            height: 10
        }
    );
    for value in [f64::NAN, f64::INFINITY, 0., -1., 16385.] {
        assert!(svg_size(1., value, 1., true).is_err());
    }
    let mut pixels = [0, 1, 2, 3, 4, 5, 6, 7];
    rgba_from_bgra(&mut pixels);
    assert_eq!(pixels, [2, 1, 0, 3, 6, 5, 4, 7]);
}

#[test]
fn crop_moves_overlapping_rows_in_place_and_rejects_bad_extents_before_writing() {
    let size = Size {
        width: 4,
        height: 3,
    };
    let area = Area {
        x: 1,
        y: 0,
        width: 3,
        height: 3,
    };
    for channels in [3, 4] {
        let mut data = (0..12 * channels).collect::<Vec<_>>();
        let original = data.clone();
        assert!(!crop(
            &mut data,
            size,
            Area {
                x: u32::MAX,
                ..area
            },
            channels
        ));
        assert!(!crop(
            &mut data,
            size,
            Area {
                height: u32::MAX,
                ..area
            },
            channels
        ));
        assert!(!crop(&mut data[..3], size, area, channels));
        assert_eq!(data, original);
        assert!(crop(&mut data, size, area, channels));
        let stride = usize::from(channels);
        for row in 0..3 {
            assert_eq!(
                data[row * 3 * stride..(row + 1) * 3 * stride],
                original[(row * 4 + 1) * stride..(row + 1) * 4 * stride]
            );
        }
    }
}

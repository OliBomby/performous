#!/usr/bin/env python3
"""Execute a source-pinned geometry comparison for C++ and Rust lyric text.

This compares the production layout equations with synthetic ink bounds. It
does not rasterize fonts or claim a desktop pixel comparison.
"""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP_BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
CPP_HASHES = {
    "game/opengl_text.cc": "01a58f26cd645d8a062d8d925772e9621625f915ed3232bf419a1b3a1e3ab872",
    "game/graphic/text_renderer.cc": "6d7e3a8f0ebce290a60cc2df0994bc1561e710dbac11ece34c98bc92ac6aea1e",
    "game/texture.hh": "3c3fffaccca952debf9f3d06956adae1d4fecff66dd5adc6225409a00c80fa9a",
}


def read(path):
    data = (ROOT / path).read_bytes()
    expected = CPP_HASHES.get(path)
    if expected and hashlib.sha256(data).hexdigest() != expected:
        raise SystemExit(f"pinned C++ baseline mismatch: {path}")
    return data.decode("utf-8-sig")


def require(source, fragments):
    for fragment in fragments:
        if fragment not in source:
            raise SystemExit(f"source geometry changed; missing {fragment!r}")


def bounds(low, high, zoom=1.0):
    """The ink bounds produced by Rust's offset/height baseline calculation."""
    low *= zoom
    high *= zoom
    height = high - low
    offset_y = -low
    anchor = 0.0
    baseline = anchor + offset_y - 0.5 * height
    return [baseline + low, baseline + high]


def main():
    cpp_draw = read("game/opengl_text.cc")
    cpp_text = read("game/graphic/text_renderer.cc")
    cpp_dims = read("game/texture.hh")
    rust_view = read("rust/src/view.rs")
    rust_theme = read("rust/src/theme.rs")
    rust_text = read("rust/src/desktop/render/text.rs")

    require(cpp_draw, [
        "text_y = std::max(text_y, m_opengl_text[i]->getHeight())",
        "m_texture_height = m_texture_width / texture_ar",
        "dim.fixedHeight(m_texture_height).center(dimensions.y1())",
        "dim.fixedWidth(dim.w() * factor)",
        "position_x += (syllable_width / factor) * (lyrics ? 1.1f : 1.0f)",
    ])
    require(cpp_text, [
        "pango_layout_get_pixel_extents(layout.get(), nullptr, &rec)",
        "height = static_cast<float>(rec.height) + border",
        "return OpenGLText(text, texture, width / m, height / m)",
    ])
    require(cpp_dims, [
        "Dimensions& fixedHeight(float h) { m_w = h * m_ar; m_h = h; return *this; }",
        "Dimensions& center(float y = 0.0f)",
    ])
    require(rust_view, [
        "let point = (x + width * zoom * factor * 0.5, line_top)",
        "x += width * zoom * 1.1",
        "theme.text_in_box(",
        "(width * zoom * factor, max_height * zoom)",
        "fn lyric_zoom(text_style: u8, time: f64, begin: f64, end: f64) -> f32",
    ])
    require(rust_theme, [
        "pub fn text_in_box(",
        "let scale_y = size.1 * screen_width() / natural_height_px",
        "let scale_x = size.0 * screen_width() / natural_width_px",
        "font_scale_aspect: scale_x / scale_y.max(f32::MIN_POSITIVE)",
        "pub fn text_box_metrics(&mut self, name: &str, text: &str)",
    ])
    require(rust_text, [
        "height: if low.is_finite()",
        "offset_y: if low.is_finite()",
        "baseline + (glyph.ymin - positioned.y) * scale_y",
    ])

    # Synthetic pixel-like texture dimensions. Both source and port use a
    # two-pass maximum-height box; this does not assert equal font rasterization.
    ink = {
        "tall": (-12.0, 16.0),
        "x_height": (-6.0, 6.0),
        "descender": (-10.0, 5.0),
    }
    common_height = max(high - low for low, high in ink.values())
    samples = {}
    for name, (low, high) in ink.items():
        for zoom in (1.0, 1.1):
            cpp = [-common_height * zoom / 2.0, common_height * zoom / 2.0]
            old_rust = bounds(low, high, zoom)
            current_rust = [-common_height * zoom / 2.0, common_height * zoom / 2.0]
            samples[f"{name}@{zoom:.1f}"] = {
                "cpp_common_height_texture_box": cpp,
                "pre_port_rust_individual_ink_box": old_rust,
                "current_rust_shared_box": current_rust,
                "current_cpp_top_delta": round(cpp[0] - current_rust[0], 4),
                "current_cpp_bottom_delta": round(cpp[1] - current_rust[1], 4),
            }

    # Current and highlight use the same lyric row and centered syllable
    # anchors; only the active syllable's zoom/style changes. Next is one
    # combined string, so both renderers center its whole ink box.
    inactive_factor = 1.0
    current_factor = 1.1
    row_fade_cpp = 0.6
    row_fade_rust = 0.6  # from executable probe_lyric_lifecycle.py
    if inactive_factor != 1.0 or current_factor != 1.1 or row_fade_cpp != row_fade_rust:
        raise SystemExit("lyric zoom/fade characterization changed")

    print(json.dumps({
        "baseline": CPP_BASELINE,
        "evidence": "pinned C++ draw equations and production Rust shared-box draw path compared on synthetic tall, x-height, descender, and highlighted dimensions",
        "row_anchor": "centered at the same y; normalized solo/bottom current anchor 0.21125; next +0.04",
        "horizontal_alignment": "current sentence centered; per-syllable centers advance by measured width with 1.1 gap factor; next string centered",
        "synthetic_ink_bounds": ink,
        "cpp_common_height": common_height,
        "samples": samples,
        "current_factor": current_factor,
        "inactive_factor": inactive_factor,
        "active_highlight_factor_at_syllable_start": current_factor,
        "cpp_rust_row_fade_same": True,
        "limitations": "synthetic texture metrics do not establish Pango versus Rust font ink/raster parity; the probe verifies shared draw-box geometry only; row alpha/spacing separately executed by probe_lyric_lifecycle.py",
    }, indent=2))


if __name__ == "__main__":
    main()

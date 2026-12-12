#!/usr/bin/env python3
"""Observe pinned C++ lyric texture sizing from Pango logical rectangles.

This is a source-side characterization, not a claim that Rust font rasterization
matches Pango. Production passes a null ink pointer and uses the distinct
logical rectangle returned by Pango for texture dimensions.
"""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP_BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
SOURCE_SHA256 = "6d7e3a8f0ebce290a60cc2df0994bc1561e710dbac11ece34c98bc92ac6aea1e"
FIXTURE = ROOT / "testing/desktop-parity/singing/lyric-font-resolution.expected.json"
SOURCE = ROOT / "game/graphic/text_renderer.cc"
RUST_TEXT = ROOT / "rust/src/desktop/render/text.rs"
RUST_THEME = ROOT / "rust/src/theme.rs"


def main():
    source = SOURCE.read_bytes()
    if hashlib.sha256(source).hexdigest() != SOURCE_SHA256:
        raise SystemExit("pinned C++ TextRenderer source changed")
    text = source.decode("utf-8-sig")
    for fragment in (
        "pango_layout_get_pixel_extents(layout.get(), nullptr, &rec)",
        "width = static_cast<float>(rec.width) + border",
        "height = static_cast<float>(rec.height) + border",
        "auto border = style.stroke_width * m",
        "cairo_move_to(dc.get(), 0.5f * border, 0.5f * border)",
        "return OpenGLText(text, texture, width / m, height / m)",
    ):
        if fragment not in text:
            raise SystemExit(f"pinned C++ texture-box formula changed: missing {fragment!r}")

    fixture = json.loads(FIXTURE.read_text())
    if fixture["baseline"] != CPP_BASELINE:
        raise SystemExit("Pango capture is from a different C++ baseline")
    multiplier = fixture["cpp_theme_style"]["quality_multiplier"]
    stroke_px = 3 * multiplier
    rust_text = RUST_TEXT.read_text()
    rust_theme = RUST_THEME.read_text()
    for fragment in (
        "width: width * font_scale",
        "(high - low) * font_scale",
        "offset_y: if low.is_finite()",
    ):
        if fragment not in rust_text:
            raise SystemExit(f"Rust measurement changed; missing {fragment!r}")
    if "measure_text(text, font, size, 1.0)" not in rust_theme:
        raise SystemExit("Rust theme no longer measures lyrics at the parsed font size")
    observed = {}
    for row in fixture["cpp_actual_measurements"]:
        x, y, width, height = row["pixel_logical_rect_scaled3"]
        texture_pixels = [width + stroke_px, height + stroke_px]
        texture = [dimension / multiplier for dimension in texture_pixels]
        observed[row["text"]] = {
            "pixel_logical_rect": [x, y, width, height],
            "pixel_ink_rect": row["pixel_ink_rect_scaled3"],
            "stroke_border_px": stroke_px,
            "texture_theme_size": texture,
            "texture_surface_pixels": texture_pixels,
            "logical_advance_px": row["logical_advance_40px"],
            "layout_baseline_scaled3": row["layout_baseline_scaled3"],
            "layout_baseline_after_cairo_origin_scaled3": row["layout_baseline_scaled3"] + stroke_px / 2,
            "cairo_raster_ink": row["raster_ink_scaled3"],
        }

    space = observed[" "]
    if space["texture_theme_size"] != [15.0, 160 / 3] or space["logical_advance_px"] != 12:
        raise SystemExit("captured whitespace texture/advance observation changed")
    print(json.dumps({
        "baseline": CPP_BASELINE,
        "source_sha256": SOURCE_SHA256,
        "comparison": "C++ Pango integer pixel logical rectangle (not ink) + scaled stroke border, divided by quality multiplier",
        "measurements": observed,
        "rust_current_measurement": "advance width and per-string glyph-union height; no fixed logical line box or stroke border",
        "rust_current_inputs": {"theme_font_size_px": 40, "font_family": "Goblin", "weight": "bold", "measure_scale": 1.0, "font_size_rounding": "round then clamp to 1..192 then u16", "stroke_width_applied_to_metrics": False},
        "limitations": "The Pango baseline is captured for reference; C++ positions the layout at half-border in the texture and centers the returned texture box. This observer does not claim Rust metric or raster parity.",
    }, indent=2))


if __name__ == "__main__":
    main()

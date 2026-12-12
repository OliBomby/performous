#!/usr/bin/env python3
"""Observe the pinned C++ lyric texture box formula against its captured data.

This is a source-side characterization, not a claim that Rust font rasterization
matches Pango. It keeps the currently known production seam executable while
the Rust renderer lacks Pango's integer ink rectangle and baseline.
"""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP_BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
SOURCE_SHA256 = "6d7e3a8f0ebce290a60cc2df0994bc1561e710dbac11ece34c98bc92ac6aea1e"
FIXTURE = ROOT / "testing/desktop-parity/singing/lyric-font-resolution.expected.json"
SOURCE = ROOT / "game/graphic/text_renderer.cc"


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
    observed = {}
    for row in fixture["cpp_actual_measurements"]:
        x, y, width, height = row["pixel_extents_scaled3"]
        texture = [(width + stroke_px) / multiplier, (height + stroke_px) / multiplier]
        observed[row["text"]] = {
            "pixel_ink_rect": [x, y, width, height],
            "stroke_border_px": stroke_px,
            "texture_theme_size": texture,
            "logical_advance_px": row["logical_advance_40px"],
            "cairo_raster_ink": row["raster_ink_scaled3"],
        }

    space = observed[" "]
    if space["texture_theme_size"] != [14 / 3, 14 / 3] or space["logical_advance_px"] != 12:
        raise SystemExit("captured whitespace texture/advance observation changed")
    print(json.dumps({
        "baseline": CPP_BASELINE,
        "source_sha256": SOURCE_SHA256,
        "comparison": "C++ Pango integer pixel ink rectangle + scaled stroke border, divided by quality multiplier",
        "measurements": observed,
        "limitations": "Rust safely exposes advance and unhinted glyph-union metrics, not Pango's resolved integer pixel ink rectangle/baseline. This observer preserves C++ evidence; it does not claim Rust metric or raster parity.",
    }, indent=2))


if __name__ == "__main__":
    main()

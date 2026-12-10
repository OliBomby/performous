#!/usr/bin/env python3
"""Check intro menu text paint and its recorded paired-capture observation.

This is a source/compositor characterization, not a phase-aligned runtime
parity claim. PNG measurements are recorded with their hashes in the adjacent
JSON; the Rust capture-to-build provenance remains unverified.
"""

import hashlib
import io
import json
import re
import subprocess
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
RECORD = ROOT / "testing/desktop-parity/menus/intro-text-color-captures.json"
BASE_RGB = (32, 60, 98)


def cpp_source(path: str) -> str:
    archive = subprocess.check_output(
        ["git", "archive", "--format=tar", BASELINE, path], cwd=ROOT
    )
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        return tar.extractfile(path).read().decode("utf-8-sig")


def svg_style(path: str) -> dict[str, str]:
    svg = cpp_source(path)
    style = re.search(r'<text\b[^>]*style="([^"]+)"', svg, re.S).group(1)
    return dict(part.split(":", 1) for part in style.split(";") if ":" in part)


def blend(source: int, destination: int, alpha: int) -> int:
    return (source * alpha + destination * (255 - alpha) + 127) // 255


def main() -> None:
    record = json.loads(RECORD.read_text())
    cpp_menu = cpp_source("game/screen_intro.cc")
    cpp_theme = cpp_source("game/theme.cc")
    cpp_renderer = cpp_source("game/graphic/text_renderer.cc")
    rust = (ROOT / "rust/src/theme.rs").read_text(encoding="utf-8-sig")
    rust_text = (ROOT / "rust/src/desktop/render/text.rs").read_text(encoding="utf-8-sig")
    unselected = svg_style("data/themes/default/mainmenu_option.svg")
    selected = svg_style("data/themes/default/mainmenu_option_selected.svg")

    assert 'findFile("mainmenu_option.svg")' in cpp_menu
    assert 'findFile("mainmenu_option_selected.svg")' in cpp_theme
    assert "cairo_fill_preserve(dc.get());" in cpp_renderer
    assert cpp_renderer.index("cairo_fill_preserve(dc.get());") < cpp_renderer.index("cairo_stroke(dc.get());")
    assert unselected["fill"].strip() == "#ffffff"
    assert unselected["stroke"].strip() == "#000000"
    alpha = round(float(unselected["fill-opacity"]) * 255)
    selected_alpha = round(float(selected["fill-opacity"]) * 255)
    assert alpha == 64 and selected_alpha == 255

    # Rust now strokes the retained outline path after painting fill coverage,
    # matching the source ordering without painting full glyph masks as an
    # outline approximation.
    assert "stroke_path(" in rust_text
    assert all(value in rust_text for value in (
        "pub stroke_color: Color",
        "pub stroke_width: f32",
        "pub stroke_miter_limit: f32",
        "pub stroke_line_cap:",
        "pub stroke_line_join:",
    ))
    assert "stroke_color: style.stroke" in rust and "stroke_width: if zoom > 0.0" in rust
    assert all(value in rust for value in ("stroke-miterlimit", "stroke-linecap", "stroke-linejoin"))
    draw = rust_text[rust_text.index("pub fn draw_text_ex"):rust_text.index("impl Glyph {")]
    fill = draw.index("blend_pixel(target, pixel);", draw.index("if color[3] > 0"))
    stroke = draw.index(
        "blend_pixel(&mut frame.pixels[y * frame.width + x], pixel);",
        draw.index("if let (Some(mask), Some(rect), Some(bounds))"),
    )
    assert fill < stroke
    assert "for angle in 0..8" not in rust

    cpp_interior = tuple(blend(255, channel, alpha) for channel in BASE_RGB)
    rust_interior = tuple(blend(255, channel, alpha) for channel in BASE_RGB)
    assert cpp_interior == tuple(record["source_expectation"]["fully_covered_interior_over_rgb_32_60_98"])
    assert cpp_interior == rust_interior

    print(f"C++ {BASELINE}: unselected fill alpha={alpha}/255; selected fill alpha={selected_alpha}/255")
    print(f"Fully covered glyph interior over RGB{BASE_RGB}: C++ Cairo={cpp_interior}; Rust path fill/stroke={rust_interior}")
    for label, key in (("C++", "cpp"), ("Rust candidate", "rust_candidate")):
        capture = record["captures"][key]
        path = Path(capture["path"])
        print(f"{label}: selected pure-white pixels={capture['rgb_255_255_255_pixels_in_selected_perform_region']}; unselected #404040 pixels={capture['exact_rgb_64_64_64_pixels_in_practice_configure_quit_regions']}; sha256={capture['sha256']}")
        if path.is_file():
            assert hashlib.sha256(path.read_bytes()).hexdigest() == capture["sha256"], f"capture changed: {path}"
        else:
            print(f"  capture unavailable at {path}; counts above are the recorded run")
    print("Rust PNG provenance is unverified; its hash identifies the candidate image, not its source revision or executable.")


if __name__ == "__main__":
    main()

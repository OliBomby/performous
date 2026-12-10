#!/usr/bin/env python3
"""Compare pinned C++ song-info anchor/style with the current Rust draw call.

This is a source/component characterization, not a rendered desktop or
glyph-raster differential. It deliberately exits nonzero while Rust differs.
"""
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE.parent / "playback/song-title/anchor.json"
PROVENANCE = ROOT / "testing/desktop-parity/source-provenance.json"


def pinned(path: str) -> str:
    raw = (ROOT / path).read_bytes()
    expected = json.loads(PROVENANCE.read_text())["files"][path]
    digest = hashlib.sha256(raw).hexdigest()
    if digest != expected:
        raise RuntimeError(f"{path} provenance mismatch: {digest}, expected {expected}")
    return raw.decode("utf-8-sig")


def main() -> None:
    expected = json.loads(FIXTURE.read_text())
    assert expected["baseline"] == BASELINE
    cpp = pinned("game/screen_sing.cc")
    svg_text = pinned("data/themes/default/sing-songinfo.svg")
    rust = (ROOT / "rust/src/view.rs").read_text()
    theme_rs = (ROOT / "rust/src/theme.rs").read_text()

    assert "theme->songinfo.dimensions.screenBottom(-0.01f);" in cpp
    assert "theme->songinfo.draw(window, songinfo);" in cpp
    match = re.search(r'theme\.text\(\s*"sing-songinfo\.svg",\s*&format!\("\{\} - \{\}", game\.song\.artist, game\.song\.title\),\s*Some\(\(([^,]+),\s*bottom\(\) - 0\.01\)\)', rust)
    if not match:
        raise RuntimeError("could not extract singing song-info draw point from Rust view.rs")
    rust_x = float(match.group(1).strip().rstrip("f"))

    root = ET.fromstring(svg_text)
    text = next(node for node in root.iter() if node.tag.endswith("}text"))
    props = dict(part.strip().split(":", 1) for part in text.attrib["style"].split(";") if ":" in part)
    svg_x = float(text.attrib["x"])
    svg_width = float(root.attrib["width"])
    cpp_x = svg_x / svg_width - 0.5
    svg_anchor = props["text-anchor"]
    svg_family = props["font-family"].strip("'")
    svg_weight = props["font-weight"]
    svg_size = float(props["font-size"].removesuffix("px"))
    parsed_typeface = "Mono" if svg_family == "Droid Sans Mono" else "unknown"
    parsed_size = int(svg_size // 1)

    recorded = expected["cpp"]
    assert abs(recorded["svg_x_anchor"] - cpp_x) < 1e-10
    assert abs(recorded["svg_x"] - svg_x) < 1e-10
    assert recorded["text_anchor"] == svg_anchor
    assert recorded["font_family"] == svg_family
    assert recorded["font_weight"] == svg_weight
    assert abs(recorded["font_size_px"] - svg_size) < 1e-10
    assert expected["rust"]["draw_x"] == rust_x
    assert expected["rust"]["parsed_typeface"] == parsed_typeface
    assert expected["rust"]["parsed_font_size_px"] == parsed_size

    observed = {
        "baseline": BASELINE,
        "cpp_anchor": cpp_x,
        "rust_anchor": rust_x,
        "anchor_delta_screen_widths": rust_x - cpp_x,
        "svg_text_anchor": svg_anchor,
        "svg_font_family": svg_family,
        "svg_font_weight": svg_weight,
        "svg_font_size_px": svg_size,
        "rust_parsed_typeface": parsed_typeface,
        "rust_parsed_font_size_px": parsed_size,
        "location_matches": abs(rust_x - cpp_x) < 1e-6,
        "style_selection_matches": parsed_typeface == "Mono" and svg_weight == "bold" and parsed_size == svg_size,
        "glyph_raster_compared": False,
    }
    print(json.dumps(observed, indent=2))
    if not observed["location_matches"] or not observed["style_selection_matches"]:
        raise SystemExit("RED: singing song-title anchor/style differs from pinned C++ source; glyph raster was not compared")


if __name__ == "__main__":
    main()

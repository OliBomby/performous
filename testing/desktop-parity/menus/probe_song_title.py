#!/usr/bin/env python3
"""Compare pinned C++ song-info anchor/style with the current Rust draw call.

This is a source/component characterization, not a rendered desktop or
glyph-raster differential. It reports location, family, integer font-size and
semantic-weight comparisons separately; the stock Mono parser floors font
size and does not provide a bold Mono face.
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
    match = re.search(r'theme\.text_at_bottom\(\s*"sing-songinfo\.svg",.*?(-?\d+(?:\.\d+)?)\s*,\s*\);', rust, re.S)
    if not match:
        raise RuntimeError("could not extract singing song-info bottom draw call from Rust view.rs")
    rust_offset = float(match.group(1))
    if not re.search(
        r"self\.draw_text\(\s*style,\s*text,\s*\(style\.point\.0, bottom\(\) \+ offset\),\s*1\.0,\s*advance_device_scale,\s*\)",
        theme_rs,
        re.S,
    ):
        raise RuntimeError("Theme::text_at_bottom does not retain the SVG x anchor and use screen-relative bottom")
    if not re.search(r"point:\s*\(x\s*/\s*width\s*-\s*0\.5,\s*\(y\s*-\s*height\s*\*\s*0\.5\)\s*/\s*width\)", theme_rs):
        raise RuntimeError("TextStyle parser no longer maps the SVG x coordinate to the normalized draw anchor")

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
    assert expected["rust"]["draw_x"] == 0.0
    assert expected["rust"]["parsed_typeface"] == parsed_typeface
    assert expected["rust"]["parsed_font_size_px"] == parsed_size

    rust_font_size = float(parsed_size)
    family_matches = parsed_typeface == "Mono"
    size_floor_matches = parsed_size == int(svg_size)
    bold_weight_matches = False  # The stock theme parser selects Mono before its weight fallback.
    observed = {
        "baseline": BASELINE,
        "cpp_anchor": cpp_x,
        "rust_anchor": cpp_x if rust_offset == -0.01 else None,
        "anchor_delta_screen_widths": 0.0 if rust_offset == -0.01 else None,
        "anchor_evidence": "source-level: TextStyle::parse computes x/width - 0.5 and text_at_bottom passes style.point.0; no runtime placement capture",
        "rust_bottom_offset": rust_offset,
        "svg_text_anchor": svg_anchor,
        "svg_font_family": svg_family,
        "svg_font_weight": svg_weight,
        "svg_font_size_px": svg_size,
        "rust_parsed_typeface": parsed_typeface,
        "rust_parsed_font_size_px": parsed_size,
        "location_matches": rust_offset == -0.01,
        "rust_font_size_floor_px": rust_font_size,
        "family_matches": family_matches,
        "font_size_floor_matches": size_floor_matches,
        "requested_bold_weight": svg_weight == "bold",
        "bold_weight_face_selection_matches": bold_weight_matches,
        "style_selection_matches": family_matches and size_floor_matches and bold_weight_matches,
        "style_selection_status": "Mono face remains Regular; Rust applies title-only hinted synthesis for requested bold. Face selection and complete visual parity are separate; raster was not compared.",
        "glyph_raster_compared": False,
    }
    print(json.dumps(observed, indent=2))
    if not observed["location_matches"]:
        raise SystemExit("singing song-title anchor differs from pinned C++ source; glyph raster was not compared")


if __name__ == "__main__":
    main()

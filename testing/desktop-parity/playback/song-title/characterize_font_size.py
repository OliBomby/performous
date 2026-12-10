#!/usr/bin/env python3
"""Check the recorded C++/Rust song-title font size and asset characterization."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent


def main():
    evidence = json.loads((HERE / "font-probe.json").read_text())
    svg = (ROOT / evidence["theme"]).read_text()
    font = ROOT / evidence["rust"]["font_asset"]
    digest = hashlib.sha256(font.read_bytes()).hexdigest()
    size = evidence["comparison"]["theme_fractional_px"]
    cpp_size = int(size)
    rust_size = int(size + 0.5)

    assert "font-size:12.45777512px" in svg
    assert digest == evidence["cpp"]["font_asset_sha256"]
    assert digest == evidence["rust"]["font_asset_sha256"]
    assert cpp_size == evidence["cpp"]["pango_absolute_size_px"] == 12
    assert rust_size == evidence["rust"]["font_pixel_size"] == 12
    assert evidence["cpp"]["pango_selected_pixel_size"] == rust_size
    assert evidence["comparison"]["layout_or_raster_difference_demonstrated"] is False
    print("song title font: same bundled face asset and 12 px effective size; no raster parity claim")


if __name__ == "__main__":
    main()

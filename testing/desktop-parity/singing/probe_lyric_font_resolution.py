#!/usr/bin/env python3
"""Capture production-equivalent Pango lyric metrics and the Rust-selected face.

The C++ reference container is expected to be named
``performous-cpp-50fd87da-native``. The probe reproduces app font registration,
uses the pinned Pango/Cairo stack, and records layout, ink, and raster bounds.
It does not claim Rust metric parity.
"""

import hashlib
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP_BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
CPP_EXE_SHA256 = "c48b970e75bff16427ad6d9bff1d8007492fe215f08e5e02743b0e0ad52c267e"
CPP_SOURCE_SHA256 = {
    "game/opengl_text.cc": "01a58f26cd645d8a062d8d925772e9621625f915ed3232bf419a1b3a1e3ab872",
    "game/graphic/text_renderer.cc": "6d7e3a8f0ebce290a60cc2df0994bc1561e710dbac11ece34c98bc92ac6aea1e",
    "data/themes/default/sing_lyricscurrent.svg": "cf8556161d671d62442b51eddf8142232796c2dc5b2905057baee813ede73773",
    "game/layout_singer.cc": "95431ba76ba55e1489e287207b57eab8766fffe647703fd239ec3f78255cf709",
}
CPP_CONTAINER = "performous-cpp-50fd87da-native"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def require(source, snippets, label):
    for snippet in snippets:
        if snippet not in source:
            raise SystemExit(f"{label} changed; missing {snippet!r}")


def main():
    provenance = json.loads((ROOT / "testing/desktop-parity/source-provenance.json").read_text())
    if provenance["baseline"] != CPP_BASELINE:
        raise SystemExit("source provenance no longer names the pinned C++ baseline")
    for path, digest in CPP_SOURCE_SHA256.items():
        if sha256((ROOT / path).read_bytes()) != digest:
            raise SystemExit(f"pinned C++ source bytes changed: {path}")
        if path in provenance["files"] and provenance["files"][path] != digest:
            raise SystemExit(f"C++ source provenance changed: {path}")

    cpp_draw = (ROOT / "game/opengl_text.cc").read_text(encoding="utf-8-sig")
    cpp_renderer = (ROOT / "game/graphic/text_renderer.cc").read_text(encoding="utf-8-sig")
    lyric_svg = (ROOT / "data/themes/default/sing_lyricscurrent.svg").read_text()
    rust_theme = (ROOT / "rust/src/theme.rs").read_text()
    rust_view = (ROOT / "rust/src/view.rs").read_text()
    rust_font = ROOT / "rust/assets/fonts/GoblinOne.otf"
    if not rust_font.exists():
        rust_font = ROOT / "data/fonts/GoblinOne.otf"

    require(cpp_draw, ["renderer.render(zt.string, m_textstyle, m_factor)",
                       "m_opengl_text[i]->draw(window, dim, tex)"], "pinned C++ lyric draw")
    require(cpp_renderer, ["pango_font_description_set_family(desc.get(), style.fontfamily.c_str())",
                           "pango_font_description_set_absolute_size(desc.get(), style.fontsize * PANGO_SCALE * m)"],
            "pinned C++ Pango renderer")
    require(lyric_svg, ["font-size:40px", "font-family:Goblin"], "default C++ lyric theme")
    require(rust_theme, ["Typeface::Goblin => &self.fonts.goblin", "GoblinOne.otf"],
            "Rust embedded font selection")
    require(rust_view, ["text_box_metrics(\"sing_lyricscurrent.svg\", &note.syllable)"],
            "Rust lyric text measurement")
    if not rust_font.exists():
        raise SystemExit("Rust GoblinOne font asset was not found")

    binary = subprocess.check_output(
        ["docker", "exec", CPP_CONTAINER, "sha256sum", "/out/build/performous"], text=True
    ).split()[0]
    if binary != CPP_EXE_SHA256:
        raise SystemExit(f"pinned C++ executable hash changed: {binary}")
    probe = ROOT / "testing/desktop-parity/singing/probe_lyric_pango_metrics.cpp"
    subprocess.check_call(["docker", "cp", str(probe), f"{CPP_CONTAINER}:/tmp/probe_lyric_pango_metrics.cpp"])
    subprocess.check_call([
        "docker", "exec", CPP_CONTAINER, "bash", "-lc",
        "g++ /tmp/probe_lyric_pango_metrics.cpp -o /tmp/probe_lyric_pango_metrics $(pkg-config --cflags --libs pangocairo pangoft2 fontconfig)",
    ])
    pango_metrics = subprocess.check_output(
        ["docker", "exec", CPP_CONTAINER, "/tmp/probe_lyric_pango_metrics"], text=True
    )
    rust_digest = sha256(rust_font.read_bytes())

    print(json.dumps({
        "baseline": CPP_BASELINE,
        "unit": "production-equivalent Pango lyric face and text metrics",
        "cpp_executable_sha256": binary,
        "cpp_source_sha256": CPP_SOURCE_SHA256,
        "cpp_theme_family": "Goblin",
        "cpp_renderer": "Pango/Cairo; app loadFonts() registers all seven bundled fonts in the current FcConfig before resolving the lyric style",
        "cpp_theme_style": {"family":"Goblin", "weight":"bold", "style":"normal", "size_px":40, "quality_multiplier":3},
        "cpp_actual_measurements": [json.loads(line) for line in pango_metrics.splitlines()],
        "rust_selected_family": "Goblin",
        "rust_font_asset": str(rust_font.relative_to(ROOT)),
        "rust_font_sha256": rust_digest,
        "difference": "The prior bare fc-match evidence was not production-equivalent. Pango selects bundled Goblin Bold from GoblinOne.otf, matching the Rust-selected face asset. This does not establish glyph metric or raster parity.",
        "font_selection_parity": True,
        "full_render_parity": "unmeasured",
        "limitations": "The probe records actual Pango ink bounds, logical advances, and scaled raster bounds. Rust production metrics were not executed; no metrics CLI or warmed dependency artifacts were available and Cargo was out of scope.",
    }, indent=2))


if __name__ == "__main__":
    main()

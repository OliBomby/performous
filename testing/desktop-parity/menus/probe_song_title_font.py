#!/usr/bin/env python3
"""Probe pinned song-info bold resolution in real Pango/Cairo and Rust source.

This compiles a tiny Pango/Cairo program in the original Ubuntu 24.04 C++
container. It checks the baseline SVG style and bundled font provenance, then
compares measured normal/bold Pango outlines at the app's recorded text LOD.
The Rust side is a source-component check; this is not a Rust runtime raster
differential.
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
CONTAINER = "performous-cpp-50fd87da-native"
FIXTURE = HERE / "song-title-font.json"
FONT = "data/fonts/DroidSansMono.ttf"
FONT_SHA256 = "30512eadb46048e3dfaf048be0e0c276d111fc1de973711971049f425ebffa67"
CAPTURE_CONFIG_SHA256 = "47a7a2d70a84614696db75148fb03e89b9cd52a25727e1b0813c32201bce13d7"
TEXT = "Performous - Port Duet Demo"
LODS = 1.5
QUALITY_MULTIPLIER = 2.0
FONT_SIZE_PX = 12
RENDER_SIZE_PX = FONT_SIZE_PX * LODS * QUALITY_MULTIPLIER
OFFSCREEN_SCALE = RENDER_SIZE_PX / FONT_SIZE_PX

PANGO_HARNESS = r'''#include <pango/pangocairo.h>
#include <pango/pangofc-font.h>
#include <fontconfig/fontconfig.h>
#include <stdio.h>

int main(void) {
  FcConfig *config = FcInitLoadConfig();
  FcBool added = FcConfigAppFontAddFile(config, (const FcChar8*)"/src/data/fonts/DroidSansMono.ttf");
  if (!added || !FcConfigBuildFonts(config)) return 2;
  FcConfigSetCurrent(config);
  PangoContext *context = pango_font_map_create_context(pango_cairo_font_map_get_default());
  const char *text = "Performous - Port Duet Demo";
  for (int i = 0; i < 2; ++i) {
    PangoFontDescription *desc = pango_font_description_new();
    pango_font_description_set_family(desc, "Droid Sans Mono");
    pango_font_description_set_weight(desc, i ? PANGO_WEIGHT_BOLD : PANGO_WEIGHT_NORMAL);
    pango_font_description_set_style(desc, PANGO_STYLE_NORMAL);
    pango_font_description_set_absolute_size(desc, 36 * PANGO_SCALE);
    PangoLayout *layout = pango_layout_new(context);
    pango_layout_set_font_description(layout, desc);
    pango_layout_set_text(layout, text, -1);
    PangoRectangle ink, logical;
    pango_layout_get_extents(layout, &ink, &logical);
    PangoLayoutIter *iter = pango_layout_get_iter(layout);
    PangoLayoutRun *run = pango_layout_iter_get_run_readonly(iter);
    PangoFont *font = run ? run->item->analysis.font : NULL;
    if (!font || !PANGO_IS_FC_FONT(font)) return 3;
    PangoFontFace *face = pango_font_get_face(font);
    FcPattern *pattern = pango_fc_font_get_pattern(PANGO_FC_FONT(font));
    FcChar8 *file = NULL, *family = NULL, *style = NULL;
    int weight = 0, slant = 0, index = -1;
    double pixel_size = 0;
    FcBool embolden = FcFalse;
    FcResult embolden_result = FcPatternGetBool(pattern, FC_EMBOLDEN, 0, &embolden);
    FcPatternGetString(pattern, FC_FILE, 0, &file);
    FcPatternGetString(pattern, FC_FAMILY, 0, &family);
    FcPatternGetString(pattern, FC_STYLE, 0, &style);
    FcPatternGetInteger(pattern, FC_WEIGHT, 0, &weight);
    FcPatternGetInteger(pattern, FC_SLANT, 0, &slant);
    FcPatternGetInteger(pattern, FC_INDEX, 0, &index);
    FcPatternGetDouble(pattern, FC_PIXEL_SIZE, 0, &pixel_size);
    cairo_surface_t *surface = cairo_image_surface_create(CAIRO_FORMAT_A8, 4096, 160);
    cairo_t *cr = cairo_create(surface);
    cairo_move_to(cr, 2, 100);
    pango_cairo_layout_path(cr, layout);
    double x0, y0, x1, y1;
    cairo_path_extents(cr, &x0, &y0, &x1, &y1);
    printf("{\"request\":\"%s\",\"requested_desc\":\"%s\",\"text\":\"%s\","
      "\"font_file\":\"%s\",\"family\":\"%s\",\"style\":\"%s\",\"index\":%d,"
      "\"fontconfig_weight\":%d,\"fontconfig_slant\":%d,\"fontconfig_embolden\":%s,"
      "\"fontconfig_embolden_property_present\":%s,\"pixel_size\":%.3f,\"pango_face_name\":\"%s\","
      "\"pango_face_synthesized\":%s,\"ink\":[%d,%d,%d,%d],\"logical\":[%d,%d,%d,%d],"
      "\"cairo_path\":[%.3f,%.3f,%.3f,%.3f],\"glyphs\":[",
      i ? "bold" : "normal", pango_font_description_to_string(desc), text,
      file, family, style, index, weight, slant, embolden ? "true" : "false",
      embolden_result == FcResultMatch ? "true" : "false",
      pixel_size, pango_font_face_get_face_name(face),
      pango_font_face_is_synthesized(face) ? "true" : "false",
      ink.x, ink.y, ink.width, ink.height, logical.x, logical.y, logical.width, logical.height,
      x0, y0, x1 - x0, y1 - y0);
    int pen_x = logical.x;
    for (int j = 0; j < run->glyphs->num_glyphs; ++j) {
      PangoGlyphInfo *glyph = &run->glyphs->glyphs[j];
      if (j) printf(",");
      printf("{\"glyph_id\":%u,\"log_cluster\":%d,\"pen_x\":%d,"
        "\"pen_y\":%d,\"advance\":%d,\"x_offset\":%d,\"y_offset\":%d}",
        glyph->glyph, run->glyphs->log_clusters[j], pen_x, 0,
        glyph->geometry.width, glyph->geometry.x_offset, glyph->geometry.y_offset);
      pen_x += glyph->geometry.width;
    }
    printf("]}\n");
    cairo_destroy(cr);
    cairo_surface_destroy(surface);
    pango_layout_iter_free(iter);
    g_object_unref(layout);
    pango_font_description_free(desc);
  }
  printf("{\"versions\":{\"pango\":\"%s\",\"cairo\":\"%s\",\"fontconfig\":%d}}\n",
    pango_version_string(), cairo_version_string(), FcGetVersion());
  g_object_unref(context);
  FcConfigDestroy(config);
  return 0;
}
'''


def pinned_source(path: str) -> bytes:
    raw = (ROOT / path).read_bytes()
    expected = json.loads((ROOT / "testing/desktop-parity/source-provenance.json").read_text())["files"][path]
    digest = hashlib.sha256(raw).hexdigest()
    if digest != expected:
        raise SystemExit(f"pinned source hash mismatch for {path}: {digest} != {expected}")
    return raw


def rust_evidence() -> dict:
    view = (ROOT / "rust/src/view.rs").read_text()
    theme = (ROOT / "rust/src/theme.rs").read_text()
    text = (ROOT / "rust/src/desktop/render/text.rs").read_text()
    asset = (ROOT / FONT).read_bytes()
    if hashlib.sha256(asset).hexdigest() != FONT_SHA256:
        raise SystemExit("DroidSansMono.ttf does not match the recorded C++ bundled asset")
    family_match = re.search(r'"Droid Sans Mono"\s*\|\s*"DroidSansMono"\s*\|\s*"monospace"\s*=>\s*Some\(Typeface::Mono\)', theme)
    weight_match = re.search(r'let bold = matches!\(prop\("font-weight"\), Some\("bold" \| "bolder" \| "700"\)\);', theme)
    typeface_branch = re.search(r'let font = prop\("font-family"\).*?\.unwrap_or_else\(\|\| match \(bold, oblique\)', theme, re.S)
    font_load = 'mono: font("DroidSansMono.ttf")' in theme
    no_bold_transform = "embolden" not in text.lower() and "weight" not in text.lower()
    songinfo = '"sing-songinfo.svg"' in view and 'format!("{} - {}", game.song.artist, game.song.title)' in view
    if not (family_match and weight_match and typeface_branch and font_load and no_bold_transform and songinfo):
        raise SystemExit("Rust song-info font path changed; re-characterize the live implementation")
    source_component = json.loads(subprocess.run(
        [sys.executable, str(HERE / "probe_song_title.py")],
        text=True, capture_output=True, check=True,
    ).stdout)
    return {
        "songinfo_call": "sing-songinfo.svg: artist - title",
        "family_branch": "Droid Sans Mono => Typeface::Mono (runs before bold/oblique fallback)",
        "bold_property_parsed": True,
        "bold_affects_selected_typeface": False,
        "font_asset": FONT,
        "font_asset_sha256": FONT_SHA256,
        "font_loaded_as": "bundled regular Mono; no bold variant or synthetic embolden in text renderer",
        "pinned_source_component": source_component,
        "parity": "RED: C++ bold path has FC_EMBOLDEN=true; Rust selects the unemboldened regular outline",
    }


def pango_observation(container: str) -> tuple[list[dict], dict]:
    command = [
        "docker", "exec", "-i", container, "bash", "-lc",
        "gcc -x c - -o /tmp/probe-song-title-font $(pkg-config --cflags --libs pangocairo pangoft2 fontconfig) && /tmp/probe-song-title-font",
    ]
    output = subprocess.run(command, input=PANGO_HARNESS, text=True, capture_output=True, check=True).stdout
    records = [json.loads(line) for line in output.splitlines()]
    versions = next(item["versions"] for item in records if "versions" in item)
    return [item for item in records if "request" in item], versions


def captured_text_lod(container: str) -> float:
    raw = subprocess.run(
        ["docker", "exec", container, "cat", "/out/config.xml"],
        text=True, capture_output=True, check=True,
    ).stdout.encode()
    if hashlib.sha256(raw).hexdigest() != CAPTURE_CONFIG_SHA256:
        raise SystemExit("reference container config.xml is not the recorded run-05 seed")
    root = ET.fromstring(raw)
    entry = next(
        node for node in root.iter("entry")
        if node.attrib.get("name") == "graphic/text_lod"
    )
    return float(entry.attrib["value"])


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--container", default=CONTAINER, help="exact C++ reference container")
    parser.add_argument("--record", action="store_true", help="update pinned metrics fixture")
    args = parser.parse_args()
    expected = json.loads(FIXTURE.read_text()) if FIXTURE.exists() else None
    screen = pinned_source("game/screen_sing.cc").decode("utf-8-sig")
    cpp_theme = pinned_source("game/opengl_text.cc").decode("utf-8-sig")
    theme_source = pinned_source("game/theme.cc").decode("utf-8-sig")
    svg = pinned_source("data/themes/default/sing-songinfo.svg").decode("utf-8-sig")
    if "theme->songinfo.draw(window, songinfo);" not in screen:
        raise SystemExit("pinned C++ singing song-info draw call changed")
    text_renderer = pinned_source("game/graphic/text_renderer.cc").decode("utf-8-sig")
    if ('pango_font_description_set_weight(desc.get(), parseWeight(style.fontweight));' not in text_renderer
            or 'if (fontweight == "bold") return PANGO_WEIGHT_BOLD;' not in text_renderer
            or 'factor *= 2.0f;' not in text_renderer or 'alignFactor(m);' not in text_renderer):
        raise SystemExit("pinned C++ bold weight mapping changed")
    if ('iss2 >> value;' not in cpp_theme
            or '_theme.fontsize = static_cast<float>(value);' not in cpp_theme
            or 'songinfo(findFile("sing-songinfo.svg"), config["graphic/text_lod"].f())' not in theme_source):
        raise SystemExit("pinned C++ SVG integer-size or text LOD path changed")
    if not re.search(r"font-weight:bold;.*?font-size:12\.45777512px", svg):
        raise SystemExit("pinned SVG title style changed")
    source_style = json.loads((HERE.parent / "playback/song-title/anchor.json").read_text())
    if source_style["baseline"] != BASELINE:
        raise SystemExit("singing title anchor fixture baseline mismatch")
    lod = captured_text_lod(args.container)
    if lod != LODS:
        raise SystemExit(f"capture text LOD changed: {lod}")
    bolded, versions = pango_observation(args.container)
    if [row["request"] for row in bolded] != ["normal", "bold"]:
        raise SystemExit("Pango probe returned an unexpected case set")
    normal, bold = bolded
    if normal["glyphs"] != bold["glyphs"]:
        raise SystemExit("normal/bold Pango glyph IDs or positions changed; update characterization")
    expected_font = "/src/data/fonts/DroidSansMono.ttf"
    for row in bolded:
        if row["font_file"] != expected_font or row["pixel_size"] != RENDER_SIZE_PX:
            raise SystemExit(f"Pango resolved a different face or size: {row}")
        if row["logical"] != normal["logical"]:
            raise SystemExit("normal/bold logical extents changed; update characterization")
    if normal["fontconfig_embolden"] or not bold["fontconfig_embolden"]:
        raise SystemExit("expected Fontconfig to enable FC_EMBOLDEN only for the bold request")
    if bold["fontconfig_weight"] <= normal["fontconfig_weight"]:
        raise SystemExit("bold request did not resolve a heavier Fontconfig weight")
    delta = {
        "cairo_path_width_px": round(bold["cairo_path"][2] - normal["cairo_path"][2], 3),
        "cairo_path_height_px": round(bold["cairo_path"][3] - normal["cairo_path"][3], 3),
        "normalized_cairo_path_width_px": round(
            (bold["cairo_path"][2] - normal["cairo_path"][2]) / OFFSCREEN_SCALE, 3
        ),
        "normalized_cairo_path_height_px": round(
            (bold["cairo_path"][3] - normal["cairo_path"][3]) / OFFSCREEN_SCALE, 3
        ),
        "pango_ink_width_units": bold["ink"][2] - normal["ink"][2],
        "pango_ink_height_units": bold["ink"][3] - normal["ink"][3],
    }
    result = {
        "baseline": BASELINE,
        "capture_case": {
            "artist": "Performous",
            "title": "Port Duet Demo",
            "text": TEXT,
            "source": "testing/desktop-parity/menus/runtime-capture-50fd87da.md; run-05 chart SHA 039a35b7d2538148d104f681d77807832d01b3201572bde6293adb33b525d165",
            "svg_size_px": 12.45777512,
            "cpp_integer_font_size_px": FONT_SIZE_PX,
            "config_text_lod": LODS,
            "config_sha256": CAPTURE_CONFIG_SHA256,
            "align_factor_multiplier": QUALITY_MULTIPLIER,
            "pango_absolute_size_px": RENDER_SIZE_PX,
        },
        "runtime_versions": versions,
        "normal": normal,
        "bold": bold,
        "bold_minus_normal": delta,
        "mechanism": {
            "fontconfig": "FC_EMBOLDEN=true on the requested bold pattern; same DroidSansMono.ttf regular face/file",
            "pango": "PangoCairo passes its PangoFc font pattern to cairo_ft_font_face_create_for_pattern",
            "cairo": "Cairo 1.18.0 maps FC_EMBOLDEN to CAIRO_FT_SYNTHESIZE_BOLD and calls FT_GlyphSlot_Embolden",
            "source_lines": {
                "Pango": "pango/pangocairo-fcfont.c:71",
                "Cairo_options": "src/cairo-ft-font.c:1928-1935",
                "Cairo_synthesis": "src/cairo-ft-font.c:2473-2475",
            },
            "evidence": "Ubuntu source package pango1.0 1.52.1+ds-1build1 and cairo 1.18.0 inspected in the exact reference container",
        },
        "rust": rust_evidence(),
        "shaping_positions": {
            "pango": {
                "source": "the single PangoLayoutRun for each normal/bold 36px C++ case above",
                "units": "PANGO_SCALE (1024 units per pixel)",
                "position_rule": "pen_x is the cumulative preceding glyph advance; offsets are per-glyph Pango geometry",
                "run_count_per_case": 1,
                "cases": {
                    row["request"]: {
                        "glyph_count": len(row["glyphs"]),
                        "total_advance_units": sum(glyph["advance"] for glyph in row["glyphs"]),
                        "glyphs": row["glyphs"],
                    }
                    for row in bolded
                },
            },
            "rust_cases": {
                "harfrust_nominal": {
                    "crate": "harfrust 0.15.0",
                    "input": "the captured title text, measured with nominal HarfRust advances at 36px",
                    "advance_px": 583.2949,
                    "delta_from_pango_logical_advance_px": round(583.2949 - bold["logical"][2] / 1024, 4),
                    "limitation": "nominal shaping comparison only; not Pango positioning or rendered bounds",
                },
                "skrifa_pango_positions": {
                    "crate": "skrifa 0.49.0",
                    "input": "same captured Pango glyph IDs and exact Pango advances/positions at 36px",
                    "hinting": "HintOptions::interpreter with RasterTarget::Normal",
                    "size_px": [588.453, 27.0],
                    "pango_cairo_path_bounds_px": normal["cairo_path"][2:4],
                    "width_delta_px": round(588.453 - normal["cairo_path"][2], 3),
                    "height_delta_px": round(27.0 - normal["cairo_path"][3], 3),
                    "limitation": "normal hinted outline size comparison only; raster pixels and bold weight parity are not established",
                },
            },
            "rust_measurement_provenance": {
                "harness": "standalone /tmp/title-probe Cargo project; not production code",
                "source_inputs": "HarfRust nominal text metric and Pango glyph IDs/positions; Skrifa outline loop in /tmp/title-probe/src/main.rs",
                "dependency_lock": "/tmp/title-probe/Cargo.lock (HarfRust 0.15.0, Skrifa 0.49.0)",
                "reproducibility": "measurement transcription; temporary harness source is not checked in",
            },
        },
        "raster_differential": "not run: this probe compares Pango path metrics with Rust source selection only",
    }
    if args.record:
        FIXTURE.write_text(json.dumps(result, indent=2) + "\n")
        print(f"recorded {FIXTURE}")
        return
    if expected is None:
        raise SystemExit(f"missing metrics fixture: {FIXTURE}")
    if result != expected:
        print(json.dumps(result, indent=2))
        raise SystemExit("Pango/Cairo or Rust source characterization differs from pinned fixture")
    print(json.dumps({
        "baseline": BASELINE,
        "status": "RED: font weight differs",
        "pango_cairo_path_delta_at_36px": delta,
        "fc_embolden_normal_bold": [normal["fontconfig_embolden"], bold["fontconfig_embolden"]],
        "rust_weight_selection_matches_cpp": False,
        "raster_differential": result["raster_differential"],
    }, indent=2))


if __name__ == "__main__":
    main()

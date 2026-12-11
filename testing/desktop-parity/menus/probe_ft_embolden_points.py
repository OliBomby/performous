#!/usr/bin/env python3
"""Capture FreeType's hinted outline mutation for the pinned title font.

This compiles a tiny oracle inside the exact C++ reference container. The
recorded arrays are FreeType 26.1.20's FT_LOAD_DEFAULT outlines at 36 ppem,
before and after FT_GlyphSlot_Embolden; no Rust or production code is involved.
"""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CONTAINER = "performous-cpp-50fd87da-native"
FONT = "data/fonts/DroidSansMono.ttf"
FONT_SHA256 = "30512eadb46048e3dfaf048be0e0c276d111fc1de973711971049f425ebffa67"
FIXTURE = HERE / "ft-embolden-points.json"

HARNESS = r'''#include <ft2build.h>
#include FT_FREETYPE_H
#include FT_SYNTHESIS_H
#include <stdio.h>

static void outline(FT_GlyphSlot s) {
  FT_Outline *o = &s->outline;
  printf("{\"advance_26_6\":[%ld,%ld],\"points\":[", s->advance.x, s->advance.y);
  for (int i = 0; i < o->n_points; ++i) {
    if (i) putchar(',');
    printf("[%d,%d,%u]", o->points[i].x, o->points[i].y,
           (unsigned char)o->tags[i]);
  }
  printf("],\"contour_ends\":[");
  for (int i = 0; i < o->n_contours; ++i) {
    if (i) putchar(',');
    printf("%s%d", "", o->contours[i]);
  }
  printf("]}");
}

int main(void) {
  FT_Library library; FT_Face face;
  if (FT_Init_FreeType(&library) ||
      FT_New_Face(library, "/src/data/fonts/DroidSansMono.ttf", 0, &face) ||
      FT_Set_Pixel_Sizes(face, 0, 36)) return 2;
  int major, minor, patch;
  FT_Library_Version(library, &major, &minor, &patch);
  printf("{\"freetype\":\"%d.%d.%d\",\"requested_ppem\":36,"
         "\"load_flags\":\"FT_LOAD_DEFAULT | FT_LOAD_NO_BITMAP\","
         "\"glyphs\":[", major, minor, patch);
  const unsigned ids[] = {51, 72, 85, 82};
  for (unsigned k = 0; k < sizeof(ids) / sizeof(ids[0]); ++k) {
    if (FT_Load_Glyph(face, ids[k], FT_LOAD_DEFAULT | FT_LOAD_NO_BITMAP)) return 3;
    FT_GlyphSlot slot = face->glyph;
    if (slot->format != FT_GLYPH_FORMAT_OUTLINE) return 4;
    if (k) putchar(',');
    printf("{\"glyph_id\":%u,\"ppem\":[%u,%u],\"before\":", ids[k],
           face->size->metrics.x_ppem, face->size->metrics.y_ppem);
    outline(slot);
    FT_GlyphSlot_Embolden(slot);
    printf(",\"after\":");
    outline(slot);
    putchar('}');
  }
  puts("]}");
  FT_Done_Face(face); FT_Done_FreeType(library);
  return 0;
}
'''


def observe(container: str) -> dict:
    font = (ROOT / FONT).read_bytes()
    if hashlib.sha256(font).hexdigest() != FONT_SHA256:
        raise SystemExit("bundled title font differs from the pinned C++ asset")
    command = [
        "docker", "exec", "-i", container, "bash", "-lc",
        "gcc -x c - -o /tmp/probe-ft-embolden-points $(pkg-config --cflags --libs freetype2) && /tmp/probe-ft-embolden-points",
    ]
    result = subprocess.run(command, input=HARNESS, text=True, capture_output=True, check=True)
    observed = json.loads(result.stdout)
    if observed["freetype"] != "2.13.2" or any(g["ppem"] != [36, 36] for g in observed["glyphs"]):
        raise SystemExit(f"unexpected FreeType runtime or size: {observed['freetype']} / {observed['glyphs'][0]['ppem']}")
    observed["font"] = FONT
    observed["font_sha256"] = FONT_SHA256
    observed["units"] = "26.6 pixel coordinates; point tuple is [x, y, raw outline tag byte]"
    observed["source_runtime"] = "Ubuntu 24.04 C++ reference container; FreeType runtime FT_Library_Version"
    return observed


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--container", default=CONTAINER)
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    actual = observe(args.container)
    if args.record:
        FIXTURE.write_text(json.dumps(actual, indent=2) + "\n")
        print(f"recorded {FIXTURE}")
        return
    expected = json.loads(FIXTURE.read_text())
    if actual != expected:
        print(json.dumps(actual, indent=2))
        raise SystemExit("FT_GlyphSlot_Embolden outline observations differ from the pinned fixture")
    print(json.dumps({
        "status": "matches pinned FreeType outline observations",
        "freetype": actual["freetype"],
        "glyphs": [g["glyph_id"] for g in actual["glyphs"]],
        "outline_point_counts": [len(g["before"]["points"]) for g in actual["glyphs"]],
        "advance_delta_26_6": [g["after"]["advance_26_6"][0] - g["before"]["advance_26_6"][0] for g in actual["glyphs"]],
    }, indent=2))


if __name__ == "__main__":
    main()

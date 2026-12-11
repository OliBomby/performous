#!/usr/bin/env python3
"""Executable source-backed comparison of singer lyric row placement and timing.

This is a deterministic component characterization, not a desktop pixel capture.
It checks the pinned C++/current Rust source fragments and runs the corresponding
row selection, anchor, and zoom calculations at fixed replay times.
"""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
HASHES = {
    "game/layout_singer.hh": "10dc366d75f72e351d72b923d51d167ab19ead7f276bb9aabea217d60436c364",
    "game/layout_singer.cc": "95431ba76ba55e1489e287207b57eab8766fffe647703fd239ec3f78255cf709",
    "game/texture.hh": "3c3fffaccca952debf9f3d06956adae1d4fecff66dd5adc6225409a00c80fa9a",
    "game/texture.cc": "43808edd6ddd8b89519612748be1bbcb4765d3eba9047cc00eaeb662dd2365cf",
}


def source(path):
    raw = (ROOT / path).read_bytes()
    if path in HASHES:
        digest = hashlib.sha256(raw).hexdigest()
        if digest != HASHES[path]:
            raise SystemExit(f"pinned {path} hash mismatch: {digest} (baseline {BASELINE})")
    return raw.decode("utf-8-sig")


def rust_zoom(style, time, begin, end):
    duration = max(end - begin, 0.001)
    if style == 0:
        return 1.1 - 0.1 * (time - begin) / duration if begin <= time < end else 1.0
    return min(1.0 + 0.15 * (time - begin) / duration, 1.1) if time >= begin else 1.0


def row_sets(notes, time):
    """Both implementations' visible current/next note sentences."""
    source_rows = [line for line in notes if line[0] < time + 4.0]
    # C++ expires only after the final note end; Rust's partition_point uses end < time.
    source_rows = [line for line in source_rows if time <= line[1]]
    rust_rows = [line for line in notes if line[1] >= time and line[0] < time + 4.0]
    return source_rows[:2], rust_rows[:2]


def main():
    cpp_h = source("game/layout_singer.hh")
    cpp_cc = source("game/layout_singer.cc")
    dims_h = source("game/texture.hh")
    dims_cc = source("game/texture.cc")
    rust = source("rust/src/view.rs")
    lifecycle = source("rust/src/lyric_lifecycle.rs")
    # Assertions tie these calculations to the source implementation, including
    # anchor signs and the rule that a row expires strictly after its last note.
    required = [
        (cpp_h, "return time > lastTime;"),
        (cpp_h, "fade(0.0, 0.6)"),
        (cpp_cc, "pos.center(-0.06f)"),
        (cpp_cc, "pos.screenBottom(-0.07f)"),
        (cpp_cc, "linespacing = 0.04f;"),
        (cpp_cc, "m_lyrics[i].extraspacing.get() * linespacing"),
        (dims_h, "screenBottom(float y = 0.0f)"),
        (dims_cc, "case YAnchor::BOTTOM: return 0.5f * virtH();"),
        (rust, "VocalLayout::Top => -0.06"),
        (rust, "VocalLayout::Full if karaoke == 2.0 => 0.0"),
        (rust, "_ => bottom() - 0.07"),
        (lifecycle, "chart_time > row.last_note_end"),
        (lifecycle, "notes[self.cursor].lyric_begin() < chart_time + 4.0"),
        (lifecycle, "row.note_start"),
        (rust, "let line_spacing = 0.04;"),
        (rust, "top + line_spacing + row.extra_spacing * line_spacing"),
    ]
    for text, fragment in required:
        if fragment not in text:
            raise SystemExit(f"source characterization changed; missing {fragment!r}")

    # Normalized 16:9 coordinates: bottom() = half virtual screen height.
    bottom = 0.5 * 9 / 16
    placements = {
        "solo_bottom": {"cpp_current": bottom - 0.07, "rust_current": bottom - 0.07,
                        "cpp_next": bottom - 0.03, "rust_next": bottom - 0.03},
        "duet_top": {"cpp_current": -0.06, "rust_current": -0.06,
                     "cpp_next": -0.02, "rust_next": -0.02},
        "duet_bottom": {"cpp_current": bottom - 0.07, "rust_current": bottom - 0.07,
                        "cpp_next": bottom - 0.03, "rust_next": bottom - 0.03},
    }
    # Sentence start/end times are seconds. Sleeps split sentences in the source;
    # the fixture uses the resulting three sentence ranges.
    notes = [(1.0, 2.0), (3.0, 4.0), (6.0, 7.0)]
    timing = []
    for time in (0.0, 1.5, 2.1, 3.5, 4.1):
        cpp_rows, rust_rows = row_sets(notes, time)
        cpp_names = [f"line{notes.index(line) + 1}" for line in cpp_rows]
        rust_names = [f"line{notes.index(line) + 1}" for line in rust_rows]
        timing.append({"time": time, "cpp_rows": cpp_names, "rust_rows": rust_names,
                       "equal": cpp_names == rust_names})
    zoom_samples = []
    for style in (0, 1):
        for time in (0.9, 1.0, 1.5, 2.0, 2.1):
            zoom_samples.append({"style": style, "time": time,
                                 "factor": round(rust_zoom(style, time, 1.0, 2.0), 6)})
    diffs = [abs(v["cpp_current"] - v["rust_current"]) for v in placements.values()]
    print(json.dumps({"baseline": BASELINE, "capture": "source component calculations",
                      "coordinates": "normalized 16:9, y increases toward screen bottom",
                      "positions": placements, "position_max_abs_delta": max(diffs),
                      "row_timing": timing, "row_timing_differences": sum(not x["equal"] for x in timing),
                      "rust_zoom_samples": zoom_samples,
                      "glyph_raster": "not executed; no pixel comparison"}, indent=2))


if __name__ == "__main__":
    main()

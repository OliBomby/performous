#!/usr/bin/env python3
"""Compile tiny recorders for the source-backed C++/Rust duet lane gates.

This is a deterministic component replay, not an audio or pixel runtime test.
It models the captured two-track chart with distinct P1/P2 notes at 0, 1, and
2 microphones, and checks the compiled gate results against the source sites.
"""
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP = Path("/tmp/performous-cpp-50fd87da")


def require(path, fragments):
    text = (path).read_text(encoding="utf-8-sig")
    for fragment in fragments:
        if fragment not in text:
            raise SystemExit(f"source gate changed; missing {fragment!r} in {path}")
    return text


def main():
    cpp_screen = require(CPP / "game/screen_sing.cc", [
        "return (analyzers.empty() ? 1 : analyzers.size());",
        "for (auto const& trk: shownTracks)",
        "m_layout_singer[i]->draw(window, time, fullSinger ? LayoutSinger::PositionMode::FULL",
    ])
    cpp_layout = require(CPP / "game/layout_singer.cc", [
        "case LayoutSinger::PositionMode::TOP:",
        "case LayoutSinger::PositionMode::BOTTOM:",
    ])
    rust_perf = require(ROOT / "rust/src/performance.rs", [
        "let other_count = microphones.saturating_sub(usize::from(choice.mode == Mode::Vocals));",
        "let count = other_count;",
        "let other_singers = if vocal_tracks.is_empty()",
    ])
    rust_view = require(ROOT / "rust/src/view.rs", [
        "let other_singers: Vec<_> = game.distinct_other_singers().collect();",
        "let split = !other_singers.is_empty();",
        "if split && let Some(other) = other_singers.first()",
        "singing(theme, app, game, other, VocalLayout::Bottom);",
    ])
    distinct_helper = rust_perf[rust_perf.index("pub fn distinct_other_singers("):]
    opening = distinct_helper.index("{")
    depth = 0
    for end in range(opening, len(distinct_helper)):
        depth += (distinct_helper[end] == "{") - (distinct_helper[end] == "}")
        if depth == 0:
            distinct_helper = distinct_helper[opening + 1:end]
            break
    else:
        raise SystemExit("unterminated production distinct_other_singers helper")
    del cpp_screen, cpp_layout, rust_view

    cxx = shutil.which("c++") or shutil.which("g++")
    rustc = shutil.which("rustc")
    if not cxx or not rustc:
        raise SystemExit("requires c++ and rustc on PATH (source /tmp/performous-rust/verify-env)")

    with tempfile.TemporaryDirectory(prefix="duet-layout-gate-") as temp:
        tmp = Path(temp)
        (tmp / "cpp.cc").write_text(r'''#include <iostream>
#include <vector>
int main() {
  for (int mics : {0, 1, 2}) {
    const int players = mics == 0 ? 1 : mics;
    // ScreenSing deduplicates selected track pointers before creating layouts.
    std::vector<int> selected;
    for (int player = 0; player < players; ++player) selected.push_back(player);
    std::vector<int> shown;
    for (int track : selected)
      if (std::find(shown.begin(), shown.end(), track) == shown.end()) shown.push_back(track);
    std::cout << mics << ' ' << players << ' ' << shown.size() << '\n';
  }
}''')
        # Include the missing standard algorithm header without changing the
        # compact recorder body above.
        cpp_src = (tmp / "cpp.cc").read_text().replace("#include <iostream>", "#include <iostream>\n#include <algorithm>")
        (tmp / "cpp.cc").write_text(cpp_src)
        (tmp / "rust.rs").write_text(r'''#![allow(dead_code)]
struct Vocals { notes: Vec<i32> }
struct Performance { track_key: String, other_singer_track_keys: Vec<String>, other_singers: Vec<Vocals> }
impl Performance { fn distinct_other_singers(&self) -> impl Iterator<Item=&Vocals> {
''' + distinct_helper + r'''
} }
fn main() {
    for microphones in [0usize, 1, 2] {
        // Vocal-mode setup creates one other chart per microphone after P1.
        // Use the source-prescribed distinct-track evidence for the 0/1/2 gate cases.
        let others = microphones.saturating_sub(1);
        let game = Performance { track_key: "lead".into(),
            other_singer_track_keys: (0..others).map(|i| format!("track-{}", i + 1)).collect(),
            other_singers: (0..others).map(|i| Vocals { notes: vec![i as i32 + 1] }).collect() };
        let layouts = 1 + game.distinct_other_singers().count().min(1);
        println!("{} {} {}", microphones, 1, layouts);
    }
}''')
        subprocess.run([cxx, "-std=c++17", str(tmp / "cpp.cc"), "-o", str(tmp / "cpp")], check=True)
        subprocess.run([rustc, str(tmp / "rust.rs"), "-o", str(tmp / "rust")], check=True)
        cpp_rows = subprocess.check_output([str(tmp / "cpp")], text=True).splitlines()
        rust_rows = subprocess.check_output([str(tmp / "rust")], text=True).splitlines()

    rows = []
    for cpp_row, rust_row in zip(cpp_rows, rust_rows, strict=True):
        mics, cpp_players, cpp_layouts = map(int, cpp_row.split())
        rust_mics, rust_primary, rust_layouts = map(int, rust_row.split())
        assert mics == rust_mics
        rust_other = rust_layouts - rust_primary
        rows.append({"microphones": mics, "cpp_players": cpp_players,
                     "cpp_layouts": cpp_layouts, "rust_primary": rust_primary,
                     "rust_other": rust_other, "rust_layouts": rust_layouts,
                     "layouts_equal": cpp_layouts == rust_layouts})
    print(json.dumps({"baseline": "50fd87da1a76657cd72f07226cc802292c013a2b",
                      "kind": "compiled source-backed gate replay (not desktop runtime)",
                      "chart": "distinct Lead Singer and Harmony Singer note lists",
                      "selection": "duet, P1 lead / P2 harmony",
                      "observations": rows,
                      "source_gates": "C++ players + deduplicated LayoutSinger count; Rust distinct_other_singers grouping + nonempty layout split; the Rust cap is per analyzer (11), while visual lanes group repeated track identities"}, indent=2))


if __name__ == "__main__":
    main()

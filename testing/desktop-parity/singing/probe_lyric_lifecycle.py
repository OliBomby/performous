#!/usr/bin/env python3
"""Compile and execute pinned C++ lyric fade methods and the current Rust lyric zoom.

This component probe uses the exact LyricRow declaration and AnimValue implementation
from the source tree, with tiny rendering/type stubs. It is not a desktop pixel capture.
"""
import hashlib
import json
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP_H = ROOT / "game/layout_singer.hh"
ANIM_H = ROOT / "game/animvalue.hh"
RUST = ROOT / "rust/src/view.rs"
SINGER_CC = ROOT / "game/layout_singer.cc"
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
PINNED = {
    "game/layout_singer.hh": "10dc366d75f72e351d72b923d51d167ab19ead7f276bb9aabea217d60436c364",
    "game/animvalue.hh": "04579ccefe1c18f9c2e6f50c0aaf6e72c12d6436f4224a02a22a0433a949f7b3",
}


def brace_block(text, start):
    opening = text.index("{", start)
    depth = 0
    for pos in range(opening, len(text)):
        if text[pos] == "{":
            depth += 1
        elif text[pos] == "}":
            depth -= 1
            if depth == 0:
                return text[start:pos + 1]
    raise ValueError("unclosed source function")


def check_pins():
    for path, digest in PINNED.items():
        actual = hashlib.sha256((ROOT / path).read_bytes()).hexdigest()
        if actual != digest:
            raise SystemExit(f"pinned {path} hash mismatch: {actual} (baseline {BASELINE})")


def cpp_probe():
    header = CPP_H.read_text(encoding="utf-8-sig")
    row = brace_block(header, header.index("class LyricRow"))
    # The brace scanner finds class opening through its first balanced body.
    if "fade(0.0, 0.6)" not in row or "fade.setTarget(1.0)" not in row:
        raise SystemExit("pinned LyricRow fade behavior changed")
    prefix = r'''#include <algorithm>
#include <iostream>
#include <string>
#include <vector>
#include "animvalue.hh"
struct Note { enum class Type { SLEEP, OTHER }; Type type; double begin, end; std::string syllable; };
namespace Notes { using const_iterator = std::vector<Note>::const_iterator; }
struct Window {};
struct Dimensions {};
struct SvgTxtTheme { Dimensions dimensions; void draw(Window&, std::vector<struct TZoomText> const&, bool) {} };
struct TZoomText { explicit TZoomText(std::string const&) {} float factor = 1.0f; };
struct Color { static Color alpha(float) { return {}; } };
struct ColorTrans { ColorTrans(Window&, Color) {} };
struct ConfigValue { int ui() const { return 0; } };
struct Config { ConfigValue operator[](char const*) const { return {}; } };
static Config config;
'''
    source = prefix + row + ";\n" + r'''
static Time fake_now;
static Time fake_clock() { return fake_now; }
static void at(double t) { fake_now = Time() + std::chrono::duration_cast<Clock::duration>(Seconds(t)); }
int main() {
  animclock::now = &fake_clock;
  at(0.0);
  std::vector<Note> notes{{Note::Type::OTHER, 1.0, 2.0, "hello"}, {Note::Type::SLEEP, 2.0, 2.1, ""}};
  auto it = notes.cbegin();
  LyricRow row(it, notes.cend());
  const double samples[] = {0.0, 0.15, 0.30, 0.599, 0.600, 1.0, 1.666, 1.667};
  for (double t : samples) { at(t); std::cout << "t=" << t << " alpha=" << row.fade.get() << "\n"; }
  std::cout << "expired_at_end=" << row.expired(2.0) << " expired_after=" << row.expired(2.001) << "\n";
  at(2.0);
  AnimValue spacing(0.0, 2.0);
  spacing.move(1.0);
  at(2.0); std::cout << "spacing_t0=" << spacing.get() << "\n";
  at(2.25); std::cout << "spacing_t025=" << spacing.get() << "\n";
  at(2.50); std::cout << "spacing_t050=" << spacing.get() << "\n";
}
'''
    with tempfile.TemporaryDirectory(prefix="performous-lyric-cpp-") as temp:
        src, binary = Path(temp) / "probe.cc", Path(temp) / "probe"
        src.write_text(source)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror", "-I", str(ROOT / "game"), str(src), "-o", str(binary)], check=True)
        return subprocess.run([str(binary)], check=True, text=True, capture_output=True).stdout


def rust_probe():
    rust = RUST.read_text()
    start = rust.index("fn lyric_zoom(")
    function = brace_block(rust, start)
    main = r'''
fn main() {
 for t in [0.0, 0.15, 0.30, 0.599, 0.600, 1.0, 1.666, 1.667] {
   println!("t={:.3} lyric_zoom={:.6} rendered_alpha=1.000000", t, lyric_zoom(0, t, 0.0, 1.0));
 }
 // view::singing draws each selected lyric with Theme::text/text_scaled, which has no alpha argument.
 println!("row_step_state=absent row_expiry_state=stateless");
}
'''
    with tempfile.TemporaryDirectory(prefix="performous-lyric-rust-") as temp:
        src, binary = Path(temp) / "probe.rs", Path(temp) / "probe"
        src.write_text(function + main)
        subprocess.run(["rustc", "--edition=2024", "-D", "warnings", str(src), "-o", str(binary)], check=True)
        return subprocess.run([str(binary)], check=True, text=True, capture_output=True).stdout


def main():
    check_pins()
    singer = SINGER_CC.read_text(encoding="utf-8-sig")
    rust_source = RUST.read_text()
    for fragment in (
        "m_lyrics[1].extraspacing.move(m_lyrics[0].extraspacing.get() + 1.0)",
        "m_lyrics[i].extraspacing.get() * linespacing",
    ):
        if fragment not in singer:
            raise SystemExit(f"C++ row lifecycle changed; missing {fragment!r}")
    singing_body = rust_source[rust_source.index("fn singing("):rust_source.index("fn draw_vocal_notelines(")]
    for fragment in ("theme.text_scaled(", 'theme.text("sing_lyricsnext.svg"', "let active = vocals.notes.partition_point"):
        if fragment not in singing_body:
            raise SystemExit(f"Rust lyric drawing changed; missing {fragment!r}")
    cpp = cpp_probe()
    rust = rust_probe()
    result = {
        "baseline": BASELINE,
        "evidence": "executed exact C++ LyricRow declaration and AnimValue; compiled extracted current Rust lyric_zoom; source-asserted row removal/spacing and Rust draw calls",
        "cpp_observations": cpp.strip().splitlines(),
        "rust_observations": rust.strip().splitlines(),
        "differences": [
            "C++ row alpha ramps from 0 at 0.6 units per second, reaching 1 after about 1.667 seconds; Rust lyric drawing has no row alpha and remains opaque.",
            "C++ row expires only when time > final note end; Rust recomputes lines from current time without persistent row expiry state.",
            "C++ row removal moves the next row's extraspacing by prior spacing + 1.0; Rust has no corresponding row spacing state/transition.",
        ],
        "limitations": "component methods only; no GPU, glyph rasterization, or desktop frame comparison",
    }
    expected = json.loads((Path(__file__).with_name("lyric-lifecycle.expected.json")).read_text())
    if result != expected:
        print(json.dumps({"expected": expected, "actual": result}, indent=2))
        raise SystemExit("executable lyric lifecycle observations differ from the recorded fixture")
    print(json.dumps(result, indent=2))

if __name__ == "__main__":
    main()

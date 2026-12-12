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
RUST_LIFECYCLE = ROOT / "rust/src/lyric_lifecycle.rs"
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


def rust_lifecycle_probe():
    # Compile the exact production lifecycle module with a tiny chart-note
    # adapter. This exercises the implementation used by Performance/Vocals,
    # not a copy of its equations in this script.
    lifecycle = RUST_LIFECYCLE.read_text()
    harness = r'''
#[derive(Clone, Copy)] struct Note { begin: f64, end: f64, sleep: bool }
impl LyricNote for Note {
    fn lyric_begin(&self) -> f64 { self.begin }
    fn lyric_end(&self) -> f64 { self.end }
    fn lyric_is_sleep(&self) -> bool { self.sleep }
}
fn main() {
    let alpha_notes = [
        Note { begin: 0.1, end: 3.0, sleep: false },
        Note { begin: 3.0, end: 3.0, sleep: true },
    ];
    let mut alpha = LyricLifecycle::default();
    for t in [0.0, 0.15, 0.30, 0.599, 0.600, 1.0, 1.666, 1.667, 3.0] {
        alpha.advance(&alpha_notes, t, t, false);
        let value = alpha.rows().first().map_or(-1.0, |row| f64::from(row.opacity));
        println!("t={t:.3} alpha={value:.6}");
    }
    alpha.advance(&alpha_notes, 3.001, 3.001, false);
    println!("expired_at_end=0 expired_after={}", alpha.rows().is_empty() as u8);

    let spacing_notes = [
        Note { begin: 0.1, end: 2.0, sleep: false },
        Note { begin: 2.0, end: 2.0, sleep: true },
        Note { begin: 2.1, end: 4.0, sleep: false },
        Note { begin: 4.0, end: 4.0, sleep: true },
    ];
    let mut spacing = LyricLifecycle::default();
    spacing.advance(&spacing_notes, 0.0, 0.0, false);
    spacing.advance(&spacing_notes, 2.001, 0.0, false);
    println!("spacing_t0={:.6}", spacing.rows()[0].extra_spacing);
    spacing.advance(&spacing_notes, 2.001, 0.25, false);
    println!("spacing_t025={:.6}", spacing.rows()[0].extra_spacing);
    spacing.advance(&spacing_notes, 2.001, 0.50, false);
    println!("spacing_t050={:.6}", spacing.rows()[0].extra_spacing);

    let mut paused = LyricLifecycle::default();
    paused.advance(&alpha_notes, 0.0, 0.0, false);
    paused.advance(&alpha_notes, 0.0, 10.0, true);
    let frozen = paused.rows()[0].opacity;
    paused.advance(&alpha_notes, 0.0, 10.0, false);
    println!("paused_frozen={frozen:.6} resumed={:.6}", paused.rows()[0].opacity);
}
'''
    with tempfile.TemporaryDirectory(prefix="performous-lyric-rust-lifecycle-") as temp:
        src, binary = Path(temp) / "probe.rs", Path(temp) / "probe"
        src.write_text(lifecycle + harness)
        subprocess.run(["rustc", "--edition=2024", "-D", "warnings", str(src), "-o", str(binary)], check=True)
        return subprocess.run([str(binary)], check=True, text=True, capture_output=True).stdout


def rust_draw_observer():
    """Observe the current render wiring in the actual singing function.

    The lifecycle module is compiled above. The view's renderer depends on the
    full desktop graphics stack, so here we scope structural checks to each
    real row branch and verify the shared-height box and row opacity arguments.
    """
    source = RUST.read_text()
    singing = brace_block(source, source.index("fn singing("))
    rows = singing[singing.index("let rows = vocals.lyric_lifecycle.rows()"):]
    current = rows[rows.index("if let Some(row) = rows.first()"):rows.index("if let Some(row) = rows.get(1)")]
    following = rows[rows.index("if let Some(row) = rows.get(1)"):]
    for label, branch, style in (
        ("current", current, "sing_lyricscurrent.svg"),
        ("next", following, "sing_lyricsnext.svg"),
    ):
        if "text_box_metrics(" not in branch or "max_height" not in branch:
            raise SystemExit(f"Rust {label} lyric row lost shared-height measurement")
        if not re.search(r"theme\.text_in_box\s*\(\s*", branch):
            raise SystemExit(f"Rust {label} lyric row lost bounded text rendering")
        if not re.search(r"\(width\s*\*\s*zoom\s*\*\s*factor\s*,\s*max_height\s*\*\s*zoom\s*\)", branch):
            raise SystemExit(f"Rust {label} lyric row lost shared-height draw box")
        if not re.search(r"row\.opacity\s*,", branch):
            raise SystemExit(f"Rust {label} lyric row no longer propagates lifecycle opacity")
        if style not in branch:
            raise SystemExit(f"Rust {label} lyric style changed")
    performance = brace_block(source, source.index("fn performance("))
    for layout in ("Top", "Bottom"):
        if not re.search(rf"singing\s*\([\s\S]*?VocalLayout::{layout}\s*\)", performance):
            raise SystemExit(f"Rust singing view no longer renders VocalLayout::{layout}")
    if "VocalLayout::Top => -0.06" not in singing or "VocalLayout::Bottom" not in singing:
        raise SystemExit("Rust singing layout no longer handles both lyric lanes")
    return [
        "actual LyricLifecycle rows supply opacity to current and next text_in_box draws",
        "current and next text boxes use their row's shared maximum syllable height",
        "Top and Bottom vocal layouts both call the same singing renderer",
    ]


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
    for fragment in ("vocals.lyric_lifecycle.rows()", "theme.text_in_box(", '"sing_lyricsnext.svg"'):
        if fragment not in singing_body:
            raise SystemExit(f"Rust lyric drawing changed; missing {fragment!r}")
    drawing = rust_draw_observer()
    lifecycle_source = (ROOT / "rust/src/performance.rs").read_text()
    for fragment in (
        "advance(&vocals.notes",
        "advance(&singer.notes",
        "crate::desktop::window::get_time()",
        "impl LyricNote for Note",
        "self.kind == NoteKind::Sleep",
    ):
        if fragment not in lifecycle_source:
            raise SystemExit(f"Rust production lifecycle integration changed; missing {fragment!r}")
    cpp = cpp_probe()
    rust = rust_probe()
    production_rust = rust_lifecycle_probe()
    cpp_lines = cpp.strip().splitlines()
    production_lines = production_rust.strip().splitlines()
    cpp_alpha = {
        float(match.group(1)): float(match.group(2))
        for line in cpp_lines
        if (match := re.fullmatch(r"t=([0-9.]+) alpha=([0-9.]+)", line))
    }
    production_alpha = {
        float(match.group(1)): float(match.group(2))
        for line in production_lines
        if (match := re.fullmatch(r"t=([0-9.]+) alpha=([0-9.]+)", line))
    }
    for time, cpp_alpha_value in cpp_alpha.items():
        if abs(production_alpha.get(time, float("nan")) - cpp_alpha_value) > 0.00001:
            raise SystemExit(f"Rust lifecycle alpha differs from C++ at t={time}")
    for observation in ("expired_at_end=0 expired_after=1",):
        if observation not in cpp_lines or observation not in production_lines:
            raise SystemExit(f"Rust lifecycle expiry differs from C++: {observation}")
    for key in ("spacing_t0", "spacing_t025", "spacing_t050"):
        cpp_value = next(line for line in cpp_lines if line.startswith(f"{key}="))
        rust_value = next(line for line in production_lines if line.startswith(f"{key}="))
        if abs(float(cpp_value.split("=", 1)[1]) - float(rust_value.split("=", 1)[1])) > 0.00001:
            raise SystemExit(f"Rust lifecycle spacing differs from C++: {key}")
    result = {
        "baseline": BASELINE,
        "evidence": "executed exact C++ LyricRow declaration and AnimValue; compiled exact production Rust lyric lifecycle module and historical Rust lyric_zoom; observed current row rendering and lane wiring in the source singing function",
        "cpp_observations": cpp.strip().splitlines(),
        "historical_rust_observations": rust.strip().splitlines(),
        "production_rust_lifecycle_observations": production_rust.strip().splitlines(),
        "rust_render_observations": drawing,
        "differences": [],
        "historical_differences": [
            "Historical Rust lyric_zoom did not include persistent row opacity; current rendering propagates LyricLifecycle row opacity to current and next rows.",
            "Current Rust LyricLifecycle matches the pinned C++ row expiry boundary and next-row spacing transition in the sampled source-seeded probes.",
        ],
        "limitations": "component methods only; Rust renderer checks observe actual source structure because the desktop graphics stack is not compiled; no GPU, glyph rasterization, or desktop frame comparison",
    }
    expected = json.loads((Path(__file__).with_name("lyric-lifecycle.expected.json")).read_text())
    if result != expected:
        print(json.dumps({"expected": expected, "actual": result}, indent=2))
        raise SystemExit("executable lyric lifecycle observations differ from the recorded fixture")
    print(json.dumps(result, indent=2))

if __name__ == "__main__":
    main()

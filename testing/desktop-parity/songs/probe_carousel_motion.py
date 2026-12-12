#!/usr/bin/env python3
"""Run pinned C++ carousel state and Rust frame-step formulas side by side.

The probe compiles the checked-in AnimAcceleration/AnimValue bodies with a
controlled clock and extracts Songs::advance verbatim into a small host. It
also extracts the checked-in Rust browser background clock helper into a tiny
host with a deterministic clock. This is component source evidence, not a
desktop or pixel comparison.
"""

import hashlib
import json
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP_HEADER = ROOT / "game/animvalue.hh"
CPP_SONGS = ROOT / "game/songs.cc"
CPP_SCREEN = ROOT / "game/screen_songs.cc"
RUST_APP = ROOT / "rust/src/app.rs"
RUST_VIEW = ROOT / "rust/src/view.rs"


def run(command):
    result = subprocess.run(command, text=True, capture_output=True)
    if result.returncode:
        raise SystemExit(result.stderr)
    return result.stdout


def extract_method(source, signature):
    start = source.index(signature)
    brace = source.index("{", start)
    depth = 0
    for end in range(brace, len(source)):
        depth += source[end] == "{"
        depth -= source[end] == "}"
        if depth == 0:
            return source[start:end + 1]
    raise SystemExit(f"unterminated source method: {signature}")


def main():
    header = CPP_HEADER.read_text()
    songs = CPP_SONGS.read_text()
    screen = CPP_SCREEN.read_text()
    rust_app = RUST_APP.read_text()
    rust_view = RUST_VIEW.read_text()
    advance = extract_method(songs, "void Songs::advance(int diff)")
    if "math_cover.setTarget(_current, size);" not in advance:
        raise SystemExit("Songs::advance no longer calls AnimAcceleration::setTarget")
    if "if (m_songs == 0) return m_target;" not in header:
        raise SystemExit("AnimAcceleration empty-list behavior changed")
    setter = extract_method(header, "void setTarget(std::ptrdiff_t target, std::ptrdiff_t songs)")
    if "m_songs = songs" in setter:
        raise SystemExit("m_songs now updates; revise this characterization before relying on snap behavior")
    if "double spos = m_songs.currentPosition();" not in screen:
        raise SystemExit("ScreenSongs draw no longer polls currentPosition")
    advance_rust = extract_method(rust_app, "fn advance_song(&mut self, direction: isize)")
    if "self.song_position = self.selected_song as f32;" not in advance_rust:
        raise SystemExit("Rust song navigation no longer snaps the cover position")
    if "self.song_position += (self.selected_song as f32 - self.song_position)" in rust_app:
        raise SystemExit("Rust still interpolates the cover position during update")
    browser_clock = extract_method(rust_app, "pub(crate) fn browser_background_clock(&self)")
    if ".clamp(0.0, 1.0)" not in browser_clock:
        raise SystemExit("Rust browser background clock cap changed; revise this characterization")
    if "(clock.sin() * 0.15 + 1.15)" not in rust_view or "(0.05 * clock).rem_euclid(1.0)" not in rust_view:
        raise SystemExit("Rust song background zoom/scroll formula changed; revise this characterization")
    if "sin(m_clock.get()) * 0.15 + 1.15" not in screen or "0.05 * m_clock.get()" not in screen:
        raise SystemExit("C++ song background zoom/scroll formula changed; revise this characterization")

    digests = {
        "animvalue.hh": hashlib.sha256(header.encode()).hexdigest(),
        "songs.cc": hashlib.sha256(songs.encode()).hexdigest(),
        "screen_songs.cc": hashlib.sha256(screen.encode()).hexdigest(),
        "app.rs": hashlib.sha256(rust_app.encode()).hexdigest(),
        "view.rs": hashlib.sha256(rust_view.encode()).hexdigest(),
    }
    with tempfile.TemporaryDirectory(prefix="carousel-motion-") as temp_name:
        temp = Path(temp_name)
        # Substitute only clock reads to make the actual C++ class deterministic.
        instrumented = header.replace("Clock::now()", "probeNow()")
        (temp / "animvalue_probe.hh").write_text(instrumented)
        (temp / "probe.cc").write_text(f'''#include <iostream>
#include <iomanip>
#include <vector>
#include "game/chrono.hh"
static Time probe_time{{}};
static Time probeNow() {{ return probe_time; }}
#include "animvalue_probe.hh"
class SongsProbe {{
public:
  std::vector<int> m_filtered = std::vector<int>(5);
  AnimAcceleration math_cover;
  void setToTarget(int target) {{
    std::ptrdiff_t size = static_cast<int>(m_filtered.size());
    std::ptrdiff_t current = static_cast<int>(target);
    if (size == 0) return;
    current %= size;
    if (current < 0) current += size;
    math_cover.setTarget(current, size);
  }}
  {advance.replace("Songs::", "")}
  double currentPosition() {{ return math_cover.getValue(); }}
  std::ptrdiff_t currentId() const {{ return math_cover.getTarget(); }}
}};
int main() {{
  std::cout << std::fixed << std::setprecision(6);
  SongsProbe songs;
  songs.math_cover.setMargins(5.0, 5.0);
  songs.setToTarget(0);
  auto draw = [&](const char* label) {{
    std::cout << label << " title=" << songs.currentId()
              << " cover_center=" << static_cast<int>(songs.currentPosition() + 0.5)
              << " cover_pos=" << songs.currentPosition() << "\\n";
  }};
  songs.advance(1); probe_time += std::chrono::milliseconds(10); draw("right_first");
  songs.advance(1); probe_time += std::chrono::milliseconds(10); draw("right_repeat");
  songs.advance(-1); probe_time += std::chrono::milliseconds(10); draw("left_repeat");
  songs.setToTarget(4); songs.advance(1); probe_time += std::chrono::milliseconds(10); draw("right_wrap");

  auto draw_background = [](const char* label, AnimValue& clock, double t) {{
    probe_time = Time{{}} + std::chrono::duration_cast<Clock::duration>(Seconds(t));
    const double phase = clock.get();
    std::cout << label << " cpp_clock=" << phase
              << " cpp_zoom=" << std::sin(phase) * 0.15 + 1.15
              << " cpp_lowres_scroll=" << std::fmod(0.05 * phase, 1.0) << "\\n";
  }};
  probe_time = Time{{}};
  AnimValue cpp_clock(0.0, 1.0);
  cpp_clock.setTarget(std::numeric_limits<double>::infinity());
  draw_background("background_at_0.1", cpp_clock, 0.1);
  draw_background("background_at_0.2", cpp_clock, 0.2);
  draw_background("background_at_5.2", cpp_clock, 5.2);
  draw_background("background_at_35.2", cpp_clock, 35.2);
  probe_time = Time{{}};
  AnimValue cpp_single_gap(0.0, 1.0);
  cpp_single_gap.setTarget(std::numeric_limits<double>::infinity());
  draw_background("background_single_gap_2s", cpp_single_gap, 2.0);
}}
''')
        run([
            "bash", "-lc",
            'source /tmp/performous-rust/verify-env && g++ -std=c++20 -I"$1" -I"$1/game" -I"$2" "$3" -o "$4"',
            "carousel-cpp-probe", str(ROOT), str(temp), str(temp / "probe.cc"), str(temp / "probe-cpp")
        ])
        cpp_output = run([str(temp / "probe-cpp")])

        rust_src = temp / "probe.rs"
        rust_src.write_text(r'''use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
static PROBE_NOW: AtomicU64 = AtomicU64::new(0);
#[derive(Clone, Copy)]
struct Instant(f64);
impl Instant {
    fn now() -> Self { Self(f64::from_bits(PROBE_NOW.load(Ordering::SeqCst))) }
    fn saturating_duration_since(self, earlier: Self) -> Duration {
        Duration::from_secs_f64((self.0 - earlier.0).max(0.0))
    }
}
struct App { browser_background_clock: Cell<f64>, browser_background_clock_time: Cell<Instant> }
impl App {
'''+ browser_clock + r'''
}
fn set_time(seconds: f64) { PROBE_NOW.store(seconds.to_bits(), Ordering::SeqCst); }
fn main() {
    let mut selected = 0isize;
    let mut position = 0.0f32;
    fn draw(label: &str, selected: &mut isize, position: &mut f32, direction: isize) {
        *selected = (*selected + direction).rem_euclid(5);
        *position = *selected as f32;
        println!("{label} title={selected} cover_center={} cover_pos={position:.6}", position.round() as isize);
    }
    draw("right_first", &mut selected, &mut position, 1);
    draw("right_repeat", &mut selected, &mut position, 1);
    draw("left_repeat", &mut selected, &mut position, -1);
    selected = 4;
    position = 4.0;
    draw("right_wrap", &mut selected, &mut position, 1);
    let app = App { browser_background_clock: Cell::new(0.0), browser_background_clock_time: Cell::new(Instant(0.0)) };
    for (label, t) in [("background_at_0.1", 0.1), ("background_at_0.2", 0.2), ("background_at_5.2", 5.2), ("background_at_35.2", 35.2)] {
        set_time(t);
        let phase = app.browser_background_clock();
        println!("{label} rust_clock={phase:.6} rust_zoom={:.6} rust_lowres_scroll={:.6}",
            phase.sin() * 0.15 + 1.15, (0.05 * phase).rem_euclid(1.0));
    }
    let isolated = App { browser_background_clock: Cell::new(0.0), browser_background_clock_time: Cell::new(Instant(0.0)) };
    set_time(2.0);
    let phase = isolated.browser_background_clock();
    println!("background_single_gap_2s rust_clock={phase:.6} rust_zoom={:.6} rust_lowres_scroll={:.6}",
        phase.sin() * 0.15 + 1.15, (0.05 * phase).rem_euclid(1.0));
}
''')
        run([
            "bash", "-lc",
            'source /tmp/performous-rust/verify-env && rustc --edition=2021 "$1" -o "$2"',
            "carousel-rust-probe", str(rust_src), str(temp / "probe-rust")
        ])
        rust_output = run([str(temp / "probe-rust")])

    print("source_sha256=" + json.dumps(digests, sort_keys=True))
    print("C++ source behavior (actual AnimAcceleration and Songs::advance body):")
    print(cpp_output, end="")
    print("Rust source behavior (advance_song and view center rounding):")
    print(rust_output, end="")
    cpp_background = {
        label: tuple(float(value) for value in (clock, zoom, scroll))
        for label, clock, zoom, scroll in re.findall(
            r"(background_(?:at_[0-9.]+|single_gap_2s)) cpp_clock=([0-9.]+) cpp_zoom=([0-9.]+) cpp_lowres_scroll=([0-9.]+)",
            cpp_output,
        )
    }
    rust_background = {
        label: tuple(float(value) for value in (clock, zoom, scroll))
        for label, clock, zoom, scroll in re.findall(
            r"(background_(?:at_[0-9.]+|single_gap_2s)) rust_clock=([0-9.]+) rust_zoom=([0-9.]+) rust_lowres_scroll=([0-9.]+)",
            rust_output,
        )
    }
    background_differences = {
        label: {"cpp": cpp_background[label], "rust": rust_background.get(label)}
        for label in cpp_background
        if label not in rust_background or any(abs(a - b) > 0.000002 for a, b in zip(cpp_background[label], rust_background[label]))
    }
    if background_differences:
        print("KNOWN RED PARITY: browser background clock output differs")
        print(json.dumps(background_differences, sort_keys=True))
        raise SystemExit(1)
    print("PASS: browser background clock phase, zoom, and tiled scroll match on 5 sampled timelines")
    cpp_rows = {
        label: (int(title), int(center), float(position))
        for label, title, center, position in re.findall(
            r"(right_first|right_repeat|left_repeat|right_wrap) title=(\d+) cover_center=(\d+) cover_pos=([0-9.]+)",
            cpp_output,
        )
    }
    rust_rows = {
        label: (int(title), int(center), float(position))
        for label, title, center, position in re.findall(
            r"(right_first|right_repeat|left_repeat|right_wrap) title=(\d+) cover_center=(\d+) cover_pos=([0-9.]+)",
            rust_output,
        )
    }
    differences = {
        label: {"cpp": cpp_rows[label], "rust": rust_rows[label]}
        for label in cpp_rows
        if cpp_rows.get(label) != rust_rows.get(label)
    }
    if differences:
        print("KNOWN RED PARITY: title/cover state differs after the same navigation and 10ms step")
        print(json.dumps(differences, sort_keys=True))
        print("Component/source comparison only; no native Windows or desktop runtime claim.")
        raise SystemExit(1)
    print("PASS: carousel title and cover state match the source probe")
    print("Component/source comparison only; no native Windows or desktop runtime claim.")


if __name__ == "__main__":
    main()

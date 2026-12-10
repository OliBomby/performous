#!/usr/bin/env bash
set -euo pipefail
repo=$(git rev-parse --show-toplevel)
out=$(mktemp -d "${TMPDIR:-/tmp}/performous-skip-cpp.XXXXXX")
trap 'rm -rf "$out"' EXIT
source /tmp/performous-rust/verify-env
python3 - "$repo" "$out" <<'PY'
import hashlib, json, pathlib, sys
repo, out = map(pathlib.Path, sys.argv[1:])
cpp_path = repo / "game/screen_sing.cc"
expected = json.loads((repo / "testing/desktop-parity/source-provenance.json").read_text())["files"]["game/screen_sing.cc"]
if hashlib.sha256(cpp_path.read_bytes()).hexdigest() != expected:
    raise SystemExit("game/screen_sing.cc is not from pinned C++ baseline")
cpp = cpp_path.read_text()

def block(source, marker):
    start = source.index(marker)
    brace = source.index("{", start)
    depth, pos = 1, brace + 1
    while depth:
        if source[pos] == "{": depth += 1
        elif source[pos] == "}": depth -= 1
        pos += 1
    return source[start:pos]

seek = block(cpp, "else if (status == Song::Status::INSTRUMENTAL_BREAK)")
prompt = block(cpp, 'if (status == Song::Status::INSTRUMENTAL_BREAK) {\n\t\t\t\tstatustxt')
cpp_main = r'''#include <algorithm>
#include <iostream>
#include <limits>
#include <string>
#include <vector>
struct Song { enum class Status { INSTRUMENTAL_BREAK }; };
static const char* _(const char* text) { return text; }
static double getNaN() { return std::numeric_limits<double>::quiet_NaN(); }
struct Layout { double begin; double lyrics_begin() const { return begin; } };
struct Audio { double at = 20.0; void seek(double d) { at += d; } };
int main() {
  double time = 20.0, diff;
  std::vector<Layout*> m_layout_singer{new Layout{30.0}, new Layout{27.0}};
  Audio m_audio; std::string statustxt = "00:20";
  Song::Status status = Song::Status::INSTRUMENTAL_BREAK;
  '''
cpp_main += prompt + r'''
  std::cout << "prompt=" << statustxt.substr(5) << '\n';
  ''' + seek.replace("else if", "if", 1) + r'''
  std::cout << "cpp_position=" << m_audio.at << '\n';
  for (auto p : m_layout_singer) delete p;
}
'''
# The extracted prompt block refers only to status/statustxt, matching its source body.
(out / "cpp.cc").write_text(cpp_main)

rust_path = repo / "rust/src/app.rs"
rust = rust_path.read_text()
needle = "} else if nav == Nav::Start\\n            && game.mode == Mode::Vocals"
start = rust.index(needle.replace("\\n", "\n")) + 2
rust_clause = block(rust, rust[start:rust.index("{", start)])
rust_harness = r'''#![allow(dead_code)]
#[derive(PartialEq)] enum Nav { Start, Back }
#[derive(PartialEq)] enum Mode { Vocals }
struct Note { begin: f64 }
struct Vocals { notes: Vec<Note> }
mod performance { pub enum Chart { Vocals(super::Vocals) } }
struct Game { mode: Mode, chart: performance::Chart, time: f64, paused: bool }
struct Transport { position: f64 }
impl Transport { fn seek(&mut self, p: f64) { self.position = p; } }
struct Harness { performance: Option<Game>, transport: Transport, pause_selection: usize }
impl Harness {
fn run(&mut self, nav: Nav) {
 let Some(game) = &mut self.performance else { return; };
 if nav == Nav::Back { game.paused = !game.paused; }
 else if game.paused { match nav { Nav::Start => {}, _ => {} } }
 ''' + rust_clause + r'''
}
}
fn main() {
 let mut h = Harness { performance: Some(Game { mode: Mode::Vocals,
   chart: performance::Chart::Vocals(Vocals { notes: vec![Note { begin: 27.0 }, Note { begin: 30.0 }] }),
   time: 20.0, paused: false }), transport: Transport { position: 20.0 }, pause_selection: 0 };
 h.run(Nav::Start);
 println!("rust_position={}", h.transport.position);
}
'''
(out / "rust.rs").write_text(rust_harness)
PY
c++ -std=c++17 -O0 "$out/cpp.cc" -o "$out/cpp-capture"
rustc --edition=2024 "$out/rust.rs" -o "$out/rust-capture"
{
  "$out/cpp-capture"
  "$out/rust-capture"
} > "$out/actual.txt"
diff -u "$repo/testing/desktop-parity/playback/instrumental-skip.expected.txt" "$out/actual.txt"
cat "$out/actual.txt"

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

rust_path = repo / "rust/src/performance.rs"
rust = rust_path.read_text()
status = block(rust, "fn vocal_status(")
seek = block(rust, "fn instrumental_skip<")
view = (repo / "rust/src/view.rs").read_text()
prompt = view.split('timer.push_str("', 1)[1].split('"', 1)[0]
rust_harness = r'''#![allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum VocalStatus { Normal, InstrumentalBreak, Finished }
struct Note { begin: f64, end: f64 }
''' + status + seek + r'''
fn main() {
 let notes = [Note { begin: 27.0, end: 28.0 }, Note { begin: 30.0, end: 31.0 }];
 let status = vocal_status(20.0, &notes);
 assert_eq!(status, VocalStatus::InstrumentalBreak);
 assert_eq!(vocal_status(20.0, &[Note { begin: 24.0, end: 25.0 }]), VocalStatus::Normal);
 let prompt = if status == VocalStatus::InstrumentalBreak { "''' + prompt + r'''" } else { "" };
 let diff = instrumental_skip(20.0, [&notes[..]]).unwrap();
 assert_eq!(diff, 4.0);
 let lead = [Note { begin: 30.0, end: 31.0 }];
 let harmony = [Note { begin: 27.0, end: 29.0 }];
 assert_eq!(instrumental_skip(20.0, [&lead[..], &harmony[..]]), Some(4.0));
 assert_eq!(instrumental_skip(-1.0, [&lead[..]]), Some(28.0));
 assert_eq!(instrumental_skip(32.0, [&lead[..]]), None);
 println!("prompt={prompt}");
 println!("rust_position={}", 20.0 + diff);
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
python3 - "$repo" "$out/actual.txt" <<'PY'
import pathlib, sys
repo, actual = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
lines = actual.read_text().splitlines()
baseline = (repo / "testing/desktop-parity/playback/instrumental-skip.expected.txt").read_text().splitlines()
if lines[0] != baseline[0] or lines[1] != baseline[1]:
    raise SystemExit("C++ capture differs from the recorded characterization")
if lines[2] != lines[0] or lines[3] != "rust_position=24":
    raise SystemExit("Rust production helpers differ from the C++ prompt or seek")
PY
cat "$out/actual.txt"

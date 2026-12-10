#!/usr/bin/env bash
set -euo pipefail
repo=$(git rev-parse --show-toplevel)
out=$(mktemp -d "${TMPDIR:-/tmp}/performous-navigation-parity.XXXXXX")
trap 'rm -rf "$out"' EXIT

# Expected outputs are the pinned C++ Songs::advance executable component capture.
"$repo/testing/desktop-parity/playback/capture-navigation.sh" > "$out/cpp.txt"
python3 - "$repo/rust/src/app.rs" "$out/harness.rs" <<'PY'
import pathlib, sys
source = pathlib.Path(sys.argv[1]).read_text()
marker = "fn advance_song(&mut self, direction: isize) {"
start = source.index(marker)
pos = start + len(marker)
depth = 1
while depth:
    if source[pos] == "{": depth += 1
    elif source[pos] == "}": depth -= 1
    pos += 1
method = source[start:pos]
prefix = r'''use std::time::Instant;
struct App { filtered: Vec<usize>, selected_song: usize, last_navigation: Instant }
impl App {
'''
main = r'''
fn main() {
    let cases = [("forward", 4usize, 3usize, 1isize),
                 ("backward", 4, 0, -1),
                 ("empty", 0, 7, 1),
                 ("multiple", 4, 1, 10)];
    for (name, count, selected, direction) in cases {
        let mut app = App { filtered: vec![0; count], selected_song: selected,
                            last_navigation: Instant::now() };
        app.advance_song(direction);
        println!("{}={}", name, app.selected_song);
    }
}
'''
pathlib.Path(sys.argv[2]).write_text(prefix + method + "\n}\n" + main)
PY
rustc --edition=2024 "$out/harness.rs" -o "$out/rust-navigation"
"$out/rust-navigation" > "$out/rust.txt"
python3 - "$out/cpp.txt" "$out/rust.txt" <<'PY'
import pathlib, sys
def parse(path):
    return dict(line.strip().split("=", 1) for line in pathlib.Path(path).read_text().splitlines())
cpp, rust = map(parse, sys.argv[1:])
print("C++ baseline:", ", ".join(f"{k}={v}" for k, v in cpp.items()))
print("Rust method: ", ", ".join(f"{k}={v}" for k, v in rust.items()))
diffs = [(k, cpp[k], rust.get(k)) for k in cpp if rust.get(k) != cpp[k]]
if diffs:
    for key, expected, actual in diffs:
        print(f"DIFF {key}: C++={expected}, Rust={actual}")
    raise SystemExit(1)
print("PASS: Rust navigation matches the C++ component capture")
PY

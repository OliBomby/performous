#!/usr/bin/env bash
set -euo pipefail
repo=$(git rev-parse --show-toplevel)
out=$(mktemp -d "${TMPDIR:-/tmp}/performous-navigation-cpp.XXXXXX")
trap 'rm -rf "$out"' EXIT
python3 - "$repo" "$out/capture.cc" <<'PY'
import hashlib, json, pathlib, sys
repo, target = map(pathlib.Path, sys.argv[1:])
path = "game/songs.cc"
source = (repo / path).read_text()
expected = json.loads((repo / "testing/desktop-parity/source-provenance.json").read_text())["files"][path]
if hashlib.sha256((repo / path).read_bytes()).hexdigest() != expected: raise SystemExit(f"{path} is not from pinned C++ baseline")
marker = "void Songs::advance(int diff) {"
start = source.index(marker)
pos = start + len(marker)
depth = 1
while depth:
    if source[pos] == "{": depth += 1
    elif source[pos] == "}": depth -= 1
    pos += 1
method = source[start:pos]
scaffold = r'''#include <cstddef>
#include <iostream>
struct Cover {
  std::ptrdiff_t target = 0;
  std::ptrdiff_t getTarget() const { return target; }
  void setTarget(std::ptrdiff_t value, std::ptrdiff_t) { target = value; }
};
struct Songs {
  int count = 0;
  Cover math_cover;
  void advance(int diff);
};
'''
main = r'''
int main() {
  Songs forward; forward.count = 4; forward.math_cover.target = 3; forward.advance(1);
  std::cout << "forward=" << forward.math_cover.target << '\n';
  Songs backward; backward.count = 4; backward.math_cover.target = 0; backward.advance(-1);
  std::cout << "backward=" << backward.math_cover.target << '\n';
  Songs empty; empty.math_cover.target = 7; empty.advance(1);
  std::cout << "empty=" << empty.math_cover.target << '\n';
  Songs multiple; multiple.count = 4; multiple.math_cover.target = 1; multiple.advance(10);
  std::cout << "multiple=" << multiple.math_cover.target << '\n';
}
'''
method = method.replace("m_filtered.size()", "count")
target.write_text(scaffold + "\n" + method + "\n" + main)
PY
c++ -std=c++17 -O0 "$out/capture.cc" -o "$out/navigation"
"$out/navigation"

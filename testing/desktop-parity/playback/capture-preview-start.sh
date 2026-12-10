#!/usr/bin/env bash
set -euo pipefail
repo=$(git rev-parse --show-toplevel)
out=$(mktemp -d "${TMPDIR:-/tmp}/performous-playback-cpp.XXXXXX")
trap 'rm -rf "$out"' EXIT
python3 - "$repo" "$out/capture.cc" <<'PY'
import hashlib, json, pathlib, sys
repo, target = map(pathlib.Path, sys.argv[1:])
path = "game/song_playback.cc"
source = (repo / path).read_text()
expected = json.loads((repo / "testing/desktop-parity/source-provenance.json").read_text())["files"][path]
if hashlib.sha256((repo / path).read_bytes()).hexdigest() != expected: raise SystemExit(f"{path} is not from pinned C++ baseline")
marker = "double Song::getPreviewStart() {"
start = source.index(marker)
pos = start + len(marker)
depth = 1
while depth:
    if source[pos] == "{": depth += 1
    elif source[pos] == "}": depth -= 1
    pos += 1
method = source[start:pos]
scaffold = r'''#include <cmath>
#include <iostream>
struct Song {
  enum class Type { NONE, INI };
  Type type = Type::NONE;
  double preview_start = std::nan("");
  double duration = 0.0;
  double getDurationSeconds() { return duration; }
  double getPreviewStart();
};
'''
main = r'''
int main() {
  Song shortSong; shortSong.duration = 49.9;
  std::cout << "short=" << shortSong.getPreviewStart() << '\n';
  Song longSong; longSong.duration = 50.0;
  std::cout << "long=" << longSong.getPreviewStart() << '\n';
  Song iniSong; iniSong.type = Song::Type::INI; iniSong.duration = 120.0;
  std::cout << "ini=" << iniSong.getPreviewStart() << '\n';
  Song explicitSong; explicitSong.preview_start = 17.5; explicitSong.duration = 120.0;
  std::cout << "explicit=" << explicitSong.getPreviewStart() << '\n';
}
'''
target.write_text(scaffold + "\n" + method + "\n" + main)
PY
c++ -std=c++17 -O0 "$out/capture.cc" -o "$out/preview-start"
"$out/preview-start"

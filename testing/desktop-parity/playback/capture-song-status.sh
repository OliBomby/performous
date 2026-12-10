#!/usr/bin/env bash
set -euo pipefail
repo=$(git rev-parse --show-toplevel)
out=$(mktemp -d "${TMPDIR:-/tmp}/performous-song-status-cpp.XXXXXX")
trap 'rm -rf "$out"' EXIT
python3 - "$repo" "$out/capture.cc" <<'PY'
import hashlib, json, pathlib, sys
repo, target = map(pathlib.Path, sys.argv[1:])
path = "game/song_playback.cc"
source = (repo / path).read_text()
expected = json.loads((repo / "testing/desktop-parity/source-provenance.json").read_text())["files"][path]
if hashlib.sha256((repo / path).read_bytes()).hexdigest() != expected: raise SystemExit(f"{path} is not from pinned C++ baseline")
marker = "Song::Status Song::status(double time, ScreenSing* song) {"
start = source.index(marker)
pos = start + len(marker)
depth = 1
while depth:
    if source[pos] == "{": depth += 1
    elif source[pos] == "}": depth -= 1
    pos += 1
method = source[start:pos]
scaffold = r'''#include <algorithm>
#include <iostream>
#include <vector>
struct Note { double begin = 0, end = 0; };
using Notes = std::vector<Note>;
struct VocalTrack { Notes notes; };
struct ScreenSing {
  bool menu = false, duet = false;
  int selected = 0;
  struct Menu { bool open; bool isOpen() const { return open; } };
  Menu getMenu() const { return {menu}; }
  bool singingDuet() const { return duet; }
  int selectedVocalTrack() const { return selected; }
};
namespace SongParserUtil { constexpr int DUET_BOTH = 1; }
struct Song {
  enum class Status { NORMAL, FINISHED, INSTRUMENTAL_BREAK };
  std::vector<VocalTrack> vocalTracks;
  VocalTrack& getVocalTrack(int i) { return vocalTracks.at(i); }
  Status status(double time, ScreenSing* song);
};
'''
main = r'''
static const char* name(Song::Status value) {
  switch (value) {
    case Song::Status::NORMAL: return "normal";
    case Song::Status::FINISHED: return "finished";
    case Song::Status::INSTRUMENTAL_BREAK: return "instrumental_break";
  }
  return "unknown";
}
int main() {
  Song song; song.vocalTracks.resize(1);
  song.vocalTracks[0].notes = {{10.0, 12.0}, {20.0, 22.0}};
  ScreenSing screen;
  std::cout << "before_upcoming=" << name(song.status(5.0, &screen)) << '\n';
  std::cout << "near_note=" << name(song.status(8.0, &screen)) << '\n';
  std::cout << "finished=" << name(song.status(23.0, &screen)) << '\n';
  screen.menu = true;
  std::cout << "menu_open=" << name(song.status(23.0, &screen)) << '\n';
  Song nonvocal;
  screen.menu = false;
  std::cout << "no_vocals=" << name(nonvocal.status(23.0, &screen)) << '\n';
}
'''
target.write_text(scaffold + "\n" + method + "\n" + main)
PY
c++ -std=c++17 -O0 "$out/capture.cc" -o "$out/song-status"
"$out/song-status"

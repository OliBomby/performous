#!/usr/bin/env python3
"""Compile and execute the pinned C++ Game::drawLogo body against recording stubs.

This is component-level behavior evidence, not a desktop/rendered capture.
"""
import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE / "draw-logo-component.json"


def original_body() -> str:
    source_path = ROOT / "game/game.cc"
    source_bytes = source_path.read_bytes()
    expected = json.loads((HERE.parent / "source-provenance.json").read_text())["files"]["game/game.cc"]
    digest = hashlib.sha256(source_bytes).hexdigest()
    if digest != expected:
        raise RuntimeError(f"game/game.cc provenance mismatch ({digest}); expected baseline {BASELINE} content")
    source = source_bytes.decode("utf-8-sig")
    marker = "void Game::drawLogo()"
    start = source.index(marker)
    opening = source.index("{", start)
    depth = 0
    for end in range(opening, len(source)):
        if source[end] == "{":
            depth += 1
        elif source[end] == "}":
            depth -= 1
            if depth == 0:
                return source[opening + 1:end]
    raise RuntimeError("unterminated Game::drawLogo body")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--record", action="store_true", help="write observed output fixture")
    args = parser.parse_args()
    body = original_body()
    harness = r'''#include <algorithm>
#include <cmath>
#include <iomanip>
#include <iostream>
struct Dimensions {
  float ar = 2.0f, x = 0, y = 0, width = 0, height = 0;
  Dimensions& fixedHeight(float h) { width = h * ar; height = h; return *this; }
  Dimensions& left(float v) { x = v; return *this; }
  Dimensions& screenTop(float v) { y = v; return *this; }
};
float smoothstep(float x) { x = std::clamp(x, 0.0f, 1.0f); return x*x*(3.0f-2.0f*x); }
struct Logo { Dimensions dimensions; void draw(int) const; };
struct Draw { float x,y,w,h; } observed{};
void Logo::draw(int) const { observed = {dimensions.x, dimensions.y, dimensions.width, dimensions.height}; }
struct Anim { float value; float get() const { return value; } };
struct Game { int m_window=0; Logo m_logo; Anim m_logoAnim; void drawLogo(); };
void Game::drawLogo() {
'''
    harness += body
    harness += r'''}
int main() {
  Game game;
  for (float animation : {0.0f, 0.25f, 0.5f}) {
    game.m_logoAnim.value = animation;
    game.drawLogo();
    std::cout << std::fixed << std::setprecision(6)
      << "{\"animation\":" << animation << ",\"draw\":{\"x\":" << observed.x
      << ",\"y\":" << observed.y << ",\"width\":" << observed.w
      << ",\"height\":" << observed.h << "}}\n";
  }
}
'''
    with tempfile.TemporaryDirectory() as tmp:
        cpp, exe = Path(tmp) / "probe.cc", Path(tmp) / "probe"
        cpp.write_text(harness)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror", str(cpp), "-o", str(exe)], check=True)
        output = subprocess.check_output([str(exe)], text=True)
    observed = [json.loads(line) for line in output.splitlines()]
    fixture = {"evidence": "executable original C++ component body with recording stubs; not desktop capture",
               "baseline": BASELINE, "source": "game/game.cc::Game::drawLogo", "observed": observed}
    encoded = json.dumps(fixture, indent=2) + "\n"
    if args.record:
        FIXTURE.write_text(encoded)
        print(f"recorded {FIXTURE}")
    else:
        expected = json.loads(FIXTURE.read_text())
        if expected != fixture:
            raise SystemExit("component output differs from fixture; use --record after reviewing source provenance")
        print("Game::drawLogo executable component probe matches recorded fixture (3 animation inputs)")

if __name__ == "__main__":
    main()

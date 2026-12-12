#!/usr/bin/env python3
"""Execute the pinned C++ loading methods against small recording stubs."""
import argparse
import hashlib
import json
import re
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE / "loading-component.json"


def method_body(source: str, marker: str) -> str:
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
    raise RuntimeError(f"unterminated method {marker}")


def original_bodies() -> tuple[str, str, float]:
    source_path = ROOT / "game/game.cc"
    source_bytes = source_path.read_bytes()
    expected = json.loads((HERE.parent / "source-provenance.json").read_text())["files"]["game/game.cc"]
    digest = hashlib.sha256(source_bytes).hexdigest()
    if digest != expected:
        raise RuntimeError(f"game/game.cc provenance mismatch ({digest}); expected pinned baseline {BASELINE}")
    source = source_bytes.decode("utf-8-sig")
    anchor = re.search(r"m_textMessage\.dimensions\.middle\(\)\.center\(([-+0-9.]+)f\);", source)
    if not anchor:
        raise RuntimeError("could not find the pinned notification text placement in Game constructor")
    return (method_body(source, "void Game::loading("),
            method_body(source, "void Game::drawLoading("), float(anchor.group(1)))


HARNESS = r'''#include <cmath>
#include <cstdlib>
#include <iomanip>
#include <iostream>
#include <string>
#include <utility>
#include <vector>
struct Color { float r,g,b,a; Color(float r_,float g_,float b_,float a_):r(r_),g(g_),b(b_),a(a_){} };
struct Window;
struct ColorTrans { ColorTrans(Window&, Color); };
struct Shader {};
Shader* getShader(Window&, const char*);
struct UseShader { UseShader(Shader*); };
struct Game;
struct VertexArray {
  void vertex(float x,float y) { vertices.push_back({x,y}); }
  void draw(int);
  static std::vector<std::vector<std::pair<float,float>>> all;
  std::vector<std::pair<float,float>> vertices;
};
std::vector<std::vector<std::pair<float,float>>> VertexArray::all;
namespace glutil { using VertexArray = ::VertexArray; }
constexpr int GL_TRIANGLE_STRIP=5;
static std::vector<std::string> events;
static std::vector<Color> colors;
static int shader_count=0, swap_count=0, blank_count=0;
ColorTrans::ColorTrans(Window&, Color c) { colors.push_back(c); }
Shader* getShader(Window&, const char*) { ++shader_count; static Shader shader; return &shader; }
UseShader::UseShader(Shader*) {}
void VertexArray::draw(int mode) { if(mode!=GL_TRIANGLE_STRIP) std::abort(); all.push_back(vertices); }
struct Window {
  void blank() { ++blank_count; events.push_back("blank"); }
  template<class F> void render(Game&, F f) { events.push_back("render.begin"); f(); events.push_back("render.end"); }
  void swap() { ++swap_count; events.push_back("swap"); }
};
struct Game {
  Window m_window; float m_loadingProgress=0;
  void flashMessage(const std::string&, float, float, float);
  void drawLogo() { events.push_back("logo"); }
  void drawNotifications() { events.push_back("notifications"); }
  void loading(const std::string&, float);
  void drawLoading();
};
void Game::flashMessage(const std::string& msg,float,float,float) { events.push_back("status:"+msg); }
void Game::loading(const std::string& message, float progress) {
'''


def build_harness(loading: str, drawing: str) -> str:
    return HARNESS + loading + "\n}\nvoid Game::drawLoading() {\n" + drawing + r'''
}
int main() {
  Game game;
  for (float progress : {0.0f, 0.125f, 0.5f, 1.0f}) {
    events.clear(); colors.clear(); VertexArray::all.clear(); shader_count=0; swap_count=0; blank_count=0;
    game.loading("Loading", progress);
    std::cout << std::fixed << std::setprecision(6)
      << "{\"progress\":" << progress << ",\"stored_progress\":" << game.m_loadingProgress
      << ",\"events\":[";
    for (size_t i=0;i<events.size();++i) { if(i) std::cout << ","; std::cout << "\"" << events[i] << "\""; }
    std::cout << "],\"segments\":[";
    for (size_t i=0;i<VertexArray::all.size();++i) { if(i) std::cout << ","; auto const& v=VertexArray::all[i];
      std::cout << "{\"alpha\":" << colors[i].a << ",\"vertices\":[";
      for (size_t j=0;j<v.size();++j) { if(j) std::cout << ","; std::cout << "[" << v[j].first << "," << v[j].second << "]"; }
      std::cout << "]}";
    }
    std::cout << "],\"bar_segment_count\":" << VertexArray::all.size() << ",\"shader_uses\":" << shader_count << ",\"blank_calls\":" << blank_count
      << ",\"swap_calls\":" << swap_count << "}\n";
  }
}
'''


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--record", action="store_true", help="write observed output fixture")
    args = parser.parse_args()
    loading, drawing, notification_y = original_bodies()
    with tempfile.TemporaryDirectory() as tmp:
        cpp, exe = Path(tmp) / "probe.cc", Path(tmp) / "probe"
        cpp.write_text(build_harness(loading, drawing))
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror", str(cpp), "-o", str(exe)], check=True)
        output = subprocess.check_output([str(exe)], text=True)
    observed = [json.loads(line) for line in output.splitlines()]
    fixture = {"evidence": "executable original C++ loading and drawLoading method bodies with recording stubs; not desktop capture",
               "baseline": BASELINE, "source": ["game/game.cc::Game::loading", "game/game.cc::Game::drawLoading", "game/game.cc::Game::Game notification placement"],
               "notification_anchor": [0.0, notification_y], "observed": observed}
    encoded = json.dumps(fixture, indent=2) + "\n"
    if args.record:
        FIXTURE.write_text(encoded)
        print(f"recorded {FIXTURE}")
    else:
        expected = json.loads(FIXTURE.read_text())
        if expected != fixture:
            raise SystemExit("loading component output differs from fixture; use --record after reviewing source provenance")
        print("Game loading executable component probe matches recorded fixture (4 progress inputs)")


if __name__ == "__main__":
    main()

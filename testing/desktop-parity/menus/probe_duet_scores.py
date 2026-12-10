#!/usr/bin/env python3
"""Compile the pinned C++/Rust score draw methods against typed recorders.

Component characterization only: it records geometry, colors, and score text;
it does not render pixels or claim a full desktop differential.
"""
import hashlib
import json
import os
import subprocess
import tempfile
import argparse
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CPP_FILE = ROOT / "game/layout_singer.cc"
RUST_FILE = ROOT / "rust/src/view.rs"
CAPTURE = Path("/tmp/performous-cpp-native-out/captures/run-05/performance.png")
FIXTURE = HERE / "duet-score-component.json"


def body(source: str, marker: str) -> str:
    start = source.index(marker)
    opening = source.index("{", start)
    depth = 0
    for end in range(opening, len(source)):
        depth += (source[end] == "{") - (source[end] == "}")
        if depth == 0:
            return source[opening + 1:end]
    raise RuntimeError(f"unterminated body: {marker}")


CPP_STUBS = r'''#include <iostream>
#include <list>
#include <memory>
#include <string>
#include <vector>
#include <sstream>
#define _(x) std::string(x)
template<class... A> std::string score_format(char const*, A... a) { char b[32]; std::snprintf(b,sizeof(b),"%04u",a...); return b; }
namespace fmt { template<class... A> std::string format(char const*, A... a) { return score_format("",a...); } }
float clamp(float v) { return v < 0 ? 0 : v > 1 ? 1 : v; }
struct Color { float r,g,b,a; Color(float rr,float gg,float bb,float aa):r(rr),g(gg),b(bb),a(aa){} };
struct Name { std::string name; };
struct Player { Name m_vocal; Color m_color; float active; unsigned score; double m_prevLineScore=0; struct Fade {double get()const{return 0;}} m_feedbackFader;
 float activity()const{return active;} unsigned getScore()const{return score;} };
struct Database { std::list<Player> cur; };
struct Window {};
static Color current_color{1,1,1,1};
struct ColorTrans { ColorTrans(Window&,Color c){current_color=c;} ~ColorTrans(){} };
struct Anchor { std::string kind; float value=0; };
struct Dimensions { Anchor a; Dimensions& left(float v){a={"left",v};return *this;} Dimensions& middle(float v){a={"middle",v};return *this;} Dimensions& right(float v){a={"right",v};return *this;} Dimensions& center(float v){a={"center",v};return *this;} Dimensions& screenTop(float v){a={"screenTop",v};return *this;} Dimensions& fixedWidth(float){return *this;} Dimensions& fixedHeight(float){return *this;} };
struct SvgTxtThemeSimple { Dimensions d; std::string text; Dimensions& dimensions(){return d;} void render(std::string s){text=s;} void draw(Window&){std::cout<<"score\t"<<text<<"\t"<<d.a.kind<<"\t"<<d.a.value<<"\t"<<current_color.r<<"\t"<<current_color.g<<"\t"<<current_color.b<<"\t"<<current_color.a<<"\n";} };
struct Texture { Dimensions dimensions; void draw(Window&){std::cout<<"badge\t"<<dimensions.a.kind<<"\t"<<dimensions.a.value<<"\t"<<current_color.r<<"\t"<<current_color.g<<"\t"<<current_color.b<<"\t"<<current_color.a<<"\n";} };
struct LayoutSinger { enum class PositionMode { FULL, TOP, BOTTOM, LEFT, RIGHT }; Database& m_database; Name m_vocal; std::unique_ptr<Texture> m_player_icon; std::unique_ptr<SvgTxtThemeSimple> m_score_text[4],m_line_rank_text[4]; LayoutSinger(Database& d,std::string vocal):m_database(d),m_vocal{std::move(vocal)},m_player_icon(new Texture){for(int i=0;i<4;i++){m_score_text[i].reset(new SvgTxtThemeSimple);m_line_rank_text[i].reset(new SvgTxtThemeSimple);}} void drawScore(Window&,PositionMode); };
'''

CPP_MAIN = r'''int main(){ Database db; db.cur.push_back({{"Lead"},{0.0f,43.75f/255.0f,1.0f,1.0f},1,1234}); db.cur.push_back({{"Harmony"},{1.0f,0.0f,0.0f,1.0f},1,5678}); Window w; LayoutSinger lead(db,"Lead"), harmony(db,"Harmony"); std::cout<<"track\tLead\n";lead.drawScore(w,LayoutSinger::PositionMode::TOP); std::cout<<"track\tHarmony\n";harmony.drawScore(w,LayoutSinger::PositionMode::BOTTOM); }
'''

RUST_TYPES = r'''#![allow(dead_code)]
#[derive(Clone,Copy)] struct Color{r:f32,g:f32,b:f32,a:f32}
impl Color { fn from_rgba(r:u8,g:u8,b:u8,a:u8)->Self{Self{r:r as f32/255.0,g:g as f32/255.0,b:b as f32/255.0,a:a as f32/255.0}} fn new(r:f32,g:f32,b:f32,a:f32)->Self{Self{r,g,b,a}} }
const WHITE:Color=Color{r:1.0,g:1.0,b:1.0,a:1.0};
struct Vocals{active:f32,score:f32}
impl Vocals{fn activity(&self)->f32{self.active} fn phrase_rank(&self,_:f64)->Option<(&'static str,f32)>{None}}
enum Chart{Vocals(Vocals),Other}
struct Performance{chart:Chart,other_singers:Vec<Vocals>,time:f64}
struct App{inputs:Vec<u8>,}
impl App{fn microphone_tracks(&self)->impl Iterator<Item=u8>+'_ {self.inputs.iter().copied()}}
struct Theme;
mod audio_devices { pub const MICROPHONE_COLORS:[&str;11]=["blue","red","green","yellow","fuchsia","orange","purple","aqua","white","gray","black"]; }
impl Theme{fn draw(&mut self,asset:&str,x:f32,y:f32,w:f32,_:Option<f32>,c:Color){println!("draw\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",asset,x,y,w,c.r,c.g,c.b,c.a)} fn aspect(&mut self,_:&str)->f32{1.0} fn text(&mut self,asset:&str,s:&str,p:Option<(f32,f32)>){let (x,y)=p.unwrap();println!("text\t{}\t{}\t{}\t{}",asset,s,x,y)} fn label_scaled(&mut self,_:&str,_:&str,_:(f32,f32),_:f32,_:Color){}}
fn screen_height()->f32{720.0}
fn screen_width()->f32{1280.0}
'''


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--record", action="store_true", help="write current observations to the fixture")
    args = parser.parse_args()
    cpp_raw = CPP_FILE.read_bytes()
    cpp_source = cpp_raw.decode("utf-8-sig")
    provenance = json.loads((HERE.parent / "source-provenance.json").read_text())
    cpp_digest = hashlib.sha256(cpp_raw).hexdigest()
    if provenance["baseline"] != "50fd87da1a76657cd72f07226cc802292c013a2b":
        raise SystemExit("unexpected C++ source baseline")
    if cpp_digest != provenance["files"]["game/layout_singer.cc"]:
        raise SystemExit(f"pinned C++ source hash mismatch: {cpp_digest}")
    cpp_method = body(cpp_source, "void LayoutSinger::drawScore(")
    rust_source = RUST_FILE.read_text()
    rust_method = body(rust_source, "fn singer_scores(")
    rust_color = body(rust_source, "fn singer_color(")
    rust_mic_color = body(rust_source, "fn microphone_tint(")
    cpp = CPP_STUBS + "\nvoid LayoutSinger::drawScore(Window& window, PositionMode position) {" + cpp_method + "}\n" + CPP_MAIN
    theme_source = (ROOT / "rust/src/theme.rs").read_text()
    bottom_method = body(theme_source, "pub fn bottom()")
    rust = RUST_TYPES + "\nfn bottom() -> f32 {" + bottom_method + "}\nfn microphone_tint(color: &str) -> Color {" + rust_mic_color + "}\nfn singer_scores(theme: &mut Theme, app: &App, game: &Performance) {" + rust_method + "}\nfn singer_color(index: usize) -> Color {" + rust_color + "}\n" + r'''fn main(){let mut theme=Theme;let app=App{inputs:vec![0,1]};let game=Performance{chart:Chart::Vocals(Vocals{active:1.0,score:0.1234}),other_singers:vec![Vocals{active:1.0,score:0.5678}],time:0.0};singer_scores(&mut theme,&app,&game);}'''
    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        cpp_path, cpp_exe = temp / "probe.cc", temp / "cpp-probe"
        rust_path, rust_exe = temp / "probe.rs", temp / "rust-probe"
        cpp_path.write_text(cpp)
        rust_path.write_text(rust)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", str(cpp_path), "-o", str(cpp_exe)], check=True)
        rustc = os.environ.get("RUSTC", "rustc")
        subprocess.run([rustc, "--edition=2024", str(rust_path), "-o", str(rust_exe)], check=True)
        cpp_events = subprocess.check_output([str(cpp_exe)], text=True).splitlines()
        rust_events = subprocess.check_output([str(rust_exe)], text=True).splitlines()
    output = {
        "baseline": "50fd87da1a76657cd72f07226cc802292c013a2b",
        "cpp_source_sha256": cpp_digest,
        "cpp_method": "game/layout_singer.cc::LayoutSinger::drawScore",
        "rust_method": "rust/src/view.rs::singer_scores",
        "evidence": "compiled actual method bodies with typed anchor/color/score recorders; component-level, not a rendered desktop differential",
        "capture_resolution": "1280x720",
        "coordinate_scopes": {
            "cpp": "screenTop anchor for P1 and center anchor for P2",
            "rust": "screen-relative Theme coordinates translated from C++ right/screenTop/center anchors",
        },
        "runtime_context": str(CAPTURE),
        "cpp_events": cpp_events,
        "pre_port_rust_events": [
            "draw\tsing_pbox.svg\t-0.4575\t-0.19375\t0.065\t0.19607843\t0.50980395\t1\t1",
            "text\tsing_score_text.svg\t1234\t-0.35675\t-0.19375",
            "draw\tsing_pbox.svg\t-0.32750002\t-0.19375\t0.065\t1\t0.27450982\t0.23529412\t1",
            "text\tsing_score_text.svg\t5678\t-0.22675002\t-0.19375",
        ],
        "rust_events": rust_events,
    }
    if args.record:
        FIXTURE.write_text(json.dumps(output, indent=2) + "\n")
        print(f"recorded {FIXTURE}")
        return
    expected = json.loads(FIXTURE.read_text())
    if output != expected:
        print(json.dumps(output, indent=2))
        raise SystemExit("compiled duet score draw observations differ from fixture")
    print(json.dumps(output, indent=2))
    cpp_lines = [event.split("\t") for event in cpp_events]
    rust_lines = [event.split("\t") for event in rust_events]
    cpp_scores = [line[1] for line in cpp_lines if line[0] == "score"]
    rust_scores = [line[2] for line in rust_lines if line[0] == "text"]
    cpp_badges = [line for line in cpp_lines if line[0] == "badge"]
    rust_badges = [line for line in rust_lines if line[0] == "draw"]
    checks = {
        "paired_score_values_match": cpp_scores == rust_scores == ["1234", "5678"],
        "cpp_uses_upper_then_lower_anchor_scopes": [line[1] for line in cpp_badges] == ["screenTop", "center"],
        "rust_badge_coordinates_match_cpp_anchor_conversion": len(rust_badges) == 2 and abs(float(rust_badges[0][3]) - (-0.23125)) < 0.00001 and abs(float(rust_badges[1][3]) - 0.025) < 0.00001 and abs(float(rust_badges[0][2]) - 0.125) < 0.00001 and abs(float(rust_badges[1][2]) - 0.125) < 0.00001,
        "p2_color_matches_cpp_red_microphone": cpp_badges[1][3:6] == ["1", "0", "0"] and rust_badges[1][5:8] == cpp_badges[1][3:6],
    }
    print(json.dumps({"component_checks": checks}, indent=2))
    if not all(checks.values()):
        raise SystemExit("duet score draw characterization failed")


if __name__ == "__main__":
    main()

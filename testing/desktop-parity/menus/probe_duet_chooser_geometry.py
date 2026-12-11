#!/usr/bin/env python3
"""Execute the pinned singer chooser draw and the current Rust menu_box.

The recorder compares component commands under the same synthetic font metrics;
saved runtime screenshots are cited as separate visual corroboration.
"""
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE / "duet-chooser-geometry.json"


def body(source, signature):
    start = source.index(signature)
    opening = source.index("{", start)
    depth = 0
    for end in range(opening, len(source)):
        depth += (source[end] == "{") - (source[end] == "}")
        if depth == 0:
            return source[opening + 1:end]
    raise RuntimeError(f"unterminated function: {signature}")


def main():
    cpp_path = ROOT / "game/screen_sing.cc"
    source = cpp_path.read_text(encoding="utf-8-sig")
    digest = hashlib.sha256(cpp_path.read_bytes()).hexdigest()
    provenance = json.loads((HERE.parent / "source-provenance.json").read_text())
    if digest != provenance["files"]["game/screen_sing.cc"]:
        raise SystemExit(f"pinned C++ source hash mismatch: {digest}")
    draw = body(source, "void ScreenSing::drawMenu(")
    cpp = r'''#include <algorithm>
#include <iostream>
#include <string>
#include <vector>
struct Window{};
struct Dimensions { float width=.5f,x=0,y=0,height=0; Dimensions& middle(float v){x=v;return *this;} Dimensions& center(float v){y=v;return *this;} Dimensions& stretch(float w,float h){width=w;height=h;return *this;} Dimensions& right(float v){x=v;return *this;} Dimensions& fixedHeight(float v){height=v;return *this;} Dimensions& screenBottom(float v){y=v;return *this;} float w()const{return width;} };
struct Color {float r,g,b;}; struct ColorTrans {ColorTrans(Window&,Color c){std::cout<<"tint|"<<c.r<<"|"<<c.g<<"|"<<c.b<<"\n";}};
Color getMicrophoneColor(int id){return id==0?Color{.2f,.5f,1}:Color{1,.27f,.23f};}
struct Analyzer {int id; int getId()const{return id;}};
struct Audio {std::vector<Analyzer> values{{0},{1}}; auto& analyzers(){return values;}};
struct Text {Dimensions dimensions;std::string style;float h()const{return .04f;}float w()const{return .12f;}void draw(Window&,const std::string&s){std::cout<<"text|"<<style<<"|"<<s<<"|"<<dimensions.x<<"|"<<dimensions.y<<"\n";}};
struct Texture {Dimensions dimensions;std::string asset="sing_pbox.svg";void draw(Window&){std::cout<<"draw|"<<asset<<"|"<<dimensions.x<<"|"<<dimensions.y<<"|"<<dimensions.width<<"|"<<dimensions.height<<"\n";}};
struct Row {std::string name,comment;void* value;const std::string& getName()const{return name;}const std::string& getComment()const{return comment;}}; using MenuOptions=std::vector<Row>;
struct Menu {std::vector<Row> rows;size_t selected=0;Dimensions dimensions{};bool empty()const{return rows.empty();} auto const& current()const{return rows.at(selected);}auto begin()const{return rows.begin();}auto end()const{return rows.end();}auto getOptions()const{return rows;}};
using SvgTxtTheme=Text;
struct ThemeInstrumentMenu {Text option_selected{{},"selected"},comment{{},"comment"},cached{{},"normal"};Texture bg{Dimensions{},"instrumentmenu_bg.svg"};Text& getCachedOption(const std::string&){return cached;}};
struct Game {Window window;Window& getWindow(){return window;}};
struct ScreenSing {Menu m_menu;ThemeInstrumentMenu* m_menuTheme=new ThemeInstrumentMenu;Texture* m_player_icon=new Texture;Audio m_audio;Game game;int m_vocalTracks[4]{};Game& getGame(){return game;}void drawMenu();};
'''
    cpp += "void ScreenSing::drawMenu(){" + draw + "}\n"
    cpp += r'''int main(){ScreenSing s; s.m_menu.rows={{"Start","Start performing",nullptr},{"","Switch mode",nullptr},{"","Change vocal track",&s.m_vocalTracks[0]},{"","Change vocal track",&s.m_vocalTracks[1]},{"Quit","Exit",nullptr}};s.drawMenu();}
'''
    with tempfile.TemporaryDirectory() as temp:
        path, exe = Path(temp)/"p.cc", Path(temp)/"p"
        path.write_text(cpp)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", str(path), "-o", str(exe)], check=True)
        cpp_lines = subprocess.check_output([str(exe)], text=True).splitlines()

    view = (ROOT / "rust/src/view.rs").read_text()
    menu = body(view, "fn menu_box(theme: &mut Theme, items: &[&str], selected: usize, footer: &str)")
    join = body(view, "fn join(theme: &mut Theme, app: &App)")
    # Compile the actual generic menu_box with a typed event recorder.
    rust = r'''#![allow(dead_code)]
const WHITE:u32=0; struct Theme{events:Vec<String>}
impl Theme{fn draw(&mut self,a:&str,x:f32,y:f32,w:f32,h:Option<f32>,_:u32){self.events.push(format!("draw|{a}|{x}|{y}|{w}|{}",h.unwrap_or(-1.)))}fn text(&mut self,a:&str,t:&str,p:Option<(f32,f32)>){let(x,y)=p.unwrap_or((0.,0.));self.events.push(format!("text|{a}|{t}|{x}|{y}"))}fn label(&mut self,a:&str,t:&str,p:Option<(f32,f32)>){let(x,y)=p.unwrap_or((0.,0.));self.events.push(format!("label|{a}|{t}|{x}|{y}"))}}
fn menu_box(theme:&mut Theme,items:&[&str],selected:usize,footer:&str){''' + menu + r'''}
fn main(){let mut t=Theme{events:vec![]};menu_box(&mut t,&["Start","Duet mode","Lead","Harmony","Quit"],0,"Start performing");for e in t.events{println!("{e}")}}
'''
    with tempfile.TemporaryDirectory() as temp:
        path, exe = Path(temp)/"p.rs", Path(temp)/"p"
        path.write_text(rust)
        subprocess.run(["rustc", "--edition=2024", str(path), "-o", str(exe)], check=True)
        rust_lines = subprocess.check_output([str(exe)], text=True).splitlines()

    runtime = Path("/tmp/performous-cpp-native-out/captures/run-05")
    snapshots = {}
    for name in ("song-setup.png", "normal-mode.png"):
        path = runtime / name
        snapshots[name] = {"sha256": hashlib.sha256(path.read_bytes()).hexdigest(), "path": str(path)}
    rust_snapshot = Path("/tmp/performous-f5c672d3/runtime/captures/normal-mode.png")
    snapshots["rust-normal-mode.png"] = {"sha256": hashlib.sha256(rust_snapshot.read_bytes()).hexdigest(), "path": str(rust_snapshot)}
    result = {
        "baseline": BASELINE,
        "source_sha256": digest,
        "evidence": "executed pinned ScreenSing::drawMenu and current Rust menu_box with typed draw recorders under synthetic text metrics; source/component comparison, not screenshot pixel comparison",
        "scenario": {"rows": ["Start", "Duet mode", "Lead", "Harmony", "Quit"], "selected": 0, "analyzers": [0, 1]},
        "cpp_commands": cpp_lines,
        "rust_commands": rust_lines,
        "observed_difference": {
            "cpp": "five-row background uses step=0.034 and height=0.204; two sing_pbox.svg draws at vocal selector rows, tinted blue and red; selected comment at y=-0.08",
            "rust": "generic menu_box background width 0.62 and height 0.32; no sing_pbox.svg commands; footer uses menu-relative placement"
        },
        "rust_join_calls_generic_menu_box": "menu_box(theme, &labels, selected, \"Choose a track\")" in join and "menu_box(theme, &labels, app.vocal_setup_focus, footer)" in join,
        "runtime_snapshots": snapshots,
    }
    if not result["rust_join_calls_generic_menu_box"]:
        raise SystemExit("Rust Join no longer calls the characterized generic menu_box")
    if not any("sing_pbox.svg" in line for line in cpp_lines) or any("sing_pbox.svg" in line for line in rust_lines):
        raise SystemExit("mic marker source/component observation changed")
    if FIXTURE.exists() and json.loads(FIXTURE.read_text()) != result:
        raise SystemExit("chooser geometry differs from pinned fixture")
    if not FIXTURE.exists():
        FIXTURE.write_text(json.dumps(result, indent=2) + "\n")
        print(f"recorded {FIXTURE}")
    else:
        print("duet chooser geometry matches fixture")


if __name__ == "__main__":
    main()

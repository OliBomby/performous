#!/usr/bin/env python3
"""Execute the pinned singer pause-menu construction and drawing methods.

This is a component probe with recording facades, not a rendered desktop capture.
"""
import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE / "pause-component.json"


def method_body(source: str, marker: str) -> str:
    start = source.index(marker)
    opening = source.index("{", start)
    depth = 0
    for end in range(opening, len(source)):
        depth += (source[end] == "{") - (source[end] == "}")
        if depth == 0:
            return source[opening + 1:end]
    raise RuntimeError(f"unterminated method {marker}")


HARNESS = r'''#include <algorithm>
#include <iomanip>
#include <iostream>
#include <sstream>
#include <string>
#include <utility>
#include <vector>
#define _(x) std::string(x)
std::string q(const std::string& value){std::ostringstream out;for(char c:value){if(c=='\\'||c=='\"')out<<'\\'<<c;else if(c=='\n')out<<"\\n";else out<<c;}return out.str();}
struct Window {};
struct Dimensions {
  float width=0,x=0,y=0,height=0;
  Dimensions& middle(float v){x=v;return *this;} Dimensions& center(float v){y=v;return *this;}
  Dimensions& stretch(float w,float h){width=w;height=h;return *this;} Dimensions& right(float v){x=v;return *this;}
  Dimensions& fixedHeight(float v){height=v;return *this;} Dimensions& screenBottom(float v){y=v;return *this;}
  float w()const{return width;}
};
struct DrawText { Dimensions dimensions; std::string style; float height=.04f;
  float w()const{return .10f;} float h()const{return height;}
  void draw(Window&,const std::string& value){std::cout<<"drawtext|"<<style<<"|"<<q(value)<<"|"<<dimensions.x<<"|"<<dimensions.y<<"|"<<dimensions.width<<"|"<<dimensions.height<<"\n";}
};
struct Texture { Dimensions dimensions; void draw(Window&){std::cout<<"texture|"<<dimensions.x<<"|"<<dimensions.y<<"|"<<dimensions.width<<"|"<<dimensions.height<<"\n";} };
struct Color { int value=1; }; struct ColorTrans { ColorTrans(Window&,Color){} };
Color getMicrophoneColor(int){return {};}
struct Analyzer { int getId()const{return 0;} };
struct Audio { std::vector<Analyzer> values{Analyzer{}}; std::vector<Analyzer>& analyzers(){return values;} };
struct MenuOption { enum class Type { NORMAL, CHANGE_VALUE }; std::string name,comment; Type type=Type::NORMAL;
 MenuOption(std::string n,std::string c):name(std::move(n)),comment(std::move(c)){} };
struct MenuRow { MenuOption option; void* value=nullptr; explicit MenuRow(MenuOption o):option(std::move(o)){}
 const std::string& getName()const{return option.name;} const std::string& getComment()const{return option.comment;} };
struct Menu; struct OptionRef { Menu* menu; size_t index; template<class F> OptionRef& call(F){return *this;} OptionRef& screen(const char*); };
struct Menu { std::vector<MenuRow> rows; size_t selected=0; bool opened=false; Dimensions dimensions{.5f};
 void clear(){rows.clear();} OptionRef add(MenuOption o){rows.emplace_back(std::move(o));return {this,rows.size()-1};}
 bool empty()const{return rows.empty();} auto begin()const{return rows.begin();} auto end()const{return rows.end();}
 const MenuRow& current()const{return rows.at(selected);} std::vector<MenuRow> getOptions()const{return rows;}
 bool isOpen()const{return opened;} void open(){opened=true;} void close(){} };
using MenuOptions=std::vector<MenuRow>; using SvgTxtTheme=DrawText;
OptionRef& OptionRef::screen(const char*){return *this;}
struct ThemeInstrumentMenu { DrawText option_selected{Dimensions{},"selected",.04f}; DrawText comment{Dimensions{},"comment",.03f};
 DrawText cached{Dimensions{},"normal",.04f}; Texture bg;
 DrawText& getCachedOption(const std::string&){return cached;} };
struct Playlist { bool empty=true; bool isEmpty()const{return empty;} };
struct Game { Window window; bool playlist=false; bool autoplay=false; Playlist getCurrentPlayList()const{return {!playlist};}
 Window& getWindow(){return window;} void activateScreen(const char*){} };
struct Song {void setBroken(){}};
struct ConfigValue {bool enabled=false; bool b()const{return enabled;}};
struct ConfigMap {bool autoplay=false; ConfigValue operator[](const char*)const{return {autoplay};}};
ConfigMap config;
struct ScreenSing { Menu m_menu; ThemeInstrumentMenu* m_menuTheme=new ThemeInstrumentMenu; Texture* m_player_icon=new Texture; Audio m_audio; Game game; Song* m_song=new Song; int m_vocalTracks[4]{};
 Game& getGame(){return game;} void createPauseMenu(); void drawMenu(); };
'''


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    source_path = HERE.parents[2] / "game/screen_sing.cc"
    source_raw = source_path.read_bytes()
    expected = json.loads((HERE.parent / "source-provenance.json").read_text())["files"]["game/screen_sing.cc"]
    digest = hashlib.sha256(source_raw).hexdigest()
    if digest != expected:
        raise SystemExit(f"pinned source hash mismatch: {digest} != {expected} for {BASELINE}")
    source = source_raw.decode("utf-8-sig")
    create = method_body(source, "void ScreenSing::createPauseMenu(")
    draw = method_body(source, "void ScreenSing::drawMenu(")
    open_condition = "if (!devCanParticipate(event.devType) && (nav == input::NavButton::PAUSE || nav == input::NavButton::CANCEL) && !m_audio.isPaused() && !m_menu.isOpen())"
    if open_condition not in source:
        raise SystemExit("pinned singer pause-menu open condition changed")
    harness = HARNESS + "\nvoid ScreenSing::createPauseMenu() {\n" + create + "\n}\nvoid ScreenSing::drawMenu() {\n" + draw + "\n}\n"
    harness += r'''
int main(){
 for(int scenario=0;scenario<3;++scenario){
  ScreenSing s{};s.game.playlist=scenario==1;s.game.autoplay=scenario==2;
  config.autoplay=s.game.autoplay;
  s.createPauseMenu();
  std::cout<<"{\"playlist\":"<<(s.game.playlist?"true":"false")<<",\"autoplay\":"<<(s.game.autoplay?"true":"false")<<",\"entries\":[";
  for(size_t i=0;i<s.m_menu.rows.size();++i){auto const&r=s.m_menu.rows[i];if(i)std::cout<<",";
   std::cout<<"{\"label\":\""<<q(r.getName())<<"\",\"comment\":\""<<q(r.getComment())<<"\"}";}
  s.m_menu.selected=0;
  std::cout<<"],\"layout\":{";
  std::cout<<"\"selected\":\""<<q(s.m_menu.current().getName())<<"\",\"comment\":\""<<q(s.m_menu.current().getComment())<<"\",\"rows\":"<<s.m_menu.getOptions().size()<<"}}\n";
  s.drawMenu();
 }
}
'''
    # Keep the C++ JSON observations separate from typed draw recorder lines.
    with tempfile.TemporaryDirectory() as tmp:
        cpp, exe = Path(tmp) / "probe.cc", Path(tmp) / "probe"
        cpp.write_text(harness)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", str(cpp), "-o", str(exe)], check=True)
        output = subprocess.check_output([str(exe)], text=True)
        try:
            observed = [json.loads(line) for line in output.splitlines() if line.startswith("{")]
        except json.JSONDecodeError as error:
            raise SystemExit(f"component output was not valid JSON: {output}") from error
    rust_app = (HERE.parents[2] / "rust/src/app.rs").read_text()
    rust_view = (HERE.parents[2] / "rust/src/view.rs").read_text()
    rust_evidence = (
        'pub const PAUSE_MENU: [&str; 4] = ["Resume", "Restart", "Quit", "Save for a bug report"];',
        'const VOCAL_PAUSE_MENU: [&str; 4] = ["Resume", "Restart", "Abort", "Quit"];',
        'const VOCAL_PAUSE_MENU_WITH_SKIP: [&str; 5] = ["Resume", "Restart", "Skip", "Abort", "Quit"];',
        'let include_skip = !self.playlist.is_empty() || self.settings.enabled("game/autoplay");',
        'fn vocal_pause_menu(',
        '"instrumentmenu_bg.svg",\n        0.0,\n        0.0,\n        previous_width,\n        Some(height),\n        WHITE,',
    )
    missing = [item for item in rust_evidence if item not in rust_app + rust_view]
    if missing:
        raise SystemExit(f"Rust pause source evidence changed: {missing!r}")
    draw_body = method_body(rust_view, "fn vocal_pause_menu(")
    stateful_body = method_body(rust_view, "fn vocal_stateful_menu(")
    shared_draw_body = method_body(rust_view, "fn vocal_menu(")
    app_end = rust_app.index("pub struct App {")
    app_start = rust_app.index("pub const PAUSE_MENU:")
    app_pause_code = rust_app[app_start:app_end]
    rust_harness = r'''#![allow(dead_code, private_interfaces)]
#[derive(Clone,Copy)] struct Color; const WHITE:Color=Color;
#[derive(Clone,Copy,PartialEq)] enum Mode { Vocals, Guitar }
''' + app_pause_code + r'''
struct Theme;
impl Theme {
fn draw(&mut self,n:&str,x:f32,y:f32,w:f32,h:Option<f32>,_:Color){println!("draw|{}|{}|{}|{}|{}",n,x,y,w,h.map_or(-1.0,|v|v));}
fn text_height(&mut self,_:&str)->f32{0.04}
fn text_width(&mut self,_:&str,_:&str)->f32{0.10}
fn aspect(&mut self,_:&str)->f32{1.0}
fn text(&mut self,n:&str,t:&str,p:Option<(f32,f32)>){let (x,y)=p.unwrap_or((0.0,0.0));println!("text|{}|{}|{}|{}",n,t,x,y);}
fn label(&mut self,n:&str,t:&str,p:Option<(f32,f32)>){let (x,y)=p.unwrap_or((0.0,0.0));println!("label|{}|{}|{}|{}",n,t,x,y);}}
fn microphone_marker_tint(_: &str)->Color{WHITE}
fn vocal_menu(theme: &mut Theme, items: &[&str], selected: usize, footer: &str, markers: &[Option<&str>], previous_width: f32, minimum_width: f32) -> f32 {
''' + shared_draw_body + r'''
}
fn vocal_stateful_menu(theme: &mut Theme, items: &[&str], selected: usize, footer: &str, markers: &[Option<&str>], width: &std::cell::Cell<f32>) {
''' + stateful_body + r'''
}
fn vocal_pause_menu(theme: &mut Theme, items: &[&str], selected: usize, footer: &str, width: &std::cell::Cell<f32>) {
''' + draw_body + r'''
}
fn main(){
 for skip in [false,true] {let items=pause_items(Mode::Vocals,skip); for (i,item) in items.iter().enumerate(){println!("entry|{}|{}|{}",skip,item,pause_comment(Mode::Vocals,i,skip).replace('\n',"\\n"));}
 println!("--{}--",items.len()); vocal_pause_menu(&mut Theme,items,0,pause_comment(Mode::Vocals,0,skip),&std::cell::Cell::new(0.5));}
}
'''
    with tempfile.TemporaryDirectory() as tmp:
        rs, exe = Path(tmp) / "probe.rs", Path(tmp) / "probe"
        rs.write_text(rust_harness)
        subprocess.run(["rustc", "--edition=2024", str(rs), "-o", str(exe)], check=True)
        rust_output = subprocess.check_output([str(exe)], text=True).splitlines()
    cpp_draw = [line for line in output.splitlines() if not line.startswith("{")]
    rust_entries = [line for line in rust_output if line.startswith("entry|")]
    for scenario in observed:
        skip = scenario["playlist"] or scenario["autoplay"]
        rust_scenario = [line for line in rust_entries if line.startswith(f"entry|{str(skip).lower()}|")]
        actual_entries = [line.split("|", 3)[2:] for line in rust_scenario]
        actual_entries = [[label, comment.replace("\\n", "\n")] for label, comment in actual_entries]
        if actual_entries != [[entry["label"], entry["comment"]] for entry in scenario["entries"]]:
            raise SystemExit(f"Rust pause rows differ from C++ for skip={skip}: {actual_entries!r}")

    def canonical_geometry(lines):
        result = []
        for line in lines:
            parts = line.split("|")
            if parts[0] == "texture":
                result.append(("bg", *(float(value) for value in parts[1:])))
            elif parts[0] == "draw" and parts[1] == "instrumentmenu_bg.svg":
                result.append(("bg", *(float(value) for value in parts[2:])))
            elif parts[0] == "drawtext":
                result.append(("comment", parts[2], float(parts[3]), float(parts[4])) if parts[1] == "comment" else ("text", parts[1], parts[2], float(parts[3]), float(parts[4])))
            elif parts[0] == "text":
                result.append(("text", "selected" if "selected" in parts[1] else "normal", parts[2], float(parts[3]), float(parts[4])))
            elif parts[0] == "label":
                result.append(("comment", parts[2], float(parts[3]), float(parts[4])))
        return result

    rust_draw = []
    cursor = 0
    for rows in (4, 5):
        marker = f"--{rows}--"
        marker_at = rust_output.index(marker, cursor)
        rust_lines = rust_output[marker_at + 1:]
        if rows == 4:
            rust_lines = rust_lines[:rust_output.index("--5--") - marker_at - 1]
        else:
            rust_lines = rust_lines[:]
        cpp_lines = cpp_draw[0:6] if rows == 4 else cpp_draw[6:13]
        rust_geo = canonical_geometry(rust_lines)
        cpp_geo = canonical_geometry(cpp_lines)
        if len(rust_geo) != len(cpp_geo) or any(
            left[:3] != right[:3] or any(abs(a - b) > 1e-6 for a, b in zip(left[3:], right[3:]))
            for left, right in zip(rust_geo, cpp_geo)
        ):
            raise SystemExit(f"Rust pause geometry differs for {rows} rows: {rust_geo!r} != {cpp_geo!r}")
        rust_draw.append([list(command) for command in rust_geo])
        cursor = marker_at + 1
    with open("/tmp/performous-cpp-native-out/captures/run-05/paused.png", "rb") as capture:
        capture_sha256 = hashlib.sha256(capture.read()).hexdigest()
    result = {
        "evidence": "executed pinned ScreenSing::createPauseMenu and drawMenu plus production Rust vocal pause row/comment and geometry helpers with recording facades; matched 4-row and 5-row layouts under the same synthetic text metrics; component evidence, not rendered desktop differential",
        "baseline": BASELINE,
        "source": ["game/screen_sing.cc::ScreenSing::createPauseMenu", "game/screen_sing.cc::ScreenSing::drawMenu"],
        "source_sha256": digest,
        "cpp_draw_layout_source": {
            "step": "selected_option_height * 0.85",
            "height": "option_count * step + step",
            "initial_text_position": "x = -menu_width / 2 + step; y = -height / 2 + step",
            "measured_width": "max(option_text_width + 2 * step)",
            "selected_comment": "draw current option comment at horizontal center and 0.08 from screen bottom when nonempty",
            "recording_facade_metrics": "selected text height 0.04 and all option text widths 0.10 are test stubs; positions, row spacing and background/comment calls execute the original method body"
        },
        "cpp_draw_commands": cpp_draw,
        "rust_vocal_pause_menu_commands_4_and_5_rows": rust_draw,
        "runtime_reference": {"file": "/tmp/performous-cpp-native-out/captures/run-05/paused.png", "sha256": capture_sha256, "raster_comparison": "not performed; runtime screenshot is reference context only"},
        "cpp_open_condition": "only a non-participating device can open the global menu with PAUSE or CANCEL, and only while audio is not paused and menu is closed",
        "observed": observed,
        "rust_source_observation": {
            "pause_menu_constant": ["Resume", "Restart", "Quit", "Save for a bug report"],
            "effective_pause_items_vocals": ["Resume", "Restart", "Abort", "Quit"],
            "effective_pause_items_vocals_with_skip": ["Resume", "Restart", "Skip", "Abort", "Quit"],
            "render_condition": "game.paused after results check; while not paused loading label is shown only when transport.loading()",
            "render_call": "vocal_pause_menu(theme, pause_items(game.mode, include_skip), app.pause_selection, pause_comment(...)) for vocals; existing menu_box for instruments",
            "skip_condition": "nonempty Rust playlist or game/autoplay enabled in Settings",
            "layout": "step = selected text height * 0.85; height = item_count * step + step; centered background and left-positioned rows using menu width; selected comment centered at y=-0.08",
            "instrument_pause": "existing four-row PAUSE_MENU and existing menu_box drawing/action path are preserved",
            "evidence_limit": "production Rust pause item/comment functions and vocal pause drawing helper executed with recording Theme facade; desktop dispatch and rasterization were not executed"
        }
    }
    if args.record:
        FIXTURE.write_text(json.dumps(result, indent=2) + "\n")
        print(f"recorded {FIXTURE}")
    elif json.loads(FIXTURE.read_text()) != result:
        fixture = json.loads(FIXTURE.read_text())
        changed = [key for key in result if fixture.get(key) != result[key]]
        raise SystemExit(f"pause component output differs from fixture in: {changed}")
    else:
        print("ScreenSing pause menu component probe matches fixture")


if __name__ == "__main__":
    main()

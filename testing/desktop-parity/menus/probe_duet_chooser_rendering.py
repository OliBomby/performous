#!/usr/bin/env python3
"""Run pinned C++ and production Rust duet chooser rendering helpers.

This supplements `duet-chooser-geometry.json`, which records the old generic
Rust menu_box observation. It runs the pinned C++ drawMenu and the production
Rust row/marker helpers with the same synthetic theme metrics.
"""
import argparse
import hashlib
import json
import math
import os
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE / "duet-chooser-rendering.json"


def body(source, signature):
    start = source.index(signature)
    opening = source.index("{", start)
    depth = 0
    for end in range(opening, len(source)):
        depth += (source[end] == "{") - (source[end] == "}")
        if depth == 0:
            return source[opening + 1:end]
    raise RuntimeError(f"unterminated function: {signature}")


def block(source, needle):
    start = source.index(needle)
    opening = source.rfind("namespace {", 0, start)
    depth = 0
    for end in range(opening + len("namespace "), len(source)):
        depth += (source[end] == "{") - (source[end] == "}")
        if depth == 0:
            return source[opening:end + 1]
    raise RuntimeError(f"unterminated C++ block containing: {needle}")


def pinned_source(path):
    current = (ROOT / path).read_bytes()
    tree_entry = subprocess.check_output(["git", "ls-tree", BASELINE, path], cwd=ROOT, text=True)
    blob = tree_entry.split()[2]
    pinned = subprocess.check_output(["git", "cat-file", "-p", blob], cwd=ROOT)
    if current != pinned:
        raise SystemExit(f"C++ source differs from pinned {BASELINE}: {path}")
    return current


def cpp_probe():
    sing_bytes = pinned_source("game/screen_sing.cc")
    mic_bytes = pinned_source("game/microphones.cc")
    sing = sing_bytes.decode("utf-8-sig")
    mic = mic_bytes.decode("utf-8-sig")
    draw = body(sing, "void ScreenSing::drawMenu(")
    mic_config = block(mic, "std::unordered_map<std::string, Color> MicrophoneConfigs{")
    mic_color = "Color getMicrophoneColor(std::string const& name) {" + body(
        mic, "Color getMicrophoneColor(std::string const& name)"
    ) + "}"
    harness = r'''#include <algorithm>
#include <iostream>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <vector>
struct Color {float r,g,b,a;Color(float r_,float g_,float b_,float a_):r(r_),g(g_),b(b_),a(a_){} };
''' + mic_config + "\n" + mic_color + r'''
struct Dimensions {
 float width=.5f,x=0,y=0,height=0,aspect=1;
 Dimensions(float ar=1):aspect(ar){}
 Dimensions& middle(float v){x=v;return *this;} Dimensions& center(float v){y=v;return *this;}
 Dimensions& stretch(float w,float h){width=w;height=h;return *this;} Dimensions& right(float v){x=v;return *this;}
 Dimensions& fixedHeight(float v){height=v;width=v*aspect;return *this;} Dimensions& screenBottom(float v){y=v;return *this;}
 float w()const{return width;}
};
struct Window {Color tint{1,1,1,1};};
struct ColorTrans {Window& window;Color prior;ColorTrans(Window& w,Color c):window(w),prior(w.tint){w.tint=c;}~ColorTrans(){window.tint=prior;}};
struct Analyzer {std::string id;std::string const& getId()const{return id;}};
struct Audio {std::vector<Analyzer> values;std::vector<Analyzer>& analyzers(){return values;}};
struct Text {Dimensions dimensions;std::string style;Text(std::string s):style(std::move(s)){} float h()const{return .04f;}float w()const{return .12f;}void draw(Window&,const std::string&s){std::cout<<"text|"<<style<<"|"<<s<<"|"<<dimensions.x<<"|"<<dimensions.y<<"\n";}};
struct Texture {Dimensions dimensions;std::string asset;Texture(std::string a,float aspect=1):dimensions(aspect),asset(std::move(a)){}void draw(Window&w){std::cout<<"draw|"<<asset<<"|"<<dimensions.x<<"|"<<dimensions.y<<"|"<<dimensions.width<<"|"<<dimensions.height<<"|"<<w.tint.r<<"|"<<w.tint.g<<"|"<<w.tint.b<<"|"<<w.tint.a<<"\n";}};
struct Row {std::string name,comment;void* value;const std::string& getName()const{return name;}const std::string& getComment()const{return comment;}};using MenuOptions=std::vector<Row>;
struct Menu {std::vector<Row> rows;size_t selected=0;Dimensions dimensions{};bool empty()const{return rows.empty();}auto const& current()const{return rows.at(selected);}auto begin()const{return rows.begin();}auto end()const{return rows.end();}auto getOptions()const{return rows;}};
using SvgTxtTheme=Text;
struct ThemeInstrumentMenu {Text option_selected{"selected"},comment{"comment"},cached{"normal"};Texture bg{"instrumentmenu_bg.svg"};Text& getCachedOption(const std::string&){return cached;}};
struct Game {Window window;Window& getWindow(){return window;}};
struct ScreenSing {Menu m_menu;ThemeInstrumentMenu* m_menuTheme=new ThemeInstrumentMenu;Texture* m_player_icon=new Texture("sing_pbox.svg",.9287f);Audio m_audio;Game game;int m_vocalTracks[4]{};Game& getGame(){return game;}void drawMenu();};
'''
    harness += "void ScreenSing::drawMenu(){" + draw + "}\n"
    harness += r'''
void run(const char* name,int scenario){
 ScreenSing s;
 if(scenario==0){s.m_audio.values={{"blue"},{"red"}};s.m_menu.rows={{"Start","Start performing",nullptr},{"Duet mode","Switch mode",nullptr},{"Lead","Change vocal track",&s.m_vocalTracks[0]},{"Harmony","Change vocal track",&s.m_vocalTracks[1]},{"Quit","Exit",nullptr}};}
 else if(scenario==1){s.m_audio.values={{"blue"},{"red"}};s.m_menu.rows={{"Start","Start performing",nullptr},{"Normal mode","Switch mode",nullptr},{"Together","Change vocal track",&s.m_vocalTracks[0]},{"Quit","Exit",nullptr}};}
 else {s.m_audio.values={{scenario==2?"blue":(scenario==3?"future-color":"*")}};s.m_menu.rows={{"Start","Start performing",nullptr},{"Lead","Change vocal track",&s.m_vocalTracks[0]},{"Quit","Exit",nullptr}};}
 std::cout<<"scenario|"<<name<<"\nframe|first\n";s.drawMenu();std::cout<<"frame|second\n";s.drawMenu();
}
int main(){run("duet",0);run("normal",1);run("single",2);run("unknown",3);run("wildcard",4);}
'''
    with tempfile.TemporaryDirectory() as temp:
        path, exe = Path(temp) / "probe.cc", Path(temp) / "probe"
        path.write_text(harness)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", str(path), "-o", str(exe)], check=True)
        output = subprocess.check_output([str(exe)], text=True)
    return sing_bytes, mic_bytes, output.splitlines()


def rust_probe():
    view = (ROOT / "rust/src/view.rs").read_text()
    app = (ROOT / "rust/src/app.rs").read_text()
    join = body(view, "fn join(theme: &mut Theme, app: &App)")
    menu = body(view, "fn vocal_menu(")
    chooser = body(view, "fn vocal_chooser_menu(")
    stateful_menu = body(view, "fn vocal_stateful_menu(")
    tint = body(view, "fn microphone_marker_tint(")
    row_fns = "\n".join(
        rust_signature + " {" + body(app, source_signature) + "}"
        for rust_signature, source_signature in (
            ("fn vocal_setup_rows(&self) -> Vec<(String, String)>", "fn vocal_setup_rows(&self)"),
            ("fn vocal_setup_player_count(&self) -> usize", "fn vocal_setup_player_count(&self)"),
            ("fn vocal_setup_has_duet_toggle(&self) -> bool", "fn vocal_setup_has_duet_toggle(&self)"),
            ("fn vocal_setup_marker_colors(&self) -> Vec<Option<&str>>", "fn vocal_setup_marker_colors(&self)"),
        )
    )
    analyzer_ids = (
        "fn analyzer_ids_for_channels(channels: &str, count: usize) -> Vec<String> {"
        + body(app, "fn analyzer_ids_for_channels(")
        + "}"
    )
    grouped_routes = (
        "fn group_microphone_routes(assignments: impl IntoIterator<Item = (usize, usize, &'static str)>) -> BTreeMap<usize, Vec<(usize, &'static str)>> {"
        + body(app, "fn group_microphone_routes(")
        + "}"
    )
    join_dispatch = "vocal_chooser_menu(" in join and "app.vocal_setup_marker_colors()" in join
    harness = r'''#![allow(dead_code)]
use std::cell::Cell;
use std::collections::BTreeMap;
#[derive(Clone,Copy,Debug)] struct Color(f32,f32,f32,f32);
const WHITE:Color=Color(1.0,1.0,1.0,1.0);
impl Color{fn new(r:f32,g:f32,b:f32,a:f32)->Self{Self(r,g,b,a)}}
struct Theme{events:Vec<String>}
impl Theme{
 fn draw(&mut self,a:&str,x:f32,y:f32,w:f32,h:Option<f32>,c:Color){self.events.push(format!("draw|{a}|{x}|{y}|{w}|{}|{}|{}|{}|{}",h.unwrap_or(-1.0),c.0,c.1,c.2,c.3));}
 fn text_height(&mut self,_:&str)->f32{0.04}
 fn text_width(&mut self,_:&str,_:&str)->f32{0.12}
 fn aspect(&mut self,_:&str)->f32{0.9287}
 fn text(&mut self,a:&str,t:&str,p:Option<(f32,f32)>){let(x,y)=p.unwrap_or((0.0,0.0));self.events.push(format!("text|{a}|{t}|{x}|{y}"));}
 fn label(&mut self,a:&str,t:&str,p:Option<(f32,f32)>){let(x,y)=p.unwrap_or((0.0,0.0));self.events.push(format!("label|{a}|{t}|{x}|{y}"));}
}
struct ModeChoice{name:String}
const MAX_VOCAL_ANALYZERS: usize = 11;
struct App{track_choices:Vec<ModeChoice>,vocal_setup_tracks:Vec<usize>,vocal_setup_duet:bool,analyzer_ids:Vec<String>,vocal_chooser_width:Cell<f32>}
impl App{
''' + row_fns + r'''
}
''' + analyzer_ids + "\n" + grouped_routes + r'''
fn vocal_menu(theme:&mut Theme,items:&[&str],selected:usize,footer:&str,markers:&[Option<&str>],previous_width:f32,minimum_width:f32)->f32{
''' + menu + r'''
}
fn vocal_stateful_menu(theme:&mut Theme,items:&[&str],selected:usize,footer:&str,markers:&[Option<&str>],width:&Cell<f32>){
''' + stateful_menu + r'''
}
fn vocal_chooser_menu(theme:&mut Theme,items:&[&str],selected:usize,footer:&str,markers:&[Option<&str>],width:&Cell<f32>){
''' + chooser + r'''
}
fn microphone_marker_tint(color:&str)->Color{
''' + tint + r'''
}
fn main(){
 let grouped=group_microphone_routes([(1,0,"blue"),(0,1,"red"),(0,0,"green")]);
 let ordered:Vec<_>=grouped.values().flatten().map(|(_,color)|*color).collect();
 println!("route-order|{}",ordered.join(","));
 let scenarios=[("duet","blue,red",2,true,[0,1]),("normal","blue,red",2,false,[2,1]),("single","blue",1,true,[0,1]),("unknown","future-color",1,true,[0,1]),("wildcard","*",1,true,[0,1])];
 for(name,channels,count,duet,tracks) in scenarios{
  let app=App{track_choices:["Lead","Harmony","Together"].into_iter().map(|name|ModeChoice{name:name.into()}).collect(),vocal_setup_tracks:tracks.to_vec(),vocal_setup_duet:duet,analyzer_ids:analyzer_ids_for_channels(channels,count),vocal_chooser_width:Cell::new(0.5)};
  let rows=app.vocal_setup_rows();let labels:Vec<_>=rows.iter().map(|(label,_)|label.as_str()).collect();let markers=app.vocal_setup_marker_colors();let footer=rows.first().map_or("",|(_,comment)|comment.as_str());
  let mut theme=Theme{events:vec![]};println!("scenario|{name}\nframe|first");vocal_chooser_menu(&mut theme,&labels,0,footer,&markers,&app.vocal_chooser_width);for event in theme.events.drain(..){println!("{event}");}println!("frame|second");vocal_chooser_menu(&mut theme,&labels,0,footer,&markers,&app.vocal_chooser_width);for event in theme.events{println!("{event}");}
 }
}
'''
    with tempfile.TemporaryDirectory() as temp:
        path, exe = Path(temp) / "probe.rs", Path(temp) / "probe"
        path.write_text(harness)
        rustc = os.environ.get("RUSTC", "rustc")
        subprocess.run([rustc, "--edition=2024", str(path), "-o", str(exe)], check=True)
        output = subprocess.check_output([str(exe)], text=True)
    return join_dispatch, output.splitlines()


def split_scenarios(lines):
    result = {}
    name = None
    for line in lines:
        if line.startswith("scenario|"):
            name = line.split("|", 1)[1]
            result[name] = []
        elif name is not None:
            result[name].append(line)
    return result


def normalize(lines, cpp=False):
    rows, draws, labels = [], [], []
    for line in lines:
        fields = line.split("|")
        if fields[0] == "draw":
            values = [float(value) for value in fields[2:]]
            if cpp and fields[1] == "sing_pbox.svg":
                # C++ records Dimensions.right(x); Theme::draw takes center x.
                values[0] -= values[2] * 0.5
            draws.append([fields[1], *values])
        elif fields[0] == "text":
            labels.append([fields[2], float(fields[3]), float(fields[4])])
        elif fields[0] == "label":
            labels.append([fields[2], float(fields[3]), float(fields[4])])
    return {"draws": draws, "labels": labels}


def close_value(a, b):
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(close_value(a[key], b[key]) for key in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(close_value(x, y) for x, y in zip(a, b))
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return math.isclose(a, b, rel_tol=0.0, abs_tol=1e-5)
    return a == b


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    sing_bytes, mic_bytes, cpp_lines = cpp_probe()
    join_dispatch, rust_lines = rust_probe()
    grouped_route_order = next(
        (line.removeprefix("route-order|") for line in rust_lines if line.startswith("route-order|")),
        None,
    )
    cpp, rust = split_scenarios(cpp_lines), split_scenarios(rust_lines)
    scenarios = {}
    for name in ("duet", "normal", "single", "unknown", "wildcard"):
        expected, actual = normalize(cpp[name], cpp=True), normalize(rust[name])
        cpp_background_widths = [draw[3] for draw in expected["draws"] if draw[0] == "instrumentmenu_bg.svg"]
        rust_background_widths = [draw[3] for draw in actual["draws"] if draw[0] == "instrumentmenu_bg.svg"]
        scenarios[name] = {
            "expected_cpp_commands": expected,
            "matches": close_value(expected, actual),
            "cpp_background_widths_by_frame": cpp_background_widths,
            "rust_background_widths_by_frame": rust_background_widths,
            "marker_count_per_frame": sum(line.startswith("draw|sing_pbox.svg|") for line in cpp[name]) // 2,
        }
    result = {
        "baseline": BASELINE,
        "source_sha256": {
            "game/screen_sing.cc": hashlib.sha256(sing_bytes).hexdigest(),
            "game/microphones.cc": hashlib.sha256(mic_bytes).hexdigest(),
        },
        "evidence": "executed pinned ScreenSing::drawMenu and production Rust vocal chooser row/marker helpers with identical synthetic theme metrics; component comparison, not screenshot pixels",
        "synthetic_metrics": {"option_height": 0.04, "option_width": 0.12, "menu_initial_width": 0.5, "sing_pbox_aspect": 0.9287},
        "frames_compared": ["first", "second"],
        "rust_join_dispatches_to_chooser": join_dispatch,
        "grouped_route_analyzer_ids": grouped_route_order,
        "scenarios": scenarios,
    }
    expected_markers = {"duet": 2, "normal": 1, "single": 1, "unknown": 1, "wildcard": 1}
    if not join_dispatch:
        raise SystemExit("Join vocal setup does not dispatch through the production chooser renderer")
    if grouped_route_order != "green,red,blue":
        raise SystemExit(f"grouped microphone analyzer IDs lost device/channel order: {grouped_route_order!r}")
    for name, count in expected_markers.items():
        widths = scenarios[name]["cpp_background_widths_by_frame"]
        if (
            not scenarios[name]["matches"]
            or scenarios[name]["marker_count_per_frame"] != count
            or not close_value(widths, [0.5, 0.188])
            or not close_value(widths, scenarios[name]["rust_background_widths_by_frame"])
        ):
            raise SystemExit(f"Rust chooser differs from pinned C++ for {name}: {scenarios[name]!r}")
    if args.record:
        FIXTURE.write_text(json.dumps(result, indent=2) + "\n")
        print(f"recorded {FIXTURE}")
    elif json.loads(FIXTURE.read_text()) != result:
        raise SystemExit("duet chooser rendering differs from fixture")
    else:
        print("production duet chooser matches pinned C++ for duet/normal/single/unknown/wildcard mic scenarios")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Compare pinned C++ and compiled production Rust pause width across phases.

This executes the original ScreenSing draw/create methods with synthetic text
metrics, then the production Rust vocal chooser/pause helpers with identical
metrics. It is a component trace, not a desktop screenshot comparison.
"""
import hashlib
import json
import subprocess
import tempfile
import sys
from pathlib import Path

sys.dont_write_bytecode = True
import probe_pause_component as pause

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE / "pause-width-continuity.json"


def cpp_probe():
    source_raw = (ROOT / "game/screen_sing.cc").read_bytes()
    provenance = json.loads((HERE.parent / "source-provenance.json").read_text())
    digest = hashlib.sha256(source_raw).hexdigest()
    expected = provenance["files"]["game/screen_sing.cc"]
    if digest != expected:
        raise SystemExit(f"pinned source hash mismatch: {digest} != {expected} for {BASELINE}")
    source = source_raw.decode("utf-8-sig")
    create = pause.method_body(source, "void ScreenSing::createPauseMenu(")
    draw = pause.method_body(source, "void ScreenSing::drawMenu(")
    harness = pause.HARNESS.replace(
        'float w()const{return .10f;} float h()const{return height;}\n  void draw(Window&,const std::string& value){std::cout<<"drawtext|"<<style<<"|"<<q(value)<<"|"<<dimensions.x<<"|"<<dimensions.y<<"|"<<dimensions.width<<"|"<<dimensions.height<<"\\n";}',
        'std::string last; float w()const{float base=.12f; if(last=="Start")base=.10f; else if(last=="Resume")base=.08f; else if(last=="Restart")base=.10f; else if(last=="Abort")base=.11f; else if(last=="Quit")base=.09f; return base+(style=="selected"?.02f:0.0f);} float h()const{return height;}\n  void draw(Window&,const std::string& value){last=value;std::cout<<"drawtext|"<<style<<"|"<<q(value)<<"|"<<dimensions.x<<"|"<<dimensions.y<<"|"<<dimensions.width<<"|"<<dimensions.height<<"\\n";}'
    )
    cpp = harness + "\nvoid ScreenSing::createPauseMenu() {\n" + create + "\n}\nvoid ScreenSing::drawMenu() {\n" + draw + "\n}\n"
    cpp += r'''
int main(){
 ScreenSing s{};
 s.m_menu.rows.emplace_back(MenuOption("Start",""));
 s.m_menu.rows.emplace_back(MenuOption("Together",""));
 s.m_menu.rows.emplace_back(MenuOption("Lead",""));
 auto frame=[&](const char* phase){s.drawMenu();std::cout<<"state|"<<phase<<"|"<<s.m_menu.current().getName()<<"|"<<s.m_menu.dimensions.w()<<"\n";};
 s.m_menu.selected=0;frame("chooser-1");frame("chooser-2");
 s.createPauseMenu();s.m_menu.selected=0;frame("pause-1");
 s.m_menu.selected=1;frame("pause-focus-restart");
 s.m_menu.selected=2;frame("pause-focus-abort");
 s.createPauseMenu();s.m_menu.selected=0;frame("pause-reopen");
}
'''
    with tempfile.TemporaryDirectory() as temp:
        path, exe = Path(temp) / "probe.cc", Path(temp) / "probe"
        path.write_text(cpp)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", str(path), "-o", str(exe)], check=True)
        output = subprocess.check_output([str(exe)], text=True).splitlines()
    trace = []
    last_bg = None
    for line in output:
        if line.startswith("texture|"):
            last_bg = float(line.split("|")[3])
        elif line.startswith("state|"):
            _, phase, selected, stored = line.split("|")
            trace.append({"phase": phase, "selected": selected, "background_width": last_bg, "stored_width_after_draw": float(stored)})
    return digest, trace


def rust_probe():
    source = (ROOT / "rust/src/view.rs").read_text()
    menu = pause.method_body(source, "fn vocal_menu(")
    chooser = pause.method_body(source, "fn vocal_chooser_menu(")
    pause_menu = pause.method_body(source, "fn vocal_pause_menu(")
    stateful_menu = pause.method_body(source, "fn vocal_stateful_menu(")
    harness = r'''#![allow(dead_code)]
#[derive(Clone,Copy)] struct Color; const WHITE:Color=Color;
struct Theme;
impl Theme {
 fn draw(&mut self,n:&str,_x:f32,_y:f32,w:f32,_h:Option<f32>,_:Color){if n=="instrumentmenu_bg.svg"{println!("bg|{w}");}}
 fn text_height(&mut self,_:&str)->f32{0.04}
 fn text_width(&mut self,style:&str,item:&str)->f32{let base=match item{"Start"=>0.10,"Resume"=>0.08,"Restart"=>0.10,"Abort"=>0.11,"Quit"=>0.09,_=>0.12};base+if style=="instrumentmenu_option_selected.svg"{0.02}else{0.0}}
 fn aspect(&mut self,_:&str)->f32{1.0}
 fn text(&mut self,_:&str,_:&str,_:Option<(f32,f32)>){ }
 fn label(&mut self,_:&str,_:&str,_:Option<(f32,f32)>){ }
}
fn microphone_marker_tint(_: &str)->Color{WHITE}
fn vocal_menu(theme:&mut Theme,items:&[&str],selected:usize,footer:&str,markers:&[Option<&str>],previous_width:f32,minimum_width:f32)->f32{
''' + menu + r'''
}
fn vocal_chooser_menu(theme:&mut Theme,items:&[&str],selected:usize,footer:&str,markers:&[Option<&str>],width:&std::cell::Cell<f32>){
''' + chooser + r'''
}
fn vocal_stateful_menu(theme:&mut Theme,items:&[&str],selected:usize,footer:&str,markers:&[Option<&str>],width:&std::cell::Cell<f32>){
''' + stateful_menu + r'''
}
fn vocal_pause_menu(theme:&mut Theme,items:&[&str],selected:usize,footer:&str,width:&std::cell::Cell<f32>){
''' + pause_menu + r'''
}
fn main(){
 let mut theme=Theme;let width=std::cell::Cell::new(0.5);let chooser=["Start","Together","Lead"];
 println!("phase|chooser-1");vocal_chooser_menu(&mut theme,&chooser,0,"",&[],&width);println!("state|chooser-1|{}",width.get());
 println!("phase|chooser-2");vocal_chooser_menu(&mut theme,&chooser,0,"",&[],&width);println!("state|chooser-2|{}",width.get());
 let items=["Resume","Restart","Abort","Quit"];
 for (phase,selected) in [("pause-1",0),("pause-focus-restart",1),("pause-focus-abort",2),("pause-reopen",0)] {
  println!("phase|{phase}");vocal_pause_menu(&mut theme,&items,selected,"",&width);println!("state|{phase}|{}",width.get());
 }
}
'''
    with tempfile.TemporaryDirectory() as temp:
        path, exe = Path(temp) / "probe.rs", Path(temp) / "probe"
        path.write_text(harness)
        subprocess.run(["rustc", "--edition=2024", str(path), "-o", str(exe)], check=True)
        output = subprocess.check_output([str(exe)], text=True).splitlines()
    trace=[]; phase=None; last_bg=None
    labels={"pause-1":"Resume","pause-focus-restart":"Restart","pause-focus-abort":"Abort","pause-reopen":"Resume"}
    for line in output:
        if line.startswith("phase|"):
            phase=line.split("|",1)[1]
        elif line.startswith("bg|"):
            last_bg=float(line.split("|")[1])
            if phase and phase.startswith("pause-"):
                trace.append({"phase":phase,"selected":labels[phase],"background_width":last_bg,"stored_width_after_draw":None})
        elif line.startswith("state|"):
            _,name,width=line.split("|")
            if name.startswith("chooser"):
                trace.append({"phase":name,"selected":"Start","background_width":last_bg,"stored_width_after_draw":float(width)})
            else:
                trace[-1]["stored_width_after_draw"] = float(width)
    return trace


def main():
    digest, cpp = cpp_probe()
    rust = rust_probe()
    if len(cpp) != len(rust):
        raise SystemExit(f"width trace length differs: C++ {len(cpp)}, Rust {len(rust)}")
    for cpp_row, rust_row in zip(cpp, rust):
        if cpp_row["phase"] != rust_row["phase"] or cpp_row["selected"] != rust_row["selected"]:
            raise SystemExit(f"phase mismatch: {cpp_row!r} != {rust_row!r}")
        for field in ("background_width", "stored_width_after_draw"):
            if abs(cpp_row[field] - rust_row[field]) > 2e-8:
                raise SystemExit(f"{cpp_row['phase']} {field} differs: C++ {cpp_row[field]}, Rust {rust_row[field]}")
    result = {
        "baseline": BASELINE,
        "source_sha256": digest,
        "evidence": "executed pinned ScreenSing::drawMenu/createPauseMenu and compiled production Rust vocal_chooser_menu/vocal_pause_menu/vocal_stateful_menu helpers with synthetic named text metrics; component state/geometry trace only",
        "metrics": {"text_height": 0.04, "chooser_text_width": 0.12, "pause_widths": {"Resume": 0.08, "Restart": 0.10, "Abort": 0.11, "Quit": 0.09, "selected_style_bonus": 0.02}},
        "cpp_trace": cpp,
        "rust_after_port_trace": rust,
        "width_state_model": "C++ Menu::dimensions survives clear/createPauseMenu; each draw uses prior width for background and x before storing the newly measured width. Rust chooser stores the returned width in vocal_chooser_width; vocal_pause_menu calls vocal_menu with fixed 0.5 and discards its returned width.",
        "runtime_pixels_compared": False,
    }
    if FIXTURE.exists():
        previous=json.loads(FIXTURE.read_text())
        result["rust_pre_port_trace"] = previous.get("rust_trace", previous.get("rust_pre_port_trace"))
        result["rust_trace"] = result["rust_pre_port_trace"]
        result["width_state_model"] = "C++ Menu::dimensions survives clear/createPauseMenu; each draw uses prior width for background and x before storing the newly measured width. Rust chooser and pause paths share vocal_chooser_width and update it after each draw."
    else:
        FIXTURE.write_text(json.dumps(result, indent=2)+"\n")
    print(json.dumps(result,indent=2))

if __name__ == "__main__":
    main()

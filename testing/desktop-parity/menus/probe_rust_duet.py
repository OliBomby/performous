#!/usr/bin/env python3
"""Run production Rust vocal Join rendering and navigation against C++ rows."""
import hashlib
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RUST_VIEW = ROOT / "rust/src/view.rs"
RUST_APP = ROOT / "rust/src/app.rs"
REFERENCE = HERE / "duet-component.json"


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
    expected = json.loads(REFERENCE.read_text())
    provenance = json.loads((HERE.parent / "source-provenance.json").read_text())
    cpp_path = ROOT / "game/screen_sing.cc"
    digest = hashlib.sha256(cpp_path.read_bytes()).hexdigest()
    if digest != provenance["files"]["game/screen_sing.cc"]:
        raise SystemExit(f"tracked C++ source hash mismatch: {digest}")
    # Ensure the recorded reference still executes from the tracked source.
    subprocess.run(["python3", str(HERE / "probe_duet_component.py")], check=True)

    view, app = RUST_VIEW.read_text(), RUST_APP.read_text()
    join = body(view, "fn join(theme: &mut Theme, app: &App)")
    menu_box = body(view, "fn menu_box(theme: &mut Theme, items: &[&str], selected: usize, footer: &str)")
    vocal_menu = body(view, "fn vocal_menu(")
    vocal_chooser = body(view, "fn vocal_chooser_menu(")
    vocal_stateful = body(view, "fn vocal_stateful_menu(")
    marker_tint = body(view, "fn microphone_marker_tint(")
    analyzer_cap = re.search(r"const MAX_VOCAL_ANALYZERS: usize = \d+;", app)
    if analyzer_cap is None:
        raise SystemExit("production analyzer cap declaration changed")
    choices = body(app, "pub fn join_choices(&self)")
    move = body(app, "fn move_join_selection(&mut self, direction: isize)")
    setup_active = body(app, "pub fn vocal_setup_active(&self)")
    setup_rows = body(app, "pub fn vocal_setup_rows(&self)")
    setup_player_count = body(app, "pub fn vocal_setup_player_count(&self)")
    setup_has_toggle = body(app, "pub fn vocal_setup_has_duet_toggle(&self)")
    setup_markers = body(app, "pub fn vocal_setup_marker_colors(&self)")
    move_setup = body(app, "fn move_vocal_setup(&mut self, direction: isize)")
    change_setup = body(app, "fn change_vocal_setup(&mut self, direction: isize)")
    nav_setup = body(app, "fn navigate_vocal_setup(&mut self, nav: Nav, theme: &Theme)")
    # Keep the Join arm itself sourced from navigate(), including key mapping.
    arm_start = app.index("            Screen::Join => match nav {")
    arm_end = app.index("            Screen::Perform =>", arm_start)
    join_arm = app[arm_start:arm_end].replace("            Screen::Join => match nav {", "        match nav {").replace("            },\n", "        }\n", 1)

    harness = r'''#![allow(dead_code)]
use std::cell::Cell;
''' + analyzer_cap.group() + r'''
#[derive(Clone, Copy)] struct Color;
impl Color { fn new(_: f32, _: f32, _: f32, _: f32) -> Self { Self } }
const WHITE: Color = Color;
#[derive(Clone, Copy, PartialEq, Eq)] enum Mode { Vocals, Guitar }
#[derive(Clone, Copy, PartialEq, Eq)] enum DeviceType { Generic, Guitar }
struct ModeChoice { mode: Mode, name: String }
struct Texture2D;
struct BackgroundVideo;
impl BackgroundVideo {
 fn render_target(&self) -> Option<(&Texture2D, f32)> { None }
}
#[derive(Clone, Copy, PartialEq, Eq)] enum Screen { Join }
#[derive(Clone, Copy, PartialEq, Eq)] enum Nav { Up, Down, Left, Right, Start, Back, Pause }
struct App { screen: Screen, track_choices: Vec<ModeChoice>, selected_track: usize,
 joining: Option<u8>, join_device: Option<DeviceType>, song_to_start: Option<()>,
 video: BackgroundVideo,
 vocal_setup_focus: usize, vocal_setup_duet: bool, vocal_setup_tracks: Vec<usize>, vocal_setup_duet_tracks: Vec<usize>, analyzer_ids: Vec<String>, vocal_chooser_width: Cell<f32>, closed: bool, quit_requested: bool }
struct Theme { events: Vec<String> }
impl Theme {
 fn draw(&mut self, asset: &str, _: f32, _: f32, _: f32, _: Option<f32>, _: Color) { self.events.push(format!("draw:{asset}")); }
 fn text(&mut self, _: &str, text: &str, _: Option<(f32,f32)>) { self.events.push(format!("row:{text}")); }
 fn label(&mut self, _: &str, text: &str, _: Option<(f32,f32)>) { self.events.push(format!("footer:{text}")); }
 fn text_height(&mut self, _: &str) -> f32 { 0.04 }
 fn text_width(&mut self, _: &str, _: &str) -> f32 { 0.12 }
 fn aspect(&mut self, _: &str) -> f32 { 0.9287 }
}
fn backdrop(_: &mut Theme, _: Option<&std::path::Path>, _: usize, _: Option<(&Texture2D, f32)>, _: Option<&u8>, _: bool) {}
fn controller_matches(mode: Mode, device: DeviceType) -> bool { matches!((mode,device),(Mode::Guitar,DeviceType::Guitar)) }
fn cycle(index: &mut usize, len: usize, direction: isize) { if len != 0 { *index = (*index as isize + direction).rem_euclid(len as isize) as usize; } }
impl App {
'''
    harness += "fn join_choices(&self) -> impl Iterator<Item=(usize, &ModeChoice)> {" + choices + "}\n"
    harness += "fn move_join_selection(&mut self, direction: isize) {" + move + "}\n"
    harness += "fn vocal_setup_active(&self) -> bool {" + setup_active + "}\n"
    harness += "fn vocal_setup_rows(&self) -> Vec<(String,String)> {" + setup_rows + "}\n"
    harness += "fn vocal_setup_player_count(&self) -> usize {" + setup_player_count + "}\n"
    harness += "fn vocal_setup_has_duet_toggle(&self) -> bool {" + setup_has_toggle + "}\n"
    harness += "fn vocal_setup_marker_colors(&self) -> Vec<Option<&str>> {" + setup_markers + "}\n"
    harness += "fn move_vocal_setup(&mut self, direction: isize) {" + move_setup + "}\n"
    harness += "fn change_vocal_setup(&mut self, direction: isize) {" + change_setup + "}\n"
    harness += "fn navigate_vocal_setup(&mut self, nav: Nav, theme: &Theme) {" + nav_setup + "}\n"
    harness += "fn close_join_menu(&mut self, confirm: bool, _: &Theme) { self.closed = true; if !confirm { self.quit_requested = true; } }\n"
    harness += "fn navigate_join(&mut self, nav: Nav, theme: &Theme) {\n" + join_arm + "\n    }\n}\n"
    harness += "fn menu_box(theme: &mut Theme, items: &[&str], selected: usize, footer: &str) {" + menu_box + "}\n"
    harness += "fn vocal_menu(theme: &mut Theme, items: &[&str], selected: usize, footer: &str, markers: &[Option<&str>], previous_width: f32, minimum_width: f32) -> f32 {" + vocal_menu + "}\n"
    harness += "fn vocal_stateful_menu(theme: &mut Theme, items: &[&str], selected: usize, footer: &str, markers: &[Option<&str>], width: &Cell<f32>) {" + vocal_stateful + "}\n"
    harness += "fn vocal_chooser_menu(theme: &mut Theme, items: &[&str], selected: usize, footer: &str, markers: &[Option<&str>], width: &Cell<f32>) {" + vocal_chooser + "}\n"
    harness += "fn microphone_marker_tint(color: &str) -> Color {" + marker_tint + "}\n"
    harness += "fn join(theme: &mut Theme, app: &App) {" + join + "}\n"
    harness += r'''fn main() {
 let choices = vec!["Lead", "Harmony", "Together"].into_iter().map(|name| ModeChoice{mode:Mode::Vocals,name:name.into()}).collect();
 let mut app = App{screen:Screen::Join,track_choices:choices,selected_track:0,joining:None,join_device:None,song_to_start:Some(()),video:BackgroundVideo,vocal_setup_focus:0,vocal_setup_duet:true,vocal_setup_tracks:vec![0,1],vocal_setup_duet_tracks:vec![0,1],analyzer_ids:vec!["blue".into(),"red".into()],vocal_chooser_width:Cell::new(0.5),closed:false,quit_requested:false};
 let mut theme=Theme{events:Vec::new()}; join(&mut theme,&app); let duet=theme.events.clone();
 app.navigate_vocal_setup(Nav::Down,&theme); app.navigate_vocal_setup(Nav::Down,&theme); let focus_after_down=app.vocal_setup_focus;
 app.navigate_vocal_setup(Nav::Right,&theme); app.navigate_vocal_setup(Nav::Down,&theme); app.navigate_vocal_setup(Nav::Right,&theme);
 let selected_tracks=app.vocal_setup_tracks.clone();
 app.navigate_vocal_setup(Nav::Up,&theme); app.navigate_vocal_setup(Nav::Up,&theme); app.navigate_vocal_setup(Nav::Right,&theme);
 let toggle_focus=app.vocal_setup_focus; theme.events.clear(); join(&mut theme,&app); let normal=theme.events.clone();
 app.navigate_vocal_setup(Nav::Up,&theme); app.navigate_vocal_setup(Nav::Start,&theme); let start_accepted=app.closed;
 app.closed=false; app.vocal_setup_focus=3; app.navigate_vocal_setup(Nav::Start,&theme);
 println!("{{\"duet\":{:?},\"normal\":{:?},\"focus_after_down\":{},\"toggle_focus\":{},\"selected_tracks\":{:?},\"start_accepted\":{},\"exit_accepted\":{}}}",duet,normal,focus_after_down,toggle_focus,selected_tracks,start_accepted,app.quit_requested);
}
'''
    rustc = os.environ.get("RUSTC", "rustc")
    with tempfile.TemporaryDirectory() as temp:
        source, executable = Path(temp) / "probe.rs", Path(temp) / "probe"
        source.write_text(harness)
        subprocess.run([rustc, "--edition=2024", str(source), "-o", str(executable)], check=True)
        actual = subprocess.check_output([str(executable)], text=True).strip()

    rust_observed = json.loads(actual.replace("'", '"'))
    # Keep the meaningful selector, toggle, and focus states explicit. The
    # Rust Join screen should at least retain the selectable vocal tracks and
    # move its selection with navigation; the C++ menu also has setup controls.
    cpp_single = expected["observed"][0]
    cpp_duet = expected["observed"][1]
    cpp_normal = expected["observed"][2]
    cpp_rows = cpp_single["rows"]
    rust_events = rust_observed["duet"]
    required = [value for row in cpp_rows for value in (row["label"], row["comment"]) if value]
    missing = [value for value in [row["label"] for row in cpp_rows if row["label"]] if not any(value in event for event in rust_events)]
    rust_tracks = [event.removeprefix("row:") for event in rust_events if event.startswith("row:")]
    expected_tracks = cpp_single["rows"][1]["choices"]
    semantic_checks = {
        "cpp_single_player_focus_is_start": cpp_single["focus"] == 0,
        "cpp_duet_track_defaults_are_lead_and_harmony": [
            row["selected"] for row in cpp_duet["rows"]
            if row["comment"] == "Change vocal track"
        ] == [0, 1],
        "cpp_duet_toggle_has_both_modes": cpp_duet["rows"][1]["choices"] == ["Duet mode", "Normal mode"],
        "cpp_normal_mode_selects_together": [
            row["selected"] for row in cpp_normal["rows"]
            if row["comment"] == "Change vocal track"
        ] == [2],
        "cpp_menu_focus_is_preserved": all(
            scenario["focus"] == 0 for scenario in expected["observed"]
        ),
        "rust_tracks_remain_selectable": [event.removeprefix("row:") for event in rust_events if event.startswith("row:")][2:4] == ["Lead", "Harmony"],
        "rust_down_moves_setup_focus": rust_observed["focus_after_down"] == 2,
        "rust_selector_choices_are_independent": rust_observed["selected_tracks"] == [1, 2],
        "rust_toggle_exposes_together_mode": any("Together" in event for event in rust_observed["normal"]),
        "rust_toggle_preserves_control_focus": rust_observed["toggle_focus"] == 1,
        "rust_start_control_accepted": rust_observed["start_accepted"],
        "rust_exit_control_accepted": rust_observed["exit_accepted"],
    }
    print(json.dumps({"reference_rows": cpp_rows, "reference_duet_rows": cpp_duet["rows"],
                      "reference_normal_rows": cpp_normal["rows"], "rust_setup": rust_observed,
                      "missing_reference_semantics": missing,
                      "semantic_checks": semantic_checks}, indent=2))
    if missing or not all(semantic_checks.values()):
        raise SystemExit("parity failure: Rust Join is a generic track picker and omits C++ setup controls")


if __name__ == "__main__":
    main()

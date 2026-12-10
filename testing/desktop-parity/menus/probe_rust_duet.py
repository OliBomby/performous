#!/usr/bin/env python3
"""Run actual Rust Join rendering and navigation methods against duet reference.

This is a characterization test: current Rust generic Join behavior is expected
to differ from ScreenSing's duet setup menu. It exits nonzero on that mismatch.
"""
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
    choices = body(app, "pub fn join_choices(&self)")
    move = body(app, "fn move_join_selection(&mut self, direction: isize)")
    # Keep the Join arm itself sourced from navigate(), including key mapping.
    arm_start = app.index("            Screen::Join => match nav {")
    arm_end = app.index("            Screen::Perform =>", arm_start)
    join_arm = app[arm_start:arm_end].replace("            Screen::Join => match nav {", "        match nav {").replace("            },\n", "        }\n", 1)

    harness = r'''#![allow(dead_code)]
const WHITE: u32 = 0;
#[derive(Clone, Copy, PartialEq, Eq)] enum Mode { Vocals, Guitar }
#[derive(Clone, Copy, PartialEq, Eq)] enum DeviceType { Generic, Guitar }
struct ModeChoice { mode: Mode, name: String }
#[derive(Clone, Copy, PartialEq, Eq)] enum Screen { Join }
#[derive(Clone, Copy, PartialEq, Eq)] enum Nav { Up, Down, Left, Right, Start, Back, Pause }
struct App { screen: Screen, track_choices: Vec<ModeChoice>, selected_track: usize,
 joining: Option<u8>, join_device: Option<DeviceType> }
struct Theme { events: Vec<String> }
impl Theme {
 fn draw(&mut self, asset: &str, _: f32, _: f32, _: f32, _: Option<f32>, _: u32) { self.events.push(format!("draw:{asset}")); }
 fn text(&mut self, _: &str, text: &str, _: Option<(f32,f32)>) { self.events.push(format!("row:{text}")); }
 fn label(&mut self, _: &str, text: &str, _: Option<(f32,f32)>) { self.events.push(format!("footer:{text}")); }
}
fn backdrop(_: &mut Theme, _: Option<&std::path::Path>, _: usize, _: Option<&u8>, _: Option<&u8>, _: bool) {}
fn controller_matches(mode: Mode, device: DeviceType) -> bool { matches!((mode,device),(Mode::Guitar,DeviceType::Guitar)) }
fn cycle(index: &mut usize, len: usize, direction: isize) { if len != 0 { *index = (*index as isize + direction).rem_euclid(len as isize) as usize; } }
impl App {
'''
    harness += "fn join_choices(&self) -> impl Iterator<Item=(usize, &ModeChoice)> {" + choices + "}\n"
    harness += "fn move_join_selection(&mut self, direction: isize) {" + move + "}\n"
    harness += "fn close_join_menu(&mut self, _: bool, _: &Theme) {}\n"
    harness += "fn navigate_join(&mut self, nav: Nav, theme: &Theme) {\n" + join_arm + "\n    }\n}\n"
    harness += "fn menu_box(theme: &mut Theme, items: &[&str], selected: usize, footer: &str) {" + menu_box + "}\n"
    harness += "fn join(theme: &mut Theme, app: &App) {" + join + "}\n"
    harness += r'''fn main() {
 let choices = vec!["Lead", "Harmony", "Together"].into_iter().map(|name| ModeChoice{mode:Mode::Vocals,name:name.into()}).collect();
 let mut app = App{screen:Screen::Join,track_choices:choices,selected_track:0,joining:None,join_device:None};
 let mut theme=Theme{events:Vec::new()}; join(&mut theme,&app);
 app.navigate_join(Nav::Down,&theme); theme.events.clear(); join(&mut theme,&app);
 println!("{{\"events\":{:?},\"selected_after_down\":{}}}",theme.events,app.selected_track);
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
    rust_events = rust_observed["events"]
    required = [value for row in cpp_rows for value in (row["label"], row["comment"]) if value]
    missing = [value for value in required if not any(value in event for event in rust_events)]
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
        "rust_tracks_remain_selectable": rust_tracks == expected_tracks,
        "rust_down_selects_next_track": rust_observed["selected_after_down"] == 1,
    }
    print(json.dumps({"reference_rows": cpp_rows, "reference_duet_rows": cpp_duet["rows"],
                      "reference_normal_rows": cpp_normal["rows"], "rust_join": rust_observed,
                      "missing_reference_semantics": missing,
                      "semantic_checks": semantic_checks}, indent=2))
    if missing or not all(semantic_checks.values()):
        raise SystemExit("parity failure: Rust Join is a generic track picker and omits C++ setup controls")


if __name__ == "__main__":
    main()

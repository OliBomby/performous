#!/usr/bin/env python3
"""Execute the exact Rust view::logo method with a recording Theme stub.

The paired report compares component coordinates at 2000x1000 (aspect 2),
four screens, and three shared animation phases. It is not a desktop capture.
"""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CPP_PROBE = HERE / "probe_draw_logo.py"
CPP_FIXTURE = HERE / "draw-logo-component.json"
FIXTURE = HERE / "rust-logo-component.json"
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"


def rust_method(source: str) -> str:
    marker = "fn logo(theme: &mut Theme, app: &App)"
    start = source.index(marker)
    opening = source.index("{", start)
    depth = 0
    for end in range(opening, len(source)):
        if source[end] == "{":
            depth += 1
        elif source[end] == "}":
            depth -= 1
            if depth == 0:
                return source[start:end + 1]
    raise RuntimeError("unterminated view::logo method")


def rust_observed(method: str) -> list[dict]:
    harness = r'''use std::time::Duration;
#[derive(Clone, Copy)] enum Screen { Intro, Configure, Group, Songs }
struct App { screen: Screen, entered: Entered }
struct Entered(f32);
impl Entered { fn elapsed(&self) -> Duration { Duration::from_secs_f32(self.0) } }
#[derive(Default)] struct Theme { draw: Option<(f32, f32, f32, f32)> }
impl Theme {
    fn aspect(&mut self, _: &str) -> f32 { 2.0 }
    fn draw(&mut self, _: &str, x: f32, y: f32, w: f32, h: Option<f32>, _: u32) {
        self.draw = Some((x, y, w, h.unwrap_or(0.0)));
    }
}
const WHITE: u32 = 0;
fn bottom() -> f32 { 0.25 }
'''
    harness += method
    harness += r'''
fn main() {
    for (phase, screen) in [(0.0f32, Screen::Intro), (0.25, Screen::Intro), (0.5, Screen::Intro),
                            (0.0, Screen::Configure), (0.25, Screen::Configure), (0.5, Screen::Configure),
                            (0.0, Screen::Group), (0.25, Screen::Group), (0.5, Screen::Group),
                            (0.0, Screen::Songs), (0.25, Screen::Songs), (0.5, Screen::Songs)] {
        let mut theme = Theme::default();
        let app = App { screen, entered: Entered(phase / 2.0) };
        logo(&mut theme, &app);
        let (x, y, width, height) = theme.draw.unwrap();
        println!("{{\"animation\":{phase:.6},\"screen\":\"{}\",\"draw\":{{\"x\":{x:.6},\"y\":{y:.6},\"width\":{width:.6},\"height\":{height:.6}}}}}",
            match screen { Screen::Intro => "Intro", Screen::Configure => "Configure", Screen::Group => "Group", Screen::Songs => "Songs" });
    }
}
'''
    with tempfile.TemporaryDirectory() as tmp:
        src, exe = Path(tmp) / "probe.rs", Path(tmp) / "probe"
        src.write_text(harness)
        subprocess.run(["rustc", "--edition=2024", "-Awarnings", str(src), "-o", str(exe)], check=True)
        result = subprocess.check_output([str(exe)], text=True)
    return [json.loads(line) for line in result.splitlines()]


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--compare", action="store_true", help="compare current Rust output with the pinned C++ capture (also the default)")
    args = parser.parse_args()

    # The C++ probe verifies its own source digest against the pinned provenance file.
    subprocess.run(["python3", str(CPP_PROBE)], check=True, stdout=subprocess.DEVNULL)
    cpp = json.loads(CPP_FIXTURE.read_text())
    rust_path = ROOT / "rust/src/view.rs"
    rust_bytes = rust_path.read_bytes()
    rust_text = rust_bytes.decode("utf-8")
    observed = rust_observed(rust_method(rust_text))
    cpp_by_phase = {row["animation"]: row["draw"] for row in cpp["observed"]}
    paired = []
    for row in observed:
        raw = cpp_by_phase[row["animation"]]
        # C++ stub records Dimensions' left/top anchors. Convert with the
        # source-backed fixedHeight(0.1), left(), screenTop() semantics to the
        # same center-based Theme::draw coordinates used by Rust.
        old = {"x": raw["x"] + raw["width"] / 2.0,
               "y": -0.25 + raw["y"] + raw["height"] / 2.0,
               "width": raw["width"], "height": raw["height"]}
        new = row["draw"]
        paired.append({"animation": row["animation"], "screen": row["screen"], "cpp": old,
                       "rust": new, "delta_rust_minus_cpp": {key: round(new[key] - old[key], 6)
                                                                  for key in ("x", "y", "width", "height")}})
    # Keep the pre-fix capture as provenance, but gate today's source directly
    # against the pinned C++ observations. Six decimal places are emitted by
    # both probes; tolerate only sub-micro float formatting noise.
    historical = json.loads(FIXTURE.read_text())
    if historical["source"]["pre_fix_rust_sha256"] != "2bebf54f2fe12db082bea7874b36d5ba04969f6dfe93dec2224267a4cb9840a2":
        raise SystemExit("historical Rust fixture provenance was modified")
    tolerance = 0.000002
    failed = False
    for row in paired:
        delta = row["delta_rust_minus_cpp"]
        status = "PASS" if all(abs(value) <= tolerance for value in delta.values()) else "FAIL"
        failed |= status == "FAIL"
        print(f"{status} {row['screen']} t={row['animation']:.2f}: "
              f"Δx={delta['x']:+.6f}, Δy={delta['y']:+.6f}, "
              f"Δw={delta['width']:+.6f}, Δh={delta['height']:+.6f}")
    if failed:
        raise SystemExit(1)

if __name__ == "__main__":
    main()

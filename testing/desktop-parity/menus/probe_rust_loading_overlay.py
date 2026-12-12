#!/usr/bin/env python3
"""Compile the actual Rust loading helpers and draw method with recorder stubs.

This records source-level draw calls at several viewport aspects. It does not
claim a rasterized text bound or prove that glyphs touch the progress bar.
"""
import json
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def item(source: str, marker: str) -> str:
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
    raise RuntimeError(f"unterminated Rust item {marker}")


def main() -> None:
    source = (ROOT / "rust/src/loading.rs").read_text()
    cpp_fixture = json.loads((HERE / "loading-component.json").read_text())
    notification_y = cpp_fixture["notification_anchor"][1]
    declarations = """#[derive(Clone, Debug, PartialEq)] struct LoadingOverlay { status: String, progress: f32 }
#[derive(Clone, Copy, Debug, PartialEq)] struct Segment { left:f32, right:f32, top:f32, bottom:f32, alpha:f32 }
#[derive(Clone, Copy)] struct Rect { x:f32, y:f32, w:f32, h:f32 }
impl Rect { fn new(x:f32,y:f32,w:f32,h:f32)->Self { Self{x,y,w,h} } }
#[derive(Clone, Copy)] struct Color { r:f32,g:f32,b:f32,a:f32 }
impl Color { fn new(r:f32,g:f32,b:f32,a:f32)->Self { Self{r,g,b,a} } }
"""
    segments = item(source, "pub fn segments(")
    percent = item(source, "pub fn percent(")
    draw = item(source, "pub fn draw(")
    prelude = r'''use std::cell::RefCell;
thread_local! {
 static EVENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
 static SIZE: RefCell<(f32,f32)> = const { RefCell::new((0.0,0.0)) };
}
struct Theme;
impl Theme { fn label(&mut self, style:&str, text:&str, point:Option<(f32,f32)>) {
 let (x,y)=point.unwrap(); SIZE.with(|s| { let (w,h)=*s.borrow();
 EVENTS.with(|e| e.borrow_mut().push(format!("label:{style}:{text}:{}:{}",w*(0.5+x),h*0.5+w*y))); }); } }
fn rectangle(r:Rect,c:Color) { SIZE.with(|s| { let (w,h)=*s.borrow();
 EVENTS.with(|e| e.borrow_mut().push(format!("bar:{}:{}:{}:{}:{}",w*(0.5+r.x),h*0.5+w*r.y,w*r.w,w*r.h,c.a))); }); }
'''
    harness = prelude + declarations + segments + percent + draw + r'''
fn main() {
 for (width,height) in [(1920.0f32,1080.0f32),(1600.0,1200.0),(2560.0,1080.0)] {
  for progress in [0.0f32,0.5,1.0] {
   EVENTS.with(|e| e.borrow_mut().clear());
   SIZE.with(|s| *s.borrow_mut()=(width,height));
   draw(&mut Theme, &LoadingOverlay{status:"Loading".into(),progress});
   EVENTS.with(|e| println!("{{\"viewport\":[{width:.0},{height:.0}],\"progress\":{progress:.1},\"events\":[{}]}}",
      e.borrow().iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(",")));
  }
 }
}
'''
    with tempfile.TemporaryDirectory() as tmp:
        rust = Path(tmp) / "probe.rs"
        exe = Path(tmp) / "probe"
        rust.write_text(harness)
        subprocess.run(
            ["bash", "--noprofile", "-lc",
             'source /tmp/performous-rust/verify-env && rustc --edition=2024 -Awarnings "$1" -o "$2"',
             "loading-overlay", str(rust), str(exe)], check=True
        )
        rows = [json.loads(line) for line in subprocess.check_output([str(exe)], text=True).splitlines()]

    for row in rows:
        events = row["events"]
        assert events[0].startswith("label:message_text.svg:Loading ")
        expected_y = row["viewport"][1] // 2 + round(row["viewport"][0] * notification_y)
        expected_anchor = f":{row['viewport'][0]//2}:{expected_y}"
        if not events[0].endswith(expected_anchor):
            raise AssertionError(f"status anchor {events[0]!r}, expected suffix {expected_anchor!r}")
        assert all(event.startswith("bar:") for event in events[1:])
        first_bar = events[1].split(":")
        print(f"PASS {row['viewport'][0]}x{row['viewport'][1]} p={row['progress']:.1f}: "
              f"status anchor=({row['viewport'][0]//2},{expected_y}) px, "
              f"first bar rect=({float(first_bar[1]):.1f},{float(first_bar[2]):.1f},"
              f"{float(first_bar[3]):.1f},{float(first_bar[4]):.1f}) px; "
              f"label-before-{len(events)-1} bar segment(s)")
    print("The source C++ notification anchor is read from the pinned constructor probe; this recorder checks that anchor and the label-before-bar draw order.")


if __name__ == "__main__":
    main()

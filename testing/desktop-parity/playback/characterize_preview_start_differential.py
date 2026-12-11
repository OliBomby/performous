#!/usr/bin/env python3
"""Compile the pinned C++ rule and the production Rust expression on shared inputs."""
import hashlib
import json
import pathlib
import re
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[3]
PROVENANCE = json.loads((ROOT / "testing/desktop-parity/source-provenance.json").read_text())
CPP_PATH = "game/song_playback.cc"
cpp_source = (ROOT / CPP_PATH).read_text()
if hashlib.sha256(cpp_source.encode()).hexdigest() != PROVENANCE["files"][CPP_PATH]:
    raise SystemExit("C++ preview-start source differs from pinned baseline")
method_start = cpp_source.index("double Song::getPreviewStart() {")
method_end = cpp_source.index("\n}", method_start) + 2
cpp_method = cpp_source[method_start:method_end]

rust_source = (ROOT / "rust/src/app.rs").read_text()
marker = "preview_stems(song, self.jukebox),"
pos = rust_source.index(marker) + len(marker)
start = rust_source.index("if self.jukebox", pos)
end = rust_source.index(",\n                                !self.jukebox,", start)
end = rust_source.rfind("}", start, end) + 1
expression = rust_source[start:end]

cases = [
    # name, explicit start, ini, has instruments, duration (None means failed/unavailable), preview, jukebox
    ("short_49_99", None, False, False, 49.99, False, False),
    ("threshold_50", None, False, False, 50.0, False, False),
    ("short_ini", None, True, False, 120.0, False, False),
    ("ini_long_with_instruments", None, True, True, 120.0, False, False),
    ("short_txt_instruments", None, False, True, 49.99, False, False),
    ("long_txt_instruments", None, False, True, 120.0, False, False),
    ("duration_unavailable", None, False, False, None, False, False),
    ("explicit", 17.5, False, False, 120.0, False, False),
    ("preview_asset", None, False, False, 120.0, True, False),
    ("jukebox", None, False, False, 120.0, False, True),
]

cpp = r'''#include <cmath>
#include <iostream>
#include <limits>
struct Song { enum class Type { NONE, INI }; Type type=Type::NONE;
 double preview_start=std::numeric_limits<double>::quiet_NaN(), duration=0;
 double getDurationSeconds(){return duration;} double getPreviewStart(); };
''' + cpp_method + r'''
int main(){
'''
for i, (_, explicit, ini, _, duration, _, _) in enumerate(cases):
    cpp += f"{{ Song s; s.preview_start={'NAN' if explicit is None else explicit}; s.type=Song::Type::{('INI' if ini else 'NONE')}; s.duration={0.0 if duration is None else duration}; std::cout << s.getPreviewStart() << '\\n'; }}\n"
cpp += "}\n"

rust = r'''use std::collections::BTreeMap;
struct Song { preview_start: Option<f64>, instruments: bool, music: BTreeMap<String, String> }
impl Song { fn has_instruments(&self)->bool { self.instruments } }
struct App { jukebox: bool }
impl App { fn start(&self, song: &Song)->f64 { ''' + expression + r''' } }
fn main(){
'''
for name, explicit, ini, instruments, duration, preview, jukebox in cases:
    # Rust's current production expression has no duration or parser-type input. Keep those
    # metadata visible here so the compiled evaluation documents the semantic gap.
    rust += f'{{ let mut music=BTreeMap::new(); if {str(preview).lower()} {{ music.insert("Preview".into(), "preview.ogg".into()); }} let song=Song{{preview_start:{"None" if explicit is None else f"Some({explicit})"}, instruments:{str(instruments).lower()}, music}}; let app=App{{jukebox:{str(jukebox).lower()}}}; println!("{{}}", app.start(&song)); }} // {name}, ini={ini}, duration={duration}\n'
rust += "}\n"

with tempfile.TemporaryDirectory(prefix="preview-start-") as temp:
    d = pathlib.Path(temp)
    (d / "probe.cc").write_text(cpp)
    (d / "probe.rs").write_text(rust)
    subprocess.run(["c++", "-std=c++17", str(d / "probe.cc"), "-o", str(d / "cpp")], check=True)
    verify_env = pathlib.Path("/tmp/performous-rust/verify-env")
    rust_command = f'source "{verify_env}" && rustc --edition=2021 "$1" -o "$2"'
    subprocess.run(["bash", "-c", rust_command, "preview-start", str(d / "probe.rs"), str(d / "rust")], check=True)
    cpp_values = subprocess.check_output([str(d / "cpp")], text=True).splitlines()
    rust_values = subprocess.check_output([str(d / "rust")], text=True).splitlines()

print("case\tC++ pinned\tRust production expression\tmatch")
for case, left, right in zip(cases, cpp_values, rust_values):
    print(f"{case[0]}\t{left}\t{right}\t{'yes' if float(left)==float(right) else 'NO'}")
print(f"Compared {len(cases)} cases; differences {sum(float(a)!=float(b) for a,b in zip(cpp_values,rust_values))}.")

#!/usr/bin/env python3
"""Compile the pinned C++ pre-roll cursor and production Rust activation gate."""
import hashlib
import pathlib
import re
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[3]
SOURCES = {
    "game/audio.cc": "b1112bfdd8244b655ffa52ac116ae9f0788a180ad3322fc8bb888ecc4f53af29",
    "game/audio.hh": "56ee3b45cb8c6c73f3f5061f436a432bca2e37421260c05bb1b6638329293a6a",
    "game/ffmpeg.cc": "984849918f85c20684dd43092550ad960c44e0cad2a05173e8e88f3bc626891a",
}

def source(path):
    value = (ROOT / path).read_text()
    expected = SOURCES[path]
    if expected and hashlib.sha256(value.encode()).hexdigest() != expected:
        raise SystemExit(f"{path} differs from pinned C++ baseline")
    return value

audio_cc = source("game/audio.cc")
audio_hh = source("game/audio.hh")
ffmpeg_cc = source("game/ffmpeg.cc")
seek_match = re.search(r"void seek\(double time\) \{([^}]+)\}", audio_hh)
if not seek_match:
    raise SystemExit("could not find pinned Music::seek body")
seek_body = seek_match.group(1).strip()
if "m_pos += samples;" not in audio_cc:
    raise SystemExit("could not find pinned Music callback cursor advance")
if "pos may be negative" not in ffmpeg_cc or "std::fill(begin, begin + negative_samples, 0);" not in ffmpeg_cc:
    raise SystemExit("pinned AudioBuffer negative-position silence behavior changed")

cpp = f'''#include <cstdint>
#include <iostream>
struct Music {{ double srate=48000.0; std::int64_t m_pos=0;
  void seek(double time) {{{seek_body}}}
  void callback(std::int64_t samples) {{ m_pos += samples; }}
}};
int main() {{ for (double start : {{-1.0, -5.0}}) {{ Music music; music.seek(start);
  for (int elapsed=0; elapsed<=6; ++elapsed) {{
    std::cout << start << "\\t" << elapsed << "\\t" << double(music.m_pos)/(music.srate*2.0) << "\\n";
    music.callback(96000);
  }}
}}
}}
'''

transport = (ROOT / "rust/src/transport.rs").read_text()
fn_start = transport.index("fn playback_start(")
body_start = transport.index("{", fn_start)
depth = 0
for body_end in range(body_start, len(transport)):
    if transport[body_end] == "{":
        depth += 1
    elif transport[body_end] == "}":
        depth -= 1
        if depth == 0:
            body_end += 1
            break
playback_start = transport[fn_start:body_end]
if "if position >= 0.0" not in transport:
    raise SystemExit("could not find pinned Rust nonnegative activation gate")
rust = f'''struct Request {{ start: f64, preview: bool }}
struct Loaded {{ request: Request }}
{playback_start}
fn main() {{
 for start in [-1.0, -5.0] {{ let gameplay=Loaded {{ request: Request {{ start, preview: false }} }};
 for elapsed in 0..=6 {{
   let clock_position = start + f64::from(elapsed);
   let launch = playback_start(Some(&gameplay), clock_position) >= 0.0;
   println!("gameplay\\t{{}}\\t{{}}\\t{{}}", start, elapsed, launch);
 }}
 }}
 let positive_preview=Loaded {{ request: Request {{ start: 5.0, preview: true }} }};
 println!("preview\\tstart=5.0\\tposition=27.5\\tlaunch={{}}", playback_start(Some(&positive_preview), 27.5) >= 0.0);
}}
'''

with tempfile.TemporaryDirectory(prefix="gameplay-lead-in-") as temp:
    d = pathlib.Path(temp)
    (d / "probe.cc").write_text(cpp)
    (d / "probe.rs").write_text(rust)
    subprocess.run(["c++", "-std=c++17", str(d / "probe.cc"), "-o", str(d / "cpp")], check=True)
    rust_command = 'source /tmp/performous-rust/verify-env && rustc --edition=2024 "$1" -o "$2"'
    subprocess.run(["bash", "-c", rust_command, "gameplay-lead-in", str(d / "probe.rs"), str(d / "rust")], check=True)
    cpp_rows = subprocess.check_output([str(d / "cpp")], text=True).splitlines()
    rust_rows = subprocess.check_output([str(d / "rust")], text=True).splitlines()

print("mode\tstart_s\telapsed_s\tC++ cursor_s\tRust activates")
cpp_by_case = {(float(row.split("\t")[0]), int(row.split("\t")[1])): float(row.split("\t")[2]) for row in cpp_rows}
gameplay_rows = [row for row in rust_rows if row.startswith("gameplay")]
for row in gameplay_rows:
    mode, start, elapsed, launch = row.split("\t")
    cursor = cpp_by_case[(float(start), int(elapsed))]
    print(f"{mode}\t{float(start):.1f}\t{elapsed}\t{cursor:.1f}\t{launch}")
differences = sum((cpp_by_case[(float(row.split("\t")[1]), int(row.split("\t")[2]))] >= 0.0) != (row.split("\t")[3] == "true") for row in gameplay_rows)
preview_match = rust_rows[-1].endswith("launch=true")
print(f"Compared {len(gameplay_rows)} gameplay elapsed points; activation differences {differences}; positive preview control: {'match' if preview_match else 'DIFFERENCE'}.")
if differences or not preview_match:
    raise SystemExit(1)

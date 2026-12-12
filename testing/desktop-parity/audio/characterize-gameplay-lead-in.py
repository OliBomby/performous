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
int main() {{ Music music; music.seek(-5.0);
  for (int elapsed=0; elapsed<=6; ++elapsed) {{
    std::cout << elapsed << "\\t" << double(music.m_pos)/(music.srate*2.0) << "\\n";
    music.callback(96000);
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
rust = f'''struct Request {{ start: f64 }}
struct Loaded {{ request: Request }}
{playback_start}
fn main() {{
 let gameplay=Loaded {{ request: Request {{ start: -5.0 }} }};
 for elapsed in 0..=6 {{
   let clock_position = -5.0 + f64::from(elapsed);
   let launch = playback_start(Some(&gameplay), clock_position) >= 0.0;
   println!("{{}}\\t{{}}\\t{{}}", elapsed, clock_position, launch);
 }}
 let generic_preview=Loaded {{ request: Request {{ start: 5.0 }} }};
 println!("preview\\t{{}}", playback_start(Some(&generic_preview), 0.0) >= 0.0);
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

print("elapsed_s\tC++ cursor_s\tRust clock_s\tRust activates")
cpp_by_time = {int(row.split("\t")[0]): float(row.split("\t")[1]) for row in cpp_rows}
for row in rust_rows[:-1]:
    elapsed, clock_position, launch = row.split("\t")
    print(f"{elapsed}\t{cpp_by_time[int(elapsed)]:.1f}\t{float(clock_position):.1f}\t{launch}")
preview_name, preview_value = rust_rows[-1].split("\t")
print(f"{preview_name}\tstart=5.0\tactivates={preview_value}")
gameplay_rows = rust_rows[:-1]
differences = sum((cpp_by_time[int(row.split("\t")[0])] >= 0.0) != (row.split("\t")[2] == "true") for row in gameplay_rows)
print(f"Compared {len(gameplay_rows)} gameplay time points; activation differences {differences}; generic preview control: {'match' if preview_value == 'true' else 'DIFFERENCE'}.")
print("C++ callback starts reading nonnegative audio at elapsed 5 s; Rust gameplay remains gated after the lead-in.")

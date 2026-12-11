#!/usr/bin/env python3
"""Compile and execute the pinned C++ Video::tryPop body with typed stubs."""
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
PROVENANCE = json.loads((HERE / "source-provenance.json").read_text())


def block(source, marker):
    start = source.index(marker)
    opening = source.index("{", start)
    depth = 0
    for pos in range(opening, len(source)):
        depth += source[pos] == "{"
        depth -= source[pos] == "}"
        if depth == 0:
            return source[start:pos + 1]
    raise ValueError("unclosed function")


def main():
    source_path = ROOT / "game/video.cc"
    digest = hashlib.sha256(source_path.read_bytes()).hexdigest()
    if digest != PROVENANCE["source_sha256"]["game/video.cc"]:
        raise SystemExit("pinned C++ game/video.cc digest mismatch")
    method = block(source_path.read_text(), "bool Video::tryPop(")
    wrapper = r'''#include <condition_variable>
#include <deque>
#include <iostream>
#include <mutex>
#include <utility>
#include <vector>
#include <iterator>
struct Bitmap { double timestamp{}; };
struct Video {
  static constexpr unsigned m_max = 20;
  std::deque<Bitmap> m_queue;
  std::mutex m_mutex;
  std::condition_variable m_cond;
  double m_readPosition = 0;
  bool m_seek_asked = false;
  bool tryPop(Bitmap&, double);
};
''' + method + r'''
static void run(const char* label, std::vector<double> frames, std::vector<double> requests) {
  Video v; for (double t: frames) v.m_queue.push_back({t});
  std::cout << label << ":";
  for (double t: requests) { Bitmap f{}; bool ok=v.tryPop(f,t);
    std::cout << " " << t << "=" << (ok ? std::to_string(f.timestamp) : "-"); }
  std::cout << " remaining=" << v.m_queue.size() << " seek=" << v.m_seek_asked << "\n";
}
int main() {
  run("startup", {0.0,0.1,0.2}, {0.0,0.05,0.1,0.2,0.2});
  run("strict-fresh", {0.0,0.1,0.2}, {0.2});
  run("backward", {0.0,1.0,2.0}, {1.0,0.9});
  run("forward4", {0.0,1.0}, {0.0,4.0});
  run("too-future", {0.0,1.0}, {4.01});
  run("repeat-empty", {0.0}, {0.0,0.0,0.0});
  Video full; for (unsigned i=0;i<Video::m_max;i++) full.m_queue.push_back({double(i)});
  std::cout << "capacity=" << full.m_queue.size() << "\n";
}
'''
    with tempfile.TemporaryDirectory(prefix="performous-video-try-pop-") as temp:
        cpp = Path(temp) / "probe.cc"
        exe = Path(temp) / "probe"
        cpp.write_text(wrapper)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror", str(cpp), "-o", str(exe)], check=True)
        cpp_output = subprocess.run([str(exe)], check=True, text=True, capture_output=True).stdout
        rust = Path(temp) / "probe.rs"
        rust_exe = Path(temp) / "probe-rust"
        rust.write_text(r'''#[path = "''' + str(ROOT / "rust/src/video_queue.rs") + r'''"] mod video_queue;
use video_queue::{Timestamped, VideoFrameQueue};
#[derive(Debug)]
struct Frame(f64);
impl Timestamped for Frame { fn timestamp(&self) -> f64 { self.0 } }
fn run(label: &str, frames: &[f64], requests: &[f64]) {
 let mut q = VideoFrameQueue::new(); for &t in frames { q.push(Frame(t)).unwrap(); }
 print!("{label}:");
 for &t in requests { let f=q.try_pop(t); print!(" {t}={}", f.map_or_else(|| "-".to_owned(), |v| format!("{:.6}",v.0))); }
 println!(" remaining={} seek={}", q.len(), u8::from(q.seek_asked()));
}
fn main() {
 run("startup", &[0.0,0.1,0.2], &[0.0,0.05,0.1,0.2,0.2]);
 run("strict-fresh", &[0.0,0.1,0.2], &[0.2]);
 run("backward", &[0.0,1.0,2.0], &[1.0,0.9]);
 run("forward4", &[0.0,1.0], &[0.0,4.0]);
 run("too-future", &[0.0,1.0], &[4.01]);
 run("repeat-empty", &[0.0], &[0.0,0.0,0.0]);
 let mut q=VideoFrameQueue::new(); for i in 0..20 { q.push(Frame(i as f64)).unwrap(); }
 println!("capacity={}",q.len());
}''')
        subprocess.run(["rustc", "--edition=2024", "-Awarnings", str(rust), "-o", str(rust_exe)], check=True)
        rust_output = subprocess.run([str(rust_exe)], check=True, text=True, capture_output=True).stdout
        if cpp_output != rust_output:
            raise SystemExit(f"C++/Rust queue mismatch\nC++:\n{cpp_output}Rust:\n{rust_output}")
        print(cpp_output, end="")


if __name__ == "__main__":
    main()

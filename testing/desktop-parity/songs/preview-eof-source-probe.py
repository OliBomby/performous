#!/usr/bin/env python3
"""Compile exact EOF-related source methods against small typed state stubs."""
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def method(text, signature):
    start = text.index(signature)
    brace = text.index("{", start)
    depth = 0
    for pos in range(brace, len(text)):
        if text[pos] == "{":
            depth += 1
        elif text[pos] == "}":
            depth -= 1
            if depth == 0:
                return text[start:pos + 1]
    raise ValueError(f"unterminated method {signature}")


def verify_source():
    provenance = json.loads((HERE / "preview-eof-source-provenance.json").read_text())
    pinned = subprocess.run(
        ["git", "cat-file", "blob", f'{provenance["revision"]}:game/audio.cc'],
        cwd=ROOT, check=True, capture_output=True,
    ).stdout
    current = (ROOT / "game/audio.cc").read_bytes()
    expected = provenance["sha256"]
    if hashlib.sha256(pinned).hexdigest() != expected or hashlib.sha256(current).hexdigest() != expected:
        raise SystemExit("game/audio.cc differs from the recorded preview EOF source")


def main():
    verify_source()
    cpp_source = (ROOT / "game/audio.cc").read_text()
    cpp_method = method(cpp_source, "bool Audio::isPlaying() const")
    device = (ROOT / "rust/src/audio/device.rs").read_text()
    rust_playing = method(device, "pub fn is_playing(&self) -> bool")
    transport = (ROOT / "rust/src/transport.rs").read_text()
    rust_finished = method(transport, "pub fn preview_finished_or_stopped(&self) -> bool")

    with tempfile.TemporaryDirectory(prefix="performous-preview-eof-") as temp:
        temp = Path(temp)
        cpp = temp / "cpp.cc"
        cpp_bin = temp / "cpp"
        cpp.write_text("""
#include <iostream>
#include <mutex>
#include <vector>
struct Music {};
struct Output { std::mutex mutex; bool preloading = false; std::vector<Music*> playing; };
struct Audio { Output output; };
Audio* self;
struct AudioProbe { bool isPlaying() const; };
""" + cpp_method + """
int main() {
  Audio audio;
  self = &audio;
  Music track;
  const char* names[] = {"last_buffer_active", "preloading", "eof_retired"};
  for (int c = 0; c < 3; ++c) {
    audio.output.preloading = c == 1;
    audio.output.playing.clear();
    if (c == 0) audio.output.playing.push_back(&track);
    std::cout << names[c] << "=" << (AudioProbe{}.isPlaying() ? 1 : 0) << '\\n';
  }
}
""")
        # Source body is a member of Audio; alias the extracted receiver type.
        cpp_text = cpp.read_text().replace("struct Audio { Output output; };", "struct Audio { Output output; bool isPlaying() const; };").replace("struct AudioProbe { bool isPlaying() const; };", "")
        cpp_text = cpp_text.replace("AudioProbe{}.isPlaying()", "audio.isPlaying()")
        cpp.write_text(cpp_text)
        subprocess.run(["g++", "-std=c++11", "-Wall", "-Wextra", "-Werror", str(cpp), "-o", str(cpp_bin)], check=True)

        rust = temp / "rust.rs"
        rust_bin = temp / "rust"
        rust.write_text("""
use std::sync::Mutex;
use std::time::Duration;
struct Clock(Duration);
impl Clock { fn position(&self) -> Duration { self.0 } }
struct StemAudio { frames: usize }
impl StemAudio { fn frames(&self) -> usize { self.frames } }
struct Stem { one_shot: bool, audio: StemAudio }
struct EngineState { paused: bool, frame: f64, stems: Vec<Stem>, clock: Clock }
struct AudioEngine { state: Mutex<EngineState>, duration: Duration }
impl AudioEngine { fn duration(&self) -> Duration { self.duration } fn position(&self) -> Duration { self.state.lock().unwrap().clock.position() }
""" + rust_playing + """
}
struct Transport { waiting: bool, pending_preview_cancel: Option<()>, queued: Option<()>, queued_preview: Option<()>, paused: bool, engine: Option<AudioEngine> }
impl Transport {
""" + rust_finished + """
}
fn engine(frame: f64, duration_frames: usize, paused: bool) -> AudioEngine {
 let duration = Duration::from_secs(10);
 AudioEngine { state: Mutex::new(EngineState { paused, frame, stems: vec![Stem { one_shot: false, audio: StemAudio { frames: duration_frames } }], clock: Clock(duration) }), duration }
}
fn main() {
 // exact-end models the output callback's physical frame reaching the finite
 // stem length while SampleClock is clamped at the duration.
 let cases = [
   ("exact_end", Some(engine(1000.0, 1000, false)), false),
   ("paused_end", Some(engine(1000.0, 1000, true)), false),
   ("pending_end", Some(engine(1000.0, 1000, false)), true),
   ("stopped", None, false),
 ];
 for (name, eng, pending) in cases {
   if let Some(ref e) = eng { println!("{} engine_playing={} ", name, if e.is_playing() {1} else {0}); }
   let t = Transport { waiting: false, pending_preview_cancel: if pending {Some(())} else {None}, queued: None, queued_preview: None, paused: name == "paused_end", engine: eng };
   println!("{} finished={}", name, if t.preview_finished_or_stopped() {1} else {0});
 }
}
""")
        subprocess.run(["bash", "--noprofile", "-lc", "source /tmp/performous-rust/verify-env && rustc --edition=2021 \"$1\" -o \"$2\"", "preview-eof", str(rust), str(rust_bin)], check=True)
        cpp_lines = subprocess.run([str(cpp_bin)], check=True, capture_output=True, text=True).stdout.splitlines()
        rust_lines = subprocess.run([str(rust_bin)], check=True, capture_output=True, text=True).stdout.splitlines()

    expected_cpp = ["last_buffer_active=1", "preloading=1", "eof_retired=0"]
    expected_rust = [
        "exact_end engine_playing=0 ", "exact_end finished=1",
        "paused_end engine_playing=0 ", "paused_end finished=0",
        "pending_end engine_playing=0 ", "pending_end finished=0",
        "stopped finished=1",
    ]
    if cpp_lines != expected_cpp or rust_lines != expected_rust:
        raise SystemExit("source EOF observations changed; review and update the semantic-red checkpoint")

    # Keep both the original semantic-red observation and the current compiled
    # production result so this regression proves the actual source method.
    record = {
        "case": "finite_preview_exact_end",
        "cpp_last_buffer_active_is_playing": cpp_lines[0].endswith("=1"),
        "cpp_preloading_is_playing": cpp_lines[1].endswith("=1"),
        "cpp_eof_retired_is_playing": cpp_lines[2].endswith("=1"),
        "rust_engine_playing_at_frame_equals_stem_frames": rust_lines[0].endswith("engine_playing=1 "),
        "archival_pre_fix_rust_transport_finished_at_clamped_exact_duration": False,
        "rust_transport_finished_at_clamped_exact_duration": rust_lines[1].endswith("finished=1"),
        "rust_paused_engine_playing": rust_lines[2].endswith("engine_playing=1 "),
        "rust_pending_transport_finished": rust_lines[5].endswith("finished=1"),
        "rust_stopped_transport_finished": rust_lines[6].endswith("finished=1"),
        "classification": "compiled-production-green: exhausted finite audio is finished at exact clamped duration; paused and pending states remain protected",
        "cpp_lines": cpp_lines,
        "rust_lines": rust_lines,
    }
    out = HERE / "preview-eof-source-observations.json"
    out.write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps(record, indent=2))


if __name__ == "__main__":
    main()

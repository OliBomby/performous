#!/usr/bin/env python3
"""Record pinned C++ and historical Rust traces; check current Rust components."""
import hashlib
import json
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
PROVENANCE = json.loads((HERE / "source-provenance.json").read_text())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def compile_run(compiler, source, output):
    subprocess.run([compiler, *PROVENANCE["compiler_args"][compiler], str(source), "-o", str(output)], check=True)
    return subprocess.run([str(output)], check=True, text=True, capture_output=True).stdout


def brace_block(text, start):
    opening = text.index("{", start)
    depth = 0
    for pos in range(opening, len(text)):
        if text[pos] == "{":
            depth += 1
        elif text[pos] == "}":
            depth -= 1
            if depth == 0:
                return text[start:pos + 1]
    raise ValueError("unclosed C++ function")


def main():
    cpp_sources = (ROOT / "game/video.cc", ROOT / "game/ffmpeg.cc", ROOT / "game/animvalue.hh")
    for path in cpp_sources:
        name = path.relative_to(ROOT).as_posix()
        if digest(path) != PROVENANCE["source_sha256"].get(name):
            raise SystemExit(f"pinned C++ source changed: {name}")
    for rel, expected in PROVENANCE["probe_sha256"].items():
        if digest(ROOT / rel) != expected:
            raise SystemExit(f"probe/capture changed without updating provenance: {rel}")

    fixture = json.loads((HERE / "frame-policy.json").read_text())
    if fixture["baseline"] != PROVENANCE["baseline"]:
        raise SystemExit("fixture baseline differs from its provenance record")
    if fixture["samples_song_seconds"] != [0.0, 0.1, 0.25, 0.45, 0.55, 0.6, 0.7, 0.8]:
        raise SystemExit("refresh the policy probes for the fixture's sample times")

    bg = (ROOT / "rust/src/background_video.rs").read_text()
    rust_policy = (HERE / "probe_rust_frame_policy.rs").read_text()
    if "mpsc::channel::<DecodeCommand>()" not in bg:
        raise SystemExit("current Rust worker command channel changed; refresh source check")
    if "sync_channel::<(u64, PathBuf, VideoFrame)>(1)" not in bg:
        raise SystemExit("current Rust bounded frame transit changed; refresh source check")
    if "(timestamp - target).abs() < 0.4" not in rust_policy:
        raise SystemExit("historical Rust 400ms picture recorder changed; refresh characterization")
    if "self.texture = None;" not in bg or "self.timestamp = None;" not in bg:
        raise SystemExit("Rust target-change clear behavior changed; refresh characterization")

    video_source = (ROOT / "game/video.cc").read_text()
    render = brace_block(video_source, video_source.index("void Video::render("))
    ctor = re.search(r"Video::Video\(fs::path const& _videoFile, double videoGap\):([^\{]+)\{", video_source)
    if not ctor:
        raise SystemExit("could not extract pinned Video constructor initializer")
    initializer = ctor.group(1).strip()
    cc_source = (HERE / "probe_frame_policy.cc").read_text()
    cc_source = cc_source.replace(
        "    explicit Video(double gap): m_videoGap(gap), m_textureTime(), m_alpha(-0.5f, 1.5f) {}",
        f"    explicit Video(double videoGap): {initializer} {{}}",
    )
    cc_source += "\n" + render + "\n"

    with tempfile.TemporaryDirectory(prefix="performous-video-policy-") as temp:
        temp = Path(temp)
        cpp_source = temp / "probe.cc"
        cpp_source.write_text(cc_source)
        cpp = compile_run("g++", cpp_source, temp / "cpp-probe")
        rust_build = subprocess.run(
            ["bash", "-lc", "source /tmp/performous-rust/verify-env && rustc --edition=2021 \"$1\" -o \"$2\"", "video-rust", str(HERE / "probe_rust_frame_policy.rs"), str(temp / "rust-probe")],
            text=True, capture_output=True,
        )
        if rust_build.returncode:
            raise SystemExit(rust_build.stderr)
        rust = subprocess.run([str(temp / "rust-probe")], check=True, text=True, capture_output=True).stdout

        alpha_source = temp / "alpha-probe.rs"
        alpha_source.write_text(
            f'''#[path = "{ROOT / "rust/src/video_alpha.rs"}"] mod video_alpha;
fn main() {{
    let samples = [(0.0,0.0,0.1,0.0),(0.1,0.1,0.2,0.1),(0.25,0.2,0.35,0.15),
        (0.45,0.2,0.55,0.2),(0.55,0.2,0.65,0.1),(0.6,0.5,0.7,0.05),
        (0.7,0.6,0.8,0.1),(0.8,0.6,0.9,0.1)];
    let mut alpha = video_alpha::VideoAlpha::new();
    for (time, frame, target, elapsed) in samples {{
        println!("t={{time}} frame={{frame}} alpha={{:.6}}", alpha.step(elapsed, frame, target));
    }}
}}'''
        )
        alpha_exe = temp / "alpha-probe"
        alpha_build = subprocess.run(
            ["bash", "-lc", "source /tmp/performous-rust/verify-env && rustc --edition=2021 -Awarnings \"$1\" -o \"$2\"", "video-alpha", str(alpha_source), str(alpha_exe)],
            text=True, capture_output=True,
        )
        if alpha_build.returncode:
            raise SystemExit(alpha_build.stderr)
        alpha = subprocess.run([str(alpha_exe)], check=True, text=True, capture_output=True).stdout

    if cpp != (HERE / "cpp-frame-policy.expected.txt").read_text():
        raise SystemExit("C++ executable recorder differs from checked observations")
    if rust != (HERE / "rust-frame-policy.expected.txt").read_text():
        raise SystemExit("Rust policy recorder differs from checked observations")
    print("--- pinned C++ Video queue/render target ---")
    print(cpp, end="")
    print("--- historical Rust BackgroundVideo picture policy ---")
    print(rust, end="")
    print("Historical result: pre-alpha Rust trace differs from C++ animated alpha (AnimValue starts at -0.5 and moves at 1.5/s); this is retained historical evidence, not a current implementation claim.")
    print("Scope: policy recorders and source checks only; neither FFmpeg decode timing nor desktop pixels were executed.")
    # Current production leaves are checked separately from the retained historical trace.
    subprocess.run(["python3", str(HERE / "probe_cpp_try_pop.py")], check=True)
    cpp_rows = (HERE / "cpp-frame-policy.expected.txt").read_text().splitlines()
    expected_alpha = [float(line.split(" cpp_alpha=")[1]) for line in cpp_rows]
    alpha_rows = [float(line.rsplit(" alpha=", 1)[1]) for line in alpha.splitlines()]
    if len(alpha_rows) != len(expected_alpha) or any(
        abs(actual - expected) > 1e-6 for actual, expected in zip(alpha_rows, expected_alpha)
    ):
        raise SystemExit("current production Rust VideoAlpha differs from pinned C++ alpha samples")
    print(f"Current production Rust VideoAlpha vs pinned C++ alpha: {len(alpha_rows)} samples match.")
    print("Current production Rust video_queue vs pinned C++ tryPop: comparator passed above.")


if __name__ == "__main__":
    main()

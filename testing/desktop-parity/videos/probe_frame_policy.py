#!/usr/bin/env python3
"""Compile pinned-source C++ and historical-Rust policy recorders for video timing."""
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
    if "sync_channel::<(u64, PathBuf, f64)>(1)" not in bg:
        raise SystemExit("Rust background video request channel is no longer single-slot")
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

    if cpp != (HERE / "cpp-frame-policy.expected.txt").read_text():
        raise SystemExit("C++ executable recorder differs from checked observations")
    if rust != (HERE / "rust-frame-policy.expected.txt").read_text():
        raise SystemExit("Rust policy recorder differs from checked observations")
    print("--- pinned C++ Video queue/render target ---")
    print(cpp, end="")
    print("--- historical Rust BackgroundVideo picture policy ---")
    print(rust, end="")
    print("RESULT: policy divergence includes Rust immediate visibility versus C++ animated alpha (the C++ AnimValue starts at -0.5 and fades at 1.5/s); stale fallback also differs because Rust hides at 400ms while C++ fades toward -0.5 at the same threshold.")
    print("Scope: executable policy recorders only; neither FFmpeg decode timing nor desktop pixels were executed.")


if __name__ == "__main__":
    main()

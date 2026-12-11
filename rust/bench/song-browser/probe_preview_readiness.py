#!/usr/bin/env python3
"""Compile tiny source-derived probes for C++ and Rust preview readiness.

This is a deterministic state/sample-count characterization, not a decoder
benchmark. It does not open audio files, time FFmpeg/Symphonia, or model device
latency. Run from the repository root with:

    source /tmp/performous-rust/verify-env
    python3 rust/bench/song-browser/probe_preview_readiness.py
"""

from __future__ import annotations

import hashlib
import json
import pathlib
import subprocess
import tempfile


ROOT = pathlib.Path(__file__).resolve().parents[3]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
CPP_BLOBS = {
    "game/ffmpeg.cc": "a95c577ad3b515ff7edf532117965f0a027034cc",
    "game/audio.cc": "f1c534e3be5b95d494eb616c58c5c92b2c541946",
}
RING_SAMPLES = 4_320_256  # interleaved S16 samples; default in ffmpeg.hh
RATE = 48_000
CHANNELS = 2
FIXTURES_SECONDS = (8, 120)
BLOCK_SAMPLES = 1_024  # deterministic counter quantum, not an FFmpeg frame size


def run(command: list[str], *, cwd: pathlib.Path = ROOT) -> str:
    return subprocess.check_output(command, cwd=cwd, text=True).strip()


def assert_cpp_baseline_sources() -> dict[str, str]:
    digests: dict[str, str] = {}
    for path, blob in CPP_BLOBS.items():
        pinned = subprocess.check_output(
            ["git", "cat-file", "blob", blob], cwd=ROOT
        ).decode()
        working = (ROOT / path).read_text()
        assert working == pinned, f"{path} differs from pinned C++ baseline {BASELINE}"
        digests[path] = hashlib.sha256(pinned.encode()).hexdigest()
    return digests


def assert_source_shapes() -> None:
    ffmpeg = (ROOT / "game/ffmpeg.cc").read_text()
    header = (ROOT / "game/ffmpeg.hh").read_text()
    audio = (ROOT / "game/audio.cc").read_text()
    decode = (ROOT / "rust/src/audio/decode.rs").read_text()
    transport = (ROOT / "rust/src/transport.rs").read_text()
    device = (ROOT / "rust/src/audio/device.rs").read_text()

    assert "AudioBuffer(fs::path const& file, unsigned rate, size_t size = 4320256)" in header
    assert "if (!read(nullptr, 0, pos, 1)) return true;" in ffmpeg
    assert "return m_write_pos > m_read_pos + ring_size / 16 && m_write_pos <= m_read_pos + ring_size;" in ffmpeg
    assert "m_write_pos < m_read_pos + static_cast<std::int64_t>(m_data.size() / 2)" in ffmpeg
    assert "if (eof(pos + samples) || m_quit)" in ffmpeg
    assert "pos >= m_read_pos + size - samples || pos < m_read_pos" in ffmpeg
    assert "m_seek_asked = true;" in ffmpeg
    assert "m_read_pos = pos + samples;" in ffmpeg
    assert "std::fill(m_data.begin(), m_data.end(), 0);" in ffmpeg
    assert "if (samples + pos > 0) negative_samples = samples - (samples + pos);" in ffmpeg
    assert "m_eof_pos != -1 && pos >= m_eof_pos" in header
    assert "double(pos) / m_sps >= m_duration" in header
    assert "static_cast<double>(m_read_pos) / double(m_sps)" in ffmpeg
    assert "if (preloading && preloading->prepare())" in audio
    assert "ready = false;  // Need to wait for buffering" in audio

    # Current Rust decoder accumulates the complete source and output vectors;
    # Transport sends Loaded only after every requested track decode returns.
    assert "let mut source = Vec::<f32>::new();" in decode
    assert "source.extend_from_slice(buffer.samples());" in decode
    assert "samples.extend([left, right]);" in decode
    assert "decode_file_with_normalization(path, normalize)" in transport
    assert "loaded.send(Loaded { request, result })" in transport
    assert "right_index < stem.audio.samples.len()" in device


CPP = r'''#include <cassert>
#include <cstdint>
#include <iostream>

constexpr std::int64_t ring = 4'320'256;
constexpr std::int64_t minimum_watermark = ring / 16;
constexpr std::int64_t producer_ahead_limit = ring / 2;
constexpr std::int64_t samples_per_second = 48'000 * 2;

bool ready(std::int64_t write_pos, std::int64_t read_pos) {
    // Exact readiness expression pinned from AudioBuffer::prepare.
    return write_pos > read_pos + ring / 16 && write_pos <= read_pos + ring;
}

bool eof(std::int64_t pos, std::int64_t samples, std::int64_t known_eof,
         double duration) {
    return (known_eof != -1 && pos + samples >= known_eof)
        || (double(pos + samples) / samples_per_second >= duration);
}

bool requests_seek(std::int64_t pos, std::int64_t samples, std::int64_t read_pos) {
    return pos >= read_pos + ring - samples || pos < read_pos;
}

std::int64_t negative_prefix(std::int64_t samples, std::int64_t pos) {
    if (samples + pos > 0) return samples - (samples + pos);
    return samples;
}

int main() {
    assert(!ready(minimum_watermark, 0));
    assert(ready(minimum_watermark + 1, 0));
    assert(ready(ring, 0));
    assert(!ready(ring + 1, 0));
    assert(producer_ahead_limit == 2'160'128);
    assert(!requests_seek(0, 0, 0));
    assert(requests_seek(ring, 0, 0));
    assert(requests_seek(0, 0, 1));
    assert(negative_prefix(480, -240) == 240);
    assert(negative_prefix(480, -600) == 480);
    assert(eof(8 * samples_per_second, 0, -1, 8.0));
    assert(!eof(8 * samples_per_second - 1, 0, -1, 8.0));
    assert(eof(960, 0, 960, 30.0));
    std::cout << "ring_samples=" << ring
              << " watermark_strictly_greater_than=" << minimum_watermark
              << " watermark_seconds=" << double(minimum_watermark + 1) / samples_per_second
              << " producer_ahead_limit_samples=" << producer_ahead_limit
              << " producer_ahead_limit_seconds=" << double(producer_ahead_limit) / samples_per_second
              << " ring_seconds=" << double(ring) / samples_per_second
              << " seek_sample_96000_seconds=" << double(96'000) / samples_per_second << '\n';
}
'''


RUST = r'''const RATE: usize = 48_000;
const CHANNELS: usize = 2;

// Models the current externally visible decode boundary: the worker publishes
// only after the full-file decoder has produced all interleaved output samples.
fn decode_then_publish(total_samples: usize, chunk: usize) -> (usize, usize, bool) {
    let mut decoded = 0;
    let mut peak_decoded = 0;
    while decoded < total_samples {
        decoded += chunk.min(total_samples - decoded);
        // A running Vec retains every decoded sample; there is no consumer
        // watermark or bounded audio ring between these steps.
        peak_decoded = peak_decoded.max(decoded);
    }
    (decoded, peak_decoded, true)
}

fn main() {
    for seconds in [8usize, 120] {
        let total = seconds * RATE * CHANNELS;
        let (published_samples, peak_samples, loaded) = decode_then_publish(total, 1024);
        assert_eq!(published_samples, total);
        assert_eq!(peak_samples, total);
        assert!(loaded);
        println!("seconds={seconds} decoded_samples={published_samples} published_after_samples={published_samples} output_bytes={} loaded=true", published_samples * std::mem::size_of::<f32>());
    }
}
'''


def main() -> None:
    source_hashes = assert_cpp_baseline_sources()
    assert_source_shapes()
    with tempfile.TemporaryDirectory(prefix="preview-readiness-") as temp:
        temp_path = pathlib.Path(temp)
        cpp_file, cpp_bin = temp_path / "cpp.cc", temp_path / "cpp-probe"
        rust_file, rust_bin = temp_path / "rust.rs", temp_path / "rust-probe"
        cpp_file.write_text(CPP)
        rust_file.write_text(RUST)
        run(["g++", "-std=c++20", "-O2", str(cpp_file), "-o", str(cpp_bin)])
        run(["rustc", "--edition=2024", "-O", str(rust_file), "-o", str(rust_bin)])
        cpp_result = run([str(cpp_bin)])
        rust_result = run([str(rust_bin)])

    output_samples = {
        f"{seconds}s": seconds * RATE * CHANNELS for seconds in FIXTURES_SECONDS
    }
    rust_source_samples = {
        f"{seconds}s": seconds * 44_100 * CHANNELS for seconds in FIXTURES_SECONDS
    }
    result = {
        "kind": "deterministic source-derived sample/readiness probe; not a decoder or latency benchmark",
        "cpp_baseline": BASELINE,
        "cpp_source_sha256": source_hashes,
        "fixture_output_samples_s16_cpp_or_f32_rust": output_samples,
        "rust_symphonia_source_samples_f32": rust_source_samples,
        "logical_pcm_payload_bytes": {
            "cpp_ring_s16": RING_SAMPLES * 2,
            "rust_8s_source_plus_output_f32": rust_source_samples["8s"] * 4 + output_samples["8s"] * 4,
            "rust_120s_source_plus_output_f32": rust_source_samples["120s"] * 4 + output_samples["120s"] * 4,
        },
        "cpp_probe": cpp_result,
        "rust_probe": rust_result.splitlines(),
        "limits": [
            "The 1,024-sample quantum is a probe parameter, not an observed FFmpeg frame size.",
            "No codec work, scheduler timing, UI debounce, audio callback, output device, or Windows runtime is measured.",
            "Rust counters describe the full decoded output held before Transport publishes Loaded; they do not measure decode duration.",
            "PCM payload sizes use logical sample counts; Vec capacity slack and codec/resampler working memory are excluded.",
        ],
    }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()

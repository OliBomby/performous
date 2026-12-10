#!/usr/bin/env python3
"""Analyze a Pulse monitor capture around one song-browser selection event.

Capture interleaved signed 16-bit stereo PCM, then pass the byte offset of the
input event. Frequency amplitudes use a single-bin DFT over non-overlapping
windows; this is intended for the distinct sine-wave benchmark fixtures.
"""

from __future__ import annotations

import argparse
import json
import math
import struct
from pathlib import Path


def amplitude(samples: list[int], frequency: float, sample_rate: int) -> float:
    cosine = 2.0 * math.cos(2.0 * math.pi * frequency / sample_rate)
    previous = 0.0
    previous_previous = 0.0
    for sample in samples:
        current = sample + cosine * previous - previous_previous
        previous_previous = previous
        previous = current
    power = (
        previous * previous
        + previous_previous * previous_previous
        - cosine * previous * previous_previous
    )
    return 2.0 * math.sqrt(max(0.0, power)) / len(samples)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path, help="raw s16le stereo Pulse monitor capture")
    parser.add_argument("--event-byte", type=int, required=True, help="capture byte offset at key request")
    parser.add_argument("--old-hz", type=float, required=True)
    parser.add_argument("--new-hz", type=float, required=True)
    parser.add_argument("--sample-rate", type=int, default=44_100)
    parser.add_argument("--window-ms", type=int, default=100)
    parser.add_argument("--threshold", type=float, default=20.0, help="minimum DFT amplitude in s16 counts")
    args = parser.parse_args()

    pcm = args.capture.read_bytes()
    if len(pcm) % 4:
        raise SystemExit("capture length must be a whole number of stereo s16le frames")
    if args.event_byte < 0 or args.event_byte > len(pcm):
        raise SystemExit("event byte offset is outside the capture")

    frames_per_window = args.sample_rate * args.window_ms // 1_000
    if frames_per_window <= 0:
        raise SystemExit("window must contain at least one sample frame")
    first_frame = max(0, args.event_byte // 4 - args.sample_rate // 2)
    total_frames = len(pcm) // 4
    rows = []
    for frame in range(first_frame, total_frames - frames_per_window + 1, frames_per_window):
        count = frames_per_window
        start = frame * 4
        interleaved = struct.unpack_from(f"<{count * 2}h", pcm, start)
        mono = [
            (interleaved[index] + interleaved[index + 1]) / 2.0
            for index in range(0, len(interleaved), 2)
        ]
        rows.append(
            {
                "t_ms": round((frame - args.event_byte // 4) * 1_000 / args.sample_rate),
                "old_amplitude": round(amplitude(mono, args.old_hz, args.sample_rate), 1),
                "new_amplitude": round(amplitude(mono, args.new_hz, args.sample_rate), 1),
            }
        )

    audible_old = [row for row in rows if row["old_amplitude"] >= args.threshold]
    audible_new = [row for row in rows if row["new_amplitude"] >= args.threshold]
    first_new = audible_new[0]["t_ms"] if audible_new else None
    last_old_end = audible_old[-1]["t_ms"] + args.window_ms if audible_old else None
    gap = None if first_new is None or last_old_end is None else first_new - last_old_end
    print(
        json.dumps(
            {
                "sample_rate": args.sample_rate,
                "window_ms": args.window_ms,
                "threshold": args.threshold,
                "old_hz": args.old_hz,
                "new_hz": args.new_hz,
                "first_new_ms": first_new,
                "last_old_end_ms": last_old_end,
                "gap_ms": gap,
                "windows": rows,
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Measure visible song changes and moving-background samples in an open browser."""

from __future__ import annotations

import argparse
import os
import statistics
import struct
import subprocess
import tempfile
import time
from pathlib import Path


TITLE_BOX = (28, 405, 300, 470)
MOTION_BOX = (800, 180, 1200, 380)
XWD_PATH = os.environ.get("XWD", "xwd")
XDOTOOL_PATH = os.environ.get("XDOTOOL", "xdotool")


class Capture:
    def __init__(self, window: str):
        self.window = window
        self.path = Path(tempfile.gettempdir()) / f"song-browser-{os.getpid()}.xwd"

    def __call__(self) -> tuple[int, int, int, memoryview, int, int, int]:
        started = time.monotonic_ns()
        subprocess.run(
            [XWD_PATH, "-id", self.window, "-silent", "-out", str(self.path)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )
        ended = time.monotonic_ns()
        raw = self.path.read_bytes()
        (
            header_size,
            version,
            fmt,
            _depth,
            width,
            height,
            _xoffset,
            byte_order,
            _bitmap_unit,
            _bitmap_bit_order,
            _bitmap_pad,
            bits_per_pixel,
            bytes_per_line,
            _visual_class,
            red_mask,
            green_mask,
            blue_mask,
            _bits_per_rgb,
            _colormap_entries,
            colors,
            *_rest,
        ) = struct.unpack_from(">25I", raw)
        if (
            version != 7
            or fmt != 2
            or bits_per_pixel != 32
            or (red_mask, green_mask, blue_mask) != (0xFF0000, 0x00FF00, 0x0000FF)
        ):
            raise RuntimeError("expected a 32-bit ZPixmap XWD with RGB channel masks")
        pixels = memoryview(raw)[header_size + colors * 12 :]
        return width, height, bytes_per_line, pixels, byte_order, started, ended

    @staticmethod
    def _row_rgb(row: memoryview, x: int, byte_order: int) -> tuple[int, int, int]:
        offset = x * 4
        if byte_order == 0:
            return row[offset + 2], row[offset + 1], row[offset]
        return row[offset + 1], row[offset + 2], row[offset + 3]

    def title_mask(self) -> tuple[bytes, int, int]:
        width, _height, stride, pixels, byte_order, started, ended = self()
        x0, y0, x1, y1 = TITLE_BOX
        mask = bytearray()
        for y in range(y0, y1):
            row = pixels[y * stride : y * stride + width * 4]
            for x in range(x0, x1):
                red, green, blue = self._row_rgb(row, x, byte_order)
                # The selected-song label is the pale-blue theme accent; test art is grayscale.
                mask.append(
                    int(blue > 180 and green > 145 and blue - green > 20 and red < 190)
                )
        return bytes(mask), started, ended

    def motion_region(self) -> tuple[bytes, int, int]:
        width, _height, stride, pixels, _byte_order, started, ended = self()
        x0, y0, x1, y1 = MOTION_BOX
        image = b"".join(
            pixels[y * stride + x0 * 4 : y * stride + x1 * 4] for y in range(y0, y1)
        )
        return image, started, ended


def changed_pixels(first: bytes, second: bytes) -> int:
    return sum(a != b for a, b in zip(first, second))


def p95(values: list[float]) -> float:
    if len(values) < 2:
        return 0.0
    return statistics.quantiles(values, n=20, method="inclusive")[-1]


def capture_until(capture: Capture, count: int, interval_ms: float, region: str):
    next_at = time.monotonic_ns()
    for _ in range(count):
        next_at += round(interval_ms * 1_000_000)
        delay = next_at - time.monotonic_ns()
        if delay > 0:
            time.sleep(delay / 1_000_000_000)
        yield capture.title_mask() if region == "title" else capture.motion_region()


def run_switches(args: argparse.Namespace, capture: Capture) -> None:
    subprocess.run([XDOTOOL_PATH, "windowfocus", args.window], check=True)
    previous, _, _ = capture.title_mask()
    quiet_diffs: list[int] = []
    for current, _, _ in capture_until(capture, args.calibration_samples, args.interval_ms, "title"):
        quiet_diffs.append(changed_pixels(previous, current))
        previous = current
    noise_p95 = p95([float(value) for value in quiet_diffs])
    threshold = max(3.0, noise_p95 * 2.0)
    print(
        "quiet title mask: "
        f"median={statistics.median(quiet_diffs):.0f}px p95={noise_p95:.0f}px "
        f"change threshold={threshold:.0f}px"
    )

    responses: list[float] = []
    intervals: list[float] = []
    command_durations: list[float] = []
    for switch in range(args.switches):
        before, _, _ = capture.title_mask()
        input_started = time.monotonic_ns()
        subprocess.run(
            [XDOTOOL_PATH, "key", "--clearmodifiers", "--delay", "0", "Right"],
            check=True,
        )
        input_returned = time.monotonic_ns()
        samples = list(
            capture_until(capture, args.samples_per_switch, args.interval_ms, "title")
        )
        changed_at = next(
            (
                ended
                for pixels, _started, ended in samples
                if changed_pixels(before, pixels) > threshold
            ),
            None,
        )
        latency = (changed_at - input_started) / 1_000_000 if changed_at else None
        if latency is not None:
            responses.append(latency)
        for index, (pixels, started, ended) in enumerate(samples):
            command_durations.append((ended - started) / 1_000_000)
            if index:
                intervals.append((ended - samples[index - 1][2]) / 1_000_000)
        worst = max(samples, key=lambda row: row[2] - row[1])
        print(
            f"switch {switch + 1}: event call={(input_returned - input_started) / 1e6:.2f}ms; "
            f"title change={latency if latency is not None else 'NO CHANGE'}ms; "
            f"longest XWD command={(worst[2] - worst[1]) / 1e6:.2f}ms "
            f"at={(worst[1] - input_started) / 1e6:.0f}ms"
        )
        time.sleep(args.cooldown_ms / 1000)

    if not responses:
        raise RuntimeError("no song-title changes were observed")
    print(
        f"title response n={len(responses)}; median={statistics.median(responses):.2f}ms "
        f"p95={p95(responses):.2f}ms max={max(responses):.2f}ms"
    )
    print(
        f"XWD completion intervals n={len(intervals)}; median={statistics.median(intervals):.2f}ms "
        f"p95={p95(intervals):.2f}ms max={max(intervals):.2f}ms; "
        f">25ms={sum(value > 25 for value in intervals)} "
        f">33.3ms={sum(value > 33.3 for value in intervals)}"
    )
    print(
        f"XWD command duration median={statistics.median(command_durations):.2f}ms "
        f"p95={p95(command_durations):.2f}ms max={max(command_durations):.2f}ms"
    )


def run_quiet(args: argparse.Namespace, capture: Capture) -> None:
    previous, _, _ = capture.motion_region()
    samples: list[int] = []
    times: list[int] = []
    command_durations: list[float] = []
    for image, started, ended in capture_until(
        capture, args.quiet_samples, args.interval_ms, "motion"
    ):
        samples.append((int.from_bytes(previous, "big") ^ int.from_bytes(image, "big")).bit_count())
        times.append(ended)
        command_durations.append((ended - started) / 1_000_000)
        previous = image
    intervals = [(b - a) / 1_000_000 for a, b in zip(times, times[1:])]
    print(
        f"moving-background ROI: changed captures={sum(value > 0 for value in samples)}"
        f"/{len(samples)}; changed bits median={statistics.median(samples):.0f}"
    )
    print(
        f"XWD completion intervals n={len(intervals)}; median={statistics.median(intervals):.2f}ms "
        f"p95={p95(intervals):.2f}ms max={max(intervals):.2f}ms"
    )
    print(
        f"XWD command duration median={statistics.median(command_durations):.2f}ms "
        f"p95={p95(command_durations):.2f}ms max={max(command_durations):.2f}ms; "
        f">25ms={sum(value > 25 for value in command_durations)} "
        f">33.3ms={sum(value > 33.3 for value in command_durations)}"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--window", required=True, help="X11 window ID, decimal or 0x-prefixed")
    parser.add_argument("--mode", choices=("switch", "quiet"), default="switch")
    parser.add_argument("--switches", type=int, default=8)
    parser.add_argument("--samples-per-switch", type=int, default=36)
    parser.add_argument("--calibration-samples", type=int, default=20)
    parser.add_argument("--quiet-samples", type=int, default=120)
    parser.add_argument("--interval-ms", type=float, default=16.666667)
    parser.add_argument("--cooldown-ms", type=int, default=360)
    args = parser.parse_args()
    capture = Capture(args.window)
    try:
        if args.mode == "switch":
            run_switches(args, capture)
        else:
            run_quiet(args, capture)
    finally:
        capture.path.unlink(missing_ok=True)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Create the small, mixed-artwork song set used by song-browser-benchmark.py."""

from __future__ import annotations

import argparse
import math
import shutil
import struct
import wave
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
ARTWORK = (
    "arena-1845179_1920.jpg",
    "concert-3387324_1920.jpg",
    "crowd-4312230_1920.jpg",
    "people-2567965_1920.jpg",
)
RATE = 44_100


def write_audio(path: Path, duration: int, frequency: int) -> None:
    period = bytearray()
    for frame in range(RATE):
        value = int(200 * math.sin(2 * math.pi * frequency * frame / RATE))
        period.extend(struct.pack("<hh", value, value))

    with wave.open(str(path), "wb") as audio:
        audio.setnchannels(2)
        audio.setsampwidth(2)
        audio.setframerate(RATE)
        for _ in range(duration):
            audio.writeframesraw(period)


def write_song(destination: Path, index: int) -> None:
    destination.mkdir(parents=True, exist_ok=True)
    artwork = ROOT / "data/backgrounds" / ARTWORK[index % len(ARTWORK)]
    shutil.copyfile(artwork, destination / "background.jpg")
    duration = 8 if index % 2 == 0 else 120
    write_audio(destination / "song.wav", duration, 220 + index * 10)

    notes = "".join(f": {beat * 8} 8 9 la\n" for beat in range(12))
    (destination / "song.txt").write_text(
        f"#TITLE:Switch {index:02d}\n"
        "#ARTIST:Benchmark\n"
        "#MP3:song.wav\n"
        "#BACKGROUND:background.jpg\n"
        "#BPM:120\n"
        "#PREVIEWSTART:0\n"
        f"{notes}- 96\nE\n",
        encoding="utf-8",
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("song_root", type=Path, help="directory to create the eight songs in")
    args = parser.parse_args()
    args.song_root.mkdir(parents=True, exist_ok=True)
    for index in range(8):
        write_song(args.song_root / f"{index:02d}-switch-{index}", index)


if __name__ == "__main__":
    main()

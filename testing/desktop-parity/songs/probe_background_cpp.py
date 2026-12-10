#!/usr/bin/env python3
"""Build and execute the isolated C++ background decision probe."""
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "game/screen_songs.cc"
PROBE = Path(__file__).with_suffix(".cc")
EXPECTED = Path(__file__).with_name("background-cpp.expected.txt")
PROVENANCE = ROOT / "testing/desktop-parity/source-provenance.json"


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    pinned = json.loads(PROVENANCE.read_text())["files"]
    for path in (SOURCE, PROBE, EXPECTED):
        relative = path.relative_to(ROOT).as_posix()
        if sha256(path) != pinned.get(relative):
            raise SystemExit(f"{relative} differs from its pinned source/capture bytes")
    with tempfile.TemporaryDirectory(prefix="performous-background-cpp-") as temp:
        binary = Path(temp) / "probe_background_cpp"
        subprocess.run(
            ["g++", "-std=c++11", "-Wall", "-Wextra", "-Werror", str(PROBE), "-o", str(binary)],
            check=True,
        )
        actual = subprocess.run([str(binary)], check=True, text=True, capture_output=True).stdout
    expected = EXPECTED.read_text()
    if actual != expected:
        print("--- expected ---")
        print(expected, end="")
        print("--- actual ---")
        print(actual, end="")
        raise SystemExit("isolated C++ observations differ from the recorded capture")
    print(actual, end="")
    print("PASS: 12 recorded observations match the executable C++ probe")


if __name__ == "__main__":
    main()

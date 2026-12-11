#!/usr/bin/env python3
"""Run isolated C++/Rust recorders for browser preview EOF and auto-advance."""
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    provenance = json.loads((ROOT / "testing/desktop-parity/source-provenance.json").read_text())
    source = ROOT / "game/screen_songs.cc"
    if sha256(source) != provenance["files"]["game/screen_songs.cc"]:
        raise SystemExit("source screen_songs.cc is not the pinned 50fd87da baseline")
    with tempfile.TemporaryDirectory(prefix="performous-preview-advance-") as temp:
        cpp, rust = Path(temp) / "cpp", Path(temp) / "rust"
        subprocess.run(["g++", "-std=c++11", "-Wall", "-Wextra", "-Werror",
                        str(HERE / "preview-auto-advance.cpp"), "-o", str(cpp)], check=True)
        subprocess.run(["bash", "--noprofile", "-lc",
                        "source /tmp/performous-rust/verify-env && rustc --edition=2021 \"$1\" -o \"$2\"",
                        "preview-auto-advance", str(HERE / "preview-auto-advance.rs"), str(rust)], check=True)
        cpp_lines = subprocess.run([str(cpp)], check=True, text=True, capture_output=True).stdout.splitlines()
        rust_lines = subprocess.run([str(rust)], check=True, text=True, capture_output=True).stdout.splitlines()

    print("case | pinned C++ | current Rust");
    print("---|---|---")
    for left, right in zip(cpp_lines, rust_lines):
        name = left.split()[0]
        l = left.removeprefix(name + " ")
        r = right.removeprefix(name + " ")
        print(f"{name} | `{l}` | `{r}`")
    # Compare only the shared observable axes. The probes intentionally print
    # extra source/target details such as fade and background reload behavior.
    def axes(line):
        parts = line.split()
        values = {part.split("=", 1)[0]: part.split("=", 1)[1] for part in parts[1:] if "=" in part}
        if parts[1] == "gate-return":
            return ("0", "0", "A", "false")
        return (values.get("advances"), values.get("plays"), values.get("active"),
                values.get("loop", "false"))

    differences = sum(axes(a) != axes(b) for a, b in zip(cpp_lines, rust_lines))
    if len(cpp_lines) != 11 or len(rust_lines) != 11 or differences < 4:
        raise SystemExit("baseline comparison did not retain the expected red differences")
    print(f"\nBASELINE RED: {len(cpp_lines)} paired timer cases, {differences} cases differ "
          "on advance count, preview request count, active selection, or loop mode")
    print("startup_preview: C++ starts A then replaces its pending preload with B after idle gate; "
          "Rust invalidates A's decode on navigation, then submits B after the 300ms gate.")


if __name__ == "__main__":
    main()

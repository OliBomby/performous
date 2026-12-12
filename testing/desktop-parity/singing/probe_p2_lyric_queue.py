#!/usr/bin/env python3
"""Run the production Rust lyric queue on the duet-skip chart's two tracks.

This isolates sentence queueing/opacity from the desktop audio and renderer.
It includes the exact production lyric_lifecycle module, but supplies the two
fixture-equivalent note lists directly so a result cannot be mistaken for an
end-to-end parser or microphone-assignment check.
"""

from __future__ import annotations

import os
import json
import shlex
import subprocess
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
LIFECYCLE = ROOT / "rust/src/lyric_lifecycle.rs"


def main() -> None:
    rustc = shlex.split(os.environ.get("RUSTC", "rustc"))
    source = f'''\
#[path = {json.dumps(str(LIFECYCLE))}]
mod lyric_lifecycle;
use lyric_lifecycle::{{LyricLifecycle, LyricNote}};

struct Note {{ begin: f64, end: f64, sleep: bool, text: &'static str }}
impl LyricNote for Note {{
    fn lyric_begin(&self) -> f64 {{ self.begin }}
    fn lyric_end(&self) -> f64 {{ self.end }}
    fn lyric_is_sleep(&self) -> bool {{ self.sleep }}
}}

fn main() {{
    // Values derived from fixtures/duet-skip-status/song.txt at BPM 120.
    let lead = [
        Note {{ begin: 0.5, end: 1.5, sleep: false, text: "Lead" }},
        Note {{ begin: 1.5, end: 1.5, sleep: true, text: "" }},
        Note {{ begin: 9.0, end: 10.0, sleep: false, text: "again" }},
        Note {{ begin: 10.0, end: 10.0, sleep: true, text: "" }},
    ];
    let harmony = [
        Note {{ begin: 7.0, end: 8.0, sleep: false, text: "Harmony" }},
        Note {{ begin: 8.0, end: 8.0, sleep: true, text: "" }},
    ];
    for (name, notes) in [("P1", &lead[..]), ("P2", &harmony[..])] {{
        let mut lifecycle = LyricLifecycle::default();
        for frame in 0..=420 {{
            let time = frame as f64 / 60.0;
            lifecycle.advance(notes, time, time, false);
        }}
        let rows: Vec<_> = lifecycle.rows().iter().map(|row| {{
            format!("{{}}..{{}} {{}} alpha={{:.3}}", row.note_start, row.note_end,
                notes[row.note_start].text, row.opacity)
        }}).collect();
        println!("{{name}} rows: {{}}", rows.join(" | "));
    }}
}}
'''
    with tempfile.TemporaryDirectory(prefix="performous-p2-lyric-queue-") as temp:
        temp_path = Path(temp)
        rust_file = temp_path / "probe.rs"
        binary = temp_path / "probe"
        rust_file.write_text(source)
        subprocess.run(rustc + ["--edition=2024", "-Awarnings", str(rust_file), "-o", str(binary)], check=True)
        result = subprocess.run([str(binary)], check=True, text=True, capture_output=True)
        output = result.stdout.strip()
        expected = "P1 rows: 2..3 again alpha=1.000\nP2 rows: 0..1 Harmony alpha=1.000"
        print(output)
        if output != expected:
            raise SystemExit(f"unexpected lifecycle observations; expected:\n{expected}")


if __name__ == "__main__":
    main()

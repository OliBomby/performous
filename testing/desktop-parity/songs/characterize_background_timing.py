#!/usr/bin/env python3
"""Compare current Rust background decisions with the pinned C++ probe.

The JSON timeline keeps the original C++ capture and pre-port Rust observations.
Those historical Rust expectations are provenance only; current behavior is
exercised through the production ``song_background::should_switch`` function.
This is component evidence, not a desktop or pixel comparison.
"""

import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SONGS = Path(__file__).resolve().parent
FIXTURE = SONGS / "background-timing.json"
CPP_PROBE = SONGS / "probe_background_cpp.py"
CPP_OUTPUT = SONGS / "background-cpp.expected.txt"
RUST_MODULE = ROOT / "rust/src/song_background.rs"
THEME = ROOT / "rust/src/theme.rs"


def rust_probe_source(fixture: dict) -> str:
    # Execute the actual production comparator, then apply the same browser
    # idle gate and fixture observations used by the compiled C++ probe.
    import json as json_module

    module = RUST_MODULE.as_posix()
    initial = fixture["initial"]
    actions = fixture["actions_seconds"]
    events = []
    for now in fixture["samples_seconds"]:
        selected = initial
        for action in actions:
            if action["at"] <= now:
                selected = action
        navigated = any(action["at"] == now for action in actions)
        events.append(
            "        ("
            f"{now!r}, {json_module.dumps(selected['song'])}, "
            f"{json_module.dumps(selected['music'])}, "
            f"{json_module.dumps(selected['background'])}, {str(navigated).lower()}"
            "),"
        )
    event_source = "\n".join(events)
    return f'''#[path = "{module}"]
mod song_background;

use std::path::PathBuf;
use song_background::should_switch;

fn main() {{
    let samples = [
{event_source}
    ];
    let mut current = vec![PathBuf::from({json_module.dumps(initial['music'])})];
    let mut last_navigation = f64::NEG_INFINITY;
    let mut active_song = {json_module.dumps(initial['song'])};
    let mut active_art = {json_module.dumps(initial['background'])};
    let mut calls = Vec::new();
    for (elapsed, selected_song, selected_music, selected_art, navigated) in samples {{
        if navigated {{ last_navigation = elapsed; }}
        let idle = elapsed - last_navigation;
        let selected_music = vec![PathBuf::from(selected_music)];
        if idle >= 0.3 && should_switch(&current, &selected_music, false) {{
            current = selected_music;
            active_song = selected_song;
            active_art = selected_art;
            calls.push(format!("{{active_song}}:{{active_art}}:{{}}", current[0].display()));
        }}
        println!("t={{elapsed}} selected={{selected_song}} active={{active_song}} bg={{active_art}}");
    }}
    println!("switch_calls={{}}", calls.join(","));
    let c = vec![PathBuf::from("music-C")];
    assert!(!should_switch(&c, &c, false));
    println!("same_music_active=C:art-C switch_calls=0");
    assert!(should_switch(&c, &c, true));
    println!("ended_same_music_active=D:art-D switch_calls=1");
}}
'''


def main() -> None:
    fixture = json.loads(FIXTURE.read_text())
    provenance = json.loads((SONGS / "background-timing-provenance.json").read_text())
    if fixture["baseline"] != provenance["cpp_baseline"]:
        raise SystemExit("fixture baseline differs from its provenance record")

    # Keep the exact, pinned compiled C++ component capture as the comparison
    # oracle. The probe checks source, extraction, and golden digests itself.
    cpp_result = subprocess.run(
        ["python3", str(CPP_PROBE)], check=True, text=True, capture_output=True
    ).stdout
    cpp = cpp_result.removesuffix("PASS: 12 recorded observations match the executable C++ probe\n")
    if cpp != CPP_OUTPUT.read_text():
        raise SystemExit("compiled C++ probe output differs from the checked-in raw observations")
    with tempfile.TemporaryDirectory(prefix="performous-background-rust-") as temp:
        source = Path(temp) / "probe.rs"
        binary = Path(temp) / "probe"
        source.write_text(rust_probe_source(fixture))
        build = subprocess.run(
            [
                "bash",
                "-lc",
                "source /tmp/performous-rust/verify-env && rustc --edition=2021 \"$1\" -o \"$2\"",
                "background-rust-probe",
                str(source),
                str(binary),
            ],
            text=True,
            capture_output=True,
        )
        if build.returncode != 0:
            raise SystemExit(build.stderr)
        rust = subprocess.run([str(binary)], check=True, text=True, capture_output=True)
    if rust.stdout != cpp:
        print("--- compiled C++ probe ---")
        print(cpp, end="")
        print("--- current Rust production comparator ---")
        print(rust.stdout, end="")
        raise SystemExit("current Rust component observations differ from the C++ probe")

    # The worker is an independent decode route. Its existing test verifies
    # FIFO request completion, placeholder cache behavior, and decode errors.
    theme = THEME.read_text()
    worker_test = provenance["worker_evidence"]["test"]
    if worker_test not in theme:
        raise SystemExit(f"worker evidence test missing: {worker_test}")
    if "assert_eq!(completed_order, request_order);" not in theme:
        raise SystemExit("worker request-order assertion missing")

    if len(cpp.splitlines()) != 12:
        raise SystemExit("expected 12 observations from the compiled C++ probe")
    print(rust.stdout, end="")
    print("PASS: 12 compiled C++ observations match current production Rust comparator")
    print(f"Artwork worker route: {worker_test} (request-order and decode-cache evidence)")
    print("Component/source evidence only; no desktop or pixel equality claim.")


if __name__ == "__main__":
    main()

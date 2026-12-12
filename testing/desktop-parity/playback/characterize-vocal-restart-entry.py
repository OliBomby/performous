#!/usr/bin/env python3
"""Characterize C++ vocal restart entry against Rust source routing."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[3]
CPP = (ROOT / "game/screen_sing.cc").read_text()
RUST = (ROOT / "rust/src/app.rs").read_text()

enter = CPP.split("void ScreenSing::enter() {", 1)[1].split("void ScreenSing::prepareVoicesMenu", 1)[0]
chooser = CPP.split("void ScreenSing::prepareVoicesMenu", 1)[1].split("void ScreenSing::setupVocals", 1)[0]
restart = re.search(r"\(Mode::Vocals, 1, _\)\s*=>\s*\{(?P<body>.*?)\n\s*\}", RUST, re.S)
assert restart, "Rust vocal pause Restart branch missing"

checks = {
    "C++ restart re-enters Sing and rebuilds vocal selections":
        '.screen("Sing")' in CPP and "m_duet = ConfigItem" in enter and "vocalTrack = ConfigItem" in enter,
    "C++ displays chooser for multiple vocal tracks and auto-starts mono":
        "if (tracks.size() <= 1) setupVocals()" in chooser,
    "Rust restart routes through regular vocal setup entry":
        "restart_vocal" in restart.group("body"),
}
restart_helper = RUST.split("fn restart_vocal", 1)[1].split("fn ", 1)[0] if "fn restart_vocal" in RUST else ""
checks["Rust restart mirrors multi-vocal chooser versus mono direct entry"] = (
    "vocal_count > 1" in restart_helper and "Screen::Join" in restart_helper
    and "self.perform(song, theme, false)" in restart_helper
)
for label, ok in checks.items():
    print(f"{'PASS' if ok else 'FAIL'}: {label}")
if not all(checks.values()):
    raise SystemExit(1)

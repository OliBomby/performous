#!/usr/bin/env python3
"""Check source-level startup and singing loading-stage characterization."""

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
FIXTURE = Path(__file__).with_name("singing-loading-flow.json")


def function_body(source: str, signature: str) -> str:
    start = source.index(signature)
    opening = source.index("{", start)
    depth = 0
    for index in range(opening, len(source)):
        if source[index] == "{":
            depth += 1
        elif source[index] == "}":
            depth -= 1
            if depth == 0:
                return source[opening + 1:index]
    raise AssertionError(f"unterminated function: {signature}")


def ordered(body: str, stages: list[list[object]]) -> None:
    position = 0
    for message, progress in stages:
        token = f'loading(_("{message}"), {progress:.1f}f)'
        found = body.find(token, position)
        assert found >= 0, f"missing or out-of-order stage: {token}"
        position = found + len(token)


def main() -> None:
    fixture = json.loads(FIXTURE.read_text(encoding="utf-8"))
    main_cc = (ROOT / "game/main.cc").read_text(encoding="utf-8")
    sing_cc = (ROOT / "game/screen_sing.cc").read_text(encoding="utf-8")
    app_rs = (ROOT / "rust/src/app.rs").read_text(encoding="utf-8")

    ordered(function_body(main_cc, "void mainLoop("), fixture["cpp"]["startup"])
    ordered(function_body(sing_cc, "void ScreenSing::enter()"), fixture["cpp"]["singing"])
    gate = fixture["cpp"]["startup_done_dialog_gate"]
    assert gate in main_cc
    choose_song = function_body(app_rs, "fn choose_song(")
    assert "song.load_notes()" in choose_song
    assert "loading(" not in choose_song
    assert '"Initializing webcam..."' not in app_rs
    assert '"Loading video..."' not in app_rs
    assert '"Loading menu..."' not in app_rs
    print("startup stages: 4; singing stages: 5; Rust staged overlay calls: 0")
    print("Evidence: source characterization only; no runtime pixels compared.")


if __name__ == "__main__":
    main()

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
    native_startup = function_body(app_rs, "pub fn run(")
    startup_stages = fixture["rust"]["startup_stages"]
    previous = -1
    for (message, progress) in startup_stages:
        marker = f'status: "{message}".into()'
        found = native_startup.find(marker, previous + 1)
        assert found >= 0, f"missing or out-of-order Rust startup stage: {message}"
        assert f"progress: {progress:.1f}" in native_startup[found:found + 180]
        previous = found
    assert native_startup.index("load_audio_samples(&theme, engine)") > native_startup.index(
        'status: "Loading audio samples...".into()'
    )
    assert native_startup.index("app.open(Screen::Intro, &theme)") > native_startup.index(
        'status: "Entering main menu...".into()'
    )
    assert native_startup.index("app.update(&mut theme)") > native_startup.index(
        'status: "Entering main menu...".into()'
    )
    update = function_body(app_rs, "fn update(&mut self, theme: &mut Theme)")
    assert "self.scan.as_ref().and_then(|scan| scan.try_recv().ok())" in update
    assert "if !self.displayed_done_loading" in update
    assert '"Done Loading!\\n Loaded {loaded_songs} songs."' in update
    assert "self.done_loading_dialog = Some" in update
    choose_song = function_body(app_rs, "fn choose_song(")
    advance = function_body(app_rs, "fn advance_song_loading(")
    assert "song.load_notes()" not in choose_song
    assert "pending_song_load" in choose_song
    assert f'status: "{fixture["rust"]["singing_stages"][0][0]}".into()' in choose_song
    assert f'progress: {fixture["rust"]["singing_stages"][0][1]:.1f}' in choose_song
    assert "pending.song.load_notes()" in advance
    for message, progress in fixture["rust"]["singing_stages"][1:]:
        assert f'status: "{message}".into()' in advance
        assert f"progress: {progress:.1f}" in advance
    assert "app.advance_song_loading(&theme)" in app_rs
    assert '"Initializing webcam..."' in app_rs
    assert '"Loading video..."' in app_rs
    print("C++ stages: startup 4, singing 5")
    assert "self.pending_song_load.is_some()" in app_rs
    assert "pending.song.video.clone()" in app_rs
    print("Rust native singing stages: 5 (camera/video setup, note parse, menu setup, complete)")
    print("Evidence: pinned source characterization and Rust stage assertions; no full desktop runtime pixels compared.")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Source assertions plus a deterministic timeline model for browser media timing.

This does not execute either desktop renderer. It guards source-level behavior and
prints the known rendered-background/preview-selection gap for the fixture.
"""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
FIXTURE = Path(__file__).with_name("background-timing.json")


def require(source: str, text: str, context: str) -> None:
    assert text in source, f"{context}: source evidence missing {text!r}"


def timeline(fixture: dict, implementation: str, key: str) -> list[str]:
    initial = fixture["initial"]
    actions = fixture["actions_seconds"]
    current = initial
    media = initial
    last_navigation = float("-inf")
    output = []
    for now in fixture["samples_seconds"]:
        for action in actions:
            if action["at"] <= now and action["at"] > last_navigation:
                current = action
                last_navigation = action["at"]
        settled = now - last_navigation >= 0.3
        if key == "preview_song":
            if settled and (implementation == "rust" or current["music"] != media["music"]):
                media = current
            output.append(media["song"])
        else:
            if implementation == "rust":
                media = current
            elif settled and current["music"] != media["music"]:
                media = current
            output.append(media["background"])
    return output


def main() -> None:
    fixture = json.loads(FIXTURE.read_text())
    cpp = (ROOT / "game/screen_songs.cc").read_text(encoding="utf-8-sig")
    cpp_header = (ROOT / "game/screen_songs.hh").read_text(encoding="utf-8-sig")
    cpp_texture = (ROOT / "game/texture.cc").read_text(encoding="utf-8-sig")
    queue = (ROOT / "game/texturejobqueue.hh").read_text(encoding="utf-8-sig")
    cpp_main = (ROOT / "game/main.cc").read_text(encoding="utf-8-sig")
    rust_view = (ROOT / "rust/src/view.rs").read_text()
    rust_app = (ROOT / "rust/src/app.rs").read_text()
    rust_theme = (ROOT / "rust/src/theme.rs").read_text()
    rust_video = (ROOT / "rust/src/background_video.rs").read_text()
    rust_window = (ROOT / "rust/src/desktop/window.rs").read_text()

    require(cpp, "if (m_idleTimer.get() < 0.3) return;", "C++ idle debounce")
    require(cpp, "if (m_playing != music) songChange = true;", "C++ media identity")
    require(cpp, "m_songbg.reset(); m_video.reset();", "C++ old media retention")
    require(cpp, "m_songbg = std::make_unique<Texture>(background)", "C++ static media creation")
    require(cpp_header, "AnimValue m_clock;", "C++ background clock")
    require((ROOT / "game/animvalue.hh").read_text(encoding="utf-8-sig"), "double rate = 1.0", "C++ default clock rate")
    require(cpp, "m_clock.setTarget(getInf());", "C++ clock target")
    require(cpp, "sin(m_clock.get()) * 0.15 + 1.15", "C++ large-art animation")
    require(cpp, "0.05 * m_clock.get()", "C++ small-art animation")
    require(cpp_texture, "target->load(bitmap);", "C++ placeholder texture")
    require(queue, "std::thread", "C++ texture worker")
    require(queue, "void apply()", "C++ render-thread texture apply")
    require(cpp_main, "updateTextures();", "C++ texture apply call")
    require(cpp, "if (!m_audio.isPlaying() || m_audio.getPosition() > m_audio.getLength())", "C++ forced playback change")

    require(rust_view, "theme.texture(path)", "Rust immediate static art request")
    require(rust_view, "app.video.picture(app.video_time())", "Rust rendered video request")
    require(rust_app, "self.last_navigation.elapsed().as_millis() >= 300", "Rust preview debounce")
    require(rust_app, "Screen::Songs => self.song().and_then(|song| song.video.clone())", "Rust immediate video target")
    require(rust_theme, "let bytes = fs::read(path).ok()?;", "Rust synchronous texture read")
    require(rust_theme, "let image = reader.decode().ok()?;", "Rust synchronous image decode")
    require(rust_video, "self.texture = None;", "Rust clear stale video frame")
    require(rust_video, "(timestamp - time).abs() < 0.4", "Rust video timestamp window")
    require(rust_window, "now.duration_since(self.started).as_secs_f64()", "Rust absolute clock origin")
    assert fixture["same_music_case"]["cpp_media_change"] is False
    assert fixture["same_music_case"]["rust_selected_art_change"] is True

    for implementation in ("cpp", "rust"):
        for key in ("background", "preview_song"):
            actual = timeline(fixture, implementation, key)
            expected = fixture["expected"][f"{implementation}_{key}"]
            assert actual == expected, f"{implementation} {key} timeline: {actual} != {expected}"

    print("C++ source assertions: debounce, music identity, async texture lifecycle, and clock")
    print("Rust source assertions: immediate selected art/video, preview debounce, sync texture lifecycle, and clock")
    print(f"Timeline samples: {len(fixture['samples_seconds'])}; source-model results match fixture")
    print("EXPECTED RED [rapid switch]: selected background differs at t=0.1s and t=0.2s")
    print("Preview starts after its separate 300ms settle: C++ and Rust at t=0.501s in this replay")
    print("Source characterization only; no runtime or pixel comparison was performed.")


if __name__ == "__main__":
    main()

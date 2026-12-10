# Performous desktop Rust port

The reference is Performous at `50fd87da`. The desktop contract covers opening existing songs and configurations, browsing and queuing songs, accepting the same inputs during a performance, and producing the same timing judgments, scores, and visuals. The desktop uses the artwork, fonts, and sounds under `data/`. Packaging excludes the browser interface.

## Build and run

Use stable Rust with Cargo. On Linux, install the ALSA and libudev development files before building. For example, on Ubuntu:

```sh
sudo apt-get install build-essential pkg-config libasound2-dev libudev-dev
```

The Linux desktop supports X11 and Wayland. Its window and keyboard backends load X11, Wayland, and xkbcommon runtime libraries dynamically, so install the libraries for the display server in use (`libX11`, `libxkbcommon`, and `libxkbcommon-x11` for X11; `libwayland-client` and `libxkbcommon` for Wayland). The ALSA runtime library is needed for audio. Native builds use the platform window system on macOS and Windows.

```sh
cargo run --manifest-path rust/Cargo.toml --release -- /path/to/songs
cargo test --manifest-path rust/Cargo.toml --locked
```

The game searches the original data directories. It can also use the `data` directory in this checkout, an adjacent packaged data directory, or the directory given by `PERFORMOUS_ROOT`. Install `ffmpeg` and `ffprobe` on PATH for background video and camera capture. Video tools run as separate processes. Codec and camera support follow the installed FFmpeg build.

To stage a desktop package, run `python rust/package/desktop.py <path-to-release-executable> out/performous --archive`. This creates a macOS app bundle with microphone and camera permission descriptions and carries the game data beside the executable on Linux and Windows.

## Native gameplay check

The Rust desktop workflow has a manual gameplay check for its macOS and Windows jobs. The check opens a packaged window, loads a generated UltraStar chart, runs the native audio callback, and verifies that playback pauses and resumes. It needs a graphical desktop session and working audio output. A headless runner or one without a playback endpoint reports a failure.

To run the same check in a desktop session, build with `--features desktop-smoke`, stage that executable with `rust/package/desktop.py`, and pass the package directory to `python rust/tests/desktop_smoke.py`. The script uses a temporary configuration and song directory. It reports first-frame and steady-state draw times for the menu, song browser, and performance.

## Source correspondence

| Original area | Rust files |
| --- | --- |
| Song loaders, notes, metadata and catalog | `src/songs/mod.rs` |
| Dance, guitar, bass and drum timing and scoring | `src/gameplay/dance.rs`, `src/gameplay/guitar.rs` |
| Desktop screens, control flow, configuration and theme rendering | `src/app.rs`, `src/performance.rs`, `src/settings.rs`, `src/theme.rs`, `src/view.rs` |
| Audio clock, decoding, mixing and microphone capture | `src/audio.rs`, `src/audio/`, `src/transport.rs` |
| Audio device routing | `src/audio_devices.rs`, `src/audio/device.rs`, `src/transport.rs` |
| Background video and camera | `src/video.rs`, `src/background_video.rs`, `src/webcam.rs` |
| Players and high scores | `src/database.rs` |

The first-party Rust library and desktop binary forbid unsafe Rust. Macroquad was removed from the dependency graph after the RUSTSEC review; the desktop now uses Winit's native window and event APIs and Softbuffer to present the safe Rust software framebuffer. Winit, Softbuffer, audio, and hardware backends still rely on platform APIs and code in external dependencies.

## Parity checks

The reference replay files under `testing/replays/` contain the original game's expected state. The Rust replay tests check six dance games across 8,600 recorded states and eight instrument games across 2,227 recorded states. Timing tolerances in the instrument fixture driver follow the reference harness. The song format tests cover real chart data and timed notes, and the audio tests decode the bundled Opus menu track.

Vocal input can use the default or selected microphone, route individual channels from multichannel devices, and combine multiple selected input routes into separate pitch tracks. The Audio Devices screen assigns singer colors and stereo playback to the system devices exposed by CPAL and saves them in the existing configuration format. The port uses CPAL’s default host on each OS. Legacy PortAudio backend IDs and stereo 3D rendering remain gaps. The game supports an ensemble of a primary player and up to three additional players joining on compatible mapped controllers. Bundled and user XML profiles map controller buttons, axes, and hats; MIDI note events are mapped by device and MIDI channel. Device availability and event behavior still depend on the platform backend, and the full physical-device and profile behavior has not been verified across macOS and Windows.

The software stereo renderer supports red-cyan and green-magenta anaglyph, over-under, and known HDMI frame-packed over-under geometries. Flat scenes draw once; depth-aware scenes render two eyes. Xvfb gameplay/pause/audio-clock checks passed in mono, both anaglyph modes, and fullscreen over-under. Frame-packed layout is validated against the original eye sizes and gap rows, but no HDMI display or hardware signal was tested.

A same-resolution 1366×768 Linux X11/Xvfb smoke measured steady-state frame times before and after the bounded static-texture cache. The mono baseline median/p95 was 65.72/69.41 ms in the menu, 90.05/99.11 ms in the song browser, and 50.55/58.90 ms in performance. After caching full-screen theme textures, those figures were 18.35/20.19, 7.43/10.28, and 19.57/22.95 ms. Caching the stable fallback performance background reduced performance to 11.75/15.42 ms; menu and song-browser medians/p95 were 18.18/22.56 and 7.53/9.80 ms. These are one synthetic scene on Xvfb, not hardware-wide performance claims.

The desktop CI matrix builds and tests Linux, macOS, and Windows. Local verification covered macOS ARM and Intel cross-targets, Windows MSVC and GNU, and Linux X11/Xvfb runtime behavior including gameplay, pause, PrintScreen, and Alt+F4. Native macOS and Windows playback and physical-device behavior still need runtime verification. The software renderer reuses the original art, fonts, and sounds but still differs in layout, animation, and effects. Song parsers and replay tests cover the supported UltraStar, StepMania, Frets on Fire, and SingStar paths, but do not establish parity for every extension or malformed-file edge case. There is no exact visual or hardware parity sign-off.

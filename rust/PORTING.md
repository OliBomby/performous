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

The Intro color-matrix path now uses a bounded palette cache. Its renderer differential test confirms pixel equality with the uncached path, and the isolated 1366×768 matrix-draw microbenchmark measured 9.59 ms/frame with caching versus 27.95 ms/frame without it. In the latest full-scene Rust run, warmed median rates were 127.0 FPS in Intro, 64.2 FPS in the song browser, and 75.4 FPS in performance. The browser samples were taken between screen-entry markers; performance samples excluded the input transition and used the same chart stage. They are separate Xvfb/llvmpipe captures, matched at 1366×768 with the same chart and settings, not simultaneous captures. The corresponding previously captured C++ 1.3.1 overlay samples were 52/30/67 FPS for Intro/browser/performance; its full-scene runner does not emit the same timing stream. The chart’s final note occurs after the Rust harness stops at 25 seconds, so no Results screen was measured. These are synthetic desktop measurements, not hardware-wide performance claims.

Visual comparison also used live C++ and Rust X11 windows at 1366×768 with theme 1 and the same chart. The song-browser cover baseline now follows the C++ screen-bottom placement; the measured cover top was about 515 px in C++ and 518 px in Rust, and its reflection remained visible. Intro and configuration captures use the same artwork and layout, but were not pixel-synchronized: the rotating intro color matrix was sampled at different phases. The Rust Paths screen retains its selected-row highlight for keyboard navigation; the reference capture did not show one. The Results entrance follows the source `ScoreWindow` animation (0.8 world units at 2 units/sec, settling in about 0.4 seconds) with the source projection’s inverted Y axis accounted for. A live scored Results capture was not obtained: the isolated A440 probe could not start because this environment denied Xvfb and PulseAudio socket creation. This establishes source-level animation parity, not a visual Results sign-off.

The vocal graph’s chart-wide fixed mode and dynamic mode were compared in matched performance captures. In the dynamic pair, both timer labels read 00:02 and the gold/blue note centers align at about y=284–285 and y=370. The timer labels are rounded, so horizontal note positions are not an exact-frame comparison. The Rust notelines extend about 20 px higher at the top and 6 px higher at the bottom. Unit tests cover the source scaler’s mode 2–5 range thresholds, its dynamic eight-second horizon, and its four-semitone-per-second transition; those modes have code-level coverage, not separate screenshot comparisons.

The desktop CI matrix builds and tests Linux, macOS, and Windows. Local verification covered macOS ARM and Intel cross-targets, Windows MSVC and GNU, and Linux X11/Xvfb runtime behavior including gameplay, pause, PrintScreen, and Alt+F4. Native macOS and Windows playback and physical-device behavior still need runtime verification. The software renderer reuses the original art, fonts, and sounds; remaining visual differences include unsynchronized animation phases and effects that have not been compared across every screen and resolution. Song parsers and replay tests cover the supported UltraStar, StepMania, Frets on Fire, and SingStar paths, but do not establish parity for every extension or malformed-file edge case. There is no exact visual or hardware parity sign-off.

## Loading overlay parity

The C++ `Game::loading` and `Game::drawLoading` methods are characterized by `testing/desktop-parity/menus/probe_loading_component.py`; `loading::tests::component_geometry_matches_pinned_cpp_observations` asserts the Rust `loading::segments` model against its four pinned progress observations. The source's inclusive segment loop is retained, including 21 quads at 100% and the 13% display for 12.5% progress. Song activation now exposes the five source labels across native window frames while the app initializes the selected song's camera/video path when enabled, parses notes, prepares track choices, and then enters the existing Perform or Join chooser path. The source invokes the 10% webcam and 20% video callbacks even when those features are disabled; the Rust overlay does the same, while `app.update` requests camera/video work only under their existing feature and song conditions.

Startup loading now emits the four source stages through native window frames. Existing application setup and the background song scan precede the stages, matching the C++ setup before its first `Game::loading` call. Audio samples load on the frame after the 50% stage; the Rust screen enum has no separate screen-registration work, so the 70% stage is emitted before the next transition; Intro opens after the 80% stage, and the first update completes before the 100% stage. When the initial song scan completes, Rust now shows the one-time “Done Loading!” dialog with its song count; it closes on navigation or after ten seconds, matching the source gate and timeout. Verification: cargo check passed; the compiled C++ `Game::loading`/`drawLoading` probe matched all four pinned observations; startup source assertions passed. No full C++/Rust runtime pixel comparison was performed, so this is not a visual sign-off.

## Lyric row lifecycle parity

`game/layout_singer.hh::LyricRow` and `game/layout_singer.cc::LayoutSinger::draw` map to `src/lyric_lifecycle.rs`, `Performance::begin_frame`, and the two lyric lanes in `src/view.rs`. The Rust lifecycle keeps each singer's note cursor and queued sentence rows, samples fade and spacing from the monotonic wall clock, expires a row only when chart time is strictly greater than its last note end, and moves the next row up at the source's 2 units/second rate. Text opacity multiplies both fill and stroke alpha without changing stroke width. Pausing hides lyrics and skips lifecycle sampling; as in `AnimValue`, a resumed sample clamps each wall-time delta to one second. A new performance starts with an empty queue, matching the source layout constructor; Rust's currently exposed in-performance lyric skip is forward-only, so it preserves the queue just as the C++ forward skip does. Verification: `probe_lyric_lifecycle.py` executes the pinned C++ methods and the production Rust lifecycle module; 13 C++/Rust alpha, strict-expiry, and spacing observations match, and five focused Rust lifecycle tests pass. The older opaque Rust observations remain recorded as historical evidence. This is component evidence, not a GPU or desktop pixel comparison.

## Background video fade parity

`game/video.cc::Video::Video` and `Video::render` map to `VideoAlpha`, `BackgroundVideo::update`, and the video draws in `view.rs`. Alpha starts at `-0.5`, aims for `1.2` when the last frame is less than `0.4` seconds from render time and `-0.5` otherwise, moves at `1.5` units/second, and clamps each elapsed sample to one second. The browser always retains `songs_bg_default.svg` beneath the video and suppresses chosen song art whenever a video is selected; performance and Join draws keep their static background beneath the alpha tinted video. Selected-song loading starts a new alpha/texture generation even when the path equals the browser preview, and late results from older generations are discarded without widening the existing one-slot channels. The source probe executes the pinned C++ render and `AnimValue` implementation for eight timing samples; Rust preserves the previous 400ms picture-policy trace as historical characterization. Five focused Rust video tests and an offline release binary build pass. No FFmpeg decode timing or desktop pixel comparison was performed.

## Vocal chooser geometry and microphone markers

`ScreenSing::drawMenu` in the pinned `game/screen_sing.cc` maps to the vocal Join path in `view::join`, `vocal_chooser_menu`, and the shared `vocal_menu` renderer. The chooser retains the source's row step (`selected text height * 0.85`), `n * step + step` background height, centered row positions, and screen-bottom comment at `-0.08`. It carries the previous frame's measured menu width into the next draw, as `m_menu.dimensions.w()` does. `Menu` width is reset to the characterized `0.5` initial width on entry to Join; the synthetic probe then observes the source width update from `0.5` to `0.188` on the next frame under its `0.12` text width metric.

The chooser opens configured microphone inputs at the song menu stage, matching the C++ audio object having analyzers before `ScreenSing` renders. Rust retains each analyzer color ID alongside its active channel in analyzer order; device setup groups channels by device and then channel, so this mapping stays aligned with the opened pitch tracks. The current two-slot Rust vocal selector shows the duet toggle only with at least two active analyzer IDs, emits one selector and cue in normal/Together mode, and emits one selector with no toggle for a single active analyzer. `sing_pbox.svg` uses the aspect ratio and fixed `0.04` height from C++; microphone tints match `getMicrophoneColor`, including gray for `*` and unknown IDs. The legacy non-vocal Join path still calls `menu_box`.

Verification: `probe_duet_chooser_rendering.py` executes the pinned C++ draw and microphone-color implementation plus the production Rust setup-row, channel-ID ordering, and chooser drawing helpers. It compares two consecutive frames for duet blue/red, Normal mode (only the blue P1 marker beside Together), one mic without a toggle, an unknown color, and `mics=*`; all 10 frame/scenario observations match under the recorded synthetic text metrics. The historical generic `menu_box` fixture remains intact, and the pause-menu probe passes after using the shared draw helper. The probe does not compare screenshot pixels or the song backdrop. Rust still stores two vocal track selections, while C++ can create more player selectors for larger analyzer counts; counts above two are outside this duet-scoped check. The pause probe characterizes only its initial synthetic-width frame; later pause-menu width changes remain a separate follow-up because the source reuses the previous menu dimensions there too.

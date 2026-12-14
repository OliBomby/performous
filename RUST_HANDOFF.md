# Performous Rust port handoff

Continue in the existing checkout at `/workspaces/performous` on
`rust-rewrite-2`. The user authorized incremental commits here. All code
through `5c326778` is committed locally. Keep those commits. The original
C++ comparison point is `d7ed6e21`. Read [PORTING.md](PORTING.md) for the
feature inventory, original measurements and known differences. Update it
as work advances. The user removed the six-hour reminder. Leave it off.

## User's requested outcome

Port the **entire native C++ project** to Rust. The web frontend may stay
web. Keep every feature, shape, position, color, animation, sound, input
and behavior identical. Only minor antialiasing differences are acceptable.
Match or beat the original's performance during actions as well as steady
play. Prefer safe Rust throughout. Song loading, playback and shutdown
must be stable. Deliver playable Linux, Windows and macOS builds. Continue
through implementation and verification. Keep the work focused on the
game port and avoid cybersecurity work per the user's explicit direction.

## Where to resume

The desktop still requires CMake and a C++ host. Cargo builds a Rust
library, with CXX as temporary scaffolding. Substantial work remains.
Start by checking the branch and working tree, then continue implementing.
The most recent completed changes are as follows.

* `5480c9ac` keeps StepMania charts and stops in Rust through gameplay and
  recording. Native sorting preserves simultaneous step order.
* `6bbbdd20` owns interleaved mic capture and the scoring worker in Rust.
  No C++ player, song or device reference is retained by that worker.
* `5c326778` owns decoder threads, packet dispatch, retry, queue shutdown
  and seeking in Rust. The FFmpeg adapter validates planes and reconfigures
  on a sample rate or channel count change. There is a synthetic AAC
  regression recording under `testing/replays`. The CXX adapter's exclusive
  transfer to the worker is documented in `src/playback/reader.rs`.

A useful next slice is the remaining playback and song presentation logic
in `game/song_playback.cc`, `game/screen_sing.cc` and `game/screen_songs.cc`.
Move decisions into Rust, keeping native calls thin, and verify against
the original desktop at each step. Then work down the remaining native
sources. Important areas include game startup and main loop, screen
ownership, menu construction and drawing, the song store and loading thread,
live configuration, localization, logging, controller and device access,
font and image rendering, OpenGL, FFmpeg and PortAudio adapters. The native
server dispatcher also remains. Preserve the web frontend. Finish the Rust
desktop entry point, replace temporary bridges and build dependencies, and
verify packaging and native runs on all three platforms. Do not remove
the reference inputs or substitute approximations to reach a line count.

## Verification and local resources

At the last checkpoint 206 Rust tests passed on stable and 1.88. Clippy
passed with warnings denied. The 291 desktop tests passed on Linux, Linux
with ASan/UBSan on the C++ side, and Windows x64 under Wine. The five
decoder tests passed 100 consecutive sanitizer repetitions after waiting
for the whole pitch measurement window. A full desktop run of the
changing-format song completed. The 620-block normal playback capture
matched all 317,440 reference samples. Miri was unavailable. Wine is
partial coverage. Native Windows and macOS, long sessions, all visuals
and action latency remain open. No absolute stability or parity claims.

Use the reproducible commands in PORTING.md. These additional temporary
resources are available only if the workspace host persists. Inspect scripts
before use and adapt them to changed interfaces.

* Source `~/.cargo/env` and use `CARGO_TARGET_DIR=/tmp/rs` for direct
  Cargo checks. Use `/tmp/msrv` for Cargo +1.88.0. CMake has its own target
  directories. `/tmp/b` is the Linux release tree and `/tmp/newasan` the
  instrumented build. `/tmp/ref` and `/tmp/b0` hold the original C++ source
  and release build. `/tmp/win` is MinGW x64.
* `bash /tmp/checkfinal` runs the Rust and Linux suites.
  `bash /tmp/checkasan` runs the instrumented build and a variable-resolution
  video with seeking and restarting. `bash /tmp/withdisplay 105 bash /tmp/wpl`
  builds and runs the Windows desktop tests and a song through Wine.
* `bash /tmp/formatstest` exercises changing AAC channels and rates.
  `bash /tmp/ocheckmix` compares audio blocks. `bash /tmp/comparecharts`
  compares 26,245 lines of chart data. `bash /tmp/cplay ''` checks guitar,
  drums and dance frames, scores and events. `bash /tmp/checkscreens`
  checks 215 menu and browser frames. `bash /tmp/rechecklyrics` regenerates
  the vocal comparison and `bash /tmp/progscore` then checks 48 results
  frames. Check the actual equality counts in the output files. Different
  stages of audio preload or asynchronous texture upload can cause a
  mismatch. Compare the same readiness state using the original as oracle.
* Keep `git apply --check testing/replays/generate/autoplay.patch` passing
  when changing audio, screens and instrument code. Check formatting,
  test the final desktop and commit coherent increments on this branch.

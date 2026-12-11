# Persistent X11 song-browser comparison (2026-12-11)

This is a persistent-window comparison of the first captured frame showing a
changed song-title mask after each `Right` request. It reuses one live app
window for eight consecutive inputs per implementation and samples at roughly
60 Hz. This is external X11 observation; it is not an application render timer
or an audio preview start measurement.

## Fixture and provenance

Both runs used the eight-song generated browser fixture, the same theme,
1280x720 X11 screen, persistent display `:99`, the same XWD sampler and title
region, and 480 captured ROI samples per run (60 samples per input). Each run
sent eight `Right` events, enough to traverse the complete eight-song fixture.
The recorded run directories are `/tmp/performous-xget-resume/` (Rust) and
`/tmp/performous-cpp-native-out/browser-bench-latest/xget-run-2026-12-11/cpp/`
(C++). The corresponding `switch-events.json` and `switch-frames.tsv` files
retain the per-event timing and every sample. Rust used `DISPLAY=172.17.0.2:99`
and the C++ container used `DISPLAY=127.0.0.1:99`; both address the same
persistent TCP X server.

The Rust source revision was `daad463d6bcd5ad227846c0361ed6e3e0cef3a46`.
The run record identifies the executable SHA-256 as
`b2fd20b...` (the abbreviated value available with this capture); the binary
was not present at review time to independently re-hash. The C++ source
revision was `50fd87da1a76657cd72f07226cc802292c013a2b`, using the native
Release baseline. The C++ run's sampler executable SHA-256 is
`c8f60ba797ec905c6fc62edcc0f8571ed3ee8215164c2e02169dc6220026d7b8`.

The initial selection differed: Rust began on `Switch 00`; C++ began on
`Switch 04`. Each run then sent eight `Right` inputs, so the sequence of
artwork transitions was not identical. Both used the same generated fixture
and route through the complete song list, but this is not a matched
song-by-song artwork comparison.

## Results

Visibility is measured from the monotonic timestamp immediately before
launching `xdotool` to the first later frame with a changed title mask. The
eight values below are in input order. The summary p95 uses the same inclusive
interpolation as `rust/bench/song-browser/measure.py`:

| Implementation | Title visibility p50 (ms) | Title visibility p95 (ms) | Max (ms) | XGetImage acquisition p50 / p95 (ms) |
| --- | ---: | ---: | ---: | ---: |
| Rust | 18.60 | 40.81 | 44.65 | 1.575 / 2.237 |
| C++ | 54.82 | 91.60 | 96.88 | 3.014 / 9.603 |

The per-input visibility values were Rust `19.61, 44.65, 17.33, 5.82, 26.76,
33.66, 10.98, 17.59 ms`, and C++ `32.94, 70.96, 37.05, 81.79, 52.38, 57.25,
11.06, 96.88 ms`. The previously circulated `33.66 ms` Rust and `81.79 ms`
C++ p95 figures are the seventh order statistic (floor-rank convention), not
the inclusive-interpolated p95 shown in the table. With only eight inputs,
both summaries are sensitive to rank convention; the raw values are retained
above and in the JSON artifacts.

XGetImage acquisition is the `capture_us` column of the frame TSV: the time
spent capturing a frame. It is separate from input dispatch duration
(`input_return_ns - input_request_ns`) and from request-to-visible latency.
For reference, the input dispatch medians/p95s are Rust 4.33/6.90 ms and C++
11.72/27.40 ms, using inclusive interpolation over the eight inputs.

## Limits and retained evidence

The title clock starts before `xdotool` and ends when the sampler has captured
the changed title mask. It includes event delivery, app update/draw, X server
capture, and host scheduling, so it is a conservative external response
measurement. Long-tail latency cannot be attributed to rendering alone.
Persistent sampling avoids including app launch in each event, but does not
remove display-server or scheduler variance.

These observations do not establish native FPS or predict performance on a
physical GPU, another display server, or Windows. They do not measure audio
preview readiness, playback handoff, or audible start latency. Earlier XWD
captures and benchmark artifacts are retained; this note supplements rather
than replaces them.

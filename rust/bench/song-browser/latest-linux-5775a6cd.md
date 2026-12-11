# Linux song-browser measurement after the runtime changes

Captured 2026-12-11 on Xvfb at 1280x720x24 with the existing eight-song fixture,
`game/theme=1`, the existing `measure.py` title and motion regions, and the same
nominal 16.67 ms sample interval. The normalized fixture tree hash was
`1aed6ec0072090b24bb5ec38e3be7b0065a5b346ac8b4c3b3adc4a661367748d` on both
hosts. Both applications used a null PCM output through ALSA. The Rust executable
used `LIBGL_ALWAYS_SOFTWARE=1` and `MESA_GL_VERSION_OVERRIDE=3.3`; C++ used
`LIBGL_ALWAYS_SOFTWARE=1` and `GALLIUM_DRIVER=llvmpipe`.

The Rust executable SHA-256 was
`69ed9dabbe67a18733fea8bfb7ef4b7d7671607ba3f79ec34dc4a3abf0b1af5c`, ELF build
ID `9053f2dc99b965129e0252820a26485141aa85c8`. Its dependency file lists the
current Rust desktop sources and its 08:55:39 UTC mtime is after commit
`684b67ef` (08:54:15 UTC); HEAD at capture time was `8cb9c4ad`, whose changes
were parity probes only. The build does not embed a source revision, so this is
timestamp and dependency-file provenance, not cryptographic proof of the exact
Git revision. The C++ executable hash was
`c48b970e75bff16427ad6d9bff1d8007492fe215f08e5e02743b0e0ad52c267e`, matching
the pinned `50fd87da` binary recorded in the benchmark README.

Each switch pass sent eight `Right` requests with the benchmark's 360 ms
cooldown and reported title visibility from the first changed title mask. Values
are median / p95 / max in milliseconds. “XWD interval” measures completion to
completion between captures; “XWD command” is the independent command duration
distribution collected during the same switch pass.

| Application pass | Title response | XWD interval | XWD command |
| --- | ---: | ---: | ---: |
| Rust 1 (8 switches) | 101.53 / 266.90 / 316.06 | 22.95 / 59.18 / 1913.60 | 15.76 / 52.55 / 1909.50 |
| Rust 2 (8 switches) | 119.60 / 191.39 / 216.72 | 17.28 / 35.56 / 169.04 | 10.77 / 30.52 / 165.09 |
| Rust 3 (8 switches) | 190.36 / 554.33 / 555.19 | 16.65 / 39.03 / 307.33 | 10.40 / 33.22 / 302.33 |
| C++ 1 (8 switches) | 111.75 / 150.63 / 159.61 | 30.78 / 59.54 / 327.52 | 21.57 / 52.07 / 313.80 |
| C++ 2 (8 switches) | 101.26 / 140.08 / 142.95 | 30.32 / 58.60 / 879.15 | 20.67 / 45.28 / 872.59 |

Quiet samples used 120 captures in the `(800,180)-(1200,380)` ROI. Rust changed
39/120 captures; its XWD intervals were 12.28 / 26.70 / 157.80 ms and command
durations 10.64 / 25.38 / 156.46 ms (median / p95 / max). C++ changed 52/120;
its intervals were 22.08 / 54.02 / 332.47 ms and command durations 19.95 /
52.04 / 327.43 ms. These are region-change counts, not application FPS or a
video-specific animation result.

The input, fixture bytes, resolution, title mask and sampling program match the
earlier characterization. The display paths do not: Rust ran on the host and
connected to the container's Xvfb over TCP, while C++ and the capture tools ran
inside that container and used its local X socket. The title response includes
X event delivery, the draw and XWD capture, so the results are useful as
separate Linux observations but are not a clean app-only head-to-head timing.
Long XWD tails are visible in both series. No Windows, physical-display FPS,
audio-start, or video-FIFO performance claim follows from these captures. A
separate video dataset was not collected.

During setup, one C++ launch used a malformed config root, loaded zero songs,
and remained open. Its overlapping measurements were discarded; the process
was identified by `_NET_WM_PID` and stopped before the two C++ passes above.

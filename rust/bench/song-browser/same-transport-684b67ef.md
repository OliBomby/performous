# Song browser benchmark: same X11 transport

A serial comparison of the cached Rust release from `684b67ef` and the C++ release from `50fd87da` was captured on 2026-12-11. Both apps used the same Xvfb `:99` at 1280×720×24 and connected to it over TCP at `127.0.0.1:99`. Rust ran in an Ubuntu sidecar sharing the C++ container's network namespace; C++ ran in that container. The measurement script also ran in the C++ container and used the same TCP display connection. This corrects the earlier mixed host-TCP/C++-Unix comparison.

## Inputs and setup

- C++ revision `50fd87da1a76657cd72f07226cc802292c013a2b`, binary SHA-256 `c48b970e75bff16427ad6d9bff1d8007492fe215f08e5e02743b0e0ad52c267e`.
- Rust revision `684b67ef63c26e2761d7c5ca918457bc81d3063a`, binary SHA-256 `69ed9dabbe67a18733fea8bfb7ef4b7d7671607ba3f79ec34dc4a3abf0b1af5c`.
- The same eight-song fixture was used by both containers. Its 24 files have sorted relative-path/file-hash manifest SHA-256 `05894d2096fbbd0baab8f25e3766a58b57942d1c45f8ae498da1fad83cd510d2`.
- Both used theme 1, software rendering (`LIBGL_ALWAYS_SOFTWARE=1`, `GALLIUM_DRIVER=llvmpipe`, `MESA_GL_VERSION_OVERRIDE=3.3`) and the same PulseAudio TCP endpoint at `127.0.0.1:4716`.
- The Rust browser opened on `Switch 06`, C++ on `Switch 02`. Each received the same eight `Right` key events over the eight-song list.
- One switch pass and one quiet pass were collected per app using [`measure.py`](measure.py): eight switches, 36 samples per switch at a nominal 16.67 ms, 360 ms cooldown, and 120 quiet samples. Commands were `DISPLAY=127.0.0.1:99 python3 measure.py --window <window-id> --mode switch` and the same with `--mode quiet`.

## Results

| Measurement | Rust | C++ |
| --- | ---: | ---: |
| Title response, median / p95 / max (ms), 8 switches | 47.89 / 186.98 / 253.03 | 96.74 / 117.58 / 119.51 |
| Switch XWD completion interval, median / p95 (ms), 280 intervals | 16.51 / 19.86 | 22.68 / 35.57 |
| Quiet XWD completion interval, median / p95 / max (ms), 119 intervals | 17.68 / 47.39 / 561.57 | 18.17 / 27.47 / 34.90 |
| Moving-background captures with changed pixels | 76/120 | 51/120 |

Rust's title-response median was about 50% lower in this pass. Its p95 was higher because one title response measured 253 ms while the first XWD command after that key took 231 ms, beginning 22 ms after the request. C++ also had late XWD stalls, including a 397 ms command, but those occurred after its title had already changed. The capture timing affects the measured tail.

This is one pass per executable, so it supports a better median in this run but does not verify equal-or-better tail performance. XWD cadence and changed-pixel counts are external screen observations, not application FPS. The measurements make no Windows performance claim. The Rust launch selected default output and blue/red microphone routes; C++ logged unavailable `USBMIC` and `Microphone` input routes, so this is not an audio-device or preview-decode comparison.

Detailed JSON, per-switch logs, and browser screenshots are retained at `/tmp/performous-cpp-native-out/browser-bench-latest/same-transport-684b67ef/`.

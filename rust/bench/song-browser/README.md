# Song-browser switching measurement

This benchmark measures the time from an X11 `Right` key request to the first
captured frame whose selected-song title glyphs change. It also samples a
moving background while idle. It is an external screen observation, not an
internal render timer or an audio-start timer.

## Fixture and run

Generate eight songs with four 1920-pixel JPEGs and alternating 8-second and
120-second stereo WAVs:

```sh
python3 rust/bench/song-browser/generate_fixture.py /tmp/song-browser/songs
```

Point each app's `paths/songs` setting at that directory. Use the same theme,
1280x720 window, audio sink, display, and software-rendering settings for both
executables. Open the song browser, focus its X11 window, and run:

```sh
DISPLAY=:78 python3 rust/bench/song-browser/measure.py --window 0x200002 --mode switch
DISPLAY=:78 python3 rust/bench/song-browser/measure.py --window 0x200002 --mode quiet
```

The switch run calibrates title-band pixel noise, sends eight `Right` events,
and samples 36 times per event at a nominal 16.67 ms interval. It waits 360 ms
between events. Each sample window is nominally 600 ms, so it includes the
300 ms preview debounce. The quiet run takes 120 samples at the same interval.
The script requires `xwd` and `xdotool` on `PATH`; `XWD` and `XDOTOOL` can set
their executable paths explicitly.

For the captured run, the fixture was `/tmp/performous-browser-bench/songs` on
the Rust host and `/out/browser-bench/songs` in the C++ container. Both were
generated from this script. The Rust config used
`<entry name="paths/songs" type="string_list"><stringvalue>/tmp/performous-browser-bench/songs</stringvalue></entry>`;
the C++ config used the same entry with `/out/browser-bench/songs`. Both used
`game/theme=1`, 1280x720, windowed mode, and a PulseAudio null sink. The Rust
run used `LIBGL_ALWAYS_SOFTWARE=1` and `MESA_GL_VERSION_OVERRIDE=3.3`; the C++
container used `LIBGL_ALWAYS_SOFTWARE=1` and `GALLIUM_DRIVER=llvmpipe`.
The Rust browser initially selected `Switch 00`; the C++ browser initially
selected `Switch 04`. Each run then sent the same eight `Right` events over
the eight-song library, so the exact per-event artwork order differed.

## Captured result

The C++ executable was built from exact source commit
`50fd87da1a76657cd72f07226cc802292c013a2b` in
`performous-cpp-50fd87da-native`, CMake Release, SHA-256
`c48b970e75bff16427ad6d9bff1d8007492fe215f08e5e02743b0e0ad52c267e`.
The Rust release executable SHA-256 was
`a8d6e44e4f448df854c8f7d7a0ee7e36ca07ab89f1668d98e3605b34e5f7344c`; it was
built at source revision `68c5399e` while unrelated vocal-screen edits were
in progress. The song-browser implementation was unchanged by those edits.
Both runs used Xvfb at 1280x720x24 and the same generated songs and screen
sampling script.

| Run | Title response median / p95 / max (ms) | XWD completion interval median / p95 / max (ms) | XWD command max (ms) |
| --- | ---: | ---: | ---: |
| Rust, initial | 67.1 / 81.8 / 85.5 | 16.61 / 25.52 / 862.0 | 857.2 |
| Rust, warm 1 | 51.4 / 68.4 / 69.4 | 16.87 / 28.40 / 374.5 | 369.7 |
| Rust, warm 2 | 61.0 / 70.5 / 72.1 | 16.49 / 24.67 / 244.8 | 241.1 |
| C++, pass 1 | 105.8 / 238.8 / 293.2 | 19.71 / 39.08 / 232.9 | 249.0 |
| C++, pass 2 | 96.9 / 190.7 / 232.9 | 22.52 / 41.39 / 238.9 | 230.3 |

In a separate quiet sample, the moving-background region changed in 62 of 120
Rust captures and 53 of 120 C++ captures. Completion intervals were 16.26 ms
median (25.06 ms p95) for Rust and 20.75 ms median (32.82 ms p95) for C++.
These are screenshot sampling observations; they do not establish application
FPS or predict performance on a real GPU, another display server, or Windows.

The title-response clock starts immediately before launching `xdotool` and
ends when `xwd` returns the first changed title mask. The actual X event is
delivered inside the `xdotool` call, so the reported value is a conservative
upper bound from request start. It includes event delivery, the app's update
and draw, X server capture, and host scheduling. Long XWD calls account for
some observed tails; this benchmark cannot assign those delays to app rendering
alone. Title detection uses the pale-blue glyph mask in `(28,405)-(300,470)`.
The quiet background ROI is `(800,180)-(1200,380)`. Pixel coordinates are for
the 1280x720 capture.

## Relevant source behavior

Both implementations defer preview changes until navigation has been idle for
about 300 ms. Rust updates the selected song immediately, asks `Theme::texture`
for its background in the draw path, and queues preview decoding through
`Transport`; playback waits for that decode worker to finish. C++ waits through
the same idle interval before rebuilding `m_songbg` and calling
`Audio::playMusic`; its `AudioBuffer` then decodes into a ring buffer on a
reader thread. The screen benchmark observes the title only, so it does not
measure either preview's audible start or decode completion.

The most useful production profiling seam is to timestamp the selection event,
first background texture request/decode/upload, preview request, decoder start
and completion, and first audio output. This would separate synchronous image
loading from the Rust full-file audio decode without changing song-browser
behavior. No production code was changed for this characterization.

## Audio preview characterization

`measure_preview_audio.py` analyzes raw signed 16-bit stereo PCM captured from
a PulseAudio sink monitor. Use distinct tones so a capture can identify the old
and new preview separately. For example, with a null sink named `preview`,
capture `parec --raw --format=s16le --rate=44100 --channels=2
--device=preview.monitor > preview.raw`, note the capture byte offset at the
key request, then run:

```sh
python3 rust/bench/song-browser/measure_preview_audio.py preview.raw \
  --event-byte 176400 --old-hz 230 --new-hz 220
```

The tool reports the first new-tone window, final old-tone window, any measured
silence between them, and 100 ms amplitude windows. Pulse monitor buffering and
the window size bound these observations to roughly 100–175 ms; they do not
measure acoustic output from a physical speaker.

The captured fixture was made by the existing generator: `Switch 00` is an
8-second 220 Hz WAV and `Switch 01` is a 120-second 230 Hz WAV. Both use
`PREVIEWSTART:0`. The runs used the exact C++ baseline executable documented
above and the previous Rust release from the same browser benchmark harness
(revision `68c5399e`, SHA-256
`a8d6e44e4f448df854c8f7d7a0ee7e36ca07ab89f1668d98e3605b34e5f7344c`). That
Rust executable has the same song-browser implementation, but it is not a
build of the current Rust worktree.

On the Rust 120-second-to-8-second switch, the old tone was full through about
300 ms after the Right request, the new tone was detectable at 400 ms and full
at 500 ms, and the old tone was gone by 500 ms. On the reverse switch, the old
tone began fading at 400 ms, neither tone crossed the 20-count threshold from
500 through 800 ms, and the new 120-second tone was detectable at 900 ms and
full at 1,000 ms. This is a roughly 400 ms measured silence window on the
short-to-long switch. Both measurements include the 300 ms navigation debounce.

For the exact C++ baseline, one full-fixture switch from `Switch 03` (120 s,
250 Hz) to `Switch 06` (8 s, 280 Hz) showed the new tone at about 800 ms and
full at 1,600 ms. The old tone faded from about 600 to 1,300 ms, so the two
previews overlapped rather than leaving a measured gap. The screens confirmed
the selected titles before and after that switch. This is a long-to-short
characterization, not a paired same-song comparison with the Rust capture.

The source explains why the reverse direction deserves follow-up. Rust
`DecodedAudio` stores interleaved 48 kHz stereo `f32` samples; the 120-second
output alone is 46.08 MB (43.9 MiB). Symphonia also builds a full 44.1 kHz
stereo `f32` source vector while resampling, another 42.34 MB (40.4 MiB) for
this fixture, so the two vectors together account for at least 88.42 MB
(84.3 MiB) of logical PCM payload during that decode. The C++ `AudioBuffer`
instead allocates a 4,320,256-sample `int16_t` ring (8.64 MB, about 45 seconds
at 48 kHz stereo) and fills it from its FFmpeg reader thread. These are
source-derived memory sizes, not a whole-process memory profile. No production
behavior was changed.

## Preview decode readiness and buffering source probe

`probe_preview_readiness.py` verifies that the C++ files in this checkout are
byte-for-byte the pinned `50fd87da` blobs, checks the Rust source path, then
compiles small `g++` and `rustc` probes. Run it with the supplied toolchain:

```sh
source /tmp/performous-rust/verify-env
python3 rust/bench/song-browser/probe_preview_readiness.py
```

The C++ probe executes the exact `AudioBuffer::prepare` watermark expression:
with the default 4,320,256 interleaved-sample ring, readiness requires strictly
more than 270,016 samples ahead of the read position (2.81268 s at 48 kHz
stereo), and no more than one ring ahead. The reader's `wantMore()` condition
normally stops filling at half the allocated ring (2,160,128 samples, about
22.5 s ahead), with frame-sized overshoot possible. `prepare(pos)` first makes
a zero-sample read, which can request a seek; a seek clears the ring, advances
the read cursor to the requested point, and the reader converts that cursor to
seconds using the interleaved 96 kHz sample rate. Negative requested time is
zero-filled. Normal reads report EOF at a known decoder EOF or at the declared
duration, and request a seek if the requested range is before the read cursor
or runs to the end of the ring. `Music::prepare`
waits when any track's buffer fails that readiness check, and the audio callback
promotes the queued music only once every track reports ready. This describes
the C++ buffering gate, not how long FFmpeg takes to reach it. It also exposes a
short-file edge: an initial stream with fewer than the watermark's samples
cannot pass the written-sample test, even after decoder EOF; the normal 8 s and
120 s fixtures exceed it.

The Rust probe records the current decode boundary instead: `Transport` sends
`Loaded` after `decode_file_with_normalization` has returned for each track,
and the Symphonia path accumulates a complete 44.1 kHz `f32` source vector and
then a complete interleaved 48 kHz `f32` output vector. For the deterministic
fixtures this is 768,000 output samples before publication for 8 s and
11,520,000 for 120 s. At logical vector lengths, source plus output payload is
5.8944 MB and 88.416 MB respectively; this excludes vector capacity slack and
decoder working memory. It is not a measured decode duration or resident-set
size. The probe's 1,024-sample counting quantum is only a deterministic
counter increment and is not an observed FFmpeg frame size.

The prior monitor fixtures remain the only actual audible-start timing evidence
here. The current Rust preview retains the previous audio and crossfades it
once the next complete decode is available; for the 120 s fixture the new tone
was observed about 0.8–0.9 s after the key request in those recorded runs. The
C++ monitor run is the opposite (120 s to 8 s), so there is still no matched
C++/Rust short-to-long audible-start measurement. This source probe adds no
new latency observation and does not claim Windows actual-device latency.

## Runtime measurement after preview handoff and crossfade

The two-song Rust runtime check in
[`preview-audio-runtime-28f97464.json`](preview-audio-runtime-28f97464.json)
used a release binary built from `28f97464` (SHA-256
`01cbe314ce67ee36a743ad7b84124a9f7698daa0fbcfe24cfbb71c584389eb09`). It
captured the existing 8-second `Switch 00` (220 Hz) to 120-second
`Switch 01` (230 Hz) handoff twice on a PulseAudio null sink monitor. In the two
runs, the new tone crossed threshold at 800 and 900 ms, while the old tone
remained audible until 1,500 and 1,600 ms: about 700 ms of measured overlap and
no silent gap in either run. The old tone was full immediately before each key
request. With the same 100 ms analysis window and 20-count threshold, the prior
Rust short-to-long result above had a 400 ms measured silence gap. The onset
timing remains uncertain by roughly 100–175 ms due to Pulse buffering and
window quantization. This is a Rust before/after comparison; it does not claim a
paired C++ short-to-long result.

## Texture-load thread characterization

At `a9691b7f`, the source-backed C++ `TextureJobQueue` performs file reads and
image decoding on its worker. `Texture::loader` first installs a 1x1 black
texture, then queues the request; `updateTextures()` applies completed bitmaps
on its calling thread, where OpenGL upload occurs. Rust `Theme::texture()` on a
cache miss instead calls `read_texture()` inline: `fs::read`, image decode,
optional resize, RGBA conversion, and `Texture2D::from_rgba8` all precede return
from the caller. The song browser requests artwork from its draw path. Thus a
cold Rust artwork miss can hold up that frame, while C++ can continue drawing
its placeholder while the worker decodes.

This environment did not have `rustc` or `cargo` on `PATH`, and no reusable
Rust `image` crate library artifacts were present in the workspace target
(the cached tree contained the existing executable but not `target/debug/deps`).
So a comparable Rust `Theme::read_texture` timer could not be collected without
a Cargo build, which was deliberately avoided to protect shared disk capacity.
The existing fixture has four unique 1920-pixel JPEGs, each 280,545–703,019
bytes; the eight-song fixture (two copies of each image) totals 3,677,864 bytes on disk.
Those sizes describe input only and do not estimate decode latency.

`texture_order.py` is a deterministic mocked-read recorder, not a latency
benchmark. Run it with `python3 rust/bench/song-browser/texture_order.py`; it
reports `decode-start -> decode-finish -> ui-tick` for synchronous loading and
`decode-start -> ui-tick -> decode-finish -> main-thread-apply` for worker
loading. This records the ordering consequence of the two implementations,
not real frame durations. Windows cold-load timing remains unmeasured; obtaining
that requires a Rust-enabled Windows runner or equivalent instrumented build.

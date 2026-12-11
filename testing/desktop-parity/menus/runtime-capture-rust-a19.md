# Rust duet runtime capture after `a19faf7c`

## Provenance

The capture used the Rust release binary at commit `a1edf3b9afbf3b11401870af09eba552174709b1`, which contains the chooser change from `a19faf7c990559572a2bef1eaaf9c8362176df7f` plus the later video alpha commit. The binary SHA-256 is `b71f930ed103732702264370ffa3be0ceeac4b534d80beb07dca3d27d4618b9f`.

The chart is the same pinned fixture as the C++ reference: `song.txt` SHA-256 `039a35b7d2538148d104f681d77807832d01b3201572bde6293adb33b525d165`, `song.wav` SHA-256 `b86ab4834b132fda9592a33f50f47e148fb1decca6fe3d7f7861c3bfcbb59979`. It ran at 1280x720 on Xvfb `:95` in the reference container, with the Rust app on the host. PulseAudio used a 44.1 kHz stereo null source named `duet_mics` over TCP port 4715 and the existing Pulse ALSA plugin. During the chooser and performance, PulseAudio reported `duet_mics` RUNNING and one 2-channel, 44.1 kHz source-output stream. The launch route was `dev=default out=2 mics=blue,red`.

Screenshots and run logs are preserved under `/tmp/performous-cpp-native-out/captures/rust-duet-a19-actual/`; the capture hashes and elapsed times are recorded in its `runtime-metadata.json` and `performance-timing.txt`. The app window was XID `0x200002` (focused XID 2097154). The first Return was sent after a six-second startup-notification wait, and both Returns targeted the focused app window.

## Runtime observations

`chooser.png` shows `Duet mode`, separate `Lead Singer` and `Harmony Singer` rows, and blue/red P1/P2 microphone markers. This proves that the two-channel route opened before the chooser and that the chooser exposed two distinct analyzer IDs.

The performance captures show a P1-only full lane. At elapsed 1.252 seconds (`performance-t1s.png`, timer `00:00`), P1 `Hello/world` is visible but the queued P2 `Good/evening` phrase is absent. At elapsed 5.444 seconds (`performance-t5.2s.png`, timer `00:04`), when P2 should be active, there is still no P2 lane or lyric. The 4.445, 6.448 and 7.246 second captures show the same missing P2 lane. Thus the real two-channel chooser path works, but the performance path does not carry the distinct P2 notes into rendering.

## Source diagnosis

The chart parser creates these distinct lists at 120 BPM (0.125 seconds per chart tick):

- `Vocals` / Lead Singer: `Hello` 0.5–1.5 s, `world` 1.5–2.5 s.
- `Vocals backing` / Harmony Singer: `Good` 4.0–5.0 s, `evening` 5.0–6.0 s.
- `Together`: the four notes above, merged and sorted.

The start path selects the Lead and Harmony chooser rows, then `App::perform` passes the second choice's display name (`Harmony Singer`) as `selected_other_vocal_track`. `Performance::new` treats that value as a `song.vocal_tracks` key, but the internal key is `Vocals backing`; lookup fails. Its fallback filters `.values()` from the BTreeMap without excluding `Together` or the primary track. The order is `Together`, `Vocals`, `Vocals backing`, so fallback index 1 selects the primary `Vocals` notes again. `view::performance` then compares the lists, sees that they are equal, and suppresses the split layout and second lyric call. This matches the single full lane in the screenshots.

The failing seam is the display-name-to-internal-key handoff and fallback selection in `App::perform` / `Performance::new`. The capture does not include a production fix; a separate regression characterization should cover this seam.

## Runtime follow-up after the stable-key fix

The follow-up uses the pinned `039a35b7` chart and a rebuilt release binary
after `bce309e1` / `3b845cde`. Its source checkout was `684b67ef` (the
format-only Rust commit after the bounded-FIFO commit); the binary SHA-256 was
`69ed9dabbe67a18733fea8bfb7ef4b7d7671607ba3f79ec34dc4a3abf0b1af5c`. It was
built with `source /tmp/performous-rust/verify-env` and
`CARGO_TARGET_DIR=/tmp/performous-port-target CARGO_INCREMENTAL=0 cargo build
--offline --release --bin performous`. The route was
`dev=default out=2 mics=blue,red`, the resolution was 1280x720, and the focused
window was XID `0x200002` / 2097154. The run used Xvfb `:96` and a stereo
44.1 kHz Pulse null source, with the Rust process connecting to the host
container's Pulse and X11 servers over TCP. During performance `duet_mics`
was `RUNNING`; `pactl` reported one float32le, 2-channel, 44.1 kHz
source-output. The chart and audio hashes match the pinned values above.

The new files are under
`/tmp/performous-cpp-native-out/captures/rust-duet-a19-fixed-actual/`.
`chooser-stable.png` shows the Duet mode, Lead Singer and Harmony Singer rows,
and blue/red microphone markers. `performance-t0.8s.png` shows the queued
`Good/evening` phrase in a distinct lower P2 lane. At 4.630 seconds after the
start key (`performance-t4.2s.png`, timer `00:03`), P2's lower lane is visible.
At 5.345 seconds (`performance-t5.2s.png`, timer `00:04`), `Good` is active in
the lower lane while `evening` is queued. This confirms that the stable-key
handoff reaches live rendering and that the P2 lyric transitions from queued
to active. The screenshots support the separate upper P1 and lower P2 lanes;
they do not establish pixel-level glyph parity with C++.

PNG SHA-256 values:

- `chooser-stable.png`: `479b217f7c47c7e267ee14547678d3a0b2bdd0309e9adac0ed8e18d488ebfb2a`
- `performance-t0.1s.png`: `e127739f1a6b81a680b7c3c4c66bfbaf8e876f60f4a297e15187008e59739ec4`
- `performance-t0.8s.png`: `502deed5a7d7533bc34283d09b0bb4f0c737e755e779685031fe4eb29b8fc66e`
- `performance-t3.9s.png`: `2f8d8360c7039bb537de579356f40c343fe8531ec34467b013e55048e221c0c1`
- `performance-t4.2s.png`: `940be7226d5364bbe5d5bc1315602e3ecd5058c924a37c31b3607706b86cf5c4`
- `performance-t5.2s.png`: `fa494f27a95ad45b54c64c26885b25868b925e3784fca0a7c097aa0beca3174e`
- `performance-t5.9s.png`: `e94e7a260bcc43d533a9e8902f39c921efc5977aedeb7c19aa8827cb8181840d`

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

# Linux singing-title runtime geometry at `5abd6c73`

## Runtime capture

The exact Rust release executable was `/tmp/performous-port-target/release/performous`, SHA-256 `bc274af93544c423d4a3d9e6e5888cd38b7a116b20138f3be6ce47ea0409a4e6`. The pinned C++ reference frame is `/tmp/performous-cpp-native-out/captures/run-05/performance.png`, SHA-256 `ce1b5bd0692f77af3490754adf076b25624187f1af44ebbec15877167cba1107`. The Rust frame is `/tmp/performous-cpp-native-out/captures/title-runtime-105/performance-final.png`, SHA-256 `5afd2716bf667b2cfb0d45c864aae597a4518aa55476b3bc8b468c4deed1b888`. Captures are retained outside the repository; the Rust screenshot's bottom title crop is `rust-bottom.png` beside it.

Both frames are 1280x720 and use the pinned `Port Duet Demo` chart (`song.txt` SHA-256 `039a35b7d2538148d104f681d77807832d01b3201572bde6293adb33b525d165`; `song.wav` SHA-256 `b86ab4834b132fda9592a33f50f47e148fb1decca6fe3d7f7861c3bfcbb59979`). The Rust process used the copied 1280x720 config with SVG/text LOD 1.5, default theme, locale `C`, software llvmpipe, and `--audio 'dev=default out=2 mics=blue,red'`. It connected to isolated Xvfb `:105` and PulseAudio TCP port 4723. At capture time the Pulse source `title_mics` was RUNNING, and Pulse listed one uncorked ALSA capture stream at float32, 2-channel, 44.1 kHz. The performance frame shows timer `00:01` and the active `Hello/world` lyric.

Replay: launch and wait six seconds for startup notification; focus window `0x200002`; Return to song browser; wait two seconds; Return to singer setup; wait four seconds; Down, Right; wait one second; Left, Up, Return; wait two seconds and capture the performance frame. The final frame is an active singing scene, not a component or simulated render.

## Measured title bounds

The bottom title reads `Performous - Port Duet Demo` in both frames. Measure only ROI `(x=0, y=680, width=320, height=40)`. With ImageMagick, the Rust text mask is grayscale threshold `45%`; the C++ text mask is red-channel threshold `85%` to reject its bright blue performance-bar background. Run `convert IMAGE -crop 320x40+0+680 +repage MASK -trim -format '%wx%h%X%Y\n' info:` with `MASK` equal to `-colorspace gray -threshold 45%` for Rust or `-fx 'r>0.85?1:0'` for C++.

| Capture | Text bounds in ROI | Screen bounds |
| --- | --- | --- |
| Rust runtime | 183x8 at (8, 23) | x=8..190, y=703..710 |
| C++ pinned runtime | 186x8 at (8, 23) | x=8..193, y=703..710 |

The title begins at the same screen coordinate and baseline in these captures. Its visible Rust glyph mask is three pixels narrower (about 1.6%). The masks use different thresholds because the title sits over different backgrounds, so width is a visible-bound measurement, not a same-threshold pixel diff. This is one stock title, one LOD and one active performance phase; it does not establish raster or style parity. The existing component characterization records matching rounded stock-title advances/positions, while synthetic bold selection and glyph height remain known differences.

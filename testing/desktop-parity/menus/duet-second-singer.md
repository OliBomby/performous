# Duet second-singer visual characterization

## Evidence boundary

Reference is the exact C++ `50fd87da` native desktop run in
[`runtime-capture-50fd87da.md`](runtime-capture-50fd87da.md), at 1280x720 with
the default theme and virtual microphones `blue,red`. The chart has separate
`Lead Singer` and `Harmony Singer` tracks. These are native runtime captures;
the Rust comparison below is source-path inspection because no matching Rust
runtime capture is available in this run.

## Original C++ observations

- `song-setup.png` shows a blue `sing_pbox.svg` beside Lead Singer and a red
  badge beside Harmony Singer. The badge itself is the same player glyph for
  both singers, not literal `P1`/`P2` text. `getMicrophoneColor` supplies the
  blue/red tints from the two input IDs.
- After switching to Normal mode, the menu shows one combined
  `Lead Singer & Harmony Singer` row and one blue player cue. The duet setup
  initially shows the two separate rows and both cues.
- `performance.png` shows two score badges and four-digit score text: the
  first blue badge/text is in the upper-right score row, and the second red
  badge/text is in the lower-right row. In C++ `LayoutSinger::drawScore`, the
  first duet layout is `TOP` and the second is `BOTTOM`; each draws its badge
  at `right(0.35)` and score at `right(0.45)`. Their vertical anchors advance
  by `0.050` per active player, with the bottom layout centered around its
  corresponding screen-relative position.
- The captured performance frame is at the start of the chart. The chart
  assigns `Hello` and `world` to P1 at beats 4 and 12, and `Good` and `evening`
  to P2 at beats 32 and 40. Only the P1 lyric phrase is due in this frame;
  this capture does not establish how the later P2 lyric phrase is rendered.

## Rust path comparison

`rust/src/view.rs::performance` splits distinct vocal note lists into
`VocalLayout::Top` and `VocalLayout::Bottom`, then calls `singing` separately
for each list. The lyric renderer is called for the `vocals` argument it
receives, using the top anchor `-0.06` and the bottom screen anchor
`bottom() - 0.07`. This source path accounts for distinct voice lyrics, but
the recorded native frame has no P2 phrase to compare visually.

The score path is visibly different in source. Rust calls one global
`singer_scores` after drawing the vocal layouts. It chains the primary voice
and `other_singers`, placing both score badges in the same upper score band
with x positions derived from their index. Its colors come from
`singer_color(index)`, rather than the input microphone IDs. The C++ duet
layout instead associates scores to each vocal track and places the second
track's badge/score in its bottom layout, tinted by that player's microphone
color. This is a source-identified P2 score marker placement/tint parity gap;
it is not a Rust screenshot comparison.

## Executable score draw checkpoint

`probe_duet_scores.py` compiles the actual C++ `LayoutSinger::drawScore`
and Rust `singer_scores` bodies with typed recorders for anchors, colors,
badges, and score text. Its observations are stored in
[`duet-score-component.json`](duet-score-component.json). This component
checkpoint pairs score values `1234` and `5678` by singer. C++ records P1 at
`screenTop(0.025)` and P2 at `center(0.025)`; Rust records both badges at the
same bottom-relative y coordinate (`-0.19375` at 1280x720), with x positions
from the singer index. C++ gets P2's red tint from the red microphone
(`1,0,0`); Rust uses its singer-index palette (`1,0.2745,0.2353`). These are
component observations, not pixel coordinates or a rendered Rust comparison.

Run with the verified Rust toolchain on PATH:

```sh
python3 testing/desktop-parity/menus/probe_duet_scores.py
```

The probe also requires the exact-baseline screenshot at
`/tmp/performous-cpp-native-out/captures/run-05/performance.png`, recorded at
1280x720. Its visible upper blue and lower red badges corroborate the two C++
anchor scopes. It does not derive exact screen pixel positions from the image.

## Follow-up capture needed

Capture the same duet runtime after the P2 phrase starts (chart beat 32, about
16 seconds at 120 BPM), with both singers' score badges visible. Compare the
P2 lyric text and highlight, badge tint, score text, and upper/lower placement
against the exact-baseline C++ run. A separate `:80` C++ capture was attempted
in the Oracle container; it produced a black frame, so it is not lyric
evidence. The P2 lyric appearance remains unobserved in a usable native
capture; lyric placement is source-derived only.

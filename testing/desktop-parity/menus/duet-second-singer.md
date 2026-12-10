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

## Follow-up capture needed

Capture the same duet runtime after the P2 phrase starts (chart beat 32, about
16 seconds at 120 BPM), with both singers' score badges visible. Compare the
P2 lyric text and highlight, badge tint, score text, and upper/lower placement
against the exact-baseline C++ run. Until then, report lyric placement as
source-derived and P2 lyric appearance as unobserved in the native capture.

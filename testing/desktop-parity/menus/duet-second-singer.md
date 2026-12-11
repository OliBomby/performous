# Duet second-singer visual characterization

## Evidence boundary

Reference is the exact C++ `50fd87da` native desktop run in
[`runtime-capture-50fd87da.md`](runtime-capture-50fd87da.md), at 1280x720 with
the default theme and virtual microphones `blue,red`. The chart has separate
`Lead Singer` and `Harmony Singer` tracks. The file named
`/tmp/performous-cpp-native-out/captures/p2-rust-duet/beat-4s.png` is not a Rust
capture: its `game.log` identifies Performous 1.3.1, loads paths from `/src`,
and records the C++ PortAudio setup. It was captured from the original C++
Docker image and must not be used as evidence for Rust behavior. The separate
`rust-p2-duet` capture is Rust, but its log records zero usable inputs and only
one lane. A genuine Rust performance-start frame is now preserved at
`/tmp/performous-cpp-native-out/captures/rust-duet-real/performance-start.png`.
It uses the original chart and the launch setting `dev=default out=2
mics=blue,red`; the 2-channel Pulse null source was active during performance.
The frame shows P1's `Hello/world` phrase. This run does not establish that the
application actually opened both configured input channels as separate
analyzers or entered Duet setup: the command line, stereo source, and
performance screen alone do not prove either state. It therefore is not a
valid two-microphone Rust comparison. A later run with direct two-channel
runtime evidence is documented in
[`runtime-capture-rust-a19.md`](runtime-capture-rust-a19.md).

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
- The captured C++ performance frame is at the start of the chart. The chart
  assigns `Hello` and `world` to P1 at ticks 4 and 12, and `Good` and `evening`
  to P2 at ticks 32 and 40. At `#BPM:120`, both C++ `Song::BPM` and Rust's
  `BpmSegment` use `step = 0.25 * 60 / bpm = 15 / bpm`, or 0.125 seconds per
  chart tick. With zero chart gap, P2 therefore starts at 4.0 seconds, and its
  second phrase starts at 5.0 seconds; the two phrases end at 6.0 seconds. The
  12-second WAV continues beyond the P2 phrases. The image visibly shows
  `Good evening` in P2's dim queued/pre-roll lyric; it is not the active
  highlighted phrase. This establishes that the original renderer displays
  P2 lyric text and assigns it the lower lane at the start of this chart.

## Rust path comparison

`rust/src/view.rs::performance` splits distinct vocal note lists into
`VocalLayout::Top` and `VocalLayout::Bottom`, then calls `singing` separately
for each list. The lyric renderer is called for the `vocals` argument it
receives, using the top anchor `-0.06` and the bottom screen anchor
`bottom() - 0.07`. This is the intended route when a second singer exists, but
the native Rust render path can draw the second singer when it receives that
track. The newer runtime capture confirms two analyzer markers in the chooser,
but its performance shows only the primary singer. The source diagnosis in
[`runtime-capture-rust-a19.md`](runtime-capture-rust-a19.md) finds that
`Performance::new`'s fallback selects the primary notes again, so its equality
gate suppresses the P2 lane.

The score path was visibly different in the characterized Rust source. It
chained the primary voice and `other_singers`, placing both score badges in
one upper band with x positions derived from their index, and used a separate
index palette. C++ places the second vocal track's score in its `BOTTOM`
layout and tints each badge with its microphone color. This is a P2 score
badge and four-digit score placement/tint issue. The setup marker is the same
player glyph tinted blue or red, not literal `P1`/`P2` text. P2 lyrics are
separate: the source routes Harmony's lyric list to its bottom lyric layout.
The C++ saved frame shows its queued text but has no active P2 phrase to verify
the active highlight.

## Microphone-count lane gate

[`../singing/duet-layout-gate.json`](../singing/duet-layout-gate.json) records
the C++ and Rust source gates for the same selected two-track chart with 0, 1,
and 2 microphones. The compiled component replay is
[`../singing/probe_duet_layout_gate.py`](../singing/probe_duet_layout_gate.py):
it checks the relevant source fragments, compiles small C++ and Rust recorders,
and reports the effective lane count; the preserved output is
[`duet-layout-gate-compiled.json`](../singing/duet-layout-gate-compiled.json).
Run with the verified Rust toolchain on PATH:

```sh
source /tmp/performous-rust/verify-env
python3 testing/desktop-parity/singing/probe_duet_layout_gate.py
```

Both implementations have one lane with 0 or 1 mic and two lanes with 2 mics
when P1 and P2 select distinct tracks, according to the compiled lane-gate
probe. The native C++ screenshot has two virtual input channels. The purported
Rust `p2-rust-duet/beat-4s.png` has the same C++ provenance and provides no Rust
runtime evidence. The available Rust `rust-p2-duet/perf-0_25s.png` capture had
zero usable inputs and only one lane; it is a separate zero-mic case. The
newer two-channel Rust run, documented in
[`runtime-capture-rust-a19.md`](runtime-capture-rust-a19.md), proves two active
analyzer IDs from the chooser and a running stereo Pulse source. It still
shows only P1 in performance. The source-level component gate and runtime
capture therefore cover different points: the gate passes, while the actual
selected secondary track is lost before rendering.

## Executable score draw checkpoint

`probe_duet_scores.py` compiles the actual C++ `LayoutSinger::drawScore`
and Rust `singer_scores` bodies with typed recorders for anchors, colors,
badges, and score text. Its observations are stored in
[`duet-score-component.json`](duet-score-component.json). This component
checkpoint pairs score values `1234` and `5678` by singer. C++ records P1 at
`screenTop(0.025)` and P2 at `center(0.025)`. The preserved
`pre_port_rust_events` record the original same-band placement and wrong P2
tint. After the port, the compiled Rust method records P1 at normalized
`(0.125,-0.23125)` and P2 at `(0.125,0.025)`, with P2 red (`1,0,0`), matching
the C++ anchor conversion and microphone tint. The score text values remain
`1234` and `5678`. These are component observations, not pixel coordinates or
a rendered Rust comparison.

Run with the verified Rust toolchain on PATH:

```sh
python3 testing/desktop-parity/menus/probe_duet_scores.py
```

The probe also requires the exact-baseline screenshot at
`/tmp/performous-cpp-native-out/captures/run-05/performance.png`, recorded at
1280x720. Its visible upper blue and lower red badges corroborate the two C++
anchor scopes. It does not derive exact screen pixel positions from the image.

## Runtime follow-up

The first two-channel runtime exposed a P2 routing failure: the chooser showed
both colored selectors, while performance showed only P1. After the stable
track-key fix in `bce309e1` / `3b845cde`, the follow-up runtime shows a distinct
lower P2 lane, queued `Good/evening` at the start, and active `Good` at timer
`00:04`. See [`runtime-capture-rust-a19.md`](runtime-capture-rust-a19.md) for
the run provenance, Pulse source evidence, capture timings, and PNG hashes.
This verifies the P2 live lane and active lyric; it does not claim pixel-level
glyph parity with C++. The separate `:80` C++ capture attempted in the Oracle
container produced a black frame and is not lyric evidence.

# P2 lyric queue characterization

## Controlled observation

`probe_p2_lyric_queue.py` includes the production `rust/src/lyric_lifecycle.rs`
and supplies the Lead and Harmony note lists from
`testing/desktop-parity/playback/fixtures/duet-skip-status/song.txt`. It advances
both queues at 60 Hz to chart time 7.0 using matching wall time. The observed
rows are:

```text
P1 rows: 2..3 again alpha=1.000
P2 rows: 0..1 Harmony alpha=1.000
```

This establishes that the production queue retains the correct P2 row and its
opacity by the target time when given the distinct expected note list. It does
not exercise song parsing, microphone enumeration, app track selection, or
desktop drawing.

## Runtime observation and diagnosis boundary

The saved synthetic runtime capture in
[`../playback/duet-skip-status-runtime.md`](../playback/duet-skip-status-runtime.md)
shows the P2 note graph in Rust at `00:07` without the Harmony lyric, while the
pinned C++ capture displays Harmony in the lower lane. Rust's draw path passes
`row.opacity` to `Theme::text_in_box`, which applies it to fill and stroke alpha.
Its `lyric_zoom` formula matches the C++ western and nonzero Textstyle zoom
formulas. Current source inspection therefore does not support blaming the
queue threshold, zoom formula, or an unwired row alpha for that captured
absence.

The remaining unverified seam is runtime assignment and rendering: the capture
does not record the exact selected Rust track keys, parsed P2 lyric syllable,
or number of opened logical microphone tracks. `Performance::new` creates other
singer lanes from `microphone_tracks().count()` and selected track choices, so
the old capture's ALSA `Unknown PCM pulse` warning matters. The saved frame is
evidence of a discrepancy, not proof that the Rust P2 queue received Harmony.
Earlier Good evening and four-channel captures also show that P2 lyric text is
not universally absent.

## Animation scope

The queue probe reports opacity after 7 seconds, when the 0.6-per-second fade
has completed. It is not a raster or frame-synchronized animation comparison.
The old lifecycle probe's statement that Rust lyrics are always opaque is stale:
current `view::singing` passes row opacity to the alpha-aware text draw. A
separate desktop comparison is still needed for font rasterization, actual
alpha progression, and zoom timing.

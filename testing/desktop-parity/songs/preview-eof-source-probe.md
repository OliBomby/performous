# Preview EOF state: source method characterization

Run the source extraction and tiny typed-state executables with:

```sh
python3 testing/desktop-parity/songs/preview-eof-source-probe.py
```

The probe compiles the exact pinned C++ `Audio::isPlaying()` body and extracts
the exact current Rust `AudioEngine::is_playing()` and
`Transport::preview_finished_or_stopped()` bodies. Its stubs model the output
callback at `frame == stem.frames()`, with `SampleClock` clamped to exactly
10 seconds. It also checks paused-at-end, pending preparation, and stopped
transport states. It deliberately does not compile Cargo or simulate the
browser decision/timer recorder, which remains in
`characterize_preview_auto_advance.py`.

The exact-end observation is semantic-red: the Rust audio predicate correctly
reports the finite stem exhausted at the exact final frame, but transport
reports not-finished because the output clock is clamped at the duration and
the transport predicate uses strict `position > duration`. The C++ getter is
true while the final track remains in the active list, true during preload, and
false once EOF has retired the track. The separate browser decision recorder
retains the paused guard, so paused EOF does not advance; pending preparation
also remains non-finished. Stopped transport is finished.
Raw source-level observations are recorded in
`preview-eof-source-observations.json`; source provenance is pinned separately
in `preview-eof-source-provenance.json`.

This finding is separate from the logical auto-advance decision probe and from
runtime timing. The Linux native capture at
`/tmp/performous-cpp-native-out/captures/rust-preview-e553/live-results.json`
observed the 220 Hz tone absent by about +8.5 seconds, Switch 00 still selected
at +10.5126 seconds, and Switch 01 by about +37.58 seconds. That is consistent
with the regular 35-second idle fallback; the capture does not establish EOF
causality or an exact transition time.

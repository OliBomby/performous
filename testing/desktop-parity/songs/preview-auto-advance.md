# Browser preview EOF and auto-advance baseline

This is a characterization of the existing behavior before changing preview
looping. It uses the pinned C++ `ScreenSongs::update` source (`50fd87da`, SHA-256
recorded in `source-provenance.json`) and a deterministic timer/audio recorder;
the recorders avoid SDL, codecs, and wall-clock scheduling. Run it with:

```sh
python3 testing/desktop-parity/songs/characterize_preview_auto_advance.py
```

## Source routing

- C++ `game/screen_songs.cc:181-202`: return while idle is below 300 ms; when
  unpaused and idle is strictly above one second, advance on `!isPlaying()` or
  position strictly past duration. The same-music EOF path still advances. The
  regular-mode timeout is strictly above 35 seconds; jukebox has no timeout.
- C++ `game/screen_songs.cc:209-213`: after selection, reload preview using
  `preview=true`, one-second fade, and the selected preview start.
- C++ `game/audio.cc:158-205`: `Music::operator()` returns `!eof`; it contains no
  repeat branch. The preview flag controls preview-specific processing, not
  looping. Thus finite preview EOF becomes stopped playback and triggers the
  `!isPlaying()`/past-end browser advance.
- Rust `rust/src/app.rs:1116-1142`: start a selected preview at >=300 ms with
  `play_preview(..., true)`; regular auto-advance uses >=35 seconds. It does not
  advance on EOF. Rust `:1158-1169` instead forces a same-music browser
  background reload when the transport position exceeds duration.
- Rust `rust/src/transport.rs:167-180`: navigation invalidates a queued preview
  request by advancing the request sequence; a later selection queues a new
  request. C++ `Audio::playMusic` replaces any still-preloading Music object
  when the selected media is committed after its idle gate.

## Baseline observations

The probe covers 11 timer/state samples: 299/300 ms, 1/1.001 seconds, still
playing versus not yet playing versus ended, 35/35.001 seconds, regular versus
jukebox, paused EOF, and same-media EOF at the wrap point. It reports six
semantic case differences on advance count, preview request count, active
selection, or loop mode. At 300 ms both paths request the newly selected audio,
but Rust marks it looping. At 1.001 seconds C++ advances when not yet launched
or ended; Rust does neither. At exactly 35 seconds Rust advances because its
comparison is inclusive, while C++ does not. At 35.001 seconds Rust changes the
selection/background but its preview request waits until a later update; C++
starts the next preview in the same update.

Startup cancellation is recorded as routing rather than elapsed wall time:
when navigation supersedes a pending A preview, C++ replaces the preload with B
when its idle gate allows the media switch. Rust invalidates A's decode request
at navigation, then submits B after the 300 ms gate. The stale A result is
discarded by the request-sequence check.

The probes are intentionally isolated decision recorders, not full application
integration tests. Their timer inputs and synthetic audio states are identical;
they do not validate device scheduling or decoder EOF timing.

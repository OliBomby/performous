# Browser preview EOF and auto-advance parity

This compares the pinned C++ `ScreenSongs::update` source (`50fd87da`, SHA-256
recorded in `source-provenance.json`) with both the preserved pre-fix Rust
recorder and the production Rust advance decision. Deterministic timer/audio
recorders avoid SDL, codecs, and wall-clock scheduling. Run it with:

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
- The old Rust decision recorder in `preview-auto-advance.rs` is retained as
  pre-fix evidence. Production uses `rust/src/browser.rs` from
  `rust/src/app.rs`: unpaused previews advance after one second when stopped or
  past finite EOF, and regular mode also advances strictly past 35 seconds.
  The selected preview is requested in the same update as the advance, with
  looping disabled and the source preview offset (zero in jukebox mode).
- `Transport::preview_finished_or_stopped` treats pending preparation as
  playing and only reports EOF after the finite preview position passes its
  duration. The app preserves the active audio while a replacement is loading.
- The app still keys its preview request cache by selected song index, while
  C++ switches preview audio by ordered music-file identity. Ordinary browsing
  between entries that share the same music may therefore request audio again;
  this change only forces a reload for the source's stopped/EOF case.
- Rust `rust/src/transport.rs:167-180`: navigation invalidates a queued preview
  request by advancing the request sequence; a later selection queues a new
  request. C++ `Audio::playMusic` replaces any still-preloading Music object
  when the selected media is committed after its idle gate.

## Baseline observations

The probe covers 11 timer/state samples: 299/300 ms, 1/1.001 seconds, still
playing versus not yet launched versus ended, 35/35.001 seconds, regular versus
jukebox, paused EOF, and same-media EOF at the wrap point. It preserves the old
fixture's six semantic differences and compares the production decision with
the C++ recorder across the same 11 cases.

Startup cancellation is recorded as routing rather than elapsed wall time:
when navigation supersedes a pending A preview, C++ replaces the preload with B
when its idle gate allows the media switch. Rust invalidates A's decode request
at navigation, then submits B after the 300 ms gate. The stale A result is
discarded by the request-sequence check.

The probes are intentionally isolated decision recorders, not full application
integration tests. Their timer inputs and synthetic audio states are identical;
they do not validate device scheduling or decoder EOF timing. PCM preview ring
streaming and full-decode fallback are separate transport implementation paths.

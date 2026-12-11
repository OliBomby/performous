# C++ background decision probe

Run `python3 testing/desktop-parity/songs/probe_background_cpp.py` to compile
and execute the isolated typed extraction from `ScreenSongs::update()` using
`g++`. It records the active song/background and media-switch calls for the
fixture's A→B→C timeline, a D selection with unchanged music identity, and an
ended preview with unchanged music identity. The raw expected observations are
in `background-cpp.expected.txt`.

`source-provenance.json` pins the exact `game/screen_songs.cc` bytes at the
desktop C++ baseline and the extracted probe/capture bytes. This is executable
evidence for the extracted debounce and media-switch decisions; it does not
compile `ScreenSongs::update()` itself, invoke media decoders, or compare the
Rust media-loading path. `characterize_background_timing.py` compiles a
standalone harness with `rustc` that imports the current production
`song_background::should_switch` and runs it against the same 12 observations;
the harness output is compared with this compiled C++ probe's raw output. The
same script points to the existing `browser_texture_worker_preserves_request_order_and_caches_decode_errors`
test for the asynchronous artwork route. These are component and operation
order evidence only, not desktop runtime or visual parity.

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
Rust selection path. No Rust runtime probe is included, so this is not a
C++/Rust differential result.

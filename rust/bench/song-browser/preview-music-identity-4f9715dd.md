# Preview music identity characterization

This source-level probe captures the Song Browser preview identity behavior before a production fix. The C++ reference is `4f9715dd`, whose `ScreenSongs::update` compares `m_playing` with `Song::MusicFiles`. Rust is checked at the current workspace revision, where `App::update` gates audio requests on `previewed: Option<usize>`. The parity contract defines source behavior, including quirks, as the baseline (`rust/PARITY-CONTRACT.md`).

## Executed recorders

`identity-probe/cpp.cpp` and `identity-probe/rust.rs` are small typed recorders for the decisions in those source paths, compiled independently in one shell using the workspace's isolated toolchain:

```sh
. /tmp/performous-rust/verify-env
g++ -std=c++17 -O0 -o /tmp/song-browser-identity-cpp rust/bench/song-browser/identity-probe/cpp.cpp
/tmp/song-browser-identity-cpp
rustc --edition=2024 -O -o /tmp/song-browser-identity-rust rust/bench/song-browser/identity-probe/rust.rs
/tmp/song-browser-identity-rust
```

Captured stdout is retained in `identity-probe/cpp.out` and `identity-probe/rust.out`. The recorder uses `std::map<string,string>` and Rust `BTreeMap<String,String>`, matching the source music map's key-sorted identity; input insertion order does not form a separate identity. These are isolated component observations. They do not decode audio or represent a full desktop runtime comparison.

## Observations

| Case | C++ source decision | Rust source decision | Result |
|---|---|---|---|
| Two song references with the same map, different song index | No play request | New preview request | **Mismatch.** Rust restarts audio for an alias that C++ treats as the currently playing music. |
| Same paths under different stem labels | Map changes, request reload | Background path vector stays equal | **Mismatch.** The current Rust background identity drops stem labels; audio preview identity also restarts by index. |
| New music in regular mode | Reload, selected preview start | Reload; preview tracks selected and streaming requested | Both reload. Request shape differs by API (C++ passes the whole map with preview mode; Rust resolves preview stems). |
| Same music after ended preview | Force reload | EOF clears `previewed`, then reloads | Both reload. |
| Jukebox on the fixture with `Preview` and `Guitar` entries | Reload at start 0; C++ passes the music map and preview mode | Reload at start 0; Rust selects non-Preview stems and disables PCM preview streaming | Both reset the start; requests are shaped differently. |
| Rapid selection settling after the 300 ms gate | Map equality suppresses a reload for the final alias | Different selected index triggers `play_preview` | Same alias mismatch remains observable after the gate. The production transport cancels an outstanding preview decode whenever `play_preview` replaces it; this isolated recorder does not run decoder timing or claim to reproduce a stale completion race. |

The actual source sites are `game/screen_songs.cc::ScreenSongs::update` (idle gate, ended force, map comparison and `playMusic`) and `rust/src/app.rs::App::update` (300 ms gate, selected-index preview gate, EOF reset, and background path-vector gate). Rust transport's request replacement and cancellation are in `rust/src/transport.rs::play_preview`.

## Finding

The remaining audio identity mismatch is confirmed by the executable recorders: for identical music maps, changing to a second catalog entry causes Rust to enqueue a fresh preview because `previewed != current`, while C++ compares the map and returns without calling `playMusic`. That call can also cancel an in-flight browser decode in `Transport::play_preview`. The separate background comparison has a related identity loss: it projects map values to paths, so relabeling a track while keeping its path does not switch the background, although C++'s map equality observes the changed label.

No production files were changed for this characterization. No cargo build was run. The workspace already had unrelated modified audio/transport files and scratch directories; they were left untouched.

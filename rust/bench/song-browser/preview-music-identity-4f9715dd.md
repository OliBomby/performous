# Preview music identity characterization and port

This source-level probe captures the Song Browser preview identity behavior before and after the production port. The C++ reference is `4f9715dd`, whose `ScreenSongs::update` compares `m_playing` with `Song::MusicFiles`. Rust's production `App::update` now uses an optional `BTreeMap<String, PathBuf>` identity, matching the source's ordered label-to-path map. `identity-probe/rust-red.out` preserves the original failing recorder output; `identity-probe/rust.out` records the corrected behavior. The parity contract defines source behavior, including quirks, as the baseline (`rust/PARITY-CONTRACT.md`).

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
| Two song references with the same map, different song index | No play request | No preview request | Match. The full map identity ignores catalog index. |
| Same paths under different stem labels | Map changes, request reload | Full map identity changes, request reload | Match. Stem labels participate in both preview and background identity. |
| New music in regular mode | Reload, selected preview start | Reload; preview tracks selected and streaming requested | Both reload. Request shape differs by API (C++ passes the whole map with preview mode; Rust resolves preview stems). |
| Same music after ended preview | Force reload | EOF clears `previewed`, then reloads | Both reload. |
| Jukebox on the fixture with `Preview` and `Guitar` entries | Reload at start 0; C++ passes the music map and preview mode | Reload at start 0; Rust selects non-Preview stems and disables PCM preview streaming | Both reset the start; requests are shaped differently. |
| Rapid selection settling after the 300 ms gate | Map equality suppresses a reload for the final alias | Full map equality suppresses a reload for the final alias | Match. Navigation leaves pending work alone until an effective media route is committed; transport replacement still supersedes stale work at the request boundary. |

The actual source sites are `game/screen_songs.cc::ScreenSongs::update` (idle gate, ended force, map comparison and `playMusic`) and `rust/src/app.rs::App::update` (300 ms gate, full-map preview gate, EOF reset, and full-map background gate). Rust transport's request replacement and cancellation are in `rust/src/transport.rs::play_preview`.

## Finding

The original executable recorders showed two mismatches: index-based preview reloads for identical maps and background comparison after dropping labels. The corrected Rust recorder and production code now use the full ordered map, so both same-map aliases and same-path relabelings match C++ source decisions. The ended-preview force reload and jukebox preview-start override remain covered.

The standalone identity recorder was compiled and run against both C++ and Rust observations. The production background comparator component test passed, and the changed Rust files pass `rustfmt --check`. The full warm Rust desktop build is being run separately because audio/transport files are being changed concurrently.

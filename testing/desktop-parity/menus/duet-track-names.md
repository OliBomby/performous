# Duet track chooser names

## Reference

The original desktop capture uses `testing/desktop-parity/menus/runtime-capture-50fd87da.md`'s chart, `song.txt`, with SHA-256
`039a35b7d2538148d104f681d77807832d01b3201572bde6293adb33b525d165`.
Its header sets `#DUETSINGERP1:Lead Singer` and
`#DUETSINGERP2:Harmony Singer`. The C++ chooser adds each option with
`track.second.name` in `game/screen_sing.cc::ScreenSing::prepareVoicesMenu`.
The source-pinned C++ capture shows those names. The same-hash Rust runtime
capture notes are in `/tmp/performous-cpp-native-out/browser-bench/rust-linux-parity-checkpoint.txt`;
its chooser showed `Vocals` and `Vocals backing`.

## Executable characterization

`rust/src/performance.rs::duet_track_choice_tests::duet_choices_display_chart_names_and_keep_internal_track_keys`
asserts both the user-visible names and the internal keys used to retrieve the
tracks. It is intentionally red against the current Rust chooser, which
populates `ModeChoice.name` from the map key. The fix must use the chart track's
display name while retaining the map key in `ModeChoice.track`.

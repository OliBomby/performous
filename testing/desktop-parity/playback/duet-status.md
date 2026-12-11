# Duet playback status characterization

Run `source /tmp/performous-rust/verify-env && python3 testing/desktop-parity/playback/characterize-duet-status.py`. It SHA-256 checks `game/song_playback.cc` against pinned C++ `50fd87da1a76657cd72f07226cc802292c013a2b`, extracts and compiles that exact `Song::status` body, then extracts and compiles the exact production `Performance::vocal_status_at` body. The fixtures include a distinct merged Together lane and menu context.

The probe compares five situations at playback time 20 seconds: Lead ended while P2 sings; Lead in a break while P2 sings; both in a break; selected-track routing for a non-duet; and an open pause menu. Production Rust now follows the C++ result in all five. Duet routing requires an available Together chart, vocal mode, more than one selected actor, and more than one distinct selected track identity. The Together chart is prepared by the existing song parser; status does not merge or flatten notes. Ordinary single/same-track selection continues to use the selected chart. Both the timer and START shortcut pass the actual pause/menu state to the accessor.

The previous red Rust observations are preserved here as historical evidence: `lead_ended_p2_active=finished`, `lead_break_p2_active=break`, `both_break=break`, `selected_track_path=normal`, `menu_open_status_accessor=finished`. The compiled Rust half of the probe now follows production behavior instead.

The visible timer checks `vocal_status_at` in `rust/src/view.rs`; ENTER and keypad ENTER map to `Nav::Start` in `rust/src/app.rs`, whose vocal branch checks the same status before using `instrumental_skip_at` to seek. Both calls pass the performance's pause state so an open pause menu yields `Normal`, matching `Song::status`.

This is a source/component comparison, not a full desktop replay. Runtime desktop evidence remains outstanding.

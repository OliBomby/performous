# Playback parity characterization

These fixtures describe observable input/output cases for the C++ desktop path at source revision `50fd87da1a76657cd72f07226cc802292c013a2b`. They are not Rust-side expectations. The C++ source locations below are the authority; the desktop smoke harness must record the active window and audio position for the timing cases. No timing thresholds are asserted yet because the reference build/device cadence has not been measured on this host.

## Cases to capture

`cases.json` records stable navigation and lyric layout outputs. For timing, capture at least 60 frames per case after warm-up, logging monotonic timestamp, selected title, preview playback state/position, screen, and frame delta. Report median and p95 frame delta and event-to-first-ready latency. Use identical display size, audio backend, song fixture and settings for both builds. A Windows parity run must repeat those same scripted inputs on a native Windows desktop/audio backend and save input timestamps, title/screen observations, audio position, frame timestamps and build/compiler identifiers; Linux/Xvfb evidence is not a Windows substitute.

## Source provenance

- Wrap selection: `Songs::setToTarget` and `Songs::advance`, `game/songs.cc` (negative modulo is corrected into `[0,size)`, empty list is a no-op).
- Song preview switching/cadence: `ScreenSongs::update`, `game/screen_songs.cc` (updates only when idle timer is at least 0.3 s; automatic advance after idle >35 s, or when preview ended; changed music restarts preview from `getPreviewStart`, except jukebox starts at 0).
- Preview start fallback: `Song::getPreviewStart`, `game/song_playback.cc` (INI or duration below 50 s => 5 s; otherwise 30 s when no explicit start).
- Lyric row appearance: `LayoutSinger::draw` and `LyricRow`, `game/layout_singer.cc` and `game/layout_singer.hh` (next row is created when first note begins before `time + 4.0`; expires only when `time > lastNote.end`; FULL lyrics center for karaoke mode >=2, otherwise bottom; top and bottom positions differ).
- Skip/restart/pause/title: `ScreenSing::manageEvent`/`prepare`, `game/screen_sing.cc` (START in instrumental break seeks to the earliest upcoming `lyrics_begin - 3 s`; if time <0 seeks to zero; restart R reloads and re-enters; Shift+R pauses, waits 500 ms, then restores position; title drawn as `artist + " - " + title`; pause hides lyric rendering).

## Measurement limitation

A frame-count or ready-latency result requires an actual desktop capture with a deterministic input injector and readable title/transport telemetry. Do not present source-derived values as runtime measurements. Record exact C++ binary provenance before comparing; the Ubuntu 1.3.1 supplemental binary is useful for operational smoke checks only and is not the source-revision reference.

## Executable C++ component captures

The executable component captures are `Songs::advance` (navigation), `Song::getPreviewStart` (preview selection), and `Song::status` (playback state). Run `./testing/desktop-parity/playback/capture-navigation.sh`, `./testing/desktop-parity/playback/capture-preview-start.sh`, and `bash ./testing/desktop-parity/playback/capture-song-status.sh`. Each script extracts the brace-balanced production method body from the checked-out C++ source and compiles that body with a tiny stand-in for surrounding state. Navigation captures the real `Songs::advance` modulo behavior; preview captures the real `Song::getPreviewStart` branches, with duration supplied by a stub instead of FFmpeg. These are executable component captures, not full desktop comparisons. All read C++ files are SHA-256 checked against `../source-provenance.json`, pinned to baseline `50fd87da1a76657cd72f07226cc802292c013a2b`; no Rust HEAD or temporary C++ checkout is required. The lyric-layout, screen-update, and input cases listed above remain source-derived inventory pending executable capture. Current output: `forward=0`, `backward=3`, `empty=7`; and `short=5`, `long=30`, `ini=5`, `explicit=17.5`.

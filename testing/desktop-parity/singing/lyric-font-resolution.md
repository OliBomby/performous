# Lyric font resolution mismatch

`probe_lyric_font_resolution.py` checks the same active lyric theme against
the exact C++ `50fd87da` runtime and the current Rust source. It verifies the
C++ source and executable hashes, then asks fontconfig in the source runtime
which font Pango uses for the theme's `Goblin` family. The Rust text path
selects its bundled `data/fonts/GoblinOne.otf` for that same family.

The recorded result is a concrete font-selection mismatch: pinned C++ renders
lyric text with the runtime's DejaVu Sans fallback, while Rust renders with
Goblin One. The mismatch affects glyph shapes and advances for active and
queued syllables. This probe establishes font selection, not pixel-level ink
bounds; the image backend's glyph raster difference still needs a same-phase
visual comparison after any parity change.

Run with Docker and the pinned reference container available:

```sh
python3 testing/desktop-parity/singing/probe_lyric_font_resolution.py
```

The checked observation is in `lyric-font-resolution.expected.json`. The
probe intentionally reports `"parity": false`; it characterizes the source
behavior before a port fix.

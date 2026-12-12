# Lyric font registration and Pango metrics

`probe_lyric_font_resolution.py` validates the pinned C++ source and executable,
then compiles `probe_lyric_pango_metrics.cpp` inside the same runtime container.
The probe follows `loadFonts()` from `game/opengl_text.cc`: it registers all
seven bundled fonts in a fresh Fontconfig configuration, builds it, sets it as
current, and asks Pango to lay out the 40 px bold `Goblin` lyric style. It uses
the production quality multiplier of 3, then converts the measured extents
back to theme pixels.

This corrects the earlier bare `fc-match Goblin` characterization. That query
did not add the application's fonts. Production-equivalent Pango selects
`Goblin Bold 90` from bundled `data/fonts/GoblinOne.otf`, the same face asset
Rust selects. The earlier claimed DejaVu Sans font-selection mismatch was
false.

The fixture records Pango ink bounds, logical advance, integer pixel extents,
and the Cairo path raster bounds for active/current, next, whitespace,
uppercase, and descender samples. The raster probe uses the theme's 3 px stroke
at the same 3x quality scale. The fixture therefore captures actual C++
measurements; it does not yet compare them to an executed Rust metric result.

The Rust source comparison candidates are its `measure_text().width` (shaped
advance), union of glyph outline bounds (`height` and `offset_y`), and the
`text_box_metrics` dimensions used to scale lyric textures. C++ lyric texture
width/height instead begin with Pango's integer ink rectangle plus the border.
Those are distinct metric definitions, so source inspection alone cannot
establish parity. A Rust-side measurement harness is still needed for the same
samples and with the production Goblin asset.

Run with Docker and the pinned reference container available:

```sh
python3 testing/desktop-parity/singing/probe_lyric_font_resolution.py
```

The captured output is in `lyric-font-resolution.expected.json`. The fixture
marks face selection as matching and full render parity as unmeasured.

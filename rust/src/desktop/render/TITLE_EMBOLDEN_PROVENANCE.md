# Title emboldening provenance

`title_embolden.rs` adapts the integer point expansion in FreeType
`FT_Outline_EmboldenXY` from `src/base/ftoutln.c`, release tag `VER-2-13-2`:
[source](https://github.com/freetype/freetype/blob/VER-2-13-2/src/base/ftoutln.c).
The upstream file credits David Turner, Robert Wilhelm, and Werner Lemberg,
copyright 1996–2023. The point fixtures are the captured FreeType 2.13.2
results from the pinned Ubuntu reference environment; the four glyph cases
cover the 78-point P/e/r/o contours used to validate the adapted arithmetic.

FreeType 2 offers its FreeType License and GPL version 2 as alternatives.
This derived implementation is distributed under the repository's
GPL-2.0-or-later license, as recorded in `LICENSE.md`. The vendored Skrifa
0.49.0 crate keeps its upstream MIT OR Apache-2.0 notices.

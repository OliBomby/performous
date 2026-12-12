#!/usr/bin/env python3
"""Source-backed fixture for the tiled song-background sampler divergence.

This records the C++ one-quad GL_REPEAT contract against the current Rust
30-quad/clamped sampler. It is not a GPU framebuffer comparison.
"""

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP_DEFAULT = Path('/tmp/performous-cpp-50fd87da')

# 3x3 non-palindromic RGB fixture. Rows are top-to-bottom, matching TexCoords' docs.
PIXELS = [
    [(255, 0, 0), (0, 255, 0), (0, 0, 255)],
    [(255, 255, 0), (255, 0, 255), (0, 255, 255)],
    [(255, 255, 255), (0, 0, 0), (96, 64, 32)],
]


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--cpp-root', type=Path, default=CPP_DEFAULT)
    args = parser.parse_args()
    cpp_root = args.cpp_root
    screen = (cpp_root / 'game/screen_songs.cc').read_text()
    texture = (cpp_root / 'game/texture.hh').read_text()
    rust_view = (ROOT / 'rust/src/view.rs').read_text()
    rust_render = (ROOT / 'rust/src/desktop/render.rs').read_text()
    rust_theme = (ROOT / 'rust/src/theme.rs').read_text()

    require('TexCoords(static_cast<float>(x), 0.0f, static_cast<float>(x + 5.0), 5.0f)' in screen,
            'C++ tiled branch no longer emits x..x+5 and y=0..5 UVs')
    require('glTexParameterf(type(), GL_TEXTURE_WRAP_S, repeating ? GL_REPEAT : GL_CLAMP_TO_EDGE)' in texture,
            'C++ S wrap mode changed')
    require('glTexParameterf(type(), GL_TEXTURE_WRAP_T, repeating ? GL_REPEAT : GL_CLAMP_TO_EDGE)' in texture,
            'C++ T wrap mode changed')
    require('va.texCoord(tex.x1, tex.y1).vertex(dim.x1(), dim.y1())' in texture,
            'C++ top-left UV to top-left vertex orientation changed')
    require('for row in 0..5' in rust_view and 'for column in 0..6' in rust_view,
            'Rust tiled quad count changed; revise this fixture')
    require('sy + (dst_y as f32 + 0.5 - y) * y_step' in rust_render,
            'Rust vertical sample direction changed; revise this fixture')
    require('pub fn picture_region(' in rust_theme and 'screen_height() * 0.5 + screen_width() * y' in rust_theme,
            'Rust picture screen y orientation changed; revise this fixture')
    require('(coordinate - 0.5).clamp(0.0, (extent - 1) as f32)' in rust_render,
            'Rust axis sampling stopped clamping to edge; revise this fixture')

    # Probe the exact UV seam (u=v=1). GL_LINEAR's normalized-coordinate
    # conversion is x=u*width-0.5, y=v*height-0.5. At the seam each axis is
    # halfway between the last and first texel; GL_REPEAT wraps each tap.
    wrapped_indices = [[(2, 2), (0, 2)], [(2, 0), (0, 0)]]
    wrapped_colors = [PIXELS[y][x] for row in wrapped_indices for x, y in row]
    wrapped_average = [sum(color[c] for color in wrapped_colors) / 4 for c in range(3)]
    # Rust's current clamp maps each of the four taps at u=v=1 to (2,2).
    clamped_indices = [[(2, 2), (2, 2)], [(2, 2), (2, 2)]]
    clamped_colors = [PIXELS[y][x] for row in clamped_indices for x, y in row]

    # Fixed 800x600 viewport, default mono far-plane transform, phase t=2s.
    # Rust bottom() = .5*height/width = .375. Its 30 rectangles tile the
    # visible plane; source draws one square image [-.5,.5]^2 then viewport-clips.
    phase = 2.0
    scroll = 0.05 * phase
    rust_tiles = []
    bottom = 0.5 * 600 / 800
    tile_w = 0.2
    tile_h = 2 * bottom / 5
    first_x = -0.5 - scroll * tile_w
    for row in range(5):
        y = -bottom + row * tile_h
        for column in range(6):
            x = first_x + column * tile_w
            rust_tiles.append([round(x, 6), round(y, 6), tile_w, round(tile_h, 6)])

    uv = [round(scroll, 6), 0.0, round(scroll + 5.0, 6), 5.0]
    result = {
        'baseline': 'C++ source commit 50fd87da (screen_songs.cc / texture.hh)',
        'viewport_px': [800, 600],
        'clock_seconds': phase,
        'source_cpp': {
            'draw_calls': 1,
            'uv_x1_y1_x2_y2': uv,
            'wrap': 'GL_REPEAT on S and T because UVs exceed [0,1]',
            'vertex_uv_orientation': 'top-left vertex receives (x1,y1); bottom-left receives (x1,y2)',
            'unclipped_destination': [-0.5, -0.5, 1.0, 1.0],
        },
        'current_rust': {
            'draw_calls': len(rust_tiles),
            'screen_y_orientation': 'screen_point y increases downward; first destination row uses source y=0 (top row)',
            'tiles_row_major_xywh': rust_tiles,
            'clamp_at_unit_uv_seam_four_indices_xy': clamped_indices,
        },
        'seam_probe': {
            'texture_rgb_rows_top_to_bottom': PIXELS,
            'uv': [1.0, 1.0],
            'wrapped_four_indices_xy': wrapped_indices,
            'wrapped_four_colors_rgb': wrapped_colors,
            'wrapped_unrounded_average_rgb': wrapped_average,
            'clamped_four_indices_xy': clamped_indices,
            'clamped_four_colors_rgb': clamped_colors,
            'conclusion': 'At an exact repeated-UV corner, C++ bilinear taps cross both image edges; Rust repeats the last texel four times.',
        },
        'source_sha256': {
            'screen_songs.cc': hashlib.sha256((cpp_root / 'game/screen_songs.cc').read_bytes()).hexdigest(),
            'texture.hh': hashlib.sha256((cpp_root / 'game/texture.hh').read_bytes()).hexdigest(),
            'view.rs': hashlib.sha256((ROOT / 'rust/src/view.rs').read_bytes()).hexdigest(),
            'theme.rs': hashlib.sha256((ROOT / 'rust/src/theme.rs').read_bytes()).hexdigest(),
            'render.rs': hashlib.sha256((ROOT / 'rust/src/desktop/render.rs').read_bytes()).hexdigest(),
        },
        'scope': 'Executable source/formula characterization only; no native Windows FPS or arrow-latency claim.',
    }
    require(len(rust_tiles) == 30, 'expected current 30-tile implementation')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()

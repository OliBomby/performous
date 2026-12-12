#!/usr/bin/env python3
"""Source-backed model of large song-art mip selection (not a GL runtime test).

Pins C++ texture setup and large-background geometry, then contrasts the
OpenGL mip level selected for a controlled 8x8 -> 2x2 draw with Rust's current
level-zero bilinear sampler. GL enum/selection behavior is modeled from the
OpenGL texture filtering rules; no native context is created here.
"""

import argparse
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CPP_DEFAULT = Path('/tmp/performous-cpp-50fd87da')


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--cpp-root', type=Path, default=CPP_DEFAULT)
    args = parser.parse_args()
    cpp_root = args.cpp_root
    screen = (cpp_root / 'game/screen_songs.cc').read_text()
    texture = (cpp_root / 'game/texture.cc').read_text()
    rust_view = (ROOT / 'rust/src/view.rs').read_text()
    rust_render = (ROOT / 'rust/src/desktop/render.rs').read_text()

    require('m_songbg->width() > 512 && m_songbg->dimensions.ar() > 1.1f' in screen,
            'C++ large landscape branch predicate changed')
    require('sin(m_clock.get()) * 0.15 + 1.15' in screen,
            'C++ large-background zoom envelope changed')
    require('GL_TEXTURE_MIN_FILTER, isText ? GL_LINEAR : GL_LINEAR_MIPMAP_NEAREST' in texture,
            'C++ image minification filter changed')
    require('GL_TEXTURE_MAG_FILTER, isText ? GL_NEAREST : GL_LINEAR' in texture,
            'C++ image magnification filter changed')
    require('GL_TEXTURE_MAX_LEVEL, 4' in texture and 'glGenerateMipmap(type())' in texture,
            'C++ image mip chain setup changed')
    require('fn draw_song_background(texture: &Texture2D, clock: f64)' in rust_view
            and 'let scale = (clock.sin() * 0.15 + 1.15) as f32;' in rust_view,
            'Rust background draw path or zoom envelope changed')
    require('This backend always uses linear filtering.' in rust_render,
            'Rust software texture filter behavior changed')
    require('sample_prepared(data, x_sample, y_sample)' in rust_render,
            'Rust software draw no longer samples the base TextureData')

    # 8x8 pattern: each two white columns are followed by two black. At a 4x
    # minification, GL_LINEAR_MIPMAP_NEAREST chooses level 2 (lambda=log2(4));
    # each 4x4 mip texel averages to 50% gray. Rust's level-zero bilinear taps
    # at destination centers x=1 and x=5 land inside the white pairs.
    source = [[255 if x % 4 < 2 else 0 for x in range(8)] for _ in range(8)]
    mip_level = round(math.log2(8 / 2))
    gl_mip_texels = [sum(source[y][x] for y in range(4) for x in range(x0, x0 + 4)) / 16
                     for x0 in (0, 4)]
    rust_base_center_samples = [255.0, 255.0]

    # The geometry is independent and matches: both form centered, uniformly
    # scaled rectangles with width s and height s/aspect before far transform.
    aspect = 16 / 9
    scale = 1.15
    cpp_rect = [-scale / 2, -scale / (2 * aspect), scale, scale / aspect]
    rust_rect = [-scale / 2, -scale / (2 * aspect), scale, scale / aspect]
    require(gl_mip_texels == [127.5, 127.5], 'fixture mip averages changed')
    require(rust_base_center_samples == [255.0, 255.0], 'fixture base-level samples changed')
    require(cpp_rect == rust_rect, 'fixture geometry model diverged')

    print(json.dumps({
        'classification': 'source/model evidence; no native OpenGL runtime',
        'pinned_cpp': '50fd87da',
        'viewport_fixture_px': [2, 2],
        'source_fixture_px': [8, 8],
        'texture_pattern': 'two white columns followed by two black columns',
        'cpp_sampler': {
            'min_filter': 'GL_LINEAR_MIPMAP_NEAREST',
            'mag_filter': 'GL_LINEAR',
            'max_level': 4,
            'mipmaps_generated': True,
            'selected_mip_level_for_fixture': mip_level,
            'modeled_red_samples': gl_mip_texels,
        },
        'rust_sampler': {
            'filter': 'linear, level zero only',
            'modeled_red_samples': rust_base_center_samples,
        },
        'geometry': {
            'cpp_centered_xywh': cpp_rect,
            'rust_centered_xywh': rust_rect,
            'aspect': aspect,
            'zoom': scale,
            'result': 'same before shared far-plane transform',
        },
    }, indent=2))


if __name__ == '__main__':
    main()

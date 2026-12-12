use std::path::Path;

use glam::{Mat4, Vec3, Vec4};

use crate::desktop::prelude::*;
use crate::desktop::render::draw_texture_cached;
use performous::songs::{NoteKind, Song};

use crate::app::{App, MAIN_MENU, Screen, pause_comment, pause_items};
use crate::audio_devices::OUTPUT_COLUMN;
use crate::performance::{Chart, Mode, Performance, VocalStatus, Vocals};
use crate::theme::{Theme, bottom, picture, picture_region, rectangle, screen_point};
use crate::view_instrument::{dance, guitar};

pub fn draw(theme: &mut Theme, app: &App) {
    clear_background(BLACK);
    if let Some(loading) = &app.loading {
        logo(theme, app);
        crate::loading::draw(theme, loading);
        return;
    }
    match app.screen {
        Screen::Intro | Screen::Configure | Screen::Group => intro(theme, app),
        Screen::Songs => songs(theme, app),
        Screen::Practice => practice(theme, app),
        Screen::Paths | Screen::AudioDevices => configuration(theme, app),
        Screen::Join => join(theme, app),
        Screen::Perform | Screen::Results => {
            if let Some(game) = &app.performance {
                performance(theme, app, game);
            }
        }
        Screen::Playlist => playlist(theme, app),
        Screen::Players => players(theme, app),
    }
    if app
        .message
        .as_ref()
        .is_some_and(|(_, shown)| shown.elapsed().as_secs_f64() < 4.0)
        && let Some((message, _)) = &app.message
    {
        rectangle(
            Rect::new(-0.45, -0.07, 0.9, 0.14),
            Color::new(0.0, 0.0, 0.0, 0.8),
        );
        theme.label("dialog_txt.svg", message, Some((0.0, 0.0)));
    }
    if let Some((message, shown)) = &app.done_loading_dialog {
        let elapsed = shown.elapsed().as_secs_f32();
        let vertical_offset = done_loading_dialog_vertical_offset(elapsed);
        let screen_top = -bottom();
        let width = 0.15 * theme.aspect("warning.svg");
        theme.draw(
            "warning.svg",
            0.5 - width * 0.5,
            screen_top + 0.01 - vertical_offset + 0.075,
            width,
            Some(0.15),
            WHITE,
        );
        theme.label(
            "dialog_txt.svg",
            message,
            Some((0.35, screen_top + 0.09 - vertical_offset)),
        );
    }
}

/// Match Dialog::draw's slide-in, idle, and slide-out vertical offset.
fn done_loading_dialog_vertical_offset(elapsed: f32) -> f32 {
    if elapsed < 1.0 {
        1.0 - elapsed.max(0.0)
    } else if elapsed < 7.0 {
        0.0
    } else if elapsed < 8.0 {
        elapsed - 7.0
    } else {
        1.0
    }
}

#[cfg(test)]
mod done_loading_dialog_tests {
    use super::done_loading_dialog_vertical_offset;

    #[test]
    fn dialog_matches_source_slide_in_hold_and_slide_out_timing() {
        for (elapsed, expected) in [
            (0.0, 1.0),
            (0.5, 0.5),
            (1.0, 0.0),
            (4.0, 0.0),
            (7.0, 0.0),
            (7.5, 0.5),
            (8.0, 1.0),
            (9.0, 1.0),
        ] {
            assert_eq!(done_loading_dialog_vertical_offset(elapsed), expected);
        }
    }
}

fn logo(theme: &mut Theme, app: &App) {
    let width = 0.1 * theme.aspect("logo.svg");
    let phase = (app.entered.elapsed().as_secs_f32() * 2.0).min(1.0);
    let offset = 0.11 * phase * phase * (3.0 - 2.0 * phase) - 0.1;
    theme.draw(
        "logo.svg",
        -0.45 + width * 0.5,
        -bottom() + offset + 0.05,
        width,
        Some(0.1),
        WHITE,
    );
}

fn intro(theme: &mut Theme, app: &App) {
    let angle = get_time() as f32 % 20.0 * std::f32::consts::TAU / 20.0;
    let matrix = Mat4::from_axis_angle(Vec3::ONE.normalize(), angle);
    theme.background_matrix("intro_bg.svg", matrix);
    let entries: Vec<(&str, &str)> = match app.screen {
        Screen::Configure => app
            .settings
            .menu
            .iter()
            .map(|item| (item.label.as_str(), item.help.as_str()))
            .collect(),
        Screen::Group => app
            .menu
            .iter()
            .map(|item| (item.label.as_str(), item.help.as_str()))
            .collect(),
        _ => MAIN_MENU
            .iter()
            .map(|(label, help, _)| (*label, *help))
            .collect(),
    };
    let art = if app.screen == Screen::Intro {
        MAIN_MENU
            .get(app.selection)
            .map_or("intro_sing.svg", |entry| entry.2)
    } else {
        "intro_configure.svg"
    };
    theme.background(art, WHITE);
    let footer = entries.get(app.selection).map_or("", |entry| entry.1);
    theme.draw(
        "mainmenu_comment_bg.svg",
        0.0,
        bottom() - 0.0275,
        1.0,
        Some(0.035),
        WHITE,
    );
    theme.label(
        "mainmenu_comment.svg",
        footer,
        Some((-0.48, bottom() - 0.028)),
    );
    if app.screen != Screen::Intro {
        let shortcut = "Ctrl + S to save, Ctrl + R to reset defaults";
        let width = theme.label_width("mainmenu_short_comment.svg", shortcut) + 0.065;
        theme.draw(
            "mainmenu_scomment_bg.svg",
            -0.54 + width * 0.5,
            bottom() - 0.0665,
            width,
            Some(0.025),
            WHITE,
        );
        theme.text(
            "mainmenu_short_comment.svg",
            shortcut,
            Some((-0.48, bottom() - 0.067)),
        );
    }
    let has_value = app.screen == Screen::Group;
    let first = app
        .selection
        .saturating_sub(1)
        .min(entries.len().saturating_sub(if has_value { 4 } else { 5 }));
    let width = entries
        .iter()
        .skip(first)
        .take(5)
        .map(|(entry, _)| theme.label_width("mainmenu_option_selected.svg", entry) + 0.06)
        .fold(0.0, f32::max);
    let mut row = 0_u8;
    for (index, (label, _)) in entries.iter().enumerate().skip(first) {
        if row >= 5 {
            break;
        }
        let y = -0.1 + f32::from(row) * 0.065;
        if index == app.selection {
            theme.draw(
                "mainmenu_back_highlight.svg",
                -0.38 + width * 0.5,
                y,
                width,
                Some(0.038),
                WHITE,
            );
            theme.label("mainmenu_option_selected.svg", label, Some((-0.35, y)));
            if has_value && let Some(item) = app.menu.get(index) {
                row += 1;
                theme.text(
                    "mainmenu_option_selected.svg",
                    &format!("<  {}  >", app.settings.display(&item.name)),
                    Some((-0.32, y + 0.065)),
                );
            }
        } else {
            theme.label("mainmenu_option.svg", label, Some((-0.35, y)));
        }
        row += 1;
    }
    logo(theme, app);
}

fn songs(theme: &mut Theme, app: &App) {
    let song = app.song();
    if app.jukebox {
        if !app.filtered.is_empty() {
            theme.background("songs_bg_default.svg", WHITE);
        }
        let video = app.video.render_target();
        if !app.filtered.is_empty()
            && let Some((texture, alpha)) = video
        {
            draw_fullscreen_texture_alpha(texture, alpha);
        } else if !app.filtered.is_empty()
            && !app.video.is_selected()
            && let Some(path) = app
                .browser_background
                .as_ref()
                .and_then(|background| background.art.as_ref())
            && let Some(texture) = theme.browser_texture(path)
        {
            draw_song_background(&texture, app.browser_background_clock());
        }
        if let Some(song) = song {
            let duration = app.transport.duration().unwrap_or(0.0);
            let position = app.transport.position();
            let mut remaining = position.min((duration - position).max(0.0));
            if app
                .browser_background
                .as_ref()
                .is_none_or(|background| background.art.is_none())
                && !app.video.is_selected()
            {
                remaining = 0.0;
            }
            if remaining < 3.0 {
                if let Some(path) = song.cover.as_ref()
                    && let Some(texture) = theme.browser_texture(path)
                {
                    let width = 0.15 * (texture.width() / texture.height().max(1.0)).min(1.0);
                    let height = width * texture.height() / texture.width().max(1.0);
                    picture(
                        &texture,
                        Rect::new(-0.35, -0.06 - height, width, height),
                        WHITE,
                    );
                }
                theme.text(
                    "songs_song.svg",
                    &format!("{}\n{}", song.title, song.artist),
                    None,
                );
            }
        }
        return;
    }
    if !app.filtered.is_empty() {
        theme.background("songs_bg_default.svg", WHITE);
        if let Some((texture, alpha)) = app.video.render_target() {
            draw_fullscreen_texture_alpha(texture, alpha);
        } else if !app.video.is_selected()
            && let Some(path) = app
                .browser_background
                .as_ref()
                .and_then(|background| background.art.as_ref())
            && let Some(texture) = theme.browser_texture(path)
        {
            draw_song_background(&texture, app.browser_background_clock());
        }
    }
    theme.background("songs_bg_ground.svg", WHITE);
    theme.background("songs_bg.svg", WHITE);
    let center = app.song_position.round() as isize;
    let left = center.saturating_sub(2).max(0);
    let right = (center + 6).min(app.filtered.len() as isize);
    for position in left..right {
        let Some(song) = app
            .filtered
            .get(position as usize)
            .and_then(|index| app.library.songs.get(*index))
        else {
            continue;
        };
        let Some(texture) = cover(theme, song) else {
            continue;
        };
        // The C++ browser rounds the selected position through `baseidx = spos + .5`;
        // this leaves the current cover half a slot to the right of the origin.
        let relative = position as f32 - center as f32 + 0.5;
        let highlight = cover_highlight(relative);
        let z = cover_depth(relative);
        let aspect = texture.width() / texture.height().max(1.0);
        let w = 0.17 * aspect.min(1.0);
        let h = w / aspect;
        let x = cover_x(relative);
        let x0 = cover_x(relative - 0.5);
        let x1 = cover_x(relative + 0.5);
        let angle = -(cover_depth(relative + 0.5) - cover_depth(relative - 0.5)).atan2(x1 - x0);
        let mut c = 0.4 + 0.6 * highlight;
        if position as isize == center {
            let beat = 0.5 + app.idle_seconds() as f32 / 2.0;
            c = 1.0 + (0.5 * std::f32::consts::TAU * beat).cos().abs().powi(10);
        }
        draw_cover_mesh(&texture, x, z, angle, w, h, c);
    }
    for (position, index) in app.playlist.iter().enumerate().rev() {
        let Some(song) = app.library.songs.get(*index) else {
            continue;
        };
        let Some(texture) = cover(theme, song) else {
            continue;
        };
        let ratio = position as f32 / app.playlist.len().max(5) as f32;
        let w = 0.08;
        let h = w * texture.height() / texture.width().max(1.0);
        picture(
            &texture,
            Rect::new(-0.39 + 0.06 * ratio, bottom() - 0.06 - h, w, h),
            WHITE,
        );
    }
    let (label, order) = if let Some(song) = song {
        instrument_icons(theme, song);
        if let Some(database) = &app.database
            && let Some(record) = database
                .songs()
                .iter()
                .find(|record| record.artist == song.artist && record.title == song.title)
        {
            let mut rows = Vec::new();
            for score in database.query_highscores(None, Some(record.id), None, 0, Some(8)) {
                let name = database
                    .players()
                    .iter()
                    .find(|player| player.id == score.player_id)
                    .map_or("", |player| player.name.as_str());
                rows.push(format!("{}    {}    {name}", score.track, score.score));
            }
            theme.text("songs_hiscores.svg", &rows.join("\n"), None);
        }
        (format!("{}: {}", song.artist, song.title), app.song_hint())
    } else if !app.search.is_empty() {
        (
            "Sorry, no songs match the search!".into(),
            app.search.clone(),
        )
    } else if app.filter != 0 {
        ("Sorry, no songs match the filter!".into(), app.song_hint())
    } else {
        (
            "No songs found!".into(),
            "Visit performous.org for free songs".into(),
        )
    };
    theme.text("songs_song.svg", &label, None);
    theme.text("songs_order.svg", &order, Some((0.0, bottom() - 0.03)));
    logo(theme, app);
}

fn cover(theme: &mut Theme, song: &Song) -> Option<Texture2D> {
    song.cover
        .as_ref()
        .or(song.background.as_ref())
        .and_then(|path| theme.browser_texture(path))
        .or_else(|| {
            let fallback = if song.has_dance() {
                "dance_cover.svg"
            } else if song
                .instrument_tracks
                .keys()
                .any(|name| name.to_lowercase().contains("drum"))
            {
                "band_cover.svg"
            } else if song.has_instruments() {
                "instrument_cover.svg"
            } else {
                "no_cover.svg"
            };
            theme.asset(fallback)
        })
}

fn cover_highlight(position: f32) -> f32 {
    let progress = (1.0 - position.abs() / 3.5).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

fn cover_x(position: f32) -> f32 {
    -0.2 + 0.2 * position
}

fn cover_depth(position: f32) -> f32 {
    -0.5 + 0.3 * cover_highlight(position)
}

fn project_cover_point(x: f32, y: f32, z: f32) -> Vec3 {
    let projection = 1.5 / (1.5 - z);
    let point = screen_point(x * projection, y * projection);
    Vec3::new(
        point.x + crate::desktop::render::world_z_disparity_pixels(z),
        point.y,
        0.0,
    )
}

fn draw_cover_mesh(
    texture: &Texture2D,
    center_x: f32,
    center_z: f32,
    angle: f32,
    width: f32,
    height: f32,
    brightness: f32,
) {
    let (sin, cos) = angle.sin_cos();
    let cover_bottom = bottom();
    let corners = [
        (-0.5 * width, -height),
        (0.5 * width, -height),
        (0.5 * width, 0.0),
        (-0.5 * width, 0.0),
    ];
    let uvs = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    let tint: [u8; 4] = Color::new(brightness, brightness, brightness, 1.0).into();
    let reflection_tint: [u8; 4] = Color::new(brightness, brightness, brightness, 0.4).into();
    let vertices = corners
        .iter()
        .enumerate()
        .map(|(index, (local_x, local_y))| {
            let x = center_x + cos * local_x;
            let y = cover_bottom + local_y;
            let z = center_z - sin * local_x;
            Vertex {
                position: project_cover_point(x, y, z),
                uv: uvs[index],
                color: tint,
                normal: Vec4::Z,
            }
        })
        .chain(
            corners
                .iter()
                .enumerate()
                .map(|(index, (local_x, local_y))| {
                    let x = center_x + cos * local_x;
                    let y = cover_bottom - local_y;
                    let z = center_z - sin * local_x;
                    Vertex {
                        position: project_cover_point(x, y, z),
                        uv: Vec2::new(uvs[index].x, 1.0 - uvs[index].y),
                        color: reflection_tint,
                        normal: Vec4::Z,
                    }
                }),
        )
        .collect();
    draw_mesh(&Mesh {
        vertices,
        indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
        texture: Some(texture.clone()),
    });
}

fn draw_fullscreen_texture_alpha(texture: &Texture2D, alpha: f32) {
    let height = texture.height() / texture.width().max(1.0);
    picture(
        texture,
        far_plane_rect(Rect::new(-0.5, -0.5 * height, 1.0, height)),
        Color::new(1.0, 1.0, 1.0, alpha),
    );
}

fn draw_static_song_background(texture: &Texture2D) {
    let height = texture.height() / texture.width().max(1.0);
    let rect = far_plane_rect(Rect::new(-0.5, -0.5 * height, 1.0, height));
    let point = screen_point(rect.x, rect.y);
    draw_texture_cached(
        texture,
        point.x,
        point.y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(rect.w * screen_width(), rect.h * screen_width())),
            ..Default::default()
        },
    );
}

fn draw_song_background(texture: &Texture2D, clock: f64) {
    if texture.width() > 512.0 && texture.width() / texture.height().max(1.0) > 1.1 {
        let scale = (clock.sin() * 0.15 + 1.15) as f32;
        let width = scale;
        let height = width * texture.height() / texture.width().max(1.0);
        picture(
            texture,
            far_plane_rect(Rect::new(-width * 0.5, -height * 0.5, width, height)),
            WHITE,
        );
        return;
    }
    let scroll = (0.05 * clock).rem_euclid(1.0) as f32;
    let tile_w = 0.2;
    let tile_h = 2.0 * bottom() / 5.0;
    let first_x = -0.5 - scroll * tile_w;
    let (offset, scale) = crate::desktop::render::far_plane_transform();
    for row in 0..5 {
        for column in 0..6 {
            let x = first_x + column as f32 * tile_w;
            let rect = Rect::new(x, -bottom() + row as f32 * tile_h, tile_w, tile_h);
            let center_x = (rect.x + rect.w * 0.5 - 0.5) * scale + 0.5 + offset;
            let center_y = (rect.y + rect.h * 0.5) * scale;
            picture(
                texture,
                Rect::new(
                    center_x - rect.w * scale * 0.5,
                    center_y - rect.h * scale * 0.5,
                    rect.w * scale,
                    rect.h * scale,
                ),
                WHITE,
            );
        }
    }
}

fn far_plane_rect(rect: Rect) -> Rect {
    let (offset, scale) = crate::desktop::render::far_plane_transform();
    let center_x = (rect.x + rect.w * 0.5 - 0.5) * scale + 0.5 + offset;
    let center_y = (rect.y + rect.h * 0.5) * scale;
    Rect::new(
        center_x - rect.w * scale * 0.5,
        center_y - rect.h * scale * 0.5,
        rect.w * scale,
        rect.h * scale,
    )
}

#[cfg(test)]
mod song_cover_tests {
    use super::*;

    #[test]
    fn projected_cover_and_reflection_rasterize_into_framebuffer() {
        resize_framebuffer(160, 120).expect("small test framebuffer");
        clear_background(BLACK);
        let texture = Texture2D::from_rgba8(1, 1, &[255, 255, 255, 255]);
        draw_cover_mesh(&texture, 0.0, -0.2, 0.12, 0.17, 0.17, 1.0);

        with_framebuffer(|pixels| {
            let front = pixels[..160 * 120]
                .iter()
                .any(|pixel| *pixel == 0x00ff_ffff);
            let projected_bottom = bottom() * 1.5 / (1.5 + 0.2);
            let reflection_y = (screen_height() * 0.5 + screen_width() * projected_bottom) as usize;
            let reflection = pixels[reflection_y * 160..]
                .iter()
                .any(|pixel| (0x0050_5050..0x00b0_b0b0).contains(pixel));
            assert!(front, "the cover quad should rasterize opaque texels");
            assert!(
                reflection,
                "the reflected quad should blend below the cover"
            );
        });
    }
}

#[cfg(test)]
mod song_background_benchmark {
    use super::*;

    #[test]
    #[ignore = "manual release-mode continuously zooming song-background benchmark"]
    fn continuously_zooming_song_background_release_benchmark() {
        use std::{hint::black_box, time::Instant};

        const WIDTH: usize = 1366;
        const HEIGHT: usize = 768;
        const FRAMES: usize = 48;
        resize_framebuffer(WIDTH as u32, HEIGHT as u32).unwrap();
        let background = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../data/backgrounds/arena-1845179_1920.jpg");
        let image = image::open(background).unwrap().into_rgba8();
        assert!(image.width() > 512 && image.width() as f32 / image.height() as f32 > 1.1);
        let texture = Texture2D::from_rgba8(
            image.width() as u16,
            image.height() as u16,
            image.as_raw(),
        );
        let checksum = || {
            with_framebuffer(|pixels| {
                pixels.iter().step_by(97).fold(0_u64, |sum, pixel| {
                    sum.wrapping_add(u64::from(*pixel))
                })
            })
        };

        // Match ScreenSongs::drawMultimedia's large, landscape background branch.
        for frame in 0..4 {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            draw_song_background(&texture, frame as f64 * 0.37);
            black_box(checksum());
        }
        let started = Instant::now();
        let mut final_checksum = 0;
        for frame in 0..FRAMES {
            clear_background(Color::from_rgba(12, 16, 24, 255));
            draw_song_background(&texture, frame as f64 * 0.37);
            final_checksum = checksum();
            black_box(final_checksum);
        }
        println!(
            "continuously zooming song background: {FRAMES} frames, {:.3} ms/frame, checksum={final_checksum:016x}",
            started.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64,
        );
    }
}

fn instrument_icons(theme: &mut Theme, song: &Song) {
    let Some(texture) = theme.asset("instruments.svg") else {
        return;
    };
    let has_drums = song
        .instrument_tracks
        .keys()
        .any(|name| name.to_lowercase().contains("drum"));
    let has_bass = song
        .instrument_tracks
        .keys()
        .any(|name| name.to_lowercase().contains("bass"));
    let guitar_count = song
        .instrument_tracks
        .keys()
        .filter(|name| {
            let name = name.to_lowercase();
            name.contains("guitar") || name.contains("bass")
        })
        .count();
    let vocal_count = song.vocal_tracks.len().min(2);
    let mut icons = Vec::new();
    if song.has_dance() {
        icons.push((6, 1.0));
    }
    if has_drums {
        icons.push((4, 1.0));
    }
    for index in (0..guitar_count).rev() {
        icons.push((
            if index == 0 && has_bass { 3 } else { 2 },
            if index > 0 { 0.3 } else { 1.0 },
        ));
    }
    for index in (0..vocal_count).rev() {
        icons.push((1, if index > 0 { 0.3 } else { 1.0 }));
    }
    let width = texture.width() / 8.0;
    let icon_size = 0.09;
    let mut right = 0.45;
    let top = -bottom() + 0.02;
    for (icon, spacing) in icons {
        let left = right - icon_size;
        picture_region(
            &texture,
            Rect::new(left, top, icon_size, icon_size),
            WHITE,
            Some(Rect::new(
                (icon - 1) as f32 * width,
                0.0,
                width,
                texture.height(),
            )),
            false,
        );
        right -= icon_size * spacing;
    }
}

fn practice(theme: &mut Theme, app: &App) {
    use crate::performance::PitchTrack;
    use performous::audio::Tone;

    theme.background("practice_bg.svg", WHITE);
    let mut loudest: Option<&Tone> = None;
    for (index, input) in app.microphone_tracks().take(11).enumerate() {
        let x = -0.38 + index as f32 * 0.08;
        let height = 0.04 / theme.aspect("vumeter_bg.svg");
        theme.draw(
            "vumeter_bg.svg",
            x,
            bottom() - height * 0.5,
            0.04,
            Some(height),
            WHITE,
        );
        if let Some(meter) = theme.asset("vumeter_fg.svg") {
            let level = input.level;
            picture_region(
                &meter,
                Rect::new(x - 0.02, bottom() - height * level, 0.04, height * level),
                WHITE,
                Some(Rect::new(
                    0.0,
                    meter.height() * (1.0 - level),
                    meter.width(),
                    meter.height() * level,
                )),
                false,
            );
        }
        let Some(pitch) = input.pitch else {
            continue;
        };
        for tone in input.stable_tones() {
            if pitch.hz == tone.frequency as f32
                && loudest.is_none_or(|selected| tone.db > selected.db)
            {
                loudest = Some(tone);
            }
            let Some(note) = PitchTrack::practice_note(tone) else {
                continue;
            };
            let x = -0.25 + 0.2 * index as f32 + 0.002 * tone.stable_db as f32;
            let y = -0.03 - 0.015 * (note.note_line as f32 + 0.4 * note.note_offset as f32);
            let width = 0.03 * theme.aspect("practice_note.svg");
            theme.draw(
                "practice_note.svg",
                x + width * 0.5,
                y,
                width,
                Some(0.03),
                WHITE,
            );
            if note.sharp {
                let width = 0.09 * theme.aspect("practice_sharp.svg");
                theme.draw(
                    "practice_sharp.svg",
                    x - width * 0.5,
                    y,
                    width,
                    Some(0.09),
                    WHITE,
                );
            }
        }
    }
    if let Some(tone) = loudest
        && let Some(note) = PitchTrack::practice_note(tone)
    {
        theme.text(
            "practice_txt.svg",
            &format!("{:2} {:.0} Hz", note.name, tone.frequency),
            None,
        );
    }
}

fn configuration(theme: &mut Theme, app: &App) {
    theme.background("audiodevices_bg.svg", WHITE);
    if app.screen == Screen::Paths {
        let first = app
            .selection
            .saturating_sub(1)
            .min(app.menu.len().saturating_sub(13));
        for (index, item) in app.menu.iter().enumerate().skip(first).take(13) {
            let y = -0.15 + (index - first) as f32 * 0.03;
            if index == app.selection {
                let width = theme.label_width("mainmenu_comment.svg", &item.label) + 0.06;
                theme.draw(
                    "mainmenu_back_highlight.svg",
                    -0.48 + width * 0.5,
                    y,
                    width,
                    Some(0.03),
                    WHITE,
                );
            }
            theme.label("mainmenu_comment.svg", &item.label, Some((-0.45, y)));
        }
        if let Some(item) = app.menu.get(app.selection) {
            theme.draw(
                "mainmenu_comment_bg.svg",
                0.0,
                bottom() - 0.0275,
                1.0,
                Some(0.035),
                WHITE,
            );
            theme.label(
                "mainmenu_comment.svg",
                &item.help,
                Some((-0.48, bottom() - 0.028)),
            );
        }
    } else if let Some(model) = app.audio_devices.as_ref() {
        let rows = model.devices();
        if rows.is_empty() {
            theme.label(
                "dialog_txt.svg",
                "No audio devices found.",
                Some((0.0, 0.0)),
            );
        } else {
            let columns = model.columns();
            let xoff = 0.45_f32;
            let yoff = 0.18_f32;
            let xstep = 0.4 / columns.len().max(1) as f32;
            let ystep = 2.0 * yoff / rows.len().max(1) as f32;
            let icon_width = (xstep * 0.72).min(ystep * 0.72).max(0.012);
            for (row_index, device) in rows.iter().enumerate() {
                let y = -yoff + row_index as f32 * ystep;
                theme.draw(
                    "mainmenu_comment_bg.svg",
                    0.0,
                    y,
                    0.96,
                    Some(ystep * 0.86),
                    Color::new(1.0, 1.0, 1.0, 0.72),
                );
                theme.label(
                    "mainmenu_comment.svg",
                    &format!(
                        "{}  (in {}, out {})",
                        device.name, device.input_channels, device.output_channels
                    ),
                    Some((0.0, y)),
                );
            }
            for (column_index, column) in columns.iter().enumerate() {
                let x = -xoff + xstep * 0.5 + column_index as f32 * xstep;
                let y = column
                    .device
                    .map_or(-yoff + rows.len() as f32 * ystep, |row| {
                        -yoff + row as f32 * ystep
                    });
                let tint = if column_index == OUTPUT_COLUMN {
                    Color::new(0.94, 0.94, 1.0, 1.0)
                } else {
                    microphone_tint(column.name)
                };
                let icon = if column_index == OUTPUT_COLUMN {
                    "icon_pdev.svg"
                } else {
                    "sing_pbox.svg"
                };
                theme.draw(icon, x, y, icon_width, Some(icon_width), tint);
                if column_index == model.selected_column() {
                    theme.draw(
                        "device_selector.svg",
                        x,
                        y,
                        icon_width * 1.75,
                        Some(icon_width * 1.75),
                        WHITE,
                    );
                }
            }
            theme.draw(
                "mainmenu_comment_bg.svg",
                0.0,
                bottom() - 0.0665,
                1.0,
                Some(0.025),
                WHITE,
            );
            theme.label(
                "mainmenu_comment.svg",
                "Use arrow keys to configure. Enter/Start saves, Esc/Select cancels.",
                Some((-0.48, bottom() - 0.067)),
            );
            theme.draw(
                "mainmenu_comment_bg.svg",
                0.0,
                bottom() - 0.0225,
                1.0,
                Some(0.025),
                WHITE,
            );
            theme.label(
                "mainmenu_comment.svg",
                "For advanced device configuration, use --audio (see --audiohelp).",
                Some((-0.48, bottom() - 0.023)),
            );
        }
    } else {
        theme.label(
            "dialog_txt.svg",
            "Audio device list is unavailable.",
            Some((0.0, 0.0)),
        );
    }
    logo(theme, app);
}

fn microphone_tint(color: &str) -> Color {
    match color {
        "blue" => Color::new(0.0, 43.75 / 255.0, 1.0, 1.0),
        "red" => Color::new(1.0, 0.0, 0.0, 1.0),
        "green" => Color::new(0.0, 1.0, 0.0, 1.0),
        "yellow" => Color::new(1.0, 1.0, 0.0, 1.0),
        "fuchsia" => Color::new(1.0, 0.06, 127.0 / 255.0, 1.0),
        "orange" => Color::new(1.0, 52.0 / 255.0, 0.0, 1.0),
        "purple" => Color::new(63.0 / 255.0, 0.0, 1.0, 1.0),
        "aqua" => Color::new(0.0, 1.0, 1.0, 1.0),
        "white" => WHITE,
        "gray" => Color::new(24.0 / 255.0, 24.0 / 255.0, 24.0 / 255.0, 1.0),
        "black" => Color::new(3.0 / 255.0, 3.0 / 255.0, 3.0 / 255.0, 1.0),
        _ => WHITE,
    }
}

fn players(theme: &mut Theme, app: &App) {
    theme.background("songs_bg.svg", WHITE);
    let Some(database) = &app.database else {
        return;
    };
    let names = database.players();
    let mut list: Vec<_> = names.iter().map(|player| player.name.as_str()).collect();
    let selected = if app.player_name.is_empty() {
        database
            .current_player()
            .and_then(|current| names.iter().position(|player| player.id == current.id))
            .unwrap_or(list.len())
    } else {
        list.len()
    };
    list.push(if app.player_name.is_empty() {
        "<type in a player name>"
    } else {
        &app.player_name
    });
    let label = app.pending_scores.front().map_or_else(
        || "Select a player".to_owned(),
        |score| format!("{} - {}", score.track, score.score),
    );
    menu_box(theme, &list, selected, &label);
    logo(theme, app);
}

fn playlist(theme: &mut Theme, app: &App) {
    backdrop(theme, None, 0, None, app.camera.picture(), false);
    let names: Vec<_> = app
        .playlist
        .iter()
        .filter_map(|index| app.library.songs.get(*index))
        .map(|song| format!("{} - {}", song.artist, song.title))
        .collect();
    let lines: Vec<_> = names.iter().map(String::as_str).collect();
    menu_box(theme, &lines, app.selection, "Playlist");
    logo(theme, app);
}

fn join(theme: &mut Theme, app: &App) {
    backdrop(theme, None, 1, app.video.render_target(), None, false);
    if app.vocal_setup_active() {
        let rows = app.vocal_setup_rows();
        let labels: Vec<_> = rows.iter().map(|(label, _)| label.as_str()).collect();
        let footer = rows
            .get(app.vocal_setup_focus)
            .map_or("", |(_, comment)| comment.as_str());
        let markers = app.vocal_setup_marker_colors();
        vocal_chooser_menu(
            theme,
            &labels,
            app.vocal_setup_focus,
            footer,
            &markers,
            &app.vocal_chooser_width,
        );
        return;
    }
    let mut selected = 0;
    let labels: Vec<_> = app
        .join_choices()
        .enumerate()
        .map(|(position, (index, choice))| {
            if index == app.selected_track {
                selected = position;
            }
            choice.name.as_str()
        })
        .collect();
    menu_box(theme, &labels, selected, "Choose a track");
}

fn menu_box(theme: &mut Theme, items: &[&str], selected: usize, footer: &str) {
    let first = selected
        .saturating_sub(3)
        .min(items.len().saturating_sub(7));
    let shown = items.len().min(7);
    let height = 0.1 + shown as f32 * 0.044;
    theme.draw("instrumentmenu_bg.svg", 0.0, 0.0, 0.62, Some(height), WHITE);
    for (index, item) in items.iter().enumerate().skip(first).take(shown) {
        let y = -height * 0.5 + 0.032 + (index - first) as f32 * 0.044;
        if index == selected {
            theme.draw(
                "instrumentmenu_back_highlight.svg",
                0.0,
                y,
                0.56,
                Some(0.038),
                WHITE,
            );
        }
        theme.text(
            if index == selected {
                "instrumentmenu_option_selected.svg"
            } else {
                "instrumentmenu_option.svg"
            },
            item,
            Some((0.0, y)),
        );
    }
    theme.label(
        "instrumentmenu_comment.svg",
        footer,
        Some((0.0, height * 0.5 - 0.03)),
    );
}

fn vocal_pause_menu(
    theme: &mut Theme,
    items: &[&str],
    selected: usize,
    footer: &str,
    width: &std::cell::Cell<f32>,
) {
    vocal_stateful_menu(theme, items, selected, footer, &[], width);
}

fn vocal_chooser_menu(
    theme: &mut Theme,
    items: &[&str],
    selected: usize,
    footer: &str,
    markers: &[Option<&str>],
    width: &std::cell::Cell<f32>,
) {
    vocal_stateful_menu(theme, items, selected, footer, markers, width);
}

fn vocal_stateful_menu(
    theme: &mut Theme,
    items: &[&str],
    selected: usize,
    footer: &str,
    markers: &[Option<&str>],
    width: &std::cell::Cell<f32>,
) {
    let next_width = vocal_menu(theme, items, selected, footer, markers, width.get(), 0.0);
    width.set(next_width);
}

fn vocal_menu(
    theme: &mut Theme,
    items: &[&str],
    selected: usize,
    footer: &str,
    markers: &[Option<&str>],
    previous_width: f32,
    minimum_width: f32,
) -> f32 {
    let step = theme.text_height("instrumentmenu_option_selected.svg") * 0.85;
    let height = items.len() as f32 * step + step;
    let mut measured_width = minimum_width;
    for (index, item) in items.iter().enumerate() {
        let style = if index == selected {
            "instrumentmenu_option_selected.svg"
        } else {
            "instrumentmenu_option.svg"
        };
        measured_width = measured_width.max(theme.text_width(style, item) + 2.0 * step);
    }
    theme.draw(
        "instrumentmenu_bg.svg",
        0.0,
        0.0,
        previous_width,
        Some(height),
        WHITE,
    );
    let mut y = -height * 0.5 + step;
    let x = -previous_width * 0.5 + step;
    for (index, item) in items.iter().enumerate() {
        let style = if index == selected {
            "instrumentmenu_option_selected.svg"
        } else {
            "instrumentmenu_option.svg"
        };
        theme.text(style, item, Some((x, y)));
        if let Some(Some(color)) = markers.get(index) {
            let marker_height = 0.04;
            let marker_width = marker_height * theme.aspect("sing_pbox.svg");
            theme.draw(
                "sing_pbox.svg",
                x - marker_width * 0.5,
                y,
                marker_width,
                Some(marker_height),
                microphone_marker_tint(color),
            );
        }
        y += step;
    }
    if !footer.is_empty() {
        theme.label("instrumentmenu_comment.svg", footer, Some((0.0, -0.08)));
    }
    measured_width
}

fn microphone_marker_tint(color: &str) -> Color {
    match color {
        "blue" => Color::new(0.0, 43.75 / 255.0, 1.0, 1.0),
        "red" => Color::new(1.0, 0.0, 0.0, 1.0),
        "green" => Color::new(0.0, 1.0, 0.0, 1.0),
        "yellow" => Color::new(1.0, 1.0, 0.0, 1.0),
        "fuchsia" => Color::new(1.0, 0.06, 127.0 / 255.0, 1.0),
        "orange" => Color::new(1.0, 52.0 / 255.0, 0.0, 1.0),
        "purple" => Color::new(63.0 / 255.0, 0.0, 1.0, 1.0),
        "aqua" => Color::new(0.0, 1.0, 1.0, 1.0),
        "white" => WHITE,
        "gray" => Color::new(24.0 / 255.0, 24.0 / 255.0, 24.0 / 255.0, 1.0),
        "black" => Color::new(3.0 / 255.0, 3.0 / 255.0, 3.0 / 255.0, 1.0),
        _ => Color::new(0.5, 0.5, 0.5, 1.0),
    }
}

fn backdrop(
    theme: &mut Theme,
    path: Option<&Path>,
    background_seed: usize,
    video: Option<(&Texture2D, f32)>,
    camera: Option<&Texture2D>,
    static_background: bool,
) {
    if let Some(texture) = path.and_then(|path| theme.texture(path)) {
        if static_background {
            draw_static_song_background(&texture);
        } else {
            draw_static_song_background(&texture);
        }
    } else if let Some(texture) = theme
        .background_for_seed(background_seed)
        .and_then(|path| theme.texture(&path))
        .or_else(|| theme.asset("backgrounds/concert-3387324_1920.jpg"))
    {
        if static_background {
            draw_static_song_background(&texture);
        } else {
            let ar = texture.width() / texture.height().max(1.0);
            let width = (2.0 * bottom() * ar).max(1.0);
            let height = width / ar;
            let rect = far_plane_rect(Rect::new(-width * 0.5, -height * 0.5, width, height));
            let point = screen_point(rect.x, rect.y);
            draw_texture_cached(
                &texture,
                point.x,
                point.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(rect.w * screen_width(), rect.h * screen_width())),
                    ..Default::default()
                },
            );
        }
    }
    if let Some(texture) = camera {
        let height = texture.height() / texture.width().max(1.0);
        let rect = far_plane_rect(Rect::new(-0.5, -0.5 * height, 1.0, height));
        let point = screen_point(rect.x, rect.y);
        draw_texture_ex(
            texture,
            point.x,
            point.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(rect.w * screen_width(), rect.h * screen_width())),
                flip_x: true,
                ..Default::default()
            },
        );
    }
    if let Some((texture, alpha)) = video {
        let height = texture.height() / texture.width().max(1.0);
        picture(
            texture,
            far_plane_rect(Rect::new(-0.5, -0.5 * height, 1.0, height)),
            Color::new(1.0, 1.0, 1.0, alpha),
        );
    }
    let height = 1.0 / theme.aspect("sing_bg_top.svg");
    theme.draw(
        "sing_bg_top.svg",
        0.0,
        -bottom() - 0.2 + 0.5 * height,
        1.0,
        Some(height),
        WHITE,
    );
    let height = 1.0 / theme.aspect("sing_bg_bottom.svg");
    theme.draw(
        "sing_bg_bottom.svg",
        0.0,
        bottom() + 0.2 - 0.5 * height,
        1.0,
        Some(height),
        WHITE,
    );
}

fn performance(theme: &mut Theme, app: &App, game: &Performance) {
    backdrop(
        theme,
        game.song.background.as_deref(),
        game.fallback_background_seed,
        app.video.render_target(),
        app.camera.picture(),
        true,
    );
    if app.screen == Screen::Perform {
        match &game.chart {
            Chart::Vocals(vocals) => {
                let other_singers: Vec<_> = game.distinct_other_singers().collect();
                let split = !other_singers.is_empty();
                singing(
                    theme,
                    app,
                    game,
                    vocals,
                    if split {
                        VocalLayout::Top
                    } else {
                        VocalLayout::Full
                    },
                );
                if split && let Some(other) = other_singers.first() {
                    singing(theme, app, game, other, VocalLayout::Bottom);
                }
            }
            Chart::Dance(_) | Chart::Guitar(_) => {}
        }
        let instruments: Vec<_> = std::iter::once(game)
            .chain(app.ensemble.iter().map(|(_, player)| player))
            .filter(|player| player.mode != Mode::Vocals)
            .collect();
        let width = (1.0_f32 / instruments.len().max(1) as f32).min(0.5);
        for (index, player) in instruments.iter().enumerate() {
            let center = (index as f32 + 0.5 - instruments.len() as f32 * 0.5) * width;
            match &player.chart {
                Chart::Dance(engine) => dance(theme, player, engine, center, width),
                Chart::Guitar(engine) => guitar(theme, player, engine, center, width),
                Chart::Vocals(_) => {}
            }
        }
        if game.mode != Mode::Vocals
            && let Some(vocals) = game.other_singers.first()
        {
            singing(theme, app, game, vocals, VocalLayout::Top);
        }
        if app.settings.number("game/karaoke_mode") == 0.0 {
            singer_scores(theme, app, game);
        }
    }
    let progress = (game.time / game.duration.max(0.001)).clamp(0.0, 1.0) as f32;
    let height = 0.4 / theme.aspect("sing_progressbg.svg");
    theme.draw(
        "sing_progressbg.svg",
        -0.3,
        -bottom() + height * 0.5,
        0.4,
        Some(height),
        WHITE,
    );
    if let Some(fg) = theme.asset("sing_progressfg.svg") {
        picture_region(
            &fg,
            Rect::new(-0.5, -bottom(), 0.4 * progress, height),
            WHITE,
            Some(Rect::new(0.0, 0.0, progress * fg.width(), fg.height())),
            false,
        );
    }
    let seconds = game.time.max(0.0) as u32;
    let mut timer = format!("{:02}:{:02}", seconds / 60, seconds % 60);
    if game.mode == Mode::Vocals
        && !game.song.vocal_tracks.is_empty()
        && !app
            .ensemble
            .iter()
            .any(|(_, player)| player.mode != Mode::Vocals)
        && game.vocal_status_at(app.transport.position(), game.paused)
            == VocalStatus::InstrumentalBreak
    {
        timer.push_str("   ENTER to skip instrumental break");
    }
    theme.text(
        "sing_timetxt.svg",
        &timer,
        Some((-0.1, -bottom() + height * 0.5)),
    );
    theme.text_at_bottom(
        "sing-songinfo.svg",
        &format!("{} - {}", game.song.artist, game.song.title),
        -0.01,
    );
    if app.screen == Screen::Results {
        results(theme, app);
    } else if game.paused {
        let include_skip = !app.playlist.is_empty() || app.settings.enabled("game/autoplay");
        let items = pause_items(game.mode, include_skip);
        if game.mode == Mode::Vocals {
            vocal_pause_menu(
                theme,
                items,
                app.pause_selection,
                pause_comment(game.mode, app.pause_selection, include_skip),
                &app.vocal_chooser_width,
            );
        } else {
            menu_box(theme, items, app.pause_selection, "");
        }
    } else if app.transport.loading() {
        theme.label("message_text.svg", "Loading song...", Some((0.0, 0.0)));
    }
}

#[derive(Clone, Copy)]
enum VocalLayout {
    Full,
    Top,
    Bottom,
}

fn singing(theme: &mut Theme, app: &App, game: &Performance, vocals: &Vocals, layout: VocalLayout) {
    let karaoke = app.settings.number("game/karaoke_mode");
    let start = vocals
        .notes
        .partition_point(|note| note.end < game.time - 1.5);
    let visible: Vec<_> = vocals
        .notes
        .iter()
        .enumerate()
        .skip(start)
        .take_while(|(_, note)| note.begin < game.time + 3.5)
        .filter(|(_, note)| note.kind != NoteKind::Sleep)
        .collect();
    if karaoke == 0.0 && !visible.is_empty() {
        let visible_bounds = visible
            .iter()
            .fold((i32::MAX, i32::MIN), |(low, high), (_, note)| {
                (low.min(note.pitch), high.max(note.pitch))
            });
        let (low, high) = vocals
            .graph_bounds()
            .unwrap_or((visible_bounds.0 as f32, visible_bounds.1 as f32));
        let average = (f64::from(low) + f64::from(high)) as f32 * 0.5;
        let (center, height) = match layout {
            VocalLayout::Full => (0.0, 0.5),
            VocalLayout::Top => (-0.16, 0.32),
            VocalLayout::Bottom => (0.16, 0.32),
        };
        let unit =
            height / (f64::from(high) - f64::from(low) + 14.0).max(f64::from(48.0 * height)) as f32;
        let y = |pitch: f32| center + (average - pitch) * unit;
        // The original graph crops the repeating octave texture to its pitch
        // range. Draw the same octave strips so the range and semitone spacing
        // stay tied to the scaler bounds.
        draw_vocal_notelines(theme, low, high, unit, &y);
        for (index, note) in visible {
            let x = -0.2 + ((note.begin - game.time) * 0.2) as f32 - unit;
            let width = ((note.end - note.begin) * 0.2) as f32 + 2.0 * unit;
            let power = vocals.powers.get(index).copied().unwrap_or_default();
            let asset = match (note.kind, power > 0.0) {
                (NoteKind::Golden | NoteKind::GoldenRap, true) => "notebargold_hi.svg",
                (NoteKind::Golden | NoteKind::GoldenRap, false) => "notebargold.svg",
                (NoteKind::Freestyle, true) => "notebarfs_hi.svg",
                (NoteKind::Freestyle, false) => "notebarfs.svg",
                (_, true) => "notebar_hi.svg",
                _ => "notebar.svg",
            };
            let pitch_y = y(note.pitch as f32);
            theme.draw(
                asset,
                x + width * 0.5,
                pitch_y,
                width,
                Some(2.0 * unit),
                WHITE,
            );
            if vocals.stars.get(index) == Some(&true) {
                theme.draw(
                    "star.svg",
                    x + width * 0.5,
                    pitch_y,
                    unit * 2.0,
                    Some(unit * 2.0),
                    WHITE,
                );
            }
        }
        if app.settings.enabled("game/pitch") {
            let mut last: Option<(f64, Vec2)> = None;
            let mut note_index = 0;
            let mut previous_note = None;
            for (time, note) in &vocals.pitch_history {
                while let Some(chart_note) = vocals.notes.get(note_index) {
                    if chart_note.kind == NoteKind::Sleep {
                        note_index += 1;
                    } else if chart_note.end < *time {
                        previous_note = Some(chart_note);
                        note_index += 1;
                    } else {
                        break;
                    }
                }
                let next_note = vocals.notes.get(note_index);
                let target = match (previous_note, next_note) {
                    (_, Some(next)) if next.begin <= *time => next.pitch as f32,
                    (Some(previous), Some(next)) => (previous.pitch + next.pitch) as f32 * 0.5,
                    (Some(previous), None) => previous.pitch as f32,
                    (None, Some(next)) => next.pitch as f32,
                    (None, None) => average,
                };
                let pitch = target + (*note - target + 6.0).rem_euclid(12.0) - 6.0;
                let x = -0.2 + ((*time - game.time) * 0.2) as f32;
                let point = screen_point(x, y(pitch));
                if x > -0.5
                    && let Some((before, prior)) = last
                    && time - before < 0.05
                {
                    draw_line(
                        prior.x,
                        prior.y,
                        point.x,
                        point.y,
                        3.0,
                        Color::from_rgba(70, 165, 255, 220),
                    );
                }
                last = Some((*time, point));
            }
        }
    }
    if game.paused {
        return;
    }
    let top = match layout {
        VocalLayout::Top => -0.06,
        VocalLayout::Full if karaoke == 2.0 => 0.0,
        _ => bottom() - 0.07,
    };
    let text_style = app.settings.number("game/Textstyle") as u8;
    let rows = vocals.lyric_lifecycle.rows();
    let line_spacing = 0.04;
    if let Some(row) = rows.first()
        && let Some(line) = vocals.notes.get(row.note_start..row.note_end)
    {
        let line_top = top + row.extra_spacing * line_spacing;
        let metrics: Vec<_> = line
            .iter()
            .map(|note| theme.text_box_metrics("sing_lyricscurrent.svg", &note.syllable))
            .collect();
        let total: f32 = metrics.iter().map(|(width, _)| width).sum();
        let max_height = metrics
            .iter()
            .map(|(_, height)| *height)
            .fold(0.0_f32, f32::max);
        let zoom = (0.96 / total.max(0.001)).min(1.0);
        let mut x = -total * zoom * 0.5;
        for (note, (width, _)) in line.iter().zip(metrics) {
            let factor = lyric_zoom(text_style, game.time, note.begin, note.end);
            let hit = factor > 1.0;
            let style = if hit {
                "sing_lyricshighlight.svg"
            } else {
                "sing_lyricscurrent.svg"
            };
            let point = (x + width * zoom * factor * 0.5, line_top);
            theme.text_in_box(
                style,
                &note.syllable,
                point,
                (width * zoom * factor, max_height * zoom),
                row.opacity,
            );
            x += width * zoom * 1.1;
        }
    }
    if let Some(row) = rows.get(1)
        && let Some(next) = vocals.notes.get(row.note_start..row.note_end)
    {
        let y = top + line_spacing + row.extra_spacing * line_spacing;
        let metrics: Vec<_> = next
            .iter()
            .map(|note| theme.text_box_metrics("sing_lyricsnext.svg", &note.syllable))
            .collect();
        let total: f32 = metrics.iter().map(|(width, _)| width).sum();
        let max_height = metrics
            .iter()
            .map(|(_, height)| *height)
            .fold(0.0_f32, f32::max);
        let zoom = (0.96 / total.max(0.001)).min(1.0);
        let mut x = -total * zoom * 0.5;
        for (note, (width, _)) in next.iter().zip(metrics) {
            let factor = lyric_zoom(text_style, game.time, note.begin, note.end);
            theme.text_in_box(
                "sing_lyricsnext.svg",
                &note.syllable,
                (x + width * zoom * factor * 0.5, y),
                (width * zoom * factor, max_height * zoom),
                row.opacity,
            );
            x += width * zoom * 1.1;
        }
    }
}

fn draw_vocal_notelines(
    theme: &mut Theme,
    low: f32,
    high: f32,
    unit: f32,
    y: &impl Fn(f32) -> f32,
) {
    let Some(texture) = theme.asset("notelines.svg") else {
        return;
    };
    let source_octave = texture.height();
    let source_c_line = vocal_grid_c_line(source_octave);
    let semitone_pixels = source_octave / 12.0;
    let range_low = low;
    let range_high = high + 1.0;
    let first_pitch = range_low.floor() as i32;
    let last_pitch = range_high.ceil() as i32;
    for pitch in first_pitch..last_pitch {
        let lower = range_low.max(pitch as f32);
        let upper = range_high.min((pitch + 1) as f32);
        let pitch_class = pitch.rem_euclid(12);
        if pitch_class == 11 {
            // The C line is deliberately at 245.3/256px, so its texture seam
            // falls a fraction of a semitone before pitch + 0.5.
            let seam = pitch as f32 + source_c_line / semitone_pixels - pitch_class as f32;
            let before_seam_end = upper.min(seam);
            if before_seam_end > lower {
                draw_vocal_grid_fragment(
                    &texture,
                    lower,
                    before_seam_end,
                    source_y_b_to_seam(before_seam_end, pitch, source_c_line, semitone_pixels),
                    source_y_b_to_seam(lower, pitch, source_c_line, semitone_pixels),
                    unit,
                    y,
                );
            }
            let after_seam_begin = lower.max(seam);
            if upper > after_seam_begin {
                draw_vocal_grid_fragment(
                    &texture,
                    after_seam_begin,
                    upper,
                    source_y_seam_to_c(upper, pitch, source_c_line, semitone_pixels),
                    source_y_seam_to_c(after_seam_begin, pitch, source_c_line, semitone_pixels),
                    unit,
                    y,
                );
            }
        } else if upper > lower {
            let source_top = vocal_grid_source_y(upper, source_octave);
            let source_bottom = vocal_grid_source_y(lower, source_octave);
            draw_vocal_grid_fragment(&texture, lower, upper, source_top, source_bottom, unit, y);
        }
    }
}

fn vocal_grid_c_line(source_octave: f32) -> f32 {
    source_octave * (245.3 / 256.0)
}

fn vocal_grid_source_y(pitch: f32, source_octave: f32) -> f32 {
    let pitch_class = pitch.rem_euclid(12.0);
    vocal_grid_c_line(source_octave) - pitch_class * source_octave / 12.0
}

fn source_y_b_to_seam(pitch: f32, start: i32, c_line: f32, semitone: f32) -> f32 {
    c_line - start.rem_euclid(12) as f32 * semitone - (pitch - start as f32) * semitone
}

fn source_y_seam_to_c(pitch: f32, start: i32, c_line: f32, semitone: f32) -> f32 {
    c_line + (start as f32 + 1.0 - pitch) * semitone
}

fn draw_vocal_grid_fragment(
    texture: &Texture2D,
    lower: f32,
    upper: f32,
    source_top: f32,
    source_bottom: f32,
    unit: f32,
    y: &impl Fn(f32) -> f32,
) {
    let dest_y = y(upper);
    let height = (upper - lower) * unit;
    picture_region(
        texture,
        Rect::new(-0.5, dest_y, 1.0, height),
        WHITE,
        Some(Rect::new(
            0.0,
            source_top,
            texture.width(),
            source_bottom - source_top,
        )),
        false,
    );
}

fn lyric_zoom(text_style: u8, time: f64, begin: f64, end: f64) -> f32 {
    let duration = (end - begin).max(0.001);
    if text_style == 0 {
        if (begin..end).contains(&time) {
            (1.1 - 0.1 * (time - begin) / duration) as f32
        } else {
            1.0
        }
    } else if time >= begin {
        (1.0 + 0.15 * (time - begin) / duration).min(1.1) as f32
    } else {
        1.0
    }
}

#[cfg(test)]
mod singing_setting_tests {
    use super::*;

    #[test]
    fn western_lyric_highlight_decays_and_asian_highlight_persists() {
        assert_eq!(lyric_zoom(0, 1.0, 1.0, 3.0), 1.1);
        assert_eq!(lyric_zoom(0, 2.0, 1.0, 3.0), 1.05);
        assert_eq!(lyric_zoom(0, 3.0, 1.0, 3.0), 1.0);
        assert_eq!(lyric_zoom(1, 0.9, 1.0, 3.0), 1.0);
        assert_eq!(lyric_zoom(1, 2.0, 1.0, 3.0), 1.075);
        assert_eq!(lyric_zoom(1, 3.0, 1.0, 3.0), 1.1);
        assert_eq!(lyric_zoom(1, 4.0, 1.0, 3.0), 1.1);
    }

    #[test]
    fn note_grid_crop_uses_semitone_rows_and_stitches_the_octave_seam() {
        let lower_c_source = vocal_grid_source_y(1.0, 256.0);
        let seam = 245.3 / (256.0 / 12.0);
        let b_to_c_semitone = source_y_b_to_seam(seam, 11, 245.3, 256.0 / 12.0);
        let seam_to_c = source_y_seam_to_c(seam, 11, 245.3, 256.0 / 12.0);
        let octave_seam = source_y_seam_to_c(12.0, 11, 245.3, 256.0 / 12.0);
        assert!((lower_c_source - 223.96667).abs() < 0.001);
        assert!(b_to_c_semitone.abs() < 0.001);
        assert!((seam_to_c - 256.0).abs() < 0.001);
        assert!((octave_seam - 245.3).abs() < 0.001);
    }
}

fn singer_scores(theme: &mut Theme, app: &App, game: &Performance) {
    if app.inputs.is_empty() {
        return;
    }
    let primary = match &game.chart {
        Chart::Vocals(voice) => Some(voice),
        _ => None,
    };
    for (index, voice) in primary
        .into_iter()
        .chain(&game.other_singers)
        .take(8)
        .enumerate()
    {
        let activity = voice.activity();
        if activity == 0.0 {
            continue;
        }
        let color = Color {
            a: activity,
            ..singer_color(index)
        };
        // LayoutSinger::drawScore places each vocal track in its own score
        // band: the primary track is anchored from the top, duet partners
        // from the center. Its right() dimensions are margins from screen
        // edges, while Theme::draw takes the center of the texture.
        let height = 0.05;
        let width = height * theme.aspect("sing_pbox.svg");
        let badge_right = 0.15;
        let x = badge_right - width * 0.5;
        let y = if index == 0 {
            -bottom() + 0.025 + height * 0.5
        } else {
            0.025 + 0.05 * (index - 1) as f32
        };
        theme.draw("sing_pbox.svg", x, y, width, Some(height), color);
        theme.text(
            "sing_score_text.svg",
            &format!("{:04}", (voice.score * 10_000.0) as u32),
            Some((0.05, y)),
        );
        if let Some((rank, fade)) = voice.phrase_rank(game.time) {
            let rank_color = Color {
                a: (fade * 2.0).min(1.0),
                ..color
            };
            theme.label_scaled(
                "sing_score_text.svg",
                rank,
                (x + width, y + 0.05),
                3.0 / (2.0 + fade),
                rank_color,
            );
        }
    }
}

fn singer_color(index: usize) -> Color {
    microphone_tint(
        crate::audio_devices::MICROPHONE_COLORS
            [index % crate::audio_devices::MICROPHONE_COLORS.len()],
    )
}

fn results(theme: &mut Theme, app: &App) {
    let vertical_offset = (0.8 - 2.0 * app.entered.elapsed().as_secs_f32()).max(0.0);
    theme.background_offset("score_window.svg", WHITE, vertical_offset);
    let scores = app.all_scores();
    let rank = if let Some(winner) = scores.first() {
        let thresholds = match winner.mode {
            Mode::Vocals => [
                "Hit singer",
                "Lead singer",
                "Rising star",
                "Amateur",
                "Tone deaf",
            ],
            Mode::Dance => ["Maniac", "Hoofer", "Rising star", "Amateur", "Loser"],
            _ => ["Virtuoso", "Rocker", "Rising star", "Amateur", "Tone deaf"],
        };
        match winner.score {
            8001.. => thresholds[0],
            6001..=8000 => thresholds[1],
            4001..=6000 => thresholds[2],
            2001..=4000 => thresholds[3],
            _ => thresholds[4],
        }
    } else {
        "No player!"
    };
    let count = scores.len().min(9) as f32;
    for (index, player) in scores.iter().take(9).enumerate() {
        let spacing = 0.1 + 0.1 / count;
        let x = spacing * (index as f32 + 0.5 - count * 0.5);
        let height = 0.09 / theme.aspect("score_bar_bg.svg");
        let tint = match player.mode {
            Mode::Vocals => singer_color(index),
            Mode::Bass => Color::new(0.5, 0.3, 0.1, 1.0),
            Mode::Drums => Color::new(0.1, 0.1, 0.1, 1.0),
            _ => RED,
        };
        theme.draw(
            "score_bar_bg.svg",
            x,
            0.20 - height * 0.5 + vertical_offset,
            0.09,
            Some(height),
            tint,
        );
        if let Some(fill) = theme.asset("score_bar_fg.svg") {
            let ratio = (player.score as f32 / 10_000.0).clamp(0.0, 1.0);
            picture_region(
                &fill,
                Rect::new(
                    x - 0.045,
                    0.20 - height * ratio + vertical_offset,
                    0.09,
                    height * ratio,
                ),
                tint,
                Some(Rect::new(
                    0.0,
                    fill.height() * (1.0 - ratio),
                    fill.width(),
                    fill.height() * ratio,
                )),
                false,
            );
        }
        theme.text(
            "score_txt.svg",
            &player.score.to_string(),
            Some((x, 0.26 + vertical_offset)),
        );
        theme.text(
            "score_txt.svg",
            &player.track,
            Some((x, 0.22 + vertical_offset)),
        );
    }
    theme.label("score_rank.svg", rank, Some((0.0, vertical_offset)));
    logo(theme, app);
}

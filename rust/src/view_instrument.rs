//! Instrument highway rendering, kept separate from menu and vocal drawing.

use crate::desktop::prelude::*;

use crate::performance::{Mode, Performance};
use crate::theme::{Theme, bottom, picture, picture_region, screen_point};
use performous::gameplay::{dance, guitar};

const DANCE_PAST: f32 = -0.3;
const DANCE_FUTURE: f32 = 2.0;
const GUITAR_PAST: f32 = -0.2;
const GUITAR_FUTURE: f32 = 1.5;

/// Draw the atlas lane selected by `panel` at the given normalized position.
pub fn arrow(texture: &Texture2D, panel: usize, x: f32, y: f32, size: f32, color: Color) {
    let panel_width = texture.width() / 8.0;
    picture_region(
        texture,
        Rect::new(x - size * 0.5, y - size * 0.5, size, size),
        color,
        Some(Rect::new(
            (panel % 8) as f32 * panel_width,
            0.0,
            panel_width,
            texture.height(),
        )),
        false,
    );
}

pub fn dance(
    theme: &mut Theme,
    game: &Performance,
    engine: &dance::DanceEngine<crate::performance::Feedback>,
    center_x: f32,
    width: f32,
) {
    let width = width.clamp(0.05, 0.5);
    let (panel_map, panels) = dance_panel_map(&game.track_name);
    let panel_width = width / panels as f32;
    let panel_x = |panel: usize| {
        let mapped = panel_map.get(panel).copied().unwrap_or(-1) as f32;
        center_x + (mapped + 0.5 - panels as f32 * 0.5) * panel_width
    };
    let head_size = (width * 0.8 / panels as f32).clamp(0.035, 0.2);
    let cursor_y = -bottom() + 0.13;
    let time_y = |time: f64| {
        cursor_y + ((time - game.chart_time) as f32 * 0.52 / (DANCE_FUTURE - DANCE_PAST))
    };

    // Beat lanes are projected on the same vertical time scale as the arrows.
    if let Some(beat) = theme.asset("dancebeat.svg") {
        let left = center_x - width * 0.5;
        for &time in &game.song.beats {
            let delta = time - game.chart_time;
            if delta < f64::from(DANCE_PAST) || delta > f64::from(DANCE_FUTURE) {
                continue;
            }
            let y = time_y(time);
            let alpha = (1.0 - delta as f32 / DANCE_FUTURE)
                .clamp(0.0, 1.0)
                .powf(0.8);
            picture(
                &beat,
                Rect::new(left, y - 0.0015, width, 0.003),
                Color::new(1.0, 1.0, 1.0, alpha * 0.65),
            );
        }
    }

    if let Some(cursor) = theme.asset("arrows_cursor.svg") {
        for panel in 0..panels {
            let tint = if engine.pressed(panel) {
                Color::new(1.0, 1.0, 0.58, 1.0)
            } else {
                WHITE
            };
            arrow(&cursor, panel, panel_x(panel), cursor_y, head_size, tint);
        }
    }

    let arrows = theme.asset("arrows.svg");
    let holds = theme.asset("arrows_hold.svg");
    let mine = theme.asset("mine.svg");
    for played in engine.notes() {
        let note = &played.note;
        if note.begin - game.chart_time > f64::from(DANCE_FUTURE)
            || note.end - game.chart_time < f64::from(DANCE_PAST)
            || note.panel >= panels
        {
            continue;
        }
        let depth = ((note.begin - game.chart_time - f64::from(DANCE_PAST))
            / f64::from(DANCE_FUTURE - DANCE_PAST))
        .clamp(0.0, 1.0) as f32;
        let x =
            panel_x(note.panel) + crate::desktop::render::world_z_disparity_pixels(-0.5 * depth);
        let mut begin_y = time_y(note.begin);
        let mut end_y = time_y(note.end);
        if played.is_hit && played.release_time.is_none() && note.end > note.begin {
            begin_y = begin_y.min(cursor_y);
            end_y = end_y.min(cursor_y);
        }
        if let Some(release) = played.release_time {
            begin_y = time_y(release);
        }
        let tint = if played.is_hit {
            Color::new(0.82, 1.0, 0.82, 1.0)
        } else {
            let alpha = (1.0 - (note.begin - game.chart_time) as f32 / DANCE_FUTURE)
                .clamp(0.0, 1.0)
                .powf(0.8);
            Color::new(1.0, 1.0, 1.0, alpha)
        };

        if end_y - begin_y > head_size * 0.8 {
            if note.kind == dance::NoteType::Mine {
                if let Some(texture) = &mine {
                    picture(
                        texture,
                        Rect::new(
                            x - head_size * 0.5,
                            begin_y - head_size * 0.5,
                            head_size,
                            head_size,
                        ),
                        tint,
                    );
                }
            } else if let Some(texture) = &holds {
                let lane_width = texture.width() / 8.0;
                let slice_height = texture.height() / 3.0;
                let lane_x = (note.panel % 8) as f32 * lane_width;
                let cap_height = head_size * 0.5;
                let body_height = (end_y - begin_y - cap_height).max(0.0);
                picture_region(
                    texture,
                    Rect::new(
                        x - head_size * 0.5,
                        begin_y - cap_height * 0.5,
                        head_size,
                        cap_height,
                    ),
                    tint,
                    Some(Rect::new(lane_x, 0.0, lane_width, slice_height)),
                    false,
                );
                if body_height > 0.0 {
                    picture_region(
                        texture,
                        Rect::new(
                            x - head_size * 0.5,
                            begin_y + body_height * 0.5,
                            head_size,
                            body_height,
                        ),
                        tint,
                        Some(Rect::new(lane_x, slice_height, lane_width, slice_height)),
                        false,
                    );
                }
                picture_region(
                    texture,
                    Rect::new(
                        x - head_size * 0.5,
                        end_y - cap_height * 0.5,
                        head_size,
                        cap_height,
                    ),
                    tint,
                    Some(Rect::new(
                        lane_x,
                        slice_height * 2.0,
                        lane_width,
                        slice_height,
                    )),
                    false,
                );
            }
        } else if note.kind == dance::NoteType::Mine {
            if let Some(texture) = &mine {
                picture(
                    texture,
                    Rect::new(
                        x - head_size * 0.5,
                        begin_y - head_size * 0.5,
                        head_size,
                        head_size,
                    ),
                    tint,
                );
            }
        } else if let Some(texture) = &arrows {
            arrow(texture, note.panel, x, begin_y, head_size, tint);
        }
    }

    theme.text(
        "sing_score_text.svg",
        &game.score().to_string(),
        Some((center_x + width * 0.58, cursor_y)),
    );
    theme.text(
        "sing_timetxt.svg",
        &format!("{}/{}", engine.streak(), engine.longest_streak()),
        Some((center_x + width * 0.58, cursor_y + 0.04)),
    );
}

fn dance_panel_map(track: &str) -> (&'static [i8], usize) {
    const MAP_4: &[i8] = &[0, 1, 2, 3];
    const MAP_5: &[i8] = &[0, 1, 3, 4, 2];
    const MAP_6: &[i8] = &[0, 2, 3, 5, 1, 4];
    const MAP_7: &[i8] = &[0, 2, 4, 6, 1, 5, 3];
    const MAP_8: &[i8] = &[0, 3, 4, 7, 1, 6, 2, 5];
    const MAP_10: &[i8] = &[0, 3, 4, 7, 1, 6, 2, 5, -1, -1];
    match track {
        "dance-single" => (MAP_4, 4),
        "dance-double" | "dance-couple" => (MAP_8, 8),
        "dance-solo" => (MAP_6, 6),
        "pump-single" | "ez2-single" | "para-single" => (MAP_5, 5),
        "pump-double" | "pump-couple" | "ez2-double" => (MAP_10, 10),
        "ez2-real" => (MAP_7, 7),
        _ => (MAP_4, 4),
    }
}

pub fn guitar(
    theme: &mut Theme,
    game: &Performance,
    engine: &guitar::GuitarEngine<crate::performance::Feedback>,
    center_x: f32,
    width: f32,
) {
    let width = width.clamp(0.05, 0.5);
    let drums = game.mode == Mode::Drums;
    let cursor_y = bottom() - 0.035;
    let top_y = -bottom() + 0.035;
    let place = |lane: usize, time: f64| {
        let depth = ((time - game.chart_time - f64::from(GUITAR_PAST))
            / f64::from(GUITAR_FUTURE - GUITAR_PAST))
        .clamp(0.0, 1.0) as f32;
        let board_width = width * (1.0 - 0.68 * depth);
        let center = center_x
            + ((lane as f32 + 0.5) / 5.0 - 0.5) * board_width
            + crate::desktop::render::world_z_disparity_pixels(-0.5 * depth);
        (
            center,
            cursor_y + (top_y - cursor_y) * depth,
            board_width * 0.16,
            board_width,
        )
    };
    let neck_name = match game.mode {
        Mode::Drums => "drumneck.svg",
        Mode::Bass => "bassneck.svg",
        _ => "guitarneck.svg",
    };
    if let Some(texture) = theme.asset(neck_name) {
        let near_left = center_x - width * 0.5;
        let near_right = center_x + width * 0.5;
        let far_width = width * 0.36;
        let far_offset = crate::desktop::render::world_z_disparity_pixels(-0.5);
        let near_offset = crate::desktop::render::world_z_disparity_pixels(0.0);
        let vertices = [
            (
                screen_point(center_x - far_width * 0.5, top_y) + vec2(far_offset, 0.0),
                vec2(0.0, 0.0),
            ),
            (
                screen_point(center_x + far_width * 0.5, top_y) + vec2(far_offset, 0.0),
                vec2(1.0, 0.0),
            ),
            (
                screen_point(near_left, cursor_y) + vec2(near_offset, 0.0),
                vec2(0.0, 1.0),
            ),
            (
                screen_point(near_right, cursor_y) + vec2(near_offset, 0.0),
                vec2(1.0, 1.0),
            ),
        ];
        draw_mesh(&Mesh {
            vertices: vertices
                .into_iter()
                .map(|(point, uv)| Vertex {
                    position: vec3(point.x, point.y, 0.0),
                    uv,
                    color: WHITE.into(),
                    normal: vec4(0.0, 0.0, 1.0, 0.0),
                })
                .collect(),
            indices: vec![0, 1, 2, 1, 3, 2],
            texture: Some(texture),
        });
    }

    // Beat bars and lane lines follow the same trapezoid as the fretboard texture.
    for lane in 1..5 {
        let (near_x, _, _, _) = place(lane, game.chart_time);
        let (far_x, far_y, _, _) = place(lane, game.chart_time + f64::from(GUITAR_FUTURE));
        let near = screen_point(near_x, cursor_y);
        let far = screen_point(far_x, far_y);
        draw_line(
            near.x,
            near.y,
            far.x,
            far.y,
            1.0,
            Color::new(1.0, 1.0, 1.0, 0.18),
        );
    }
    for &beat in &game.song.beats {
        let delta = beat - game.chart_time;
        if !(f64::from(GUITAR_PAST)..=f64::from(GUITAR_FUTURE)).contains(&delta) {
            continue;
        }
        let (_, y, _, board_width) = place(0, beat);
        let left = screen_point(center_x - board_width * 0.5, y);
        let right = screen_point(center_x + board_width * 0.5, y);
        let alpha = (1.0 - delta as f32 / GUITAR_FUTURE)
            .clamp(0.0, 1.0)
            .powf(0.8);
        draw_line(
            left.x,
            left.y,
            right.x,
            right.y,
            1.0,
            Color::new(0.8, 0.8, 0.8, alpha * 0.45),
        );
    }

    let fret_colors = [GREEN, RED, YELLOW, BLUE, ORANGE];
    let active_fill = engine
        .drumfill_index()
        .and_then(|index| engine.drumfills().get(index));
    if drums
        && let Some(fill) =
            active_fill.filter(|fill| fill.begin - game.chart_time <= f64::from(GUITAR_FUTURE))
    {
        let end_time = fill.end.min(game.chart_time + f64::from(GUITAR_FUTURE));
        for (lane, color) in fret_colors.iter().copied().enumerate().skip(1) {
            let (x, y1, size, _) = place(lane, fill.begin);
            let (_, y2, _, _) = place(lane, end_time);
            let a = screen_point(x, y1);
            let b = screen_point(x, y2);
            draw_line(a.x, a.y, b.x, b.y, size * screen_width() * 0.48, color);
        }
    }
    let mut chords: Vec<_> = engine
        .chords()
        .iter()
        .filter(|chord| chord.end >= game.chart_time + f64::from(GUITAR_PAST))
        .filter(|chord| chord.begin < game.chart_time + f64::from(GUITAR_FUTURE))
        .collect();
    chords.reverse();
    for chord in chords {
        if active_fill.is_some_and(|fill| {
            chord.begin >= fill.begin - guitar::MAX_TOLERANCE
                && chord.begin <= fill.end + guitar::MAX_TOLERANCE
        }) {
            continue;
        }
        for (lane, present) in chord.frets.iter().enumerate() {
            if !present {
                continue;
            }
            if drums && lane == 0 && chord.status > 0 {
                continue;
            }
            let (x, note_y, size, board_width) = place(lane, chord.begin);
            let y = if !drums && chord.status > 0 {
                cursor_y
            } else {
                note_y
            };
            let mut color = if chord.played_frets[lane] || (!drums && chord.status > 0) {
                Color::new(1.0, 1.0, 1.0, 0.55)
            } else {
                fret_colors[lane]
            };
            if engine
                .solos()
                .iter()
                .any(|solo| chord.begin >= solo.begin && chord.begin <= solo.end)
            {
                color = Color::new(0.2, 0.9, 0.2, color.a);
            }
            let starpower = engine.starpower_level().clamp(0.0, 1.0).sqrt().sqrt() as f32;
            color.r = 0.5 * starpower + color.r * (1.0 - starpower);
            color.g = 0.5 * starpower + color.g * (1.0 - starpower);
            color.b = 1.0 * starpower + color.b * (1.0 - starpower);
            if drums && lane == 0 {
                let left = screen_point(center_x - board_width * 0.5, y);
                let right = screen_point(center_x + board_width * 0.5, y);
                draw_line(left.x, left.y, right.x, right.y, 5.0, color);
                continue;
            }
            if !drums && chord.end > chord.begin + 0.2 {
                let (end_x, end_y, _, _) = place(lane, chord.end);
                let a = screen_point(x, y);
                let b = screen_point(end_x, end_y);
                draw_line(a.x, a.y, b.x, b.y, size * screen_width() * 0.3, color);
            }
            let is_tap = if drums {
                chord.cymbals[lane]
            } else {
                chord.tappable
            };
            theme.draw(
                if is_tap { "tap.svg" } else { "button.svg" },
                x,
                y,
                size,
                Some(size * 0.47),
                color,
            );
        }
    }

    for (lane, color) in fret_colors.into_iter().enumerate() {
        if drums && lane == 0 {
            let left = screen_point(center_x - width * 0.5, cursor_y);
            let right = screen_point(center_x + width * 0.5, cursor_y);
            draw_line(left.x, left.y, right.x, right.y, 4.0, color);
            continue;
        }
        let (x, _, size, _) = place(lane, game.chart_time);
        theme.draw("button.svg", x, cursor_y, size, Some(size * 0.47), color);
        let flame = if drums {
            engine.events().iter().any(|event| {
                (game.chart_time - event.time).abs() <= 0.2 && event.fret == lane as i8
            })
        } else {
            game.frets[lane]
        };
        if flame {
            theme.draw("flame.svg", x, cursor_y - 0.02, size, Some(size), WHITE);
        }
    }
    theme.text(
        "sing_score_text.svg",
        &format!("{:04}", game.score()),
        Some((center_x + width * 0.58, cursor_y - 0.05)),
    );
    theme.text(
        "sing_timetxt.svg",
        &format!("{}x", (engine.streak() / 10 + 1).clamp(1, 4)),
        Some((center_x + width * 0.58, cursor_y - 0.01)),
    );
}

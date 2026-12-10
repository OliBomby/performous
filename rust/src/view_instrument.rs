//! Instrument highway rendering, kept separate from menu and vocal drawing.

use crate::desktop::prelude::*;

use crate::performance::{Mode, Performance};
use crate::theme::{Theme, bottom, picture, picture_region, screen_point};
use performous::gameplay::{dance, guitar};

const DANCE_PAST: f32 = -0.3;
const DANCE_FUTURE: f32 = 2.0;
const GUITAR_PAST: f32 = -0.2;
const GUITAR_FUTURE: f32 = 1.5;
const GUITAR_ANGLE: f32 = 1.4;
const GUITAR_Z0: f32 = 1.5;

#[derive(Clone, Copy)]
struct GuitarProjectionPoint {
    x: f32,
    y: f32,
    z: f32,
}

fn dance_project_y(delta: f32, track_width: f32, screen_top: f32) -> f32 {
    let scale = track_width / 8.0;
    screen_top + (delta - DANCE_PAST) * 12.0 * scale / (DANCE_FUTURE - DANCE_PAST)
}

fn guitar_project(
    center_x: f32,
    neck_width: f32,
    local_x: f32,
    delta: f32,
    aspect: f32,
) -> (GuitarProjectionPoint, f32, f32) {
    let time_y = -25.0 * (delta - GUITAR_PAST) / (GUITAR_FUTURE - GUITAR_PAST);
    let model_scale = neck_width / 5.0;
    let z = time_y * GUITAR_ANGLE.sin() * model_scale;
    let perspective = GUITAR_Z0 / (GUITAR_Z0 - z).max(0.01);
    let view_offset = center_x * 0.75;
    let eye_offset = center_x - view_offset;
    let point = GuitarProjectionPoint {
        x: (local_x * model_scale + eye_offset) * perspective + view_offset,
        y: (aspect * 0.5 + time_y * GUITAR_ANGLE.cos() * model_scale) * perspective,
        z,
    };
    (point, perspective, z)
}

fn guitar_neck_half_width(drums: bool) -> f32 {
    if drums { 2.0 } else { 2.5 }
}

fn guitar_screen_point(point: GuitarProjectionPoint) -> Vec2 {
    screen_point(point.x, point.y)
        + vec2(
            crate::desktop::render::world_z_disparity_pixels(point.z),
            0.0,
        )
}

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
    // C++ packs every dance track into the same eight-unit local grid. Tracks
    // with fewer panels therefore occupy only the center of the highway.
    let panel_width = width / 8.0;
    let panel_x = |panel: usize| {
        let mapped = panel_map.get(panel).copied().unwrap_or(-1) as f32;
        center_x + (mapped + 0.5 - panels as f32 * 0.5) * panel_width
    };
    let head_size = width * 0.8 / 8.0;
    let screen_top = -bottom();
    let cursor_y = dance_project_y(0.0, width, screen_top);
    let time_y = |time: f64| dance_project_y((time - game.chart_time) as f32, width, screen_top);

    // Beat lanes are projected on the same vertical time scale as the arrows.
    if let Some(beat) = theme.asset("dancebeat.svg") {
        let track_width = width * panels as f32 / 8.0;
        let left = center_x - track_width * 0.5;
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
                Rect::new(left, y - 0.0015, track_width, 0.003),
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
        // Dance geometry in the source is translated and scaled in the XY
        // plane only, so it remains on the zero-disparity screen plane.
        let x = panel_x(note.panel);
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

#[cfg(test)]
mod projection_tests {
    use super::*;

    #[test]
    fn dance_time_matches_eight_unit_source_projection() {
        let top = -0.28;
        assert!((dance_project_y(DANCE_PAST, 0.5, top) - top).abs() < 1e-6);
        assert!((dance_project_y(0.0, 0.5, top) - (top + 0.097_826_09)).abs() < 1e-6);
        assert!((dance_project_y(DANCE_FUTURE, 0.5, top) - (top + 0.75)).abs() < 1e-6);
    }

    #[test]
    fn guitar_projection_matches_rotated_fretboard_perspective() {
        let near_left = guitar_project(0.0, 0.5, -2.5, GUITAR_PAST, 0.5625);
        let near_right = guitar_project(0.0, 0.5, 2.5, GUITAR_PAST, 0.5625);
        let far_left = guitar_project(0.0, 0.5, -2.5, GUITAR_FUTURE, 0.5625);
        let far_right = guitar_project(0.0, 0.5, 2.5, GUITAR_FUTURE, 0.5625);
        assert!((near_left.0.z).abs() < f32::EPSILON);
        assert!((near_left.0.x + near_right.0.x).abs() < 1e-6);
        assert!(far_left.0.z < 0.0 && far_left.1 < 1.0);
        assert!((far_right.0.x - far_left.0.x) < (near_right.0.x - near_left.0.x));
    }

    #[test]
    fn drum_neck_uses_the_narrower_source_mesh() {
        assert_eq!(guitar_neck_half_width(true), 2.0);
        assert_eq!(guitar_neck_half_width(false), 2.5);
    }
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
    let aspect = screen_height() / screen_width().max(1.0);
    let cursor_y = guitar_project(center_x, width, 0.0, 0.0, aspect).0.y;
    let place = |lane: usize, time: f64| {
        let lane_x = lane as f32 - if drums { 2.5 } else { 2.0 };
        let (point, perspective, depth) = guitar_project(
            center_x,
            width,
            lane_x,
            (time - game.chart_time) as f32,
            aspect,
        );
        (
            point.x
                + crate::desktop::render::world_z_disparity_pixels(depth) / screen_width().max(1.0),
            point.y,
            width * 0.2 * perspective,
            width * perspective,
        )
    };
    let neck_name = match game.mode {
        Mode::Drums => "drumneck.svg",
        Mode::Bass => "bassneck.svg",
        _ => "guitarneck.svg",
    };
    if let Some(texture) = theme.asset(neck_name) {
        // The original neck is a rotated plane with a perspective camera,
        // rather than a trapezoid fitted to two arbitrary screen points.
        let half_width = guitar_neck_half_width(drums);
        let (left_near, _, _) = guitar_project(center_x, width, -half_width, GUITAR_PAST, aspect);
        let (right_near, _, _) = guitar_project(center_x, width, half_width, GUITAR_PAST, aspect);
        let (left_far, _, _) = guitar_project(center_x, width, -half_width, GUITAR_FUTURE, aspect);
        let (right_far, _, _) = guitar_project(center_x, width, half_width, GUITAR_FUTURE, aspect);
        let vertices = [
            (guitar_screen_point(left_far), vec2(0.0, 0.0)),
            (guitar_screen_point(right_far), vec2(1.0, 0.0)),
            (guitar_screen_point(left_near), vec2(0.0, 1.0)),
            (guitar_screen_point(right_near), vec2(1.0, 1.0)),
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

    // Beat bars and lane lines follow the projected fretboard plane.
    for lane in 1..5 {
        let (near_x, near_y, _, _) = place(lane, game.chart_time);
        let (far_x, far_y, _, _) = place(lane, game.chart_time + f64::from(GUITAR_FUTURE));
        let near = screen_point(near_x, near_y);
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
        let (left_x, _, _) = guitar_project(
            center_x,
            width,
            -2.5,
            (beat - game.chart_time) as f32,
            aspect,
        );
        let (right_x, _, _) = guitar_project(
            center_x,
            width,
            2.5,
            (beat - game.chart_time) as f32,
            aspect,
        );
        let left = guitar_screen_point(left_x);
        let right = guitar_screen_point(right_x);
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
            let (x, note_y, size, _) = place(lane, chord.begin);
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
                let delta = (chord.begin - game.chart_time) as f32;
                let (left_point, _, _) = guitar_project(center_x, width, -2.5, delta, aspect);
                let (right_point, _, _) = guitar_project(center_x, width, 2.5, delta, aspect);
                let left = guitar_screen_point(left_point);
                let right = guitar_screen_point(right_point);
                draw_line(left.x, left.y, right.x, right.y, 5.0, color);
                continue;
            }
            if !drums && chord.end > chord.begin + 0.2 {
                let end_time = chord.end.min(game.chart_time + f64::from(GUITAR_FUTURE));
                let (end_x, end_y, _, _) = place(lane, end_time);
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
            let (left_point, _, _) = guitar_project(center_x, width, -2.5, 0.0, aspect);
            let (right_point, _, _) = guitar_project(center_x, width, 2.5, 0.0, aspect);
            let left = guitar_screen_point(left_point);
            let right = guitar_screen_point(right_point);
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

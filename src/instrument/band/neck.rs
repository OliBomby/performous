//! Draw in the same order as the animated reads. In particular, sustain
//! tails sample the live audio clock individually and use the platform
//! random sequence shared with whammy and miss sounds.
use super::BandSession;
use crate::guitar::{
    bar,
    ffi::{RenderedFret, TailRow, Tint},
    fill_strip, fret_color, fret_x, fret_y, tail, tail_strip,
};
use crate::instrument::ffi::{NeckPainter, NeckScene, Vertex};
use std::pin::Pin;

#[derive(Default)]
pub(super) struct Buffers {
    visible: Vec<RenderedFret>,
    strip: Vec<TailRow>,
    vertices: Vec<Vertex>,
}

fn pads(drums: bool) -> std::ops::Range<u32> {
    u32::from(drums)..5
}

// Unlike the cursor and notes, the drum fill is never mirrored.
fn fill_lane(fret: u32, drums: bool, rows: &[TailRow], vertices: &mut Vec<Vertex>) {
    tail_strip(
        fret_x(fret, drums, false),
        rows,
        fret_color(fret, drums),
        0.,
        vertices,
    );
}

impl BandSession {
    pub fn draw_neck(
        &mut self,
        scene: NeckScene,
        beats: &[f64],
        mut painter: Pin<&mut NeckPainter>,
    ) -> Result<(), cxx::Exception> {
        let NeckScene {
            time,
            joining,
            menu,
            lefty,
        } = scene;
        let drums = self.game.drums();
        let Buffers {
            visible,
            strip,
            vertices,
        } = &mut self.buffers;
        self.game.neck_strip(time, beats, vertices);
        painter.as_mut().board(vertices)?;

        if !menu {
            let level = self.effects.brightness(0);
            bar(0., 0.01, vertices);
            painter.as_mut().bar(
                Tint {
                    channels: [level, level, level, 1.],
                },
                vertices,
            )?;
            for fret in pads(drums) {
                let x = fret_x(fret, drums, lefty);
                let tap = self.effects.brightness(fret + u32::from(!drums));
                let color = self.game.fret_tint(fret, time);
                painter.as_mut().button(x, fret_y(0.), color, tap)?;
            }
        }

        painter.as_mut().begin_notes()?;
        let fill = self
            .effects
            .prepare_notes(&self.game, time, joining, visible);
        if fill.visible {
            fill_strip(fill.begin, fill.end, strip);
            for fret in pads(drums) {
                fill_lane(fret, drums, strip, vertices);
                painter.as_mut().fill(vertices)?;
            }
        }

        for note in visible {
            if note.kick {
                bar(note.begin, 0.015, vertices);
                painter.as_mut().bar(note.color, vertices)?;
                continue;
            }
            let x = fret_x(note.fret, drums, lefty);
            let head = &note.head;
            let scale = if head.sustain {
                let now = painter.as_mut().begin_tail(note.glow)?;
                tail(head, note.glow, now, note.whammy, strip);
                painter.shake(strip);
                tail_strip(x, strip, note.color, note.whammy, vertices);
                painter.as_mut().tail(vertices)?;
                1.
            } else {
                head.scale
            };
            painter.as_mut().head(x, head.y, scale, note.color)?;
            if note.cap > 0. {
                painter
                    .as_mut()
                    .cap(x, head.cap, note.cap_scale, note.cap)?;
            }
        }
        painter.as_mut().end_notes();

        for fret in 0..5 {
            let powered = !(drums && fret == 0) && self.game.starpower() > f64::from(0.01_f32);
            self.effects.flames(fret, drums, lefty, vertices);
            if !vertices.is_empty() {
                painter.as_mut().flames(powered, vertices)?;
            }
        }
        painter.as_mut().begin_meter()?;
        self.effects.meter(vertices);
        painter.meter(vertices)
    }
}

#[test]
fn drum_fill_starts_after_the_kick_and_keeps_left_to_right_pad_colors() {
    let mut strip = vec![];
    let mut vertices = vec![];
    fill_strip(0., 1., &mut strip);
    let mut centers = vec![];
    for fret in pads(true) {
        fill_lane(fret, true, &strip, &mut vertices);
        centers.push((vertices[0].position[0] + vertices[1].position[0]) * 0.5);
        assert_eq!(
            &vertices[0].color[..3],
            &fret_color(fret, true).channels[..3]
        );
    }
    assert_eq!(centers, [-1.5, -0.5, 0.5, 1.5]);
    assert_eq!(pads(false).len(), 5);
}

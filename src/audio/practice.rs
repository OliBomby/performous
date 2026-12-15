//! Practice meters follow input order. Reuse the same analysis buffer for
//! each microphone and draw the strongest pitch after the last meter.
use super::{
    Practice,
    ffi::{LevelMeter, PracticePainter, Window},
};
use crate::playback::Inputs;
use cxx::UniquePtr;
use std::pin::Pin;

#[derive(Default)]
pub struct PracticePanel {
    meters: Vec<UniquePtr<LevelMeter>>,
    frame: Practice,
}

pub fn practice_panel() -> Box<PracticePanel> {
    Box::default()
}

impl PracticePanel {
    pub fn add_meter(&mut self, meter: UniquePtr<LevelMeter>) {
        if !meter.is_null() {
            self.meters.push(meter);
        }
    }

    pub fn clear(&mut self) {
        self.meters.clear();
    }

    pub fn draw(
        &mut self,
        inputs: &Inputs,
        mut window: Pin<&mut Window>,
        mut painter: Pin<&mut PracticePainter>,
    ) -> Result<(), cxx::Exception> {
        painter.as_mut().glyph_area(false).fixed_height(0.03);
        painter.as_mut().glyph_area(true).fixed_height(0.09);
        let count = inputs.count().min(self.meters.len());
        let frame = &mut self.frame;
        for (index, meter) in self.meters[..count].iter_mut().enumerate() {
            inputs.mic(index).practice(index, frame);
            meter
                .pin_mut()
                .meter_area()
                .screen_bottom(0.)
                .left_at(frame.meter_left)
                .fixed_width(0.04);
            meter.pin_mut().level(window.as_mut(), frame.level)?;
            for (sharp, x, y) in frame.glyphs() {
                position(painter.as_mut().glyph_area(sharp), sharp, x, y);
                painter.as_mut().glyph(window.as_mut(), sharp)?;
            }
        }
        if count != 0 && frame.frequency > 0. {
            painter.caption(window, frame.caption().as_bytes())?;
        }
        Ok(())
    }
}

impl Practice {
    fn glyphs(&self) -> impl Iterator<Item = (bool, f32, f32)> + '_ {
        self.notes.iter().flat_map(|note| {
            std::iter::once((false, note.x, note.y))
                .chain(note.sharp.then_some((true, note.x, note.y)))
        })
    }
}

#[test]
fn sharp_is_painted_above_its_note_before_the_next_pitch() {
    use super::PracticeNote;
    let frame = Practice {
        notes: vec![
            PracticeNote {
                x: 0.1,
                y: 0.2,
                sharp: true,
            },
            PracticeNote {
                x: 0.3,
                y: 0.4,
                sharp: false,
            },
        ],
        ..Default::default()
    };
    assert_eq!(
        frame.glyphs().collect::<Vec<_>>(),
        [(false, 0.1, 0.2), (true, 0.1, 0.2), (false, 0.3, 0.4)]
    );
}

fn position(layout: &mut crate::textures::ffi::Layout, sharp: bool, x: f32, y: f32) {
    if sharp {
        layout.right_at(x);
    } else {
        layout.left_at(x);
    }
    layout.center(y);
}

#[test]
fn sharp_and_note_touch_at_opposite_edges() {
    let mut note = crate::textures::layout(0.5);
    let mut sharp = crate::textures::layout(0.3);
    note.fixed_height(0.03);
    sharp.fixed_height(0.09);
    position(&mut note, false, 0.125, -0.5);
    position(&mut sharp, true, 0.125, -0.5);
    assert_eq!(note.left(), 0.125);
    assert_eq!(sharp.right_edge(), note.left());
    assert_eq!(note.y, sharp.y);
}

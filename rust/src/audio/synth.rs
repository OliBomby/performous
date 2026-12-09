use std::f64::consts::TAU;

use crate::songs::{Note, NoteKind};

pub(super) struct GuideTone {
    notes: Vec<(f64, f64, i32)>,
    phase: f64,
}

impl GuideTone {
    pub fn new(notes: &[Note]) -> Self {
        Self {
            notes: notes
                .iter()
                .filter(|note| note.kind != NoteKind::Sleep)
                .map(|note| (note.begin, note.end, note.pitch))
                .collect(),
            phase: 0.0,
        }
    }

    pub fn sample(&mut self, time: f64, rate: u32) -> f32 {
        let i = self.notes.partition_point(|(_, end, _)| *end < time);
        let Some(&(_, _, key)) = self.notes.get(i).filter(|(start, _, _)| *start <= time) else {
            self.phase = 0.0;
            return 0.0;
        };
        let note = f64::from(key % 12);
        let balance = (note + 1.0) / 13.0;
        let frequency = 440.0 * 2.0_f64.powf((note + 48.0 - 69.0) / 12.0);
        let phase = self.phase;
        self.phase = (phase + TAU * frequency / f64::from(rate)) % TAU;
        (0.2 * (balance * phase.sin()
            + (2.0 * phase).sin()
            + (1.0 - balance) * (4.0 * phase).sin())) as f32
    }
}

//! Final results are shared by the score window and the player entry screen.
//! Keep the difficulty in the stored track and show its short label on the bar.
use super::ffi::{Award, Category, Entry, Placement};
use super::{History, active, award, bar};
use crate::input::ffi::DevType;
use crate::playback::Singers;
use crate::vocals::ffi::StarColor;
use std::cmp::Reverse;

#[derive(Default)]
pub struct Board {
    rows: Vec<Placement>,
    next: usize,
}

pub fn board() -> Box<Board> {
    Box::default()
}

impl Board {
    pub fn clear(&mut self) {
        self.rows.clear();
        self.next = 0;
    }

    pub fn collect(&mut self, singers: &mut Singers) {
        self.clear();
        for (score, color) in singers.finish() {
            self.singer(score, color);
        }
    }

    pub fn singer(&mut self, score: u32, color: StarColor) {
        if active(score, Category::Singing) {
            self.add(
                score,
                Category::Singing,
                "Vocals".into(),
                "vocals",
                StarColor { a: 1., ..color },
            );
        }
    }

    pub fn instrument(&mut self, score: u32, device: DevType, track: String, label: &str) {
        let category = match device {
            DevType::VOCALS => Category::Singing,
            DevType::DANCEPAD => Category::Dancing,
            _ => Category::Band,
        };
        if !active(score, category) {
            return;
        }
        let (r, g, b) = match label {
            "Drums" => (0.1, 0.1, 0.1),
            "Bass" => (0.5, 0.3, 0.1),
            _ => (1., 0., 0.),
        };
        self.add(score, category, track, label, StarColor { r, g, b, a: 1. });
    }

    fn add(
        &mut self,
        score: u32,
        category: Category,
        track: String,
        label: &str,
        color: StarColor,
    ) {
        self.rows.push(Placement {
            score,
            category,
            track,
            label: label.into(),
            color,
            text: score.to_string(),
            bar: Default::default(),
        });
    }

    pub fn rank(&mut self) -> Award {
        // A tie goes to the first performer in microphone / join order.
        self.rows.sort_by_key(|row| Reverse(row.score));
        let count = self.rows.len();
        for (index, row) in self.rows.iter_mut().enumerate() {
            row.bar = bar(row.score, index, count);
        }
        award(self.rows.first().map(|row| (row.category, row.score)))
    }

    pub fn rows(&self) -> &[Placement] {
        &self.rows[self.next..]
    }

    pub fn advance(&mut self) {
        if self.next < self.rows.len() {
            self.next += 1;
        }
    }
}

impl Placement {
    pub fn eligible(
        &self,
        history: &History,
        song: u32,
        level: u16,
        minimum: u32,
    ) -> Result<bool, String> {
        history.qualifies(self.score, song, level, &self.track, minimum)
    }

    /// Check the cutoff again at entry time. An earlier player may have
    /// taken the last qualifying place since the results were displayed.
    pub fn record(
        &self,
        history: &mut History,
        player: u32,
        song: u32,
        level: u16,
        minimum: u32,
    ) -> Result<(), String> {
        use std::time::{SystemTime, UNIX_EPOCH};
        let timestamp = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(age) => age.as_secs() as i64,
            Err(error) => -(error.duration().as_secs() as i64),
        };
        history.insert(
            Entry {
                player,
                song,
                level,
                timestamp,
                track: self.track.clone(),
                score: self.score,
            },
            minimum,
        )
    }
}

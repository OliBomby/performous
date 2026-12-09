//! Dance chart timing, scoring, stops, holds, and combo tracking.

use std::cmp::Ordering;

pub const MAX_PANELS: usize = 10;

/// Chart note kinds relevant to dance scoring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteType {
    Freestyle,
    #[default]
    Normal,
    Golden,
    GoldenRap,
    Slide,
    Sleep,
    Rap,
    Tap,
    Mine,
    HoldBegin,
    HoldEnd,
    Roll,
    Lift,
}

/// Minimal immutable chart note data consumed by [`DanceEngine`].
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub begin: f64,
    pub end: f64,
    /// Panel index, corresponding to the source chart's note value.
    pub panel: usize,
    pub kind: NoteType,
}

impl Note {
    pub fn new(begin: f64, end: f64, panel: usize, kind: NoteType) -> Self {
        Self {
            begin,
            end,
            panel,
            kind,
        }
    }
}

impl TryFrom<&crate::songs::Note> for Note {
    type Error = std::num::TryFromIntError;

    fn try_from(note: &crate::songs::Note) -> Result<Self, Self::Error> {
        Ok(Self {
            begin: note.begin,
            end: note.end,
            panel: usize::try_from(note.pitch)?,
            kind: NoteType::from(note.kind),
        })
    }
}

pub fn notes_from_song_track(
    track: &crate::songs::Track,
) -> Result<Vec<Note>, std::num::TryFromIntError> {
    track.notes.iter().map(Note::try_from).collect()
}

impl From<crate::songs::NoteKind> for NoteType {
    fn from(kind: crate::songs::NoteKind) -> Self {
        use crate::songs::NoteKind as K;
        match kind {
            K::Normal => Self::Normal,
            K::Golden => Self::Golden,
            K::Rap => Self::Rap,
            K::GoldenRap => Self::GoldenRap,
            K::Freestyle => Self::Freestyle,
            K::Sleep => Self::Sleep,
            K::Tap => Self::Tap,
            K::HoldBegin => Self::HoldBegin,
            K::HoldEnd => Self::HoldEnd,
            K::Roll => Self::Roll,
            K::Mine => Self::Mine,
            K::Lift => Self::Lift,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DanceNote {
    pub note: Note,
    pub release_time: Option<f64>,
    pub error: f64,
    pub score: i32,
    pub is_hit: bool,
}

impl DanceNote {
    fn new(note: Note) -> Self {
        Self {
            note,
            release_time: None,
            error: f64::NAN,
            score: 0,
            is_hit: false,
        }
    }
}

/// Notifications for UI and audio effects.
pub trait Listener {
    fn on_stop(&mut self) {}
    fn on_big_streak(&mut self, _streak: i32) {}
    fn on_note_passed(&mut self, _time: f64) {}
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Settings {
    pub miss_penalty: bool,
}

/// Dance rules and score state, independent of rendering and audio.
pub struct DanceEngine<L> {
    pub settings: Settings,
    listener: L,
    stops: Vec<(f64, f64)>,
    notes: Vec<DanceNote>,
    next_note: usize,
    active_notes: [Option<usize>; MAX_PANELS],
    pressed: [bool; MAX_PANELS],
    inside_stop: bool,
    score: f64,
    score_factor: f64,
    streak: i32,
    longest_streak: i32,
    big_streak: i32,
}

impl<L: Listener> DanceEngine<L> {
    pub const MAX_TOLERANCE: f64 = 0.15;

    pub fn new(listener: L, stops: Vec<(f64, f64)>) -> Self {
        Self {
            settings: Settings::default(),
            listener,
            stops,
            notes: Vec::new(),
            next_note: 0,
            active_notes: [None; MAX_PANELS],
            pressed: [false; MAX_PANELS],
            inside_stop: false,
            score: 0.0,
            score_factor: 1.0,
            streak: 0,
            longest_streak: 0,
            big_streak: 0,
        }
    }

    pub fn points(error: f64) -> f64 {
        let accuracy = Self::accuracy(error);
        if accuracy > 0.90 {
            50.0
        } else if accuracy > 0.80 {
            40.0
        } else if accuracy > 0.70 {
            30.0
        } else if accuracy > 0.60 {
            20.0
        } else if accuracy > 0.40 {
            15.0
        } else if accuracy > 0.20 {
            10.0
        } else {
            5.0
        }
    }

    pub fn accuracy(error: f64) -> f64 {
        1.0 - error.abs() / Self::MAX_TOLERANCE
    }

    pub fn set_notes(&mut self, notes: Vec<Note>) {
        self.notes = notes.into_iter().map(DanceNote::new).collect();
        self.notes.sort_by(|a, b| {
            a.note
                .end
                .partial_cmp(&b.note.end)
                .unwrap_or(Ordering::Equal)
        });
        self.next_note = 0;
        self.active_notes = [None; MAX_PANELS];
        self.score_factor = if self.notes.is_empty() {
            1.0
        } else {
            10000.0 / (50.0 * self.notes.len() as f64)
        };
    }

    pub fn reset_score(&mut self) {
        self.score = 0.0;
        self.streak = 0;
        self.longest_streak = 0;
        self.big_streak = 0;
    }

    /// Convert song time to chart time and account for stops before scoring passed notes.
    pub fn begin_frame(&mut self, mut time: f64) -> f64 {
        let mut outside_stop = true;
        for &(start, duration) in &self.stops {
            if start >= time {
                break;
            }
            if time < start + duration {
                time = start;
                if !self.inside_stop {
                    self.listener.on_stop();
                    self.inside_stop = true;
                }
                outside_stop = false;
                break;
            }
            time -= duration;
        }
        if outside_stop {
            self.inside_stop = false;
        }
        self.pass_notes(time);
        time
    }

    pub fn input(&mut self, time: f64, panel: usize, is_pressed: bool) {
        if panel >= MAX_PANELS {
            return;
        }
        self.pressed[panel] = is_pressed;
        if !is_pressed {
            if let Some(index) = self.active_notes[panel] {
                let active = &mut self.notes[index];
                if active.release_time.is_none() && active.note.end > time + Self::MAX_TOLERANCE {
                    active.release_time = Some(time);
                    active.score = 0;
                    self.streak = 0;
                }
            }
            return;
        }

        let hit = (self.next_note..self.notes.len())
            .take_while(|&index| time <= self.notes[index].note.end + Self::MAX_TOLERANCE)
            .filter(|&index| !self.notes[index].is_hit && self.notes[index].note.panel == panel)
            .filter_map(|index| {
                let error = (time - self.notes[index].note.begin).abs();
                (error <= Self::MAX_TOLERANCE).then_some((index, error))
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal))
            .map(|pair| pair.0);
        let Some(index) = hit else { return };
        self.notes[index].is_hit = true;
        if self.notes[index].note.kind != NoteType::Mine {
            let error = self.notes[index].note.begin - time;
            self.notes[index].score = Self::points(error) as i32;
            self.notes[index].error = error;
            self.streak += 1;
            self.longest_streak = self.longest_streak.max(self.streak);
        } else {
            if self.settings.miss_penalty {
                self.score -= Self::points(0.0);
            }
            self.streak = 0;
        }
        self.active_notes[panel] = Some(index);
    }

    pub fn update(&mut self, time: f64) {
        for note in self
            .notes
            .iter_mut()
            .skip(self.next_note)
            .take_while(|note| time <= note.note.begin + Self::MAX_TOLERANCE)
        {
            if !note.is_hit
                && note.note.kind == NoteType::Mine
                && self.pressed[note.note.panel]
                && note.note.begin >= time - Self::MAX_TOLERANCE
                && note.note.end <= time + Self::MAX_TOLERANCE
            {
                note.is_hit = true;
                if self.settings.miss_penalty {
                    self.score -= Self::points(0.0);
                }
            }
        }
        if self.streak >= self.big_streak + 10 {
            self.big_streak += 10;
            self.listener.on_big_streak(self.big_streak);
        }
    }

    fn pass_notes(&mut self, time: f64) {
        while self.next_note < self.notes.len()
            && time > self.notes[self.next_note].note.end + Self::MAX_TOLERANCE
        {
            let note = &mut self.notes[self.next_note];
            if !note.is_hit {
                if note.note.kind != NoteType::Mine {
                    self.streak = 0;
                }
            } else {
                if note.note.kind != NoteType::Mine {
                    self.score += f64::from(note.score);
                }
                if note.release_time.is_none() {
                    note.release_time = Some(time);
                }
            }
            self.listener.on_note_passed(time);
            self.next_note += 1;
        }
    }

    pub fn notes(&self) -> &[DanceNote] {
        &self.notes
    }
    pub fn notes_mut(&mut self) -> &mut [DanceNote] {
        &mut self.notes
    }
    pub fn pressed(&self, panel: usize) -> bool {
        self.pressed.get(panel).copied().unwrap_or(false)
    }
    pub fn score(&self) -> f64 {
        self.score
    }
    pub fn score_factor(&self) -> f64 {
        self.score_factor
    }
    pub fn streak(&self) -> i32 {
        self.streak
    }
    pub fn longest_streak(&self) -> i32 {
        self.longest_streak
    }
    pub fn listener(&self) -> &L {
        &self.listener
    }
    pub fn listener_mut(&mut self) -> &mut L {
        &mut self.listener
    }
}

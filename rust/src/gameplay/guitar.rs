//! Guitar, bass, and drum chart construction and timing score rules.

use std::collections::BTreeMap;

pub const MAX_PADS: usize = 5;
pub const MAX_TOLERANCE: f64 = 0.15;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Duration {
    pub begin: f64,
    pub end: f64,
}

/// MIDI track data indexed by pitch, matching Performous instrument charts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstrumentTrack {
    pub notes: BTreeMap<u8, Vec<Duration>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidMidiPitch(pub i32);

impl std::fmt::Display for InvalidMidiPitch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "MIDI pitch {} is outside 0..=127", self.0)
    }
}

impl std::error::Error for InvalidMidiPitch {}

impl TryFrom<&crate::songs::Track> for InstrumentTrack {
    type Error = InvalidMidiPitch;

    fn try_from(track: &crate::songs::Track) -> Result<Self, Self::Error> {
        let mut out = Self::default();
        for note in &track.notes {
            let pitch = u8::try_from(note.pitch).map_err(|_| InvalidMidiPitch(note.pitch))?;
            out.notes.entry(pitch).or_default().push(Duration {
                begin: note.begin,
                end: note.end,
            });
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum Difficulty {
    #[default]
    Kids,
    Easy,
    Medium,
    Hard,
    Expert,
}

impl Difficulty {
    pub const ALL: [Self; 5] = [
        Self::Kids,
        Self::Easy,
        Self::Medium,
        Self::Hard,
        Self::Expert,
    ];
    pub const fn base_pitch(self) -> u8 {
        [0x3c, 0x3c, 0x48, 0x54, 0x60][self as usize]
    }
    pub const fn name(self) -> &'static str {
        ["Kids", "Easy", "Medium", "Hard", "Expert"][self as usize]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    pub begin: f64,
    pub end: f64,
    pub frets: [bool; MAX_PADS],
    pub durations: [Option<Duration>; MAX_PADS],
    pub cymbals: [bool; MAX_PADS],
    pub played_frets: [bool; MAX_PADS],
    pub polyphony: usize,
    pub tappable: bool,
    pub passed: bool,
    /// 0 = unplayed, 1 = tapped, 2 = picked; drums count pads hit.
    pub status: usize,
    pub score: f32,
}

impl Chord {
    fn new(begin: f64) -> Self {
        Self {
            begin,
            end: begin,
            frets: [false; MAX_PADS],
            durations: [None; MAX_PADS],
            cymbals: [false; MAX_PADS],
            played_frets: [false; MAX_PADS],
            polyphony: 0,
            tappable: false,
            passed: false,
            status: 0,
            score: 0.0,
        }
    }

    pub fn matches(&self, pressed: &[bool; MAX_PADS]) -> bool {
        if self.polyphony == 1 {
            let Some(first) = self.frets.iter().position(|f| *f) else {
                return false;
            };
            self.frets[first..] == pressed[first..]
        } else {
            self.frets == *pressed
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayEvent {
    pub time: f64,
    pub kind: u8,
    pub fret: i8,
    pub duration: Option<Duration>,
    pub hold_time: f64,
    pub whammy: AnimValue,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnimValue {
    value: f64,
    target: f64,
    rate: f64,
    last_wall_time: f64,
}

impl AnimValue {
    fn new(value: f64, rate: f64) -> Self {
        Self::new_at(value, rate, 0.0)
    }
    fn new_at(value: f64, rate: f64, wall_time: f64) -> Self {
        Self {
            value,
            target: value,
            rate,
            last_wall_time: wall_time,
        }
    }
    fn get(&mut self, wall_time: f64) -> f64 {
        let duration = (wall_time - self.last_wall_time).clamp(0.0, 1.0);
        self.last_wall_time = wall_time;
        let difference = self.value - self.target;
        let adjustment = (self.rate * duration).min(difference.abs());
        if difference > 0.0 {
            self.value -= adjustment;
        } else {
            self.value += adjustment;
        }
        self.value
    }
    fn set_target(&mut self, target: f64, step: bool) {
        self.target = target;
        if step {
            self.value = target;
        }
    }
    fn set_value(&mut self, value: f64) {
        self.value = value;
    }
    fn move_by(&mut self, amount: f64) {
        self.value += amount;
    }
}

pub trait Listener {
    fn on_miss(&mut self, _fret: i8) {}
    fn on_flame(&mut self, _fret: usize) {}
    fn on_drum_kick(&mut self) {}
    fn on_error_meter(&mut self, _error: f64) {}
    fn on_starpower_activated(&mut self) {}
    fn on_solo_ended(&mut self, _percent: u32) {}
    fn on_big_streak(&mut self, _streak: i32) {}
    fn on_chord_passed(&mut self, _time: f64) {}
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Settings {
    pub miss_penalty: bool,
    pub miss_volume_percent: [u8; 5],
}

/// Chord extraction and scoring primitives for instrument gameplay.
/// The UI supplies mapped fret/drum actions through `play_frets` or `drum_hit`.
pub struct GuitarEngine<L> {
    pub settings: Settings,
    listener: L,
    drums: bool,
    pro_mode: bool,
    song_has_bre: bool,
    chords: Vec<Chord>,
    next_chord: usize,
    events: Vec<PlayEvent>,
    difficulty: Difficulty,
    score: f64,
    score_factor: f64,
    streak: i32,
    longest_streak: i32,
    big_streak: i32,
    correctness: AnimValue,
    starmeter: f64,
    starpower: AnimValue,
    pressed: [bool; 10],
    holds: [Option<usize>; MAX_PADS],
    drumfills: Vec<Duration>,
    drumfill_index: Option<usize>,
    drumfill_hits: f32,
    drumfill_score: f32,
    solos: Vec<Duration>,
    solo: bool,
    solo_total: f32,
    solo_score: f32,
    whammy: f64,
    wall_time: f64,
}

impl<L: Listener> GuitarEngine<L> {
    /// Timing windows used by the instrument highway.
    pub const fn past() -> f64 {
        -0.2
    }
    pub const fn future() -> f64 {
        1.5
    }

    pub const fn points(error: f64) -> f64 {
        let mut points = 0.0;
        if error < MAX_TOLERANCE {
            points += 15.0;
        }
        if error < 0.1 {
            points += 15.0;
        }
        if error < 0.05 {
            points += 15.0;
        }
        if error < 0.03 {
            points += 5.0;
        }
        points
    }

    pub fn new(listener: L, drums: bool) -> Self {
        Self::with_options(listener, drums, false, false)
    }

    pub fn with_options(listener: L, drums: bool, pro_mode: bool, song_has_bre: bool) -> Self {
        Self {
            settings: Settings::default(),
            listener,
            drums,
            pro_mode,
            song_has_bre,
            chords: Vec::new(),
            next_chord: 0,
            events: Vec::new(),
            difficulty: Difficulty::Kids,
            score: 0.0,
            score_factor: 0.0,
            streak: 0,
            longest_streak: 0,
            big_streak: 0,
            correctness: AnimValue::new(1.0, 5.0),
            starmeter: 0.0,
            starpower: AnimValue::new(0.0, 0.1),
            pressed: [false; 10],
            holds: [None; MAX_PADS],
            drumfills: Vec::new(),
            drumfill_index: None,
            drumfill_hits: 0.0,
            drumfill_score: 0.0,
            solos: Vec::new(),
            solo: false,
            solo_total: 0.0,
            solo_score: 0.0,
            whammy: 0.0,
            wall_time: 0.0,
        }
    }

    pub fn has_difficulty(track: &InstrumentTrack, difficulty: Difficulty) -> bool {
        (0..MAX_PADS).any(|pad| {
            track
                .notes
                .contains_key(&(difficulty.base_pitch() + pad as u8))
        })
    }

    /// Select a difficulty and build same-time chords. A chart with at most one chord is rejected.
    pub fn set_difficulty(&mut self, track: &InstrumentTrack, difficulty: Difficulty) -> bool {
        if !Self::has_difficulty(track, difficulty) {
            return false;
        }
        let mut positions = [0usize; MAX_PADS];
        let mut chords = Vec::new();
        let mut score_factor = 0.0;
        let mut last_end = 0.0;
        loop {
            let earliest = (0..MAX_PADS)
                .filter_map(|pad| {
                    track
                        .notes
                        .get(&(difficulty.base_pitch() + pad as u8))
                        .and_then(|notes| notes.get(positions[pad]))
                        .map(|note| note.begin)
                })
                .fold(f64::INFINITY, f64::min);
            if !earliest.is_finite() {
                break;
            }
            let mut chord = Chord::new(earliest);
            let mut last_fret = 0;
            for pad in 0..MAX_PADS {
                let Some(note) = track
                    .notes
                    .get(&(difficulty.base_pitch() + pad as u8))
                    .and_then(|notes| notes.get(positions[pad]))
                else {
                    continue;
                };
                if note.begin > earliest {
                    continue;
                }
                chord.end = chord.end.max(note.end);
                chord.frets[pad] = true;
                chord.durations[pad] = Some(*note);
                last_fret = pad;
                chord.polyphony += 1;
                positions[pad] += 1;
                score_factor += 50.0 + 50.0 * (note.end - note.begin).max(0.0);
            }
            if !self.drums && chord.polyphony == 1 {
                chord.tappable = chords
                    .last()
                    .is_some_and(|previous: &Chord| !previous.frets[last_fret])
                    && last_end + 0.15 >= earliest;
            }
            last_end = chord.end;
            chords.push(chord);
        }
        if chords.len() <= 1 {
            return false;
        }
        let solos: Vec<_> = track
            .notes
            .get(&103)
            .into_iter()
            .flatten()
            .copied()
            .filter(|solo| solo.end - solo.begin >= 6.0)
            .collect();
        let drumfills: Vec<_> = track.notes.get(&124).cloned().unwrap_or_default();
        if (!self.drums || self.song_has_bre) && !drumfills.is_empty() {
            let last = drumfills[drumfills.len() - 1];
            score_factor += 50.0 * (last.end - last.begin);
        }
        for (fret, tom_pitch) in [(2usize, 110u8), (3, 111), (4, 112)] {
            let Some(toms) = track.notes.get(&tom_pitch) else {
                continue;
            };
            for tom in toms {
                for chord in &mut chords {
                    if chord.begin >= tom.end {
                        break;
                    }
                    if chord.frets[fret] {
                        chord.cymbals[fret] = chord.begin < tom.begin;
                    }
                }
            }
        }
        self.difficulty = difficulty;
        self.chords = chords;
        self.next_chord = 0;
        self.score_factor = 10000.0 / score_factor;
        self.drumfills = drumfills;
        self.drumfill_index = None;
        self.solos = solos;
        self.holds = [None; MAX_PADS];
        true
    }

    pub fn set_wall_time(&mut self, seconds: f64) {
        self.wall_time = seconds;
    }

    pub fn read_correctness(&mut self) -> f64 {
        self.correctness.get(self.wall_time)
    }

    pub fn set_pressed(&mut self, panel: usize, pressed: bool) {
        if let Some(state) = self.pressed.get_mut(panel) {
            *state = pressed;
        }
    }

    pub fn pressed(&self, panel: usize) -> bool {
        self.pressed.get(panel).copied().unwrap_or(false)
    }

    pub fn begin_frame(&mut self, time: f64) {
        if !self.drumfills.is_empty() {
            self.update_drumfill(time);
        }
        self.whammy = 0.0;
    }

    /// Accept a recorded controller button number and value, preserving the game's numeric mapping.
    pub fn input(&mut self, time: f64, button: u16, value: f64, whammy_noise: f64) {
        let pressed = value != 0.0;
        if !self.drums {
            if button == 0x0f00 && pressed {
                self.activate_starpower();
            }
            if button == 0x0f01 {
                self.whammy = (1.0 + value + 2.0 * whammy_noise) / 4.0;
            }
            if button <= MAX_PADS as u16 && !pressed {
                self.end_hold(button as usize, time);
            }
        }

        if self.drums {
            let layer = u32::from(button) >> 8;
            let fret = usize::from(button & 0xff);
            if pressed && layer < 8 && fret < MAX_PADS {
                self.drum_hit_layer(time, layer, fret);
            }
        } else {
            self.guitar_input(time, button, pressed);
        }
        self.score = self.score.max(0.0);
    }

    fn guitar_input(&mut self, time: f64, button: u16, pressed: bool) {
        let picked = matches!(button, 10 | 11) && pressed;
        let button_id = usize::from(button);
        if self.drumfill_index.is_some_and(|index| {
            time >= self.drumfills[index].begin - MAX_TOLERANCE
                && time <= self.drumfills[index].end + MAX_TOLERANCE
        }) {
            if !pressed || button_id >= MAX_PADS {
                return;
            }
            self.drumfill_hits += 1.0;
            self.listener.on_flame(button_id);
            return;
        }

        let mut frets = [false; MAX_PADS];
        if picked {
            for (fret, state) in frets.iter_mut().enumerate() {
                *state = self.pressed[fret + 1];
            }
        } else {
            if button_id >= MAX_PADS
                || (self.correctness.get(self.wall_time) < 0.5
                    && self.starpower.get(self.wall_time) < 0.001)
            {
                return;
            }
            if (button_id + 1..MAX_PADS).any(|fret| self.pressed[fret + 1]) {
                return;
            }
            if pressed {
                frets[button_id] = true;
            } else {
                let Some(fret) = (0..button_id).rev().find(|&fret| self.pressed[fret + 1]) else {
                    return;
                };
                frets[fret] = true;
            }
        }
        self.play_frets(time, frets, picked);
    }

    fn activate_starpower(&mut self) {
        if self.starmeter > 6000.0 {
            self.starmeter = 0.0;
            self.starpower.set_value(1.0);
            self.listener.on_starpower_activated();
        }
    }

    fn end_hold(&mut self, fret: usize, time: f64) {
        if fret >= MAX_PADS {
            return;
        }
        let Some(_) = self.holds[fret].take() else {
            return;
        };
        if time > 0.0 {
            for chord in &mut self.chords {
                if time > chord.begin + MAX_TOLERANCE && time < chord.end - MAX_TOLERANCE {
                    self.correctness.set_target(self.miss_volume_target(), true);
                    break;
                }
            }
        }
    }

    fn miss_volume_target(&self) -> f64 {
        f64::from(self.settings.miss_volume_percent[self.difficulty as usize].min(100)) / 100.0
    }

    pub fn reset_score(&mut self) {
        self.score = 0.0;
        self.starmeter = 0.0;
        self.streak = 0;
        self.longest_streak = 0;
        self.big_streak = 0;
    }

    /// Score a guitar action. `picked` means a pick was strummed; otherwise it is a tap.
    pub fn play_frets(&mut self, time: f64, frets: [bool; MAX_PADS], picked: bool) -> bool {
        let best = (self.next_chord..self.chords.len())
            .take_while(|&i| self.chords[i].begin <= time + MAX_TOLERANCE)
            .filter(|&i| {
                self.chords[i].status <= 1
                    && (picked || (self.chords[i].status == 0 && self.chords[i].tappable))
            })
            .filter(|&i| {
                picked
                    || self.starpower.get(self.wall_time) >= 0.001
                    || (i > 0 && self.chords[i - 1].status != 0)
            })
            .filter(|&i| self.chords[i].matches(&frets))
            .map(|i| (i, (self.chords[i].begin - time).abs()))
            .filter(|(_, error)| *error < MAX_TOLERANCE)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((index, error)) = best else {
            self.fail(time, if picked { -1 } else { -2 });
            return false;
        };
        self.next_chord = index;
        let chord = &mut self.chords[index];
        self.score -= f64::from(chord.score);
        self.starmeter -= f64::from(chord.score);
        let first = chord.score == 0.0;
        if first {
            self.streak += 1;
        }
        self.longest_streak = self.longest_streak.max(self.streak);
        chord.score = (Self::points(error) * chord.polyphony as f64) as f32;
        chord.status = if picked { 2 } else { 1 };
        self.score += f64::from(chord.score);
        self.starmeter += f64::from(chord.score);
        self.correctness.set_target(1.0, true);
        self.listener.on_error_meter(chord.begin - time);
        for fret in 0..MAX_PADS {
            if let Some(duration) = chord.durations[fret] {
                self.events.push(PlayEvent {
                    time,
                    kind: if picked { 2 } else { 1 },
                    fret: fret as i8,
                    duration: Some(duration),
                    hold_time: duration.begin,
                    whammy: AnimValue::new_at(0.0, 0.5, self.wall_time),
                });
                self.holds[fret] = Some(self.events.len() - 1);
                if first {
                    self.listener.on_flame(fret);
                }
            }
        }
        if self.drumfill_hits > 0.0 && index + 1 == self.chords.len() {
            self.end_bre();
        }
        true
    }

    /// Score a single drum pad against the nearest available chord.
    pub fn drum_hit(&mut self, time: f64, fret: usize) -> bool {
        self.drum_hit_layer(time, 1, fret)
    }

    pub fn drum_hit_layer(&mut self, time: f64, layer: u32, fret: usize) -> bool {
        if fret >= MAX_PADS {
            return false;
        }
        if self.drumfill_index.is_some_and(|index| {
            time >= self.drumfills[index].begin - MAX_TOLERANCE
                && time <= self.drumfills[index].end + MAX_TOLERANCE
        }) {
            let index = self.drumfill_index.expect("fill checked above");
            let fill = self.drumfills[index];
            self.drumfill_hits += 1.0;
            if fret == 4
                && time >= fill.end - MAX_TOLERANCE
                && (!self.song_has_bre || index + 1 != self.drumfills.len())
            {
                if self.drumfill_hits >= (6.0 * (fill.end - fill.begin)) as f32 {
                    self.activate_starpower();
                    self.score += f64::from(self.drumfill_score);
                }
                self.drumfill_score = 0.0;
                self.drumfill_hits = 0.0;
            }
            self.listener.on_flame(fret);
            return true;
        }
        let best = (self.next_chord..self.chords.len())
            .take_while(|&i| self.chords[i].begin <= time + MAX_TOLERANCE)
            .filter(|&i| {
                self.difficulty == Difficulty::Kids || self.chords[i].durations[fret].is_some()
            })
            .filter(|&i| self.difficulty == Difficulty::Kids || !self.chords[i].played_frets[fret])
            .filter(|&i| {
                !self.pro_mode
                    || fret <= 1
                    || (self.chords[i].cymbals[fret] && layer == 2)
                    || (!self.chords[i].cymbals[fret] && layer == 1)
            })
            .map(|i| (i, (self.chords[i].begin - time).abs()))
            .filter(|(_, error)| *error < MAX_TOLERANCE)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((index, error)) = best else {
            self.fail(time, fret as i8);
            return false;
        };
        self.next_chord = index;
        let chord = &mut self.chords[index];
        chord.status += 1;
        chord.played_frets[fret] = true;
        let points = Self::points(if self.difficulty == Difficulty::Kids {
            error / 2.0
        } else {
            error
        });
        chord.score += points as f32;
        self.score += points;
        if !self.drumfills.is_empty() {
            self.starmeter += points;
        }
        self.correctness.set_target(1.0, true);
        self.correctness
            .set_target(chord.status as f64 / chord.polyphony.max(1) as f64, false);
        self.events.push(PlayEvent {
            time,
            kind: 1,
            fret: fret as i8,
            duration: chord.durations[fret],
            hold_time: chord.durations[fret].map_or(f64::NAN, |duration| duration.begin),
            whammy: AnimValue::new_at(0.0, 0.5, self.wall_time),
        });
        self.listener.on_flame(fret);
        if fret == 0 {
            self.listener.on_drum_kick();
        }
        if chord.status == chord.polyphony {
            self.streak += 1;
            self.longest_streak = self.longest_streak.max(self.streak);
            self.listener.on_error_meter(chord.begin - time);
            if self.drumfill_hits > 0.0 && index + 1 == self.chords.len() {
                self.end_bre();
            }
        }
        true
    }

    fn end_bre(&mut self) {
        let Some(fill) = self.drumfill_index.map(|index| self.drumfills[index]) else {
            return;
        };
        let length = (fill.end - fill.begin) as f32;
        if length > 0.0 && self.drumfill_hits / length >= 6.0 {
            self.score += f64::from(self.drumfill_score);
            self.score += 50.0 * f64::from(length);
        }
        self.drumfill_hits = 0.0;
        self.drumfill_score = 0.0;
        self.drumfill_index = None;
    }

    fn fail(&mut self, time: f64, fret: i8) {
        if fret == -2 {
            return;
        }
        if fret == -1 {
            for fret in 0..MAX_PADS {
                self.end_hold(fret, time);
            }
        }
        if fret != -2 && self.starpower.get(self.wall_time) < 0.01 {
            self.events.push(PlayEvent {
                time,
                kind: 0,
                fret,
                duration: None,
                hold_time: f64::NAN,
                whammy: AnimValue::new_at(0.0, 0.5, self.wall_time),
            });
            self.listener.on_miss(fret);
            if self.settings.miss_penalty {
                self.score -= if self.difficulty == Difficulty::Kids {
                    Self::points(0.0) / 2.0
                } else {
                    Self::points(0.0)
                };
            }
            self.correctness.set_target(self.miss_volume_target(), true);
        }
        self.streak = 0;
        self.big_streak = 0;
        self.score = self.score.max(0.0);
    }

    pub fn update(&mut self, time: f64) {
        while self.next_chord < self.chords.len()
            && self.chords[self.next_chord].begin + MAX_TOLERANCE < time
        {
            let chord = &self.chords[self.next_chord];
            if chord.status == 0 || (self.drums && chord.status < chord.polyphony) {
                self.streak = 0;
            }
            if self.solo {
                self.solo_score += chord.score;
                self.solo_total += chord.polyphony as f32 * Self::points(0.0) as f32;
            } else if self.solo_total > 0.0 {
                self.listener
                    .on_solo_ended((self.solo_score / self.solo_total * 100.0) as u32);
                self.solo_score = 0.0;
                self.solo_total = 0.0;
            }
            self.listener.on_chord_passed(time);
            self.next_chord += 1;
        }
        if self.next_chord < self.chords.len()
            && self.chords[self.next_chord].begin < time
            && self.chords[self.next_chord].status == 0
        {
            self.correctness
                .set_target(self.miss_volume_target(), false);
        }
        if !self.drums {
            let mut held_frets = 0usize;
            let mut has_holds = false;
            for fret in 0..MAX_PADS {
                let Some(event_index) = self.holds[fret] else {
                    continue;
                };
                has_holds = true;
                let Some(duration) = self.events[event_index].duration else {
                    continue;
                };
                self.events[event_index]
                    .whammy
                    .set_target(self.whammy, false);
                if self.whammy > 0.0 {
                    self.events[event_index].whammy.move_by(0.5);
                    if self.events[event_index].whammy.get(self.wall_time) > 1.0 {
                        self.events[event_index].whammy.set_value(1.0);
                    }
                }
                let last = time.min(duration.end);
                let elapsed = last - self.events[event_index].hold_time;
                if elapsed < 0.0 {
                    continue;
                }
                held_frets += 1;
                let correctness = self.correctness.get(self.wall_time);
                self.score += elapsed * 50.0 * correctness;
                self.events[event_index].hold_time = time;
                let multiplier = if self.events[event_index].whammy.get(self.wall_time) > 0.01 {
                    2.0
                } else {
                    1.0
                };
                self.starmeter += f64::from((elapsed * 50.0 * multiplier) as f32);
                if time >= duration.end {
                    self.end_hold(fret, time);
                }
            }
            if has_holds && self.next_chord < self.chords.len() {
                self.correctness.set_target(
                    (held_frets as f64 / self.chords[self.next_chord].polyphony as f64)
                        .clamp(0.0, 1.0),
                    false,
                );
            }
        }
        if self.streak >= self.big_streak + 50 {
            self.big_streak += 50;
            self.starmeter += 500.0;
            self.listener.on_big_streak(self.big_streak);
        }
        self.solo = self
            .solos
            .iter()
            .any(|duration| time >= duration.begin && time <= duration.end);
        if self.starpower.get(self.wall_time) > 0.01 {
            self.correctness.set_target(1.0, true);
        }
        self.update_lookahead(time);
    }

    fn update_lookahead(&mut self, time: f64) {
        let Some(fill_index) = self.drumfill_index else {
            return;
        };
        let fill = self.drumfills[fill_index];
        for chord in &mut self.chords {
            let begin_delta = (chord.begin - time) as f32;
            let end_delta = if self.drums {
                begin_delta
            } else {
                (chord.end - time) as f32
            };
            if begin_delta > 1.5 {
                break;
            }
            if end_delta < -0.2 {
                chord.passed = true;
                continue;
            }
            if chord.passed || (begin_delta > MAX_TOLERANCE as f32 && chord.status > 0) {
                continue;
            }
            if chord.begin >= fill.begin - MAX_TOLERANCE
                && chord.begin <= fill.end + MAX_TOLERANCE
                && chord.status == 0
            {
                chord.status = chord.polyphony;
                self.drumfill_score += chord.polyphony as f32 * 50.0;
            }
        }
    }

    fn update_drumfill(&mut self, time: f64) {
        if let Some(index) = self.drumfill_index {
            let is_last = index + 1 == self.drumfills.len();
            if time > self.drumfills[index].end + 0.2
                && (!is_last || (self.drums && !self.song_has_bre))
            {
                self.drumfill_hits = 0.0;
                self.drumfill_score = 0.0;
                self.drumfill_index = None;
            }
            return;
        }
        if self.drums && self.starmeter > 6000.0 {
            self.drumfill_index = self
                .drumfills
                .iter()
                .position(|fill| fill.begin >= time + 1.5);
        } else if self.drumfills.last().is_some_and(|fill| {
            (!self.drums && fill.begin >= time + 1.5)
                || (self.drums && self.song_has_bre && fill.begin <= time + 1.5)
        }) {
            self.drumfill_index = self.drumfills.len().checked_sub(1);
        }
    }

    pub fn chords(&self) -> &[Chord] {
        &self.chords
    }
    pub fn events(&self) -> &[PlayEvent] {
        &self.events
    }
    /// Solo sections used to tint upcoming notes in the highway.
    pub fn solos(&self) -> &[Duration] {
        &self.solos
    }
    /// Drum fill sections currently available to the highway renderer.
    pub fn drumfills(&self) -> &[Duration] {
        &self.drumfills
    }
    /// Index of the active or upcoming drum fill, if any.
    pub fn drumfill_index(&self) -> Option<usize> {
        self.drumfill_index
    }
    /// Current star power amount for note tinting.
    pub fn starpower_level(&self) -> f64 {
        self.starpower.value
    }
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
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
    pub fn starmeter(&self) -> f64 {
        self.starmeter
    }
    pub fn correctness(&self) -> f64 {
        self.correctness.value
    }
    pub fn listener(&self) -> &L {
        &self.listener
    }
    pub fn listener_mut(&mut self) -> &mut L {
        &mut self.listener
    }
}

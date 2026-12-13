//! Dance chart clock, panel state and scoring. Chart time freezes during stops.
#[allow(unsafe_code)] // Only the generated CXX bindings.
#[cxx::bridge(namespace = "dance")]
pub mod ffi {
    #[derive(Clone, Copy, Default)]
    struct Stop {
        time: f64,
        duration: f64,
    }

    #[derive(Clone, Copy, Default)]
    struct Step {
        begin: f64,
        end: f64,
        panel: u32,
        mine: bool,
        hit: bool,
        released: bool,
        release_time: f64,
        error: f64,
        score: i32,
    }

    #[derive(Default)]
    struct Score {
        points: f64,
        streak: i32,
        longest: i32,
        milestone: i32,
    }

    struct Frame {
        time: f64,
        stopped: bool,
        passed: usize,
    }

    extern "Rust" {
        type Dance;
        fn new_dance(stops: Vec<Stop>) -> Box<Dance>;
        fn accuracy(error: f64) -> f64;
        fn points(error: f64) -> i32;
        fn set_steps(self: &mut Dance, steps: Vec<Step>);
        fn reset_score(self: &mut Dance);
        fn begin_frame(self: &mut Dance, song_time: f64) -> Frame;
        fn input(self: &mut Dance, time: f64, panel: u32, pressed: bool, penalty: bool);
        fn update(self: &mut Dance, time: f64, penalty: bool) -> i32;
        fn pressed(self: &Dance, panel: u32) -> bool;
        fn score(self: &Dance) -> &Score;
        fn factor(self: &Dance) -> f64;
        fn steps(self: &Dance) -> &[Step];
        fn changes(self: &Dance) -> &[usize];
    }
}

use ffi::{Frame, Score, Step, Stop};

const WINDOW: f64 = 0.15;
const PANELS: usize = 10;

pub fn accuracy(error: f64) -> f64 {
    1.0 - error.abs() / WINDOW
}

pub fn points(error: f64) -> i32 {
    let a = accuracy(error);
    for (threshold, score) in [
        (0.9, 50),
        (0.8, 40),
        (0.7, 30),
        (0.6, 20),
        (0.4, 15),
        (0.2, 10),
    ] {
        if a > threshold {
            return score;
        }
    }
    5
}

#[derive(Default)]
pub struct Dance {
    stops: Vec<Stop>,
    stopped: bool,
    steps: Vec<Step>,
    earliest: Vec<f64>,
    next: usize,
    active: [Option<usize>; PANELS],
    pressed: [bool; PANELS],
    score: Score,
    changes: Vec<usize>,
}

pub fn new_dance(stops: Vec<Stop>) -> Box<Dance> {
    Box::new(Dance {
        stops,
        ..Dance::default()
    })
}

impl Dance {
    pub fn set_steps(&mut self, mut steps: Vec<Step>) {
        // Keep equal-end notes in the order supplied by the renderer.
        steps.sort_by(|a, b| a.end.total_cmp(&b.end));
        // Steps are in end order. A long hold can start before many shorter
        // notes, so the first future tap alone cannot terminate a hit search.
        self.earliest.resize(steps.len(), f64::INFINITY);
        let mut earliest = f64::INFINITY;
        for (start, step) in self.earliest.iter_mut().zip(&steps).rev() {
            earliest = earliest.min(step.begin);
            *start = earliest;
        }
        self.steps = steps;
        self.next = 0;
        self.active.fill(None);
        self.changes.clear();
    }

    pub fn reset_score(&mut self) {
        self.score = Score::default();
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    pub fn changes(&self) -> &[usize] {
        &self.changes
    }
    pub fn score(&self) -> &Score {
        &self.score
    }
    pub fn pressed(&self, panel: u32) -> bool {
        self.pressed.get(panel as usize).copied().unwrap_or(false)
    }
    pub fn factor(&self) -> f64 {
        if self.steps.is_empty() {
            1.0
        } else {
            10000.0 / (50.0 * self.steps.len() as f64)
        }
    }

    pub fn begin_frame(&mut self, mut time: f64) -> Frame {
        self.changes.clear();
        let was_stopped = self.stopped;
        self.stopped = false;
        for stop in &self.stops {
            if stop.time >= time {
                break;
            }
            if time < stop.time + stop.duration {
                time = stop.time;
                self.stopped = true;
                break;
            }
            time -= stop.duration;
        }
        let first = self.next;
        while let Some(step) = self.steps.get_mut(self.next) {
            if time.is_nan() || time <= step.end + WINDOW {
                break;
            }
            if step.hit {
                if !step.mine {
                    self.score.points += f64::from(step.score);
                }
                if !step.released {
                    step.released = true;
                    step.release_time = time;
                    self.changes.push(self.next);
                }
            } else if !step.mine {
                self.score.streak = 0;
            }
            self.next += 1;
        }
        Frame {
            time,
            stopped: self.stopped && !was_stopped,
            passed: self.next - first,
        }
    }

    pub fn input(&mut self, time: f64, panel: u32, pressed: bool, penalty: bool) {
        self.changes.clear();
        let p = panel as usize;
        if p >= PANELS {
            return;
        }
        self.pressed[p] = pressed;
        if !pressed {
            if let Some(i) = self.active[p] {
                let step = &mut self.steps[i];
                if !step.released && step.end > time + WINDOW {
                    step.released = true;
                    step.release_time = time;
                    step.score = 0;
                    self.score.streak = 0;
                    self.changes.push(i);
                }
            }
            return;
        }

        let earliest = &self.earliest;
        let Some((i, step)) = self
            .steps
            .iter_mut()
            .enumerate()
            .skip(self.next)
            .take_while(|(i, s)| earliest[*i] - time <= WINDOW && time <= s.end + WINDOW)
            .filter(|(_, s)| !s.hit && s.panel == panel && (time - s.begin).abs() <= WINDOW)
            .min_by(|(_, a), (_, b)| (time - a.begin).abs().total_cmp(&(time - b.begin).abs()))
        else {
            return;
        };
        step.hit = true;
        if step.mine {
            if penalty {
                self.score.points -= 50.0;
            }
            self.score.streak = 0;
        } else {
            step.error = step.begin - time;
            step.score = points(step.error);
            self.score.streak += 1;
            self.score.longest = self.score.longest.max(self.score.streak);
        }
        self.active[p] = Some(i);
        self.changes.push(i);
    }

    pub fn update(&mut self, time: f64, penalty: bool) -> i32 {
        self.changes.clear();
        for (i, step) in self
            .steps
            .iter_mut()
            .enumerate()
            .skip(self.next)
            .take_while(|(_, s)| s.end <= time + WINDOW && time <= s.begin + WINDOW)
        {
            if !step.hit
                && step.mine
                && self.pressed.get(step.panel as usize) == Some(&true)
                && step.begin >= time - WINDOW
                && step.end <= time + WINDOW
            {
                step.hit = true;
                self.changes.push(i);
                if penalty {
                    self.score.points -= 50.0;
                }
            }
        }
        if self.score.streak >= self.score.milestone + 10 {
            self.score.milestone += 10;
            return self.score.milestone;
        }
        0
    }
}

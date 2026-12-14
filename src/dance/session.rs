//! One live dancer. Reports use unadjusted song time, while input, stepping
//! and the countdown share the chart time resolved at the start of the frame.
use super::ffi::{DanceTracks, Frame, Layout, Scene, Step};
use super::{Dance, View, new_view, player};
use crate::instrument::{displayed_score, ffi::Participation};
use crate::recording::{Recorder, recorder};

pub struct Session {
    game: Box<Dance>,
    view: Box<View>,
    recorder: Box<Recorder>,
    level: u32,
    time: f64,
    penalty: bool,
}

pub fn session(tracks: &DanceTracks) -> Box<Session> {
    Box::new(Session {
        game: player(tracks),
        view: new_view(),
        recorder: recorder(),
        level: 0,
        time: 0.,
        penalty: false,
    })
}

impl Session {
    pub fn select_steps(&mut self, track: &str, level: u32, steps: Vec<Step>) {
        self.game.set_steps(steps);
        self.view.reset_hits(self.game.steps().len());
        self.level = level;
        self.recorder.chart(track, level);
    }

    pub fn level(&self) -> u32 {
        self.level
    }

    pub fn notes_begin(&self) -> f64 {
        self.game.steps().first().map_or(f64::INFINITY, |s| s.begin)
    }

    pub fn game(&self) -> &Dance {
        &self.game
    }

    pub fn report(&self) -> &Recorder {
        &self.recorder
    }

    pub fn start_frame(
        &mut self,
        song_time: f64,
        penalty: bool,
        participant: &mut Participation,
    ) -> Frame {
        self.recorder.frame(song_time);
        self.penalty = penalty;
        let frame = self.game.begin_frame(song_time);
        self.time = frame.time;
        for _ in 0..frame.passed {
            participant.note_passed(self.time);
        }
        frame
    }

    pub fn press(&mut self, button: u32, panel: u32, value: f64) {
        self.recorder.input(button, value, 0.);
        self.game.input(self.time, panel, value != 0., self.penalty);
        self.view.light(panel, value != 0.);
    }

    pub fn end_frame(&mut self, changed: bool, participant: &mut Participation) -> i32 {
        let streak = self.game.update(self.time, self.penalty);
        if changed {
            participant.active();
        }
        let score = self.game.score();
        self.recorder
            .state(score.points, score.streak, score.longest, 0.);
        streak
    }

    pub fn rejoin(&mut self) {
        self.game.reset_score();
        self.recorder.rejoin();
    }

    pub fn displayed_score(&self) -> u32 {
        displayed_score(self.game.score().points, self.game.factor())
    }

    pub fn draw(&mut self, song_time: f64, layout: &Layout, beats: &[f64], scene: &mut Scene) {
        self.view
            .prepare(&self.game, song_time, layout, beats, scene);
    }
}

//! Guitar, bass and drum frame sequencing. Held frets and menu flashes
//! are updated even when the menu consumes the event before scoring.
use super::{
    displayed_score,
    ffi::{BandHint, Participation, Route},
};
use crate::guitar::{
    Effects, Guitar,
    ffi::{DrumFill, Notification, Part, RenderedFret, Settings},
    new_effects, new_guitar,
};
use crate::recording::{Recorder, recorder};

pub struct BandSession {
    game: Box<Guitar>,
    effects: Box<Effects>,
    recorder: Box<Recorder>,
    time: f64,
    settings: Settings,
}

pub fn band_session(drums: bool, pro: bool, bre: bool) -> Box<BandSession> {
    Box::new(BandSession {
        game: new_guitar(drums, pro, bre),
        effects: new_effects(),
        recorder: recorder(),
        time: 0.,
        settings: Settings::default(),
    })
}

impl BandSession {
    pub fn select_part(&mut self, part: &Part, level: u32) -> bool {
        if !part.supports(level) {
            return false;
        }
        let selected = self.game.select(&part.frets, level);
        // A supported but unusable track rebuilds the previous difficulty.
        self.effects.reset_hits(self.game.chords().len());
        if selected {
            self.recorder.chart(&part.name, level);
        }
        selected
    }

    pub fn game(&self) -> &Guitar {
        &self.game
    }

    pub fn effects(&mut self) -> &mut Effects {
        &mut self.effects
    }

    pub fn report(&self) -> &Recorder {
        &self.recorder
    }

    pub fn start_frame(&mut self, time: f64, settings: Settings) -> f64 {
        self.recorder.frame(time);
        self.time = time;
        self.settings = settings;
        self.game.begin_frame(time);
        self.game
            .chords()
            .first()
            .map_or(f64::INFINITY, |c| c.begin)
    }

    pub fn buttons(&mut self, route: &Route, value: f64) {
        if route.hold {
            self.game.set_pressed(route.panel, value != 0.);
            self.recorder
                .pressed(route.panel, self.game.pressed(route.panel));
        }
        if route.flash {
            self.effects.flash_button(route.panel);
        }
    }

    pub fn play(
        &mut self,
        button: u32,
        value: f64,
        noise: f64,
        player: &mut Participation,
    ) -> bool {
        // The recorder keeps drum releases even though only strikes reach
        // the scoring engine. A release must never replay the previous hit.
        self.game
            .input(self.time, button, value, noise, self.settings);
        self.recorder.input(button, value, self.game.state().whammy);
        !self.game.feedback(&mut self.effects, player).is_empty()
    }

    pub fn end_frame(&mut self, player: &mut Participation) -> bool {
        if !self.game.drums() {
            self.effects.hold_buttons(&self.game);
        }
        self.game.update(self.time, self.settings);
        let score = self.game.state();
        self.recorder
            .state(score.score, score.streak, score.longest, score.meter);
        !self.game.feedback(&mut self.effects, player).is_empty()
    }

    pub fn notifications(&self) -> &[Notification] {
        self.game.notifications()
    }

    pub fn rejoin(&mut self) {
        self.game.reset_score();
        self.recorder.rejoin();
    }

    pub fn displayed_score(&self) -> u32 {
        let score = self.game.state();
        displayed_score(score.score, score.factor)
    }

    pub fn prepare_notes(
        &mut self,
        time: f64,
        joining: bool,
        out: &mut Vec<RenderedFret>,
    ) -> DrumFill {
        self.effects.prepare_notes(&self.game, time, joining, out)
    }

    pub fn record_draw(&mut self, time: f64) {
        self.recorder.draw(time);
    }

    pub fn hint(&self, time: f64) -> BandHint {
        if self.game.can_activate() {
            if !self.game.drums() {
                return BandHint::Power;
            }
            if self
                .game
                .fill_span()
                .is_some_and(|s| time >= s.begin && time <= s.end)
            {
                return BandHint::Fill;
            }
        } else if self.game.state().solo {
            return BandHint::Solo;
        }
        BandHint::Idle
    }
}

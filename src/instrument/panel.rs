//! Instrument join and pause menus. Navigation and a fret change can both
//! occur on one input, with the navigation taking effect first.
use super::{Tracks, ffi::*};
use crate::{input::ffi::DevType, menu, settings::step_option};

pub fn panel() -> Panel {
    Panel {
        nav: menu::state(),
        rows: Vec::with_capacity(5),
        track: 0,
        difficulty: 0,
        lefty: false,
        rejoin: false,
    }
}

impl Panel {
    fn push(&mut self, item: Item, caption: Caption, enabled: bool) {
        self.rows.push(PanelRow {
            item,
            caption,
            enabled,
        });
    }

    fn clear(&mut self) {
        self.rows.clear();
        // Rebuilding a panel preserves whether the player has it open.
        self.nav.reset();
    }

    pub fn join(&mut self, tracks: &Tracks, level: i32, labels: JoinLabels) -> bool {
        self.clear();
        let levels = tracks.levels();
        if levels.is_empty() {
            return false;
        }
        self.track = tracks.index() as u16;
        self.difficulty = levels.iter().rposition(|&n| n == level).unwrap_or(0) as u16;
        self.push(Item::Close, labels.ready, true);
        if tracks.device() != DevType::DRUMS {
            self.push(Item::Track, labels.track, tracks.entries().len() > 1);
        }
        self.push(Item::Difficulty, labels.level, levels.len() > 1);
        if tracks.device() != DevType::DANCEPAD {
            self.push(Item::Lefty, labels.lefty, true);
        }
        self.push(Item::Quit, labels.quit, true);
        true
    }

    pub fn pause(&mut self, report: bool, labels: PauseLabels) {
        self.clear();
        self.push(Item::Close, labels.resume, true);
        if report {
            self.push(Item::Report, labels.report, true);
        }
        self.push(Item::Rejoin, labels.rejoin, true);
        self.push(Item::Restart, labels.restart, true);
        self.push(Item::Quit, labels.quit, true);
    }

    pub fn refresh(&mut self, track: String, level: String, lefty: String) {
        for row in &mut self.rows {
            match row.item {
                Item::Track => row.caption.name.clone_from(&track),
                Item::Difficulty => row.caption.name.clone_from(&level),
                Item::Lefty => row.caption.comment.clone_from(&lefty),
                _ => {}
            }
        }
    }

    fn activate(&mut self, dir: i32, tracks: &Tracks) -> Response {
        let Some(row) = self.rows.get(self.nav.selected as usize) else {
            return Response::default();
        };
        let mut response = Response::default();
        match row.item {
            Item::Close => self.nav.back(),
            Item::Quit | Item::Restart => {
                response.effect = if row.item == Item::Quit {
                    PanelEffect::Quit
                } else {
                    PanelEffect::Restart
                };
                self.clear();
            }
            Item::Report => {
                response.effect = PanelEffect::Report;
                response.name.clone_from(&row.caption.name);
            }
            item => {
                response.effect = PanelEffect::Changed;
                response.name.clone_from(&row.caption.name);
                match item {
                    Item::Track => {
                        self.track = step_option(self.track, dir, tracks.entries().len())
                    }
                    Item::Difficulty => {
                        self.difficulty = step_option(self.difficulty, dir, tracks.levels().len())
                    }
                    Item::Lefty => self.lefty = !self.lefty,
                    Item::Rejoin => self.rejoin = !self.rejoin,
                    _ => {}
                }
            }
        }
        response
    }

    pub fn apply(&mut self, route: &Route, tracks: &Tracks) -> [Response; 2] {
        let mut effects = [Response::default(), Response::default()];
        match route.action {
            Action::Open => self.nav.open = true,
            Action::Close => self.nav.open = false,
            Action::Previous => self.nav.step(-1, self.rows.len()),
            Action::Next => self.nav.step(1, self.rows.len()),
            Action::Increase => effects[0] = self.activate(1, tracks),
            Action::Decrease => effects[0] = self.activate(-1, tracks),
            _ => {}
        }
        if route.fret_action != 0 {
            effects[1] = self.activate(route.fret_action, tracks);
        }
        effects
    }
}

impl Default for PanelEffect {
    fn default() -> Self {
        Self::Idle
    }
}

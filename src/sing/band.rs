//! Players stay in join order, including equal scores and shared stems.
use super::{
    Stage,
    ffi::{BandAction, InstrumentView},
    lane,
};
use cxx::UniquePtr;

#[derive(Default)]
pub struct Band {
    pub(crate) views: Vec<UniquePtr<InstrumentView>>,
}

pub fn band() -> Box<Band> {
    Box::default()
}

impl Band {
    pub fn add(&mut self, view: UniquePtr<InstrumentView>) {
        if !view.is_null() {
            self.views.push(view);
        }
    }

    pub fn size(&self) -> usize {
        self.views.len()
    }

    pub fn empty(&self) -> bool {
        self.views.is_empty()
    }

    pub fn clear(&mut self) {
        self.views.clear();
    }

    pub fn playing(&self) -> bool {
        self.views.iter().any(|view| !view.menu_open())
    }

    pub fn prepare(&mut self, stage: &mut Stage, time: f64) {
        prepare_menus(
            stage,
            self.views.iter_mut().map(|view| {
                let joining = view.joining(time);
                if !joining {
                    view.pin_mut().close_menu();
                }
                joining
            }),
        );
    }

    pub fn begin(&mut self, stage: &Stage, time: f64, paused: bool) -> BandAction {
        self.views.retain(|view| !view.dead());
        let open = self.views.iter().any(|view| view.menu_open());
        stage.band_action(time, !self.empty(), open, paused)
    }

    pub fn draw(&mut self, stage: &mut Stage, time: f64) -> Result<(), cxx::Exception> {
        let count = self.size();
        for (index, view) in self.views.iter_mut().enumerate() {
            view.pin_mut().engine()?;
            let lane = lane(index, count);
            view.pin_mut().position(lane.center, lane.width);
            view.pin_mut().draw(time)?;
            stage.instrument(&view.track_label()?, view.correctness(), view.whammy());
        }
        Ok(())
    }

    pub fn draw_menus(&mut self) -> Result<(), cxx::Exception> {
        for view in &mut self.views {
            if view.menu_open() {
                view.pin_mut().draw_menu()?;
            }
        }
        Ok(())
    }
}

fn prepare_menus(stage: &mut Stage, members: impl Iterator<Item = bool>) {
    if !stage.menu_open() {
        return;
    }
    // A joining player dismisses the global menu. Finish the pass so
    // players after them still close their individual menus.
    for joining in members {
        if joining {
            stage.set_menu(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joining_closes_the_stage_menu_but_later_players_still_close_their_own() {
        let mut stage = Stage::default();
        stage.set_menu(true);
        let mut visited = Vec::new();
        prepare_menus(
            &mut stage,
            [false, true, false, true]
                .into_iter()
                .inspect(|value| visited.push(*value)),
        );
        assert!(!stage.menu_open());
        assert_eq!(visited, [false, true, false, true]);
        prepare_menus(
            &mut stage,
            std::iter::once_with(|| panic!("no global menu")),
        );
    }

    #[test]
    fn stage_menu_remains_open_when_everyone_is_playing() {
        let mut stage = Stage::default();
        stage.set_menu(true);
        prepare_menus(&mut stage, [false, false].into_iter());
        assert!(stage.menu_open());
        prepare_menus(&mut stage, std::iter::empty());
        assert!(stage.menu_open());
    }
}

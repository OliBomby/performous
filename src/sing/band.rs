//! Players stay in join order, including equal scores and shared stems.
use super::{
    Stage,
    ffi::{BandAction, InstrumentView, StageHost},
    lane,
};
use cxx::UniquePtr;

#[derive(Default)]
pub struct Band {
    pub(crate) views: Vec<UniquePtr<InstrumentView>>,
}

/// Read mute before running any graph. Graph callbacks can change the
/// selected track, pause playback or change the screen for the next frame.
pub fn play_stage(
    mut host: std::pin::Pin<&mut StageHost>,
    time: f64,
) -> Result<(), cxx::Exception> {
    host.as_mut().runtime().begin_mix();
    let mute = host.option("audio/mute_vocals_track")?;
    if host.chart().has_controllers() {
        let paused = host.output().paused();
        match host.as_mut().runtime().begin_band(time, paused) {
            BandAction::TogglePause => host.output().pause(!host.output().paused()),
            BandAction::Help => host.as_mut().help(super::help_alpha(time))?,
            _ => {}
        }
        host.as_mut().runtime().draw_band(time)?;
    }
    host.mix(mute)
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

    pub fn draw_menus(&mut self) -> Result<(), cxx::Exception> {
        for view in &mut self.views {
            if view.menu_open() {
                view.pin_mut().draw_menu()?;
            }
        }
        Ok(())
    }
}

impl Stage {
    pub fn prepare_band(&mut self, time: f64) {
        let mut open = self.menu_open();
        prepare_menus(
            &mut open,
            self.instruments.views.iter_mut().map(|view| {
                let joining = view.joining(time);
                if !joining {
                    view.pin_mut().close_menu();
                }
                joining
            }),
        );
        self.set_menu(open);
    }

    fn begin_band(&mut self, time: f64, paused: bool) -> BandAction {
        self.instruments.views.retain(|view| !view.dead());
        let open = self.instruments.views.iter().any(|view| view.menu_open());
        self.band_action(time, !self.instruments.empty(), open, paused)
    }

    fn draw_band(&mut self, time: f64) -> Result<(), cxx::Exception> {
        let count = self.instruments.size();
        for index in 0..count {
            let view = &mut self.instruments.views[index];
            view.pin_mut().engine()?;
            let lane = lane(index, count);
            view.pin_mut().position(lane.center, lane.width);
            view.pin_mut().draw(time)?;
            let track = view.track_label()?;
            let correctness = view.correctness();
            let whammy = view.whammy();
            self.instrument(&track, correctness, whammy);
        }
        Ok(())
    }
}

fn prepare_menus(open: &mut bool, members: impl Iterator<Item = bool>) {
    if !*open {
        return;
    }
    // A joining player dismisses the global menu. Finish the pass so
    // players after them still close their individual menus.
    for joining in members {
        if joining {
            *open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joining_closes_the_stage_menu_but_later_players_still_close_their_own() {
        let mut open = true;
        let mut visited = Vec::new();
        prepare_menus(
            &mut open,
            [false, true, false, true]
                .into_iter()
                .inspect(|value| visited.push(*value)),
        );
        assert!(!open);
        assert_eq!(visited, [false, true, false, true]);
        prepare_menus(&mut open, std::iter::once_with(|| panic!("no global menu")));
    }

    #[test]
    fn stage_menu_remains_open_when_everyone_is_playing() {
        let mut open = true;
        prepare_menus(&mut open, [false, false].into_iter());
        assert!(open);
        prepare_menus(&mut open, std::iter::empty());
        assert!(open);
    }
}

#[test]
fn an_empty_stage_shows_help_only_before_the_join_cutoff() {
    let mut stage = Stage::default();
    stage.prepare_band(-1.);
    assert_eq!(stage.begin_band(-0.501, false), BandAction::Help);
    assert_eq!(stage.begin_band(-0.5, false), BandAction::None);
    stage.clear_views();
    assert!(stage.instruments.empty());
    assert!(stage.singers.empty());
}

//! Loading is synchronous, but the desktop can draw or deliver events during
//! a progress update. Only the final progress update admits play input.
use super::{
    Stage,
    ffi::{Chart, Load, Loading},
    setup_delay,
};

impl Stage {
    pub fn abort_load(&mut self) {
        self.loading = None;
    }

    pub fn ready(&self) -> bool {
        self.loading == Some(Loading::Done)
    }

    pub fn next_load(&mut self, chart: &Chart) -> Load {
        use Loading as L;
        let step = self.loading.unwrap_or(L::Done);
        let mut load = Load {
            step,
            progress: 0.0,
            delay: 0.0,
            translate_stems: false,
        };
        let (next, progress) = match step {
            L::Camera => (L::Video, 0.1),
            L::Video => (L::Notes, 0.2),
            L::Notes => (L::Music, 0.4),
            L::Music => {
                // A cached header may no longer describe the tracks on disk.
                // Choose the countdown only after the full chart is loaded.
                load.translate_stems = chart.has_controllers();
                load.delay = setup_delay(load.translate_stems);
                (L::Menu, 0.0)
            }
            L::Menu => (L::Complete, 0.7),
            L::Complete => (L::Done, 1.0),
            _ => return load,
        };
        self.loading = Some(next);
        load.progress = progress;
        load
    }

    pub fn controller_events(&self, chart: &Chart, results: bool) -> bool {
        self.ready() && chart.has_controllers() && !self.menu_open() && !results
    }
}

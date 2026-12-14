//! Automatic browsing and the shared browser/playlist cover policy.
use super::{
    Screen,
    ffi::{Background, Carousel, CoverArt, Preview, PreviewStart},
};
use crate::{
    animation::Animation,
    charts::ffi::Format,
    library::ffi::{Chart, Music},
};

pub(super) struct Timers {
    background: Animation,
    pub(super) idle: Animation,
}

impl Default for Timers {
    fn default() -> Self {
        Self {
            background: Animation::timer(),
            idle: Animation::timer(),
        }
    }
}

pub fn poll_library(idle: f64) -> bool {
    idle >= 0.3
}

impl Screen {
    /// Keep a snapshot of the header. Loading a controller chart to find
    /// its beats can discover extra tracks after the selection was made.
    pub fn select_preview(&mut self, action: Preview, files: &Music) -> bool {
        if action != Preview::Restart && self.playing.same_files(files) {
            return false;
        }
        self.playing.clone_from(files);
        true
    }

    pub fn playing(&self) -> &Music {
        &self.playing
    }

    pub fn stop_preview(&mut self) {
        self.playing.stems.clear();
    }

    pub fn requires_duration(&self, chart: &Chart) -> bool {
        !self.jukebox
            && chart
                .timeline
                .needs_preview_duration(chart.format == Format::Ini)
    }

    pub fn begin_preview(&self, chart: &mut Chart, duration: f64) -> PreviewStart {
        if self.jukebox {
            return PreviewStart::default();
        }
        let seconds = chart
            .timeline
            .preview_start(chart.format == Format::Ini, duration);
        PreviewStart {
            seconds,
            analyze: seconds > 0. && !chart.has_controllers(),
        }
    }

    /// The audio clock is shared with the mixer. Read it only for the
    /// active cover when the chart supplies beat or instrument timing.
    pub fn follow_beats(&self, chart: &Chart, layout: &mut Carousel) -> bool {
        layout.controllers = false;
        layout.quarter = 0.;
        if !self.playing.same_files(&chart.music) {
            return false;
        }
        layout.controllers = chart.has_controllers();
        if layout.controllers || !chart.timeline.beats.is_empty() {
            return true;
        }
        if let Some(tempo) = chart.timeline.tempos.first() {
            layout.quarter = tempo.step;
        }
        false
    }

    pub fn ready(&self) -> bool {
        poll_library(self.timers.idle.get())
    }

    pub fn backdrop(&self, width: f32, aspect: f32) -> Background {
        background(width, aspect, self.timers.background.get())
    }

    // Avoid locking the transport while paused or during navigation.
    pub fn preview_due(&self, paused: bool) -> bool {
        !paused && self.timers.idle.get() > 1.0
    }

    pub fn step_preview(&self, ended: bool) -> Preview {
        let idle = &self.timers.idle;
        let action = if ended {
            Preview::Restart
        } else if !self.jukebox && idle.get() > 35.0 {
            Preview::Advance
        } else {
            return Preview::Keep;
        };
        idle.value.set(0.0);
        action
    }
}

pub fn background(width: f32, aspect: f32, clock: f64) -> Background {
    let zoom = width > 512.0 && aspect > 1.1;
    let x = 0.05 * clock;
    Background {
        zoom,
        scale: if zoom {
            (clock.sin() * 0.15 + 1.15) as f32
        } else {
            1.0
        },
        left: x as f32,
        right: (x + 5.0) as f32,
    }
}

pub fn cover_art(
    cover: bool,
    background: bool,
    dance: bool,
    drums: bool,
    instruments: bool,
) -> CoverArt {
    if cover {
        CoverArt::Cover
    } else if background {
        CoverArt::Background
    } else if dance {
        CoverArt::Dance
    } else if drums {
        CoverArt::Band
    } else if instruments {
        CoverArt::Instrument
    } else {
        CoverArt::Singing
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        animation::WALL,
        browser::{
            ffi::{Carousel, Preview},
            screen,
        },
        input::ffi::{NavButton, NavMenu},
    };

    #[test]
    fn preview_waits_for_navigation_and_distinguishes_timeout_from_eof() {
        WALL.set(0);
        let mut picker = screen();
        WALL.set(299_000_000);
        assert!(!picker.ready());
        WALL.set(300_000_000);
        assert!(picker.ready());
        WALL.set(1_000_000_000);
        assert!(!picker.preview_due(false));
        for second in 2..=35 {
            WALL.set(second * 1_000_000_000);
            assert!(picker.ready());
            assert!(picker.preview_due(false));
            assert_eq!(picker.step_preview(false), Preview::Keep);
        }
        WALL.set(35_100_000_000);
        assert!(!picker.preview_due(true));
        assert!(picker.preview_due(false));
        assert_eq!(picker.step_preview(false), Preview::Advance);
        assert!(!picker.ready());
        picker.jukebox = true;
        for second in 36..=81 {
            WALL.set(second * 1_000_000_000);
            picker.ready();
        }
        assert!(picker.preview_due(false));
        assert_eq!(picker.step_preview(false), Preview::Keep);
        assert_eq!(picker.step_preview(true), Preview::Restart);
        assert!(!picker.ready());
    }

    #[test]
    fn navigation_resets_cover_pulse_but_background_keeps_scrolling() {
        WALL.set(0);
        let mut picker = screen();
        WALL.set(3_000_000_000);
        assert!(picker.ready());
        let layout = || Carousel {
            total: 1,
            ..Default::default()
        };
        let covers = picker.carousel(layout(), &[]);
        assert_eq!(covers.entries[0].brightness, 2.0);
        assert_eq!(covers.queue_brightness, 1.0);
        assert_eq!(picker.backdrop(512.0, 1.0).left, 0.05);
        picker.handle(NavButton::NONE, NavMenu::B_NEXT, Default::default());
        assert!(!picker.ready());
        assert_eq!(picker.carousel(layout(), &[]).queue_brightness, 1.0);
        WALL.set(4_000_000_000);
        assert_eq!(picker.carousel(layout(), &[]).queue_brightness, 2.0);
        assert_eq!(picker.backdrop(512.0, 1.0).left, 0.1);
    }
}

/// Stable indices for the renderer's textures. Both the playlist and
/// browser keep a separate cache, with the original screen lifetimes.
#[derive(Default)]
pub struct Artwork {
    files: std::collections::HashMap<std::path::PathBuf, usize>,
}

pub fn artwork() -> Box<Artwork> {
    Box::default()
}

impl Artwork {
    pub fn slot(&mut self, file: &[u8]) -> std::io::Result<usize> {
        let path = crate::library::native_path(file)?;
        if let Some(&slot) = self.files.get(path) {
            return Ok(slot);
        }
        let slot = self.files.len();
        self.files.insert(path.into(), slot);
        Ok(slot)
    }

    pub fn clear(&mut self) {
        self.files.clear();
    }
}

#[cfg(test)]
mod selection_tests {
    use crate::{
        browser::{
            ffi::{Carousel, Preview},
            screen,
        },
        charts::ffi::Format,
        library::empty_chart,
    };

    #[test]
    fn header_files_survive_note_loading_until_the_next_browser_update() {
        let mut picker = screen();
        let mut chart = empty_chart(0);
        assert!(!picker.select_preview(Preview::Keep, &chart.music));
        chart.music.set_track("MAIN", b"one.ogg");
        assert!(picker.select_preview(Preview::Keep, &chart.music));
        assert!(!picker.select_preview(Preview::Advance, &chart.music));
        assert!(picker.select_preview(Preview::Restart, &chart.music));
        chart.music.set_track("GUITAR", b"second.ogg");
        assert_eq!(picker.playing().stems.len(), 1);
        assert!(picker.select_preview(Preview::Keep, &chart.music));
        assert_eq!(picker.playing().stems.len(), 2);
        picker.stop_preview();
        assert!(picker.playing().stems.is_empty());
    }

    #[test]
    fn jukebox_never_probes_or_replaces_the_unset_start() {
        let mut picker = screen();
        let mut chart = empty_chart(0);
        chart.format = Format::Txt;
        chart.timeline.preview = f64::NAN;
        picker.jukebox = true;
        assert!(!picker.requires_duration(&chart));
        assert_eq!(picker.begin_preview(&mut chart, 65.).seconds, 0.);
        assert!(chart.timeline.preview.is_nan());
        picker.jukebox = false;
        assert!(picker.requires_duration(&chart));
        let result = picker.begin_preview(&mut chart, 65.);
        assert_eq!(result.seconds, 30.);
        assert!(result.analyze);
        assert!(!picker.requires_duration(&chart));
        chart.timeline.preview = f64::NAN;
        chart.format = Format::Ini;
        assert!(!picker.requires_duration(&chart));
        assert_eq!(picker.begin_preview(&mut chart, 65.).seconds, 5.);
        chart.timeline.preview = 0.;
        assert!(!picker.begin_preview(&mut chart, 65.).analyze);
    }

    #[test]
    fn unrelated_cover_entries_do_not_follow_the_playing_beat() {
        let mut picker = screen();
        let mut chart = empty_chart(0);
        chart.music.set_track("MAIN", b"one.ogg");
        chart.timeline.beats.push(0.);
        let mut layout = Carousel::default();
        assert!(!picker.follow_beats(&chart, &mut layout));
        picker.select_preview(Preview::Keep, &chart.music);
        assert!(picker.follow_beats(&chart, &mut layout));
        chart.timeline.beats.clear();
        chart
            .timeline
            .tempos
            .push(crate::charts::initial_tempo(120., 0.).unwrap());
        assert!(!picker.follow_beats(&chart, &mut layout));
        assert_eq!(layout.quarter, 0.125);
        chart.band.add_header("GUITAR");
        chart.timeline.preview = 10.;
        assert!(picker.follow_beats(&chart, &mut layout));
        assert!(layout.controllers);
        assert_eq!(layout.quarter, 0.);
        assert!(!picker.begin_preview(&mut chart, 60.).analyze);
        chart.band.parts.clear();
        chart.dance.tracks.push(Default::default());
        assert!(!picker.begin_preview(&mut chart, 60.).analyze);
        picker.stop_preview();
        assert!(!picker.follow_beats(&chart, &mut layout));
        assert!(!layout.controllers);
    }
}

//! Automatic browsing and the shared browser/playlist cover policy.
use super::Screen;
use super::ffi::{Background, CoverArt, Preview};

pub fn poll_library(idle: f64) -> bool {
    idle >= 0.3
}

impl Screen {
    pub fn preview(&self, idle: f64, paused: bool, ended: bool) -> Preview {
        if paused || idle <= 1.0 {
            Preview::Keep
        } else if ended {
            Preview::Restart
        } else if !self.jukebox && idle > 35.0 {
            Preview::Advance
        } else {
            Preview::Keep
        }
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

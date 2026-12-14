//! Live chart data and the compact metadata retained between plays.
use super::ffi::{Chart, Header};
use crate::{charts, guitar};

pub fn empty_chart() -> Chart {
    Chart {
        info: Default::default(),
        timeline: charts::timeline(),
        vocals: charts::vocal_parts(0),
        band: Default::default(),
        dance: Default::default(),
    }
}

impl Header {
    pub fn restore(&self) -> Chart {
        let mut timeline = charts::timeline();
        timeline.preview = self.preview_start;
        timeline.duration = self.duration;
        if self.has_bpm {
            timeline.cached_bpm(self.bpm);
        }
        Chart {
            info: self.info.clone(),
            timeline,
            vocals: charts::vocal_parts(self.vocals),
            band: guitar::cached_band(self.keyboard, self.drums, self.guitars),
            dance: if self.dance {
                charts::cached_dance()
            } else {
                Default::default()
            },
        }
    }
}

impl Chart {
    /// File paths and locale-specific sort keys are supplied by the host.
    /// Probed playback duration was never part of a newly written cache.
    pub fn cache_header(&self, status: i32, mtime: i64) -> Header {
        let tempo = self.timeline.tempos.first();
        Header {
            info: self.info.clone(),
            preview_start: self.timeline.preview,
            has_bpm: tempo.is_some(),
            bpm: tempo.map_or(0., |first| 15. / first.step),
            vocals: self.vocals.tracks.len(),
            keyboard: self.band.has("Keyboard"),
            drums: self.band.has("Drums"),
            guitars: self.band.has_guitars(),
            dance: !self.dance.tracks.is_empty(),
            status,
            mtime,
            ..Header::default()
        }
    }

    pub fn drop_notes(&mut self) {
        self.vocals.drop_notes();
        self.band.drop_notes();
        self.dance.drop_steps();
    }
}

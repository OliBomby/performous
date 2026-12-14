//! Live chart data and the compact metadata retained between plays.
use super::ffi::{Chart, Format, Header, LoadStatus};
use crate::{charts, guitar};

pub fn empty_chart(random_index: i32) -> Chart {
    Chart {
        status: LoadStatus::Unloaded,
        format: Format::Unknown,
        random_index,
        mtime: 0,
        has_bre: false,
        broken: false,
        warnings: String::new(),
        info: Default::default(),
        timeline: charts::timeline(),
        vocals: charts::vocal_parts(0),
        band: Default::default(),
        dance: Default::default(),
    }
}

impl Header {
    pub fn restore(&self, random_index: i32) -> Chart {
        let mut timeline = charts::timeline();
        timeline.preview = self.preview_start;
        timeline.duration = self.duration;
        if self.has_bpm {
            timeline.cached_bpm(self.bpm);
        }
        Chart {
            status: LoadStatus { repr: self.status },
            format: Format::Unknown,
            random_index,
            mtime: self.mtime,
            has_bre: false,
            broken: false,
            warnings: String::new(),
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
    pub fn detect(&mut self, raw: &[u8], text: &str) -> Result<Format, &'static str> {
        self.format = charts::format(raw, text)?;
        Ok(self.format)
    }

    pub fn finish_header(&mut self) {
        if self.status != LoadStatus::ParserError {
            self.status = LoadStatus::Header;
        }
    }

    pub fn add_warning(&mut self, message: &str) {
        if !self.warnings.is_empty() {
            self.warnings.push('\n');
        }
        self.warnings.push_str(message);
    }

    /// File paths and locale-specific sort keys are supplied by the host.
    /// Probed playback duration was never part of a newly written cache.
    pub fn cache_header(&self) -> Header {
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
            status: self.status.repr,
            mtime: self.mtime,
            ..Header::default()
        }
    }

    pub fn drop_notes(&mut self) {
        self.vocals.drop_notes();
        self.band.drop_notes();
        self.dance.drop_steps();
        self.warnings.clear();
        self.status = LoadStatus::Header;
    }
}

//! Live chart data and the compact metadata retained between plays.
use super::ffi::{Chart, Collation, ExportSong, Format, Header, LoadStatus};
use crate::{charts, guitar};
use std::str::{self, Utf8Error};

pub fn empty_chart(random_index: i32) -> Chart {
    Chart {
        keys: Default::default(),
        status: LoadStatus::Unloaded,
        format: Format::Unknown,
        random_index,
        mtime: 0,
        has_bre: false,
        broken: false,
        warnings: String::new(),
        info: Default::default(),
        music: Default::default(),
        cover: Default::default(),
        background: Default::default(),
        video: Default::default(),
        midi: Default::default(),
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
            keys: Default::default(),
            status: LoadStatus { repr: self.status },
            format: Format::Unknown,
            random_index,
            mtime: self.mtime,
            has_bre: false,
            broken: false,
            warnings: String::new(),
            info: self.info.clone(),
            music: super::ffi::Music::restore(&self.music),
            cover: super::ffi::Name {
                bytes: self.cover.as_bytes().into(),
            },
            background: super::ffi::Name {
                bytes: self.background.as_bytes().into(),
            },
            video: super::ffi::Name {
                bytes: self.video.as_bytes().into(),
            },
            midi: super::ffi::Name {
                bytes: self.midi.as_bytes().into(),
            },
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
    pub fn has_controllers(&self) -> bool {
        !self.dance.tracks.is_empty() || !self.band.parts.is_empty()
    }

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

    /// Keep the native filename bytes as the final tie-breaker, even
    /// on filesystems where names need not be UTF-8. Catalog lookups use
    /// just the first field. Its length is independent of any "__" in it.
    pub fn collate(&mut self, artist: &[u8], title: &[u8], filename: &[u8]) {
        let join = |first: &[u8], second: &[u8]| {
            let mut key = Vec::with_capacity(first.len() + second.len() + filename.len() + 4);
            key.extend_from_slice(first);
            key.extend_from_slice(b"__");
            key.extend_from_slice(second);
            key.extend_from_slice(b"__");
            key.extend_from_slice(filename);
            key
        };
        self.keys = Collation {
            by_artist: join(artist, title),
            by_title: join(title, artist),
            artist_len: artist.len(),
            title_len: title.len(),
        };
    }

    pub fn export_row(&self) -> Result<ExportSong, Utf8Error> {
        Ok(ExportSong {
            artist_key: str::from_utf8(&self.keys.by_artist)?.into(),
            title_key: str::from_utf8(&self.keys.by_title)?.into(),
            artist: self.info.artist.clone(),
            title: self.info.title.clone(),
            cover: self.cover.bytes.clone(),
        })
    }

    /// Probed playback duration was never part of a newly written cache.
    pub fn cache_header(&self) -> Result<Header, Utf8Error> {
        let tempo = self.timeline.tempos.first();
        let by_artist = str::from_utf8(&self.keys.by_artist)?;
        let by_title = str::from_utf8(&self.keys.by_title)?;
        Ok(Header {
            artist_only: by_artist
                .get(..self.keys.artist_len)
                .unwrap_or_default()
                .into(),
            title_only: by_title
                .get(..self.keys.title_len)
                .unwrap_or_default()
                .into(),
            by_artist: by_artist.into(),
            by_title: by_title.into(),
            info: self.info.clone(),
            music: self.music.cache_slots()?,
            cover: str::from_utf8(&self.cover.bytes)?.into(),
            background: str::from_utf8(&self.background.bytes)?.into(),
            video: str::from_utf8(&self.video.bytes)?.into(),
            midi: str::from_utf8(&self.midi.bytes)?.into(),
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
        })
    }

    pub fn drop_notes(&mut self) {
        self.vocals.drop_notes();
        self.band.drop_notes();
        self.dance.drop_steps();
        self.warnings.clear();
        self.status = LoadStatus::Header;
    }
}

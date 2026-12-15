//! Live chart data and the compact metadata retained between plays.
use super::ffi::{Chart, Collation, ExportSong, Format, Header, LoadStatus};
use crate::{charts, guitar};
use std::str::{self, Utf8Error};
use std::sync::atomic::{AtomicBool, Ordering};

/// The scanner and the current performance can hold the same chart.
/// Changing its flag must not require an exclusive borrow of all notes.
#[derive(Default)]
pub struct BrokenFlag(AtomicBool);

impl Chart {
    pub fn is_broken(&self) -> bool {
        self.broken.0.load(Ordering::Relaxed)
    }

    pub fn set_broken(&self, broken: bool) {
        self.broken.0.store(broken, Ordering::Relaxed);
    }
}

pub fn empty_chart(random_index: i32) -> Chart {
    Chart {
        folder: Vec::new(),
        filename: Vec::new(),
        keys: Default::default(),
        status: LoadStatus::Unloaded,
        format: Format::Unknown,
        random_index,
        mtime: 0,
        has_bre: false,
        broken: Box::default(),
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
    pub fn restore_chart(
        &self,
        random_index: i32,
        locale: &super::ffi::ChartText,
    ) -> Result<Chart, String> {
        let mut chart = self.restore(random_index);
        // Cached keys can belong to a different language or ignore list.
        chart.refresh_keys(locale)?;
        Ok(chart)
    }

    pub fn restore(&self, random_index: i32) -> Chart {
        let mut timeline = charts::timeline();
        timeline.preview = self.preview_start;
        timeline.duration = self.duration;
        if self.has_bpm {
            timeline.cached_bpm(self.bpm);
        }
        Chart {
            folder: self.folder.as_bytes().into(),
            filename: self.filename.as_bytes().into(),
            keys: Default::default(),
            status: LoadStatus { repr: self.status },
            format: Format::Unknown,
            random_index,
            mtime: self.mtime,
            has_bre: false,
            broken: Box::default(),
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
    /// Unix paths are native bytes. Windows supplies UTF-8. Never normalize
    /// either spelling, since path sorting and old cache keys depend on it.
    pub fn set_source(&mut self, folder: &[u8], filename: &[u8]) {
        self.folder.clear();
        self.folder.extend_from_slice(folder);
        self.filename.clear();
        self.filename.extend_from_slice(filename);
    }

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

    pub(super) fn refresh_keys(&mut self, host: &super::ffi::ChartText) -> Result<(), String> {
        self.keys =
            host.locale()
                .with_keys(&self.info.artist, &self.info.title, |artist, title| {
                    #[cfg(windows)]
                    let filename = crate::logging::ffi::narrow_path(&self.filename)
                        .map_err(|e| e.to_string())?;
                    #[cfg(not(windows))]
                    let filename = &self.filename;
                    Ok(Collation::new(artist, title, filename.as_slice()))
                })?;
        Ok(())
    }

    pub fn collate(&mut self, artist: &[u8], title: &[u8], filename: &[u8]) {
        self.keys = Collation::new(artist, title, filename);
    }
}

impl Collation {
    /// Keep the native filename bytes as the final tie-breaker, even
    /// on filesystems where names need not be UTF-8. Catalog lookups use
    /// just the first field. Its length is independent of any "__" in it.
    fn new(artist: &[u8], title: &[u8], filename: &[u8]) -> Self {
        let join = |first: &[u8], second: &[u8]| {
            let mut key = Vec::with_capacity(first.len() + second.len() + filename.len() + 4);
            key.extend_from_slice(first);
            key.extend_from_slice(b"__");
            key.extend_from_slice(second);
            key.extend_from_slice(b"__");
            key.extend_from_slice(filename);
            key
        };
        Self {
            by_artist: join(artist, title),
            by_title: join(title, artist),
            artist_len: artist.len(),
            title_len: title.len(),
        }
    }
}

impl Chart {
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
            folder: str::from_utf8(&self.folder)?.into(),
            filename: str::from_utf8(&self.filename)?.into(),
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

#[cfg(test)]
mod sources {
    use super::*;
    #[test]
    fn header_round_trip_preserves_the_original_folder_and_filename() {
        let mut chart = empty_chart(12);
        let folder = "Música/星/../星".as_bytes();
        let file = "Música/星/../星/歌.txt".as_bytes();
        chart.set_source(folder, file);
        let restored = chart.cache_header().unwrap().restore(19);
        assert_eq!(restored.folder, folder);
        assert_eq!(restored.filename, file);
        assert_eq!(restored.random_index, 19);
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_sources_are_playable_but_omitted_from_json() {
        let mut chart = empty_chart(0);
        chart.set_source(b"root", b"root/\xff.txt");
        assert!(chart.cache_header().is_err());
        assert_eq!(chart.filename, b"root/\xff.txt");
        chart.set_source(b"\xfe", b"root.txt");
        assert!(chart.cache_header().is_err());
    }
}

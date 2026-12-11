//! Song metadata, chart notes, file format parsing, and library discovery.
//!
//! The public model keeps headers separate from chart data so a browser can
//! enumerate a library without retaining every note in memory.

use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const BACKGROUND: &str = "background";
pub const INSTRUMENTAL: &str = "Instrumental";
pub const VOCAL_LEAD: &str = "Vocals";
static CACHE_TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SongFormat {
    #[default]
    Unknown,
    UltraStar,
    StepMania,
    FretsOnFire,
    SingStar,
}

/// Select the browser preview offset from song metadata and background audio duration.
pub fn preview_start(preview_start: Option<f64>, format: SongFormat, duration: f64) -> f64 {
    preview_start.unwrap_or(if format == SongFormat::FretsOnFire || duration < 50.0 {
        5.0
    } else {
        30.0
    })
}

#[cfg(test)]
mod preview_start_tests {
    use super::{SongFormat, preview_start};

    #[test]
    fn preview_start_matches_source_threshold_and_format_rules() {
        assert_eq!(preview_start(None, SongFormat::Unknown, 0.0), 5.0);
        assert_eq!(preview_start(None, SongFormat::Unknown, 49.999), 5.0);
        assert_eq!(preview_start(None, SongFormat::Unknown, 50.0), 30.0);
        assert_eq!(preview_start(None, SongFormat::Unknown, 120.0), 30.0);
        assert_eq!(preview_start(None, SongFormat::FretsOnFire, 120.0), 5.0);
    }

    #[test]
    fn explicit_preview_start_is_returned_unchanged() {
        assert_eq!(
            preview_start(Some(-2.5), SongFormat::FretsOnFire, 20.0),
            -2.5
        );
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadStatus {
    #[default]
    None,
    Header,
    Full,
    ParserError,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    Normal,
    Golden,
    Rap,
    GoldenRap,
    Freestyle,
    Sleep,
    Tap,
    HoldBegin,
    HoldEnd,
    Roll,
    Mine,
    Lift,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub kind: NoteKind,
    pub begin: f64,
    pub end: f64,
    pub pitch: i32,
    pub syllable: String,
}
/// Same begin-time ordering used by Performous' `Note::ltBegin`.
pub fn note_lt_begin(a: &Note, b: &Note) -> bool {
    if a.begin == b.begin {
        if a.kind == b.kind {
            return false;
        }
        if a.kind == NoteKind::Sleep {
            return true;
        }
        if b.kind == NoteKind::Sleep {
            return false;
        }
    }
    a.begin < b.begin
}
/// Same end-time ordering used by Performous' `Note::ltEnd`.
pub fn note_lt_end(a: &Note, b: &Note) -> bool {
    a.end < b.end
}
/// Same duplicate predicate used by Performous' duet merge.
pub fn note_equal(a: &Note, b: &Note) -> bool {
    if a.kind == NoteKind::Sleep {
        return b.kind == NoteKind::Sleep;
    }
    a.begin == b.begin && a.end == b.end && a.pitch == b.pitch && a.kind == b.kind
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub name: String,
    pub notes: Vec<Note>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BpmSegment {
    pub begin: f64,
    pub step: f64,
    pub timestamp: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub format: SongFormat,
    pub status: LoadStatus,
    pub path: PathBuf,
    pub filename: PathBuf,
    pub title: String,
    pub artist: String,
    pub genre: String,
    pub tags: String,
    pub edition: String,
    pub creator: String,
    pub language: String,
    pub text: String,
    pub provided_by: String,
    pub comment: String,
    pub version: String,
    pub year: i32,
    pub music: BTreeMap<String, PathBuf>,
    pub cover: Option<PathBuf>,
    pub background: Option<PathBuf>,
    pub video: Option<PathBuf>,
    pub midi: Option<PathBuf>,
    pub start: f64,
    pub end: f64,
    pub video_gap: f64,
    pub preview_start: Option<f64>,
    pub bpms: Vec<BpmSegment>,
    pub stops: Vec<(f64, f64)>,
    pub beats: Vec<f64>,
    pub sections: Vec<(String, f64)>,
    pub has_bre: bool,
    pub mtime: i64,
    pub vocal_tracks: BTreeMap<String, Track>,
    pub instrument_tracks: BTreeMap<String, Track>,
    pub dance_tracks: BTreeMap<String, Track>,
    pub broken: Option<String>,
}
#[derive(Debug)]
pub enum SongError {
    Io(io::Error),
    Parse { line: usize, message: String },
}
impl std::fmt::Display for SongError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Parse { line, message } => write!(f, "line {line}: {message}"),
        }
    }
}
impl std::error::Error for SongError {}
impl From<io::Error> for SongError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl Song {
    fn from_cache_value(value: &serde_json::Value) -> Self {
        let string = |key: &str| {
            value
                .get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
        };
        let path = PathBuf::from(string("txtFileFolder"));
        let filename = PathBuf::from(string("txtFile"));
        let mut song = Self {
            path,
            filename,
            format: SongFormat::Unknown,
            status: match value
                .get("loadStatus")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(1)
            {
                -1 => LoadStatus::ParserError,
                0 => LoadStatus::None,
                _ => LoadStatus::Header,
            },
            title: string("title").into(),
            artist: string("artist").into(),
            edition: string("edition").into(),
            tags: string("tags").into(),
            version: string("version").into(),
            language: string("language").into(),
            creator: string("creator").into(),
            provided_by: string("providedBy").into(),
            comment: string("comment").into(),
            genre: string("genre").into(),
            year: value
                .get("year")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(0) as i32,
            cover: optional_path(value, "cover"),
            background: optional_path(value, "background"),
            video: optional_path(value, "videoFile"),
            midi: optional_path(value, "midiFile"),
            start: number(value, "start", 0.0),
            end: number(value, "end", 0.0),
            video_gap: number(value, "videoGap", 0.0),
            preview_start: value
                .get("previewStart")
                .and_then(serde_json::Value::as_f64),
            mtime: value
                .get("mtime")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(0),
            ..Self::default()
        };
        for (cache_key, track_key) in [
            ("songFile", BACKGROUND),
            ("instrumental", INSTRUMENTAL),
            ("vocals", VOCAL_LEAD),
            ("vocalsBacking", "Vocals backing"),
            ("preview", "Preview"),
            ("guitar", "Guitar"),
            ("bass", "Bass"),
            ("drums", "Drums"),
            ("drumsSnare", "Drums snare"),
            ("drumsCymbals", "Drums cymbals"),
            ("drumsToms", "Drums toms"),
            ("keyboard", "Keyboard"),
            ("guitarCoop", "Coop guitar"),
            ("guitarRhythm", "Rhythm guitar"),
        ] {
            if let Some(path) = optional_path(value, cache_key) {
                song.music.insert(track_key.into(), path);
            }
        }
        let vocal_count = value
            .get("vocalTracks")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        for idx in 0..vocal_count {
            let key = format!("Cached vocal {idx}");
            song.vocal_tracks.insert(
                key.clone(),
                Track {
                    name: key,
                    notes: Vec::new(),
                },
            );
        }
        if value
            .get("danceTracks")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        {
            song.dance_tracks.insert(
                "dance-single:CACHED".into(),
                Track {
                    name: "dance-single:CACHED".into(),
                    notes: Vec::new(),
                },
            );
        }
        if value
            .get("guitarTracks")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        {
            song.instrument_tracks.insert(
                "Guitar".into(),
                Track {
                    name: "Guitar".into(),
                    notes: Vec::new(),
                },
            );
        }
        if value
            .get("keyboardTracks")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        {
            song.instrument_tracks.insert(
                "Keyboard".into(),
                Track {
                    name: "Keyboard".into(),
                    notes: Vec::new(),
                },
            );
        }
        if value.get("drumTracks").and_then(serde_json::Value::as_bool) == Some(true) {
            song.instrument_tracks.insert(
                "Drums".into(),
                Track {
                    name: "Drums".into(),
                    notes: Vec::new(),
                },
            );
        }
        if let Some(bpm) = value.get("bpm").and_then(serde_json::Value::as_f64)
            && bpm > 0.0
        {
            song.bpms.push(BpmSegment {
                begin: 0.0,
                step: 15.0 / bpm,
                timestamp: 0.0,
            });
        }
        song
    }

    fn to_cache_value(&self) -> serde_json::Value {
        use serde_json::{Map, Value, json};
        let mut object = Map::new();
        let mut put_string = |key: &str, value: &str| {
            if !value.is_empty() {
                object.insert(key.into(), Value::String(value.into()));
            }
        };
        put_string("txtFileFolder", &self.path.to_string_lossy());
        put_string("txtFile", &self.filename.to_string_lossy());
        put_string("title", &self.title);
        put_string("artist", &self.artist);
        put_string("edition", &self.edition);
        put_string("tags", &self.tags);
        put_string("version", &self.version);
        put_string("language", &self.language);
        put_string("creator", &self.creator);
        put_string("providedBy", &self.provided_by);
        put_string("comment", &self.comment);
        put_string("genre", &self.genre);
        for (key, value) in [
            ("cover", self.cover.as_ref()),
            ("background", self.background.as_ref()),
            ("videoFile", self.video.as_ref()),
            ("midiFile", self.midi.as_ref()),
        ] {
            if let Some(path) = value {
                object.insert(
                    key.into(),
                    Value::String(path.to_string_lossy().into_owned()),
                );
            }
        }
        for (key, value) in [
            ("start", self.start),
            ("end", self.end),
            ("videoGap", self.video_gap),
        ] {
            if value.is_finite() {
                object.insert(key.into(), json!(value));
            }
        }
        if let Some(value) = self.preview_start.filter(|x| x.is_finite()) {
            object.insert("previewStart".into(), json!(value));
        }
        if self.year != 0 {
            object.insert("year".into(), json!(self.year));
        }
        for (track_key, cache_key) in [
            (BACKGROUND, "songFile"),
            (INSTRUMENTAL, "instrumental"),
            (VOCAL_LEAD, "vocals"),
            ("Vocals backing", "vocalsBacking"),
            ("Preview", "preview"),
            ("Guitar", "guitar"),
            ("Bass", "bass"),
            ("Drums", "drums"),
            ("Drums snare", "drumsSnare"),
            ("Drums cymbals", "drumsCymbals"),
            ("Drums toms", "drumsToms"),
            ("Keyboard", "keyboard"),
            ("Coop guitar", "guitarCoop"),
            ("Rhythm guitar", "guitarRhythm"),
        ] {
            if let Some(path) = self.music.get(track_key) {
                object.insert(
                    cache_key.into(),
                    Value::String(path.to_string_lossy().into_owned()),
                );
            }
        }
        if let Some(bpm) = self.bpms.first() {
            object.insert("bpm".into(), json!(15.0 / bpm.step));
        }
        if !self.vocal_tracks.is_empty() {
            object.insert("vocalTracks".into(), json!(self.vocal_tracks.len()));
        }
        object.insert(
            "keyboardTracks".into(),
            json!(self.instrument_tracks.contains_key("Keyboard")),
        );
        object.insert(
            "drumTracks".into(),
            json!(self.instrument_tracks.contains_key("Drums")),
        );
        object.insert("danceTracks".into(), json!(!self.dance_tracks.is_empty()));
        object.insert(
            "guitarTracks".into(),
            json!(self.instrument_tracks.keys().any(|key| !matches!(
                key.as_str(),
                "Keyboard" | "Drums" | "Drums snare" | "Drums cymbals" | "Drums toms"
            ))),
        );
        object.insert(
            "loadStatus".into(),
            json!(match self.status {
                LoadStatus::None => 0,
                LoadStatus::ParserError => -1,
                _ => 1,
            }),
        );
        object.insert("mtime".into(), json!(self.mtime));
        Value::Object(object)
    }

    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, SongError> {
        let file = path.as_ref();
        let size = fs::metadata(file)?.len();
        if !(10..=100_000).contains(&size) {
            return Err(SongError::Parse {
                line: 0,
                message: "song file has invalid size".into(),
            });
        }
        let data = read_song_text(file)?;
        let format = detect_format(&data);
        let mut song = Self {
            path: file.parent().unwrap_or_else(|| Path::new(".")).to_owned(),
            filename: file.to_owned(),
            format,
            mtime: compatible_mtime(file),
            ..Self::default()
        };
        match format {
            SongFormat::UltraStar => parse_ultrastar(&mut song, &data, false)?,
            SongFormat::StepMania => parse_stepmania(&mut song, &data, false)?,
            SongFormat::FretsOnFire => parse_frets_ini(&mut song, &data)?,
            SongFormat::SingStar => parse_singstar_header(&mut song, &data)?,
            SongFormat::Unknown => {
                return Err(SongError::Parse {
                    line: 1,
                    message: "unrecognized song format".into(),
                });
            }
        }
        guess_assets(&mut song);
        song.status = if format == SongFormat::UltraStar
            && !song
                .music
                .get(BACKGROUND)
                .is_some_and(|path| path.is_file())
        {
            LoadStatus::ParserError
        } else {
            LoadStatus::Header
        };
        Ok(song)
    }
    /// Load chart data on demand. Header fields are retained.
    pub fn load_notes(&mut self) -> Result<(), SongError> {
        if matches!(self.status, LoadStatus::Full | LoadStatus::ParserError) {
            return Ok(());
        }
        let data = read_song_text(&self.filename)?;
        if self.format == SongFormat::Unknown {
            self.format = detect_format(&data);
        }
        match self.format {
            SongFormat::UltraStar => parse_ultrastar(self, &data, true)?,
            SongFormat::StepMania => parse_stepmania(self, &data, true)?,
            SongFormat::FretsOnFire => parse_frets_midi(self)?,
            SongFormat::SingStar => parse_singstar_notes(self, &data)?,
            SongFormat::Unknown => {
                return Err(SongError::Parse {
                    line: 1,
                    message: "unrecognized song format".into(),
                });
            }
        }
        self.status = LoadStatus::Full;
        Ok(())
    }
    pub fn has_vocals(&self) -> bool {
        !self.vocal_tracks.is_empty()
    }
    pub fn has_dance(&self) -> bool {
        !self.dance_tracks.is_empty()
    }
    pub fn has_instruments(&self) -> bool {
        !self.instrument_tracks.is_empty()
    }
    pub fn display_name(&self) -> String {
        format!("{} by {}", self.title, self.artist)
    }
    pub fn search_text(&self) -> String {
        format!(
            "{} {} {} {} {} {} {} {} {} {} {} {} {}",
            self.title,
            self.artist,
            self.genre,
            self.tags,
            self.edition,
            self.creator,
            self.language,
            self.comment,
            self.provided_by,
            self.version,
            self.text,
            self.filename.display(),
            self.path.display()
        )
    }
}

pub fn detect_format(data: &str) -> SongFormat {
    if data.starts_with("<?") {
        return SongFormat::SingStar;
    }
    let bytes = data.as_bytes();
    let chart_sniff = bytes.len() >= 2 && bytes[0] == b'#' && bytes[1].is_ascii_uppercase();
    if chart_sniff
        && data
            .chars()
            .take_while(|ch| *ch != '\n')
            .any(|ch| ch == ';')
    {
        SongFormat::StepMania
    } else if chart_sniff {
        SongFormat::UltraStar
    } else if data.get(..1024).unwrap_or(data).lines().any(|line| {
        let line = line.trim_start();
        line.get(..6)
            .is_some_and(|header| header.eq_ignore_ascii_case("[song]"))
            && line.get(6..).is_some_and(|tail| {
                let tail = tail.trim_start();
                tail.is_empty() || tail.starts_with(';') || tail.starts_with('#')
            })
    }) {
        SongFormat::FretsOnFire
    } else {
        SongFormat::Unknown
    }
}
fn asset(song: &Song, value: &str) -> PathBuf {
    let p = Path::new(value.trim());
    if p.is_absolute() {
        p.to_owned()
    } else {
        song.path.join(p)
    }
}
fn guess_assets(song: &mut Song) {
    let Ok(entries) = fs::read_dir(&song.path) else {
        return;
    };
    let files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    let has_ext = |path: &Path, extensions: &[&str]| {
        path.extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| extensions.iter().any(|e| x.eq_ignore_ascii_case(e)))
    };
    let find = |names: &[&str], extensions: &[&str]| {
        files
            .iter()
            .find(|p| {
                has_ext(p, extensions)
                    && p.file_stem().and_then(|x| x.to_str()).is_some_and(|stem| {
                        names.iter().any(|name| stem.eq_ignore_ascii_case(name))
                    })
            })
            .cloned()
    };
    if song.cover.is_none() {
        song.cover = find(
            &["cover", "album", "label", "banner", "bn"],
            &["png", "jpg", "jpeg", "webp", "svg"],
        )
        .or_else(|| {
            files
                .iter()
                .find(|p| has_ext(p, &["png", "jpg", "jpeg", "webp", "svg"]))
                .cloned()
        });
    }
    if song.background.is_none() {
        song.background = find(
            &["background", "bg"],
            &["png", "jpg", "jpeg", "webp", "svg"],
        );
    }
    if song.video.is_none() {
        song.video = files
            .iter()
            .find(|p| {
                has_ext(
                    p,
                    &[
                        "avi", "mpg", "mpeg", "flv", "mov", "mp4", "mkv", "m4v", "webm",
                    ],
                )
            })
            .cloned();
    }
    for (key, names) in [
        ("Preview", &["preview"][..]),
        ("Guitar", &["guitar"][..]),
        ("Bass", &["bass", "rhythm"][..]),
        ("Drums", &["drums", "drums_1"][..]),
        ("Drums snare", &["drums_2"][..]),
        ("Drums cymbals", &["drums_3"][..]),
        ("Drums toms", &["drums_4"][..]),
        ("Keyboard", &["keyboard", "keys"][..]),
        ("Coop guitar", &["guitar_coop"][..]),
        ("Rhythm guitar", &["guitar_rhythm"][..]),
        ("Vocals", &["vocals", "vocals_1"][..]),
        ("Vocals backing", &["vocals_2"][..]),
        (BACKGROUND, &["song", "songs"][..]),
    ] {
        if !song.music.contains_key(key)
            && let Some(path) = find(names, &["mp3", "m4a", "ogg", "opus", "aac"])
        {
            song.music.insert(key.into(), path);
        }
    }
    if !song.music.contains_key(BACKGROUND)
        && let Some(path) = files
            .iter()
            .find(|p| has_ext(p, &["mp3", "m4a", "ogg", "opus", "aac"]))
            .cloned()
    {
        song.music.insert(BACKGROUND.into(), path);
    }
}
fn parse_float(v: &str, line: usize) -> Result<f64, SongError> {
    v.trim().parse().map_err(|_| SongError::Parse {
        line,
        message: format!("invalid number: {v}"),
    })
}
fn optional_path(value: &serde_json::Value, key: &str) -> Option<PathBuf> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}
fn compatible_mtime(path: &Path) -> i64 {
    let Some(time) = fs::metadata(path)
        .ok()
        .and_then(|metadata| metadata.modified().ok())
    else {
        return 0;
    };
    let unix_ns: i128 = match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(duration) => duration.as_nanos().min(i128::MAX as u128) as i128,
        Err(error) => -(error.duration().as_nanos().min(i128::MAX as u128) as i128),
    };
    #[cfg(target_os = "linux")]
    let value = unix_ns - 6_437_664_000_000_000_000i128; // libstdc++ file_clock epoch: 2174-01-01.
    #[cfg(target_os = "windows")]
    let value = (unix_ns + 11_644_473_600_000_000_000i128) / 100; // MSVC FILETIME epoch and 100 ns ticks.
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let value = unix_ns;
    value.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

fn atomic_replace(destination: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let filename = destination
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let (temporary, mut file) = loop {
        let id = CACHE_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{filename}.{}.{}.tmp", std::process::id(), id));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        replace_temp(&temporary, destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result?;
    #[cfg(unix)]
    if let Ok(directory) = fs::File::open(parent) {
        let _ = directory.sync_all();
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_temp(temporary: &Path, destination: &Path) -> io::Result<()> {
    fs::rename(temporary, destination)
}

#[cfg(windows)]
fn replace_temp(temporary: &Path, destination: &Path) -> io::Result<()> {
    if !destination.exists() {
        return fs::rename(temporary, destination);
    }
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let filename = destination
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let backup = parent.join(format!(".{filename}.{}.bak", std::process::id()));
    if backup.exists() {
        fs::remove_file(&backup)?;
    }
    fs::rename(destination, &backup)?;
    match fs::rename(temporary, destination) {
        Ok(()) => {
            let _ = fs::remove_file(backup);
            Ok(())
        }
        Err(error) => {
            let _ = fs::rename(&backup, destination);
            Err(error)
        }
    }
}

fn read_song_text(path: &Path) -> Result<String, SongError> {
    let bytes = fs::read(path)?;
    let (encoding, bom_length) = Encoding::for_bom(&bytes).unwrap_or((UTF_8, 0));
    let (decoded, had_errors) = encoding.decode_without_bom_handling(&bytes[bom_length..]);
    let text = if had_errors && std::ptr::eq(encoding, UTF_8) {
        WINDOWS_1252.decode(&bytes).0.into_owned()
    } else {
        decoded.into_owned()
    };
    if text
        .chars()
        .any(|ch| ch == '\0' || (ch.is_control() && !matches!(ch, '\r' | '\n' | '\t')))
    {
        return Err(SongError::Parse {
            line: 0,
            message: "song file contains binary data".into(),
        });
    }
    Ok(text)
}
fn number(value: &serde_json::Value, key: &str, default: f64) -> f64 {
    value
        .get(key)
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(default)
}
fn parse_ultrastar(song: &mut Song, data: &str, full: bool) -> Result<(), SongError> {
    let mut bpm = 0.0;
    let mut gap = 0.0;
    let mut relative = false;
    let mut shift = 0i64;
    let mut tracks: BTreeMap<String, Vec<Note>> = BTreeMap::new();
    let mut current_track = VOCAL_LEAD.to_owned();
    let mut both_players = false;
    if full {
        song.vocal_tracks.clear();
    }
    let mut in_notes = false;
    for (i, raw) in data.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if !in_notes && line.starts_with('#') {
            let Some((k, v)) = line[1..].split_once(':') else {
                return Err(SongError::Parse {
                    line: n,
                    message: "expected #key:value".into(),
                });
            };
            let key = k.trim().to_ascii_uppercase();
            let value = v.trim();
            match key.as_str() {
                "TITLE" => song.title = value.into(),
                "ARTIST" => song.artist = value.into(),
                "GENRE" => song.genre = value.into(),
                "EDITION" => song.edition = value.into(),
                "CREATOR" => song.creator = value.into(),
                "LANGUAGE" => song.language = value.into(),
                "TAGS" => song.tags = value.into(),
                "COMMENT" => song.comment = value.into(),
                "PROVIDEDBY" => song.provided_by = value.into(),
                "YEAR" => song.year = value.parse().unwrap_or(0),
                "BPM" => bpm = parse_float(value, n)?,
                "GAP" => gap = parse_float(value, n)? / 1000.,
                "RELATIVE" => relative = value == "YES" || value == "1",
                "START" => song.start = parse_float(value, n)?,
                "END" => song.end = parse_float(value, n)?,
                "VIDEOGAP" => song.video_gap = parse_float(value, n)?,
                "PREVIEWSTART" => song.preview_start = Some(parse_float(value, n)?),
                "MP3" | "AUDIO" => {
                    let p = asset(song, value);
                    song.music.insert(BACKGROUND.into(), p);
                }
                "INSTRUMENTAL" => {
                    let p = asset(song, value);
                    song.music.insert(INSTRUMENTAL.into(), p);
                }
                "COVER" => song.cover = Some(asset(song, value)),
                "BACKGROUND" => song.background = Some(asset(song, value)),
                "VIDEO" => song.video = Some(asset(song, value)),
                "P1" | "DUETSINGERP1" => {
                    song.vocal_tracks.insert(
                        VOCAL_LEAD.into(),
                        Track {
                            name: value.into(),
                            notes: vec![],
                        },
                    );
                }
                "P2" | "DUETSINGERP2" => {
                    song.vocal_tracks.insert(
                        "Vocals backing".into(),
                        Track {
                            name: value.into(),
                            notes: vec![],
                        },
                    );
                }
                _ => {}
            }
            if key == "BPM" && bpm > 0.0 {
                song.bpms = vec![BpmSegment {
                    begin: gap,
                    step: 15.0 / bpm,
                    timestamp: 0.0,
                }];
            }
            continue;
        }
        if line.starts_with('#') {
            in_notes = true;
            continue;
        }
        if !in_notes && bpm > 0.0 {
            song.bpms = vec![BpmSegment {
                begin: gap,
                step: 15.0 / bpm,
                timestamp: 0.0,
            }];
        }
        in_notes = true;
        if !full {
            continue;
        }
        if line == "E" {
            break;
        }
        if line.starts_with("P ")
            || line.starts_with("P1")
            || line.starts_with("P2")
            || line.starts_with("P3")
        {
            let player = line
                .chars()
                .rev()
                .find(|c| matches!(c, '1' | '2' | '3'))
                .unwrap_or('1');
            current_track = if player == '2' {
                "Vocals backing".into()
            } else {
                VOCAL_LEAD.into()
            };
            both_players = player == '3';
            continue;
        }
        if let Some(rest) = line.strip_prefix('B') {
            let p: Vec<_> = rest.split_whitespace().collect();
            if p.len() >= 2 {
                let beat = parse_float(p[0], n)?;
                let val = parse_float(p[1], n)?;
                let prev = song.bpms.last().copied();
                let begin = prev.map_or(gap, |x| x.begin + (beat - x.timestamp) * x.step);
                song.bpms.push(BpmSegment {
                    begin,
                    step: 15.0 / val,
                    timestamp: beat,
                });
            }
            continue;
        }
        let mut fields = line.split_whitespace();
        let Some(kind) = fields.next() else { continue };
        if kind.starts_with('P') {
            continue;
        }
        let Some(ts) = fields.next() else {
            continue;
        };
        let ts_token = ts;
        let kind_char = kind.chars().next().unwrap_or(' ');
        if kind_char == '-' {
            let raw_start: i64 = ts.parse().map_err(|_| SongError::Parse {
                line: n,
                message: "invalid sleep timestamp".into(),
            })?;
            let raw_end: i64 = fields
                .next()
                .map(|value| {
                    value.parse().map_err(|_| SongError::Parse {
                        line: n,
                        message: "invalid sleep end timestamp".into(),
                    })
                })
                .transpose()?
                .unwrap_or(raw_start);
            let end = raw_end + shift;
            let target = tracks.entry(current_track.clone()).or_default();
            if let Some(phrase_end) = target
                .last()
                .filter(|note| note.kind != NoteKind::Sleep)
                .map(|note| note.end)
            {
                target.push(Note {
                    kind: NoteKind::Sleep,
                    begin: phrase_end,
                    end: phrase_end,
                    pitch: 0,
                    syllable: String::new(),
                });
            }
            if relative {
                shift = end;
            }
            continue;
        }
        let (Some(len), Some(pitch_token)) = (fields.next(), fields.next()) else {
            continue;
        };
        let len_token = len;
        let ts: i64 = ts.parse().map_err(|_| SongError::Parse {
            line: n,
            message: "invalid note timestamp".into(),
        })?;
        let len: i64 = len_token.parse().map_err(|_| SongError::Parse {
            line: n,
            message: "invalid note length".into(),
        })?;
        let pitch = pitch_token.parse().map_err(|_| SongError::Parse {
            line: n,
            message: "invalid note pitch".into(),
        })?;
        let mut cursor = 0;
        for token in [kind, ts_token, len_token, pitch_token] {
            while line
                .as_bytes()
                .get(cursor)
                .is_some_and(u8::is_ascii_whitespace)
            {
                cursor += 1;
            }
            cursor += token.len();
        }
        let lyric_tail = line
            .get(cursor..)
            .and_then(|tail| tail.strip_prefix(' '))
            .unwrap_or("");
        let t = if relative { ts + shift } else { ts };
        let kind = match kind_char {
            ':' => NoteKind::Normal,
            '*' => NoteKind::Golden,
            'F' => NoteKind::Freestyle,
            'R' => NoteKind::Rap,
            'G' => NoteKind::GoldenRap,
            _ => continue,
        };
        let seconds = |beat: f64| {
            song.bpms
                .iter()
                .rev()
                .find(|s| s.timestamp <= beat)
                .map_or(gap, |s| s.begin + (beat - s.timestamp) * s.step)
        };
        let note = Note {
            kind,
            begin: seconds(t as f64),
            end: seconds((t + len.max(1)) as f64),
            pitch,
            syllable: lyric_tail.to_owned(),
        };
        let target = tracks.entry(current_track.clone()).or_default();
        if relative && target.is_empty() {
            shift = t;
        }
        target.push(note.clone());
        if both_players {
            let other = if current_track == VOCAL_LEAD {
                "Vocals backing"
            } else {
                VOCAL_LEAD
            };
            tracks.entry(other.into()).or_default().push(note);
        }
    }
    let _ = shift;
    if song.title.is_empty() || song.artist.is_empty() {
        return Err(SongError::Parse {
            line: 0,
            message: "required title or artist missing".into(),
        });
    }
    if !full && song.vocal_tracks.is_empty() {
        song.vocal_tracks.insert(
            VOCAL_LEAD.into(),
            Track {
                name: VOCAL_LEAD.into(),
                notes: Vec::new(),
            },
        );
    }
    if full {
        for (key, notes) in tracks {
            song.vocal_tracks
                .entry(key.clone())
                .or_insert_with(|| Track {
                    name: key,
                    notes: Vec::new(),
                })
                .notes
                .extend(notes);
        }
        if song.vocal_tracks.contains_key("Vocals backing") {
            let mut merged = Vec::new();
            if let Some(track) = song.vocal_tracks.get(VOCAL_LEAD) {
                merged.extend(track.notes.iter().cloned());
            }
            if let Some(track) = song.vocal_tracks.get("Vocals backing") {
                merged.extend(track.notes.iter().cloned());
            }
            merged.sort_by(|a, b| {
                if note_lt_begin(a, b) {
                    std::cmp::Ordering::Less
                } else if note_lt_begin(b, a) {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            });
            merged.dedup_by(|a, b| note_equal(a, b));
            song.vocal_tracks.insert(
                "Together".into(),
                Track {
                    name: "Together".into(),
                    notes: merged,
                },
            );
        }
    }
    Ok(())
}

fn parse_stepmania(song: &mut Song, data: &str, full: bool) -> Result<(), SongError> {
    song.bpms.clear();
    song.stops.clear();
    song.dance_tracks.clear();
    song.beats.clear();
    let mut fields = BTreeMap::new();
    let mut current = String::new();
    let mut value = String::new();
    let mut gap = 0.0;
    for line in data.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix('#') {
            if !current.is_empty() {
                fields.insert(
                    current.clone(),
                    value.trim().trim_end_matches(';').trim().to_owned(),
                );
            }
            let Some((k, v)) = rest.split_once(':') else {
                continue;
            };
            current = k.trim().to_ascii_uppercase();
            value = v.to_owned();
            if current == "NOTES" {
                break;
            }
        } else if !current.is_empty() {
            value.push_str(l);
        }
    }
    for (key, target) in [
        ("TITLE", 0),
        ("ARTIST", 1),
        ("MUSIC", 2),
        ("BANNER", 3),
        ("BACKGROUND", 4),
        ("SAMPLESTART", 5),
    ] {
        if let Some(v) = fields.get(key) {
            match target {
                0 => song.title = v.clone(),
                1 => song.artist = v.clone(),
                2 => {
                    song.music.insert(BACKGROUND.into(), asset(song, v));
                }
                3 => song.cover = Some(asset(song, v)),
                4 => song.background = Some(asset(song, v)),
                _ => song.preview_start = v.parse().ok(),
            }
        }
    }
    if let Some(offset) = fields.get("OFFSET") {
        gap = -parse_float(offset, 1)?;
    }
    if let Some(v) = fields.get("BPMS") {
        for pair in v.split(',') {
            if let Some((beat, b)) = pair.split_once('=') {
                let beat = parse_float(beat, 1)?;
                let bpm = parse_float(b, 1)?;
                let timestamp = beat * 4.0;
                let begin = song.bpms.last().map_or(gap, |previous| {
                    previous.begin + (timestamp - previous.timestamp) * previous.step
                });
                song.bpms.push(BpmSegment {
                    begin,
                    timestamp,
                    step: 15. / bpm,
                });
            }
        }
    }
    let time_at = |tick: f64| {
        song.bpms
            .iter()
            .rev()
            .find(|segment| segment.timestamp <= tick)
            .map_or(gap, |segment| {
                segment.begin + (tick - segment.timestamp) * segment.step
            })
    };
    if let Some(stops) = fields.get("STOPS") {
        for pair in stops.split(',') {
            if let Some((beat, duration)) = pair.split_once('=') {
                song.stops.push((
                    time_at(parse_float(beat, 1)? * 4.0),
                    parse_float(duration, 1)?,
                ));
            }
        }
    }
    if song.title.is_empty() || song.artist.is_empty() {
        return Err(SongError::Parse {
            line: 1,
            message: "required title or artist missing".into(),
        });
    }
    // NOTES fields contain chart type, description, difficulty, meter, radar data, then measures.
    let fallback_bpm = song
        .bpms
        .first()
        .map_or(120.0, |segment| 15.0 / segment.step);
    let charts = data
        .match_indices("#NOTES:")
        .map(|(start, _)| &data[start + 7..]);
    let mut chart_no = 0;
    let mut max_chart_tick: f64 = 0.0;
    for payload in charts {
        let Some(end) = payload.find(';') else {
            continue;
        };
        let fields: Vec<_> = payload[..end].splitn(6, ':').collect();
        if fields.len() != 6 {
            continue;
        }
        let chart_type = fields[0].trim().to_ascii_lowercase();
        if !matches!(
            chart_type.as_str(),
            "dance-single"
                | "dance-double"
                | "dance-solo"
                | "pump-single"
                | "ez2-single"
                | "ez2-real"
                | "para-single"
        ) {
            continue;
        }
        let difficulty = fields[2].trim().to_ascii_uppercase();
        let track_name = format!("{chart_type}:{difficulty}:{}", fields[1].trim());
        if !full {
            song.dance_tracks.insert(
                track_name.clone(),
                Track {
                    name: track_name,
                    notes: Vec::new(),
                },
            );
            continue;
        }
        let mut notes: Vec<Note> = Vec::new();
        let mut open_holds: BTreeMap<usize, usize> = BTreeMap::new();
        let measures: Vec<_> = fields[5].split(',').collect();
        max_chart_tick = max_chart_tick.max(measures.len() as f64 * 16.0);
        for (measure_no, measure) in measures.iter().enumerate() {
            let rows: Vec<_> = measure
                .lines()
                .map(str::trim)
                .filter(|row| !row.is_empty() && !row.starts_with("//"))
                .collect();
            for (row_no, row) in rows.iter().enumerate() {
                let tick = (measure_no as f64 + row_no as f64 / rows.len().max(1) as f64) * 16.0;
                let time = song
                    .bpms
                    .iter()
                    .rev()
                    .find(|segment| segment.timestamp <= tick)
                    .map_or(gap + tick * 15.0 / fallback_bpm, |segment| {
                        segment.begin + (tick - segment.timestamp) * segment.step
                    });
                for (lane, ch) in row.chars().enumerate() {
                    let kind = match ch {
                        'M' => NoteKind::Mine,
                        'L' => NoteKind::Lift,
                        '1' | 'A'..='Z' | 'a'..='z' => NoteKind::Tap,
                        '2' => NoteKind::HoldBegin,
                        '3' => NoteKind::HoldEnd,
                        '4' => NoteKind::Roll,
                        '0' => continue,
                        _ => continue,
                    };
                    if kind == NoteKind::HoldEnd {
                        if let Some(idx) = open_holds.remove(&lane) {
                            notes[idx].end = time;
                        }
                        continue;
                    }
                    if kind == NoteKind::Mine || kind == NoteKind::Lift || kind == NoteKind::Tap {
                        notes.push(Note {
                            kind,
                            begin: time,
                            end: time,
                            pitch: lane as i32,
                            syllable: String::new(),
                        });
                    } else {
                        let idx = notes.len();
                        notes.push(Note {
                            kind,
                            begin: time,
                            end: time,
                            pitch: lane as i32,
                            syllable: String::new(),
                        });
                        open_holds.insert(lane, idx);
                    }
                }
            }
        }
        song.dance_tracks.insert(
            track_name.clone(),
            Track {
                name: track_name,
                notes,
            },
        );
        chart_no += 1;
    }
    if full {
        let time_at = |tick: f64| {
            song.bpms
                .iter()
                .rev()
                .find(|segment| segment.timestamp <= tick)
                .map_or(gap + tick * 15.0 / fallback_bpm, |segment| {
                    segment.begin + (tick - segment.timestamp) * segment.step
                })
        };
        let mut tick = 0.0;
        while tick < max_chart_tick {
            song.beats.push(time_at(tick));
            tick += 4.0;
        }
    }
    let _ = chart_no;
    Ok(())
}
fn parse_frets_ini(song: &mut Song, data: &str) -> Result<(), SongError> {
    let mut in_song = false;
    for (i, line) in data.lines().enumerate() {
        let l = line.trim();
        if l.starts_with('[') {
            in_song = l.eq_ignore_ascii_case("[song]");
            if !in_song {
                break;
            }
            continue;
        }
        if !in_song || l.starts_with(';') || l.starts_with('#') {
            continue;
        }
        let Some((k, v)) = l.split_once('=') else {
            continue;
        };
        let val = v.trim();
        match k.trim().to_ascii_lowercase().as_str() {
            "name" => song.title = val.into(),
            "artist" => song.artist = val.into(),
            "genre" => song.genre = val.into(),
            "frets" => song.creator = val.into(),
            "cover" => song.cover = Some(asset(song, val)),
            "background" => song.background = Some(asset(song, val)),
            "video" => song.video = Some(asset(song, val)),
            "delay" => song.start = val.parse::<f64>().unwrap_or(0.) / 1000.,
            "video_start_time" => song.video_gap = val.parse::<f64>().unwrap_or(0.) / 1000.,
            "preview_start_time" => song.preview_start = val.parse::<f64>().ok().map(|x| x / 1000.),
            _ => {}
        }
        let _ = i;
    }
    if song.title.is_empty() || song.artist.is_empty() {
        return Err(SongError::Parse {
            line: 0,
            message: "required title or artist missing".into(),
        });
    }
    let standard = song.path.join("notes.mid");
    song.midi = if standard.is_file() {
        Some(standard)
    } else {
        fs::read_dir(&song.path).ok().and_then(|entries| {
            entries.flatten().map(|e| e.path()).find(|p| {
                p.extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("mid"))
            })
        })
    };
    if let Some(path) = song.midi.clone() {
        parse_midi_file(song, &path, false)?;
    }
    Ok(())
}
fn parse_frets_midi(song: &mut Song) -> Result<(), SongError> {
    let path = song.midi.clone().ok_or_else(|| SongError::Parse {
        line: 0,
        message: "Frets on Fire MIDI chart not found".into(),
    })?;
    parse_midi_file(song, &path, true)
}

fn midi_track_name(bytes: &[u8], track_count: usize) -> Option<String> {
    let raw = String::from_utf8_lossy(bytes).trim().to_owned();
    let name = match raw.as_str() {
        "T1 GEMS" => "Guitar".to_owned(),
        "HARM1" => "Harmonic 1".into(),
        "HARM2" => "Harmonic 2".into(),
        "HARM3" => "Harmonic 3".into(),
        _ if raw.starts_with("PART ") => match &raw[5..] {
            "GUITAR" => "Guitar".into(),
            "GUITAR COOP" => "Coop guitar".into(),
            "RHYTHM" => "Rhythm guitar".into(),
            "BASS" => "Bass".into(),
            "DRUM" | "DRUMS" => "Drums".into(),
            "VOCALS" => "Vocals".into(),
            "HARM1" => "Harmonic 1".into(),
            "HARM2" => "Harmonic 2".into(),
            "HARM3" => "Harmonic 3".into(),
            _ => return None,
        },
        _ if track_count == 1 => "Guitar".into(),
        _ => return None,
    };
    Some(name)
}

fn parse_midi_file(song: &mut Song, path: &Path, full: bool) -> Result<(), SongError> {
    let bytes = fs::read(path)?;
    let smf = Smf::parse(&bytes).map_err(|e| SongError::Parse {
        line: 0,
        message: format!("invalid MIDI: {e}"),
    })?;
    let division = match smf.header.timing {
        Timing::Metrical(ppq) => f64::from(ppq.as_int()),
        Timing::Timecode(_, _) => {
            return Err(SongError::Parse {
                line: 0,
                message: "SMPTE MIDI timing is unsupported".into(),
            });
        }
    };
    let mut tempos = vec![(0u64, 500_000u32)];
    let mut last_tick = 0u64;
    for track in &smf.tracks {
        let mut tick = 0u64;
        for event in track {
            tick += u64::from(event.delta.as_int());
            last_tick = last_tick.max(tick);
            if let TrackEventKind::Meta(MetaMessage::Tempo(us)) = event.kind {
                tempos.push((tick, us.as_int()));
            }
        }
    }
    tempos.sort_by_key(|entry| entry.0);
    tempos.dedup_by_key(|entry| entry.0);
    let seconds = |target: u64| {
        let mut result = 0.0;
        let mut previous_tick = 0;
        let mut tempo = 500_000u32;
        for &(at, next_tempo) in &tempos {
            if at >= target {
                break;
            }
            result += (at - previous_tick) as f64 * f64::from(tempo) / (division * 1_000_000.0);
            previous_tick = at;
            tempo = next_tempo;
        }
        result + (target - previous_tick) as f64 * f64::from(tempo) / (division * 1_000_000.0)
    };
    song.beats.clear();
    let mut beat_tick = 0u64;
    while beat_tick < last_tick.saturating_add(division as u64) {
        song.beats.push(seconds(beat_tick) + song.start);
        beat_tick = beat_tick.saturating_add(division as u64);
    }
    if let Some((_, us)) = tempos.first() {
        song.bpms = vec![BpmSegment {
            begin: 0.0,
            step: 15.0 / (60_000_000.0 / f64::from(*us)),
            timestamp: 0.0,
        }];
    }
    if !full {
        for track in &smf.tracks {
            let name = track.iter().find_map(|event| {
                if let TrackEventKind::Meta(MetaMessage::TrackName(bytes)) = event.kind {
                    midi_track_name(bytes, smf.tracks.len())
                } else {
                    None
                }
            });
            if let Some(name) = name {
                let target = if name.starts_with("Vocals") || name.starts_with("Harmonic") {
                    &mut song.vocal_tracks
                } else {
                    &mut song.instrument_tracks
                };
                target.entry(name.clone()).or_insert(Track {
                    name,
                    notes: Vec::new(),
                });
            }
        }
        return Ok(());
    }
    song.vocal_tracks.clear();
    song.instrument_tracks.clear();
    for track in &smf.tracks {
        let name = track
            .iter()
            .find_map(|event| {
                if let TrackEventKind::Meta(MetaMessage::TrackName(bytes)) = event.kind {
                    midi_track_name(bytes, smf.tracks.len())
                } else {
                    None
                }
            })
            .or_else(|| {
                if smf.tracks.len() == 1 {
                    Some("Guitar".into())
                } else {
                    None
                }
            });
        let Some(name) = name else { continue };
        let mut tick = 0u64;
        let mut active: BTreeMap<(u8, u8), Vec<u64>> = BTreeMap::new();
        let mut lyrics: BTreeMap<u64, String> = BTreeMap::new();
        let mut notes = Vec::new();
        for event in track {
            tick += u64::from(event.delta.as_int());
            match event.kind {
                TrackEventKind::Meta(MetaMessage::Text(text))
                    if String::from_utf8_lossy(text).starts_with("[section big_rock_ending]") =>
                {
                    song.has_bre = true
                }
                TrackEventKind::Meta(MetaMessage::Text(text))
                    if String::from_utf8_lossy(text).starts_with("[section ") =>
                {
                    let raw = String::from_utf8_lossy(text);
                    let section = raw.trim_start_matches("[section ").trim_end_matches(']');
                    let name = section
                        .split('_')
                        .map(|word| {
                            let mut chars = word.chars();
                            chars
                                .next()
                                .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
                                .unwrap_or_default()
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    song.sections.push((name, seconds(tick)));
                }
                TrackEventKind::Meta(MetaMessage::Lyric(text)) => {
                    lyrics.insert(tick, String::from_utf8_lossy(text).into_owned());
                }
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOn { key, vel },
                } if vel.as_int() > 0 => active
                    .entry((channel.as_int(), key.as_int()))
                    .or_default()
                    .push(tick),
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOff { key, .. },
                }
                | TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOn { key, vel: _ },
                } => {
                    if let Some(begin_tick) = active
                        .get_mut(&(channel.as_int(), key.as_int()))
                        .and_then(Vec::pop)
                    {
                        let begin = seconds(begin_tick) + song.start;
                        let end = seconds(tick) + song.start;
                        if end > begin {
                            notes.push(Note {
                                kind: NoteKind::Tap,
                                begin,
                                end,
                                pitch: i32::from(key.as_int()),
                                syllable: lyrics.remove(&begin_tick).unwrap_or_default(),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        notes.sort_by(|a, b| a.begin.total_cmp(&b.begin));
        let target = if name.starts_with("Vocals") || name.starts_with("Harmonic") {
            &mut song.vocal_tracks
        } else {
            &mut song.instrument_tracks
        };
        target.insert(name.clone(), Track { name, notes });
    }
    Ok(())
}

fn parse_singstar_header(song: &mut Song, data: &str) -> Result<(), SongError> {
    let doc = roxmltree::Document::parse(data).map_err(|e| SongError::Parse {
        line: e.pos().row as usize,
        message: e.to_string(),
    })?;
    for node in doc.root().descendants().filter(|n| n.is_comment()) {
        let text = node.text().unwrap_or("").trim();
        if let Some(v) = text.strip_prefix("Title:") {
            song.title = v.trim().replace("&amp;", "&");
        }
        if let Some(v) = text.strip_prefix("Artist:") {
            song.artist = v.trim().replace("&amp;", "&");
        }
    }
    let root = doc.root_element();
    let melody = if root.tag_name().name() == "MELODY" {
        root
    } else {
        root.descendants()
            .find(|n| n.has_tag_name("MELODY"))
            .ok_or_else(|| SongError::Parse {
                line: 0,
                message: "unable to find BPM info".into(),
            })?
    };
    let tempo = melody
        .attribute("Tempo")
        .ok_or_else(|| SongError::Parse {
            line: 0,
            message: "missing Tempo attribute".into(),
        })?
        .parse::<f64>()
        .map_err(|_| SongError::Parse {
            line: 0,
            message: "invalid Tempo".into(),
        })?;
    let resolution = melody.attribute("Resolution").unwrap_or("");
    let factor = match resolution {
        "Semiquaver" => 1.,
        "Demisemiquaver" => 2.,
        _ => {
            return Err(SongError::Parse {
                line: 0,
                message: format!("unknown tempo resolution: {resolution}"),
            });
        }
    };
    song.bpms = vec![BpmSegment {
        begin: 0.,
        timestamp: 0.,
        step: 15. / (tempo * factor),
    }];
    let tracks: Vec<_> = melody
        .children()
        .filter(|n| n.has_tag_name("TRACK"))
        .collect();
    if tracks.is_empty() {
        song.vocal_tracks.insert(
            "Player1".into(),
            Track {
                name: song.artist.clone(),
                notes: Vec::new(),
            },
        );
    } else {
        let mut names = Vec::new();
        for track in &tracks {
            let id = track.attribute("Name").ok_or_else(|| SongError::Parse {
                line: 0,
                message: "missing TRACK Name".into(),
            })?;
            let singer = track.attribute("Artist").unwrap_or(id);
            names.push(singer.to_owned());
            song.vocal_tracks.insert(
                id.into(),
                Track {
                    name: singer.into(),
                    notes: Vec::new(),
                },
            );
        }
        if names.len() > 1 {
            song.vocal_tracks.insert(
                "Together".into(),
                Track {
                    name: names.join(" & "),
                    notes: Vec::new(),
                },
            );
        }
    }
    if song.title.is_empty() || song.artist.is_empty() {
        return Err(SongError::Parse {
            line: 0,
            message: "required title or artist missing".into(),
        });
    }
    Ok(())
}
fn parse_singstar_notes(song: &mut Song, data: &str) -> Result<(), SongError> {
    parse_singstar_header(song, data)?;
    let doc = roxmltree::Document::parse(data).map_err(|e| SongError::Parse {
        line: e.pos().row as usize,
        message: e.to_string(),
    })?;
    let melody = doc
        .root()
        .descendants()
        .find(|n| n.has_tag_name("MELODY"))
        .ok_or_else(|| SongError::Parse {
            line: 0,
            message: "unable to find MELODY".into(),
        })?;
    let mut tracks: Vec<_> = melody
        .children()
        .filter(|n| n.has_tag_name("TRACK") && n.children().any(|c| c.has_tag_name("SENTENCE")))
        .collect();
    if tracks.is_empty() && melody.children().any(|c| c.has_tag_name("SENTENCE")) {
        tracks.push(melody);
    }
    if tracks.is_empty() {
        return Err(SongError::Parse {
            line: 0,
            message: "no valid tracks or sentences found".into(),
        });
    }
    for (ti, track) in tracks.iter().enumerate() {
        let key = track.attribute("Name").unwrap_or("Player1").to_owned();
        let mut ts = 0u64;
        let mut notes = Vec::new();
        for sentence in track.children().filter(|n| n.has_tag_name("SENTENCE")) {
            if let Some(part) = sentence.attribute("Part") {
                song.sections
                    .push((part.to_owned(), ts as f64 * song.bpms[0].step));
            }
            for node in sentence.children().filter(|n| n.has_tag_name("NOTE")) {
                let number = |a: &str| node.attribute(a).and_then(|v| v.parse::<f64>().ok());
                let pitch = number("MidiNote").ok_or_else(|| SongError::Parse {
                    line: 0,
                    message: "missing or invalid MidiNote".into(),
                })? as i32;
                let duration = number("Duration").ok_or_else(|| SongError::Parse {
                    line: 0,
                    message: "missing or invalid Duration".into(),
                })? as u64;
                let begin = ts as f64 * song.bpms[0].step;
                ts += duration;
                let mut lyric = node.attribute("Lyric").unwrap_or("").to_owned();
                if lyric.ends_with('-') {
                    lyric.pop();
                    if lyric.ends_with(' ') {
                        lyric.pop();
                    } else {
                        lyric.push('~');
                    }
                } else {
                    lyric.push(' ');
                }
                let kind = if node.attribute("FreeStyle").is_some() {
                    NoteKind::Freestyle
                } else if node.attribute("Bonus").is_some() {
                    NoteKind::Golden
                } else {
                    NoteKind::Normal
                };
                notes.push(Note {
                    kind,
                    begin,
                    end: ts as f64 * song.bpms[0].step,
                    pitch,
                    syllable: lyric,
                });
            }
        }
        song.vocal_tracks.insert(
            key,
            Track {
                name: format!("Player{}", ti + 1),
                notes,
            },
        );
    }
    Ok(())
}

#[derive(Clone, Debug, Default)]
pub struct SongFilter {
    pub query: String,
    pub genre: Option<String>,
    pub language: Option<String>,
    pub has_vocals: Option<bool>,
    pub has_instruments: Option<bool>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SongSort {
    #[default]
    Title,
    Artist,
    Genre,
    Edition,
    Creator,
    Language,
    Path,
}

#[derive(Clone, Debug, Default)]
pub struct SongLibrary {
    pub songs: Vec<Song>,
}
impl SongLibrary {
    pub fn sort(&mut self, by: SongSort, descending: bool) {
        self.songs.sort_by(|a, b| {
            let (ak, bk) = match by {
                SongSort::Title => (&a.title, &b.title),
                SongSort::Artist => (&a.artist, &b.artist),
                SongSort::Genre => (&a.genre, &b.genre),
                SongSort::Edition => (&a.edition, &b.edition),
                SongSort::Creator => (&a.creator, &b.creator),
                SongSort::Language => (&a.language, &b.language),
                SongSort::Path => {
                    let (Some(a), Some(b)) = (a.filename.to_str(), b.filename.to_str()) else {
                        return a.filename.cmp(&b.filename);
                    };
                    return if descending { b.cmp(a) } else { a.cmp(b) };
                }
            };
            let cmp = ak
                .to_lowercase()
                .cmp(&bk.to_lowercase())
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()));
            if descending { cmp.reverse() } else { cmp }
        });
    }
    pub fn discover(roots: impl IntoIterator<Item = PathBuf>) -> Self {
        Self::discover_with_cache(roots, BTreeMap::new())
    }
    /// Discover songs using a compatible legacy `songs.json` header cache when entries are current.
    pub fn discover_cached(
        roots: impl IntoIterator<Item = PathBuf>,
        cache_path: impl AsRef<Path>,
    ) -> Self {
        let cached = fs::read(cache_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        let mut entries = BTreeMap::new();
        if let Some(serde_json::Value::Array(values)) = cached {
            for value in values {
                let song = Song::from_cache_value(&value);
                if !song.filename.as_os_str().is_empty() {
                    entries.insert(song.filename.clone(), song);
                }
            }
        }
        Self::discover_with_cache(roots, entries)
    }
    fn discover_with_cache(
        roots: impl IntoIterator<Item = PathBuf>,
        mut cache: BTreeMap<PathBuf, Song>,
    ) -> Self {
        use std::collections::BTreeSet;
        let mut songs = Vec::new();
        let mut pending: Vec<(PathBuf, usize)> = roots.into_iter().map(|path| (path, 0)).collect();
        let mut visited = BTreeSet::new();
        while let Some((path, depth)) = pending.pop() {
            let identity = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !visited.insert(identity) {
                continue;
            }
            let Ok(entries) = fs::read_dir(&path) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    if depth < 10 {
                        pending.push((p, depth + 1));
                    }
                } else {
                    let name = p.file_name().and_then(|x| x.to_str()).unwrap_or_default();
                    let file_type = name.to_ascii_lowercase();
                    let eligible = file_type.ends_with(".txt")
                        || file_type.ends_with(".sm")
                        || name.eq_ignore_ascii_case("song.ini")
                        || name.eq_ignore_ascii_case("notes.xml");
                    let ignored = name.starts_with("._") || name.starts_with(".#");
                    if eligible && !ignored {
                        let current_mtime = compatible_mtime(&p);
                        if let Some(cached) = cache
                            .remove(&p)
                            .filter(|song| song.mtime != 0 && song.mtime == current_mtime)
                        {
                            songs.push(cached);
                        } else if let Ok(song) = Song::from_path(&p) {
                            songs.push(song);
                        }
                    }
                }
            }
        }
        songs.sort_by(|a, b| {
            a.title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()))
        });
        Self { songs }
    }
    /// Write the same JSON array format used by the legacy C++ song header cache.
    pub fn write_cache(&self, path: impl AsRef<Path>) -> io::Result<()> {
        let values: Vec<_> = self.songs.iter().map(Song::to_cache_value).collect();
        let bytes = serde_json::to_vec_pretty(&values)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        atomic_replace(path.as_ref(), &bytes)
    }
    pub fn search<'a>(&'a self, filter: &SongFilter) -> Vec<&'a Song> {
        let q = filter.query.to_lowercase();
        self.songs
            .iter()
            .filter(|s| {
                (q.is_empty() || s.search_text().to_lowercase().contains(&q))
                    && filter
                        .genre
                        .as_ref()
                        .is_none_or(|x| s.genre.eq_ignore_ascii_case(x))
                    && filter
                        .language
                        .as_ref()
                        .is_none_or(|x| s.language.eq_ignore_ascii_case(x))
                    && filter.has_vocals.is_none_or(|x| s.has_vocals() == x)
                    && filter
                        .has_instruments
                        .is_none_or(|x| s.has_instruments() == x)
            })
            .collect()
    }
}

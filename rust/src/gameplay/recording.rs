//! Input recording and JSON game reports for reproducible gameplay reports.

use super::dance::{Note as DanceNote, NoteType};
use super::guitar::{Duration, InstrumentTrack};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChartSelection {
    pub track: String,
    pub level: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Frame {
        song_time: f64,
        wall_time: f64,
    },
    Pressed {
        panel: u32,
        pressed: bool,
    },
    Input {
        button: u32,
        value: f64,
        whammy: f64,
    },
    Draw {
        song_time: f64,
        wall_time: f64,
    },
    State {
        score: f64,
        streak: i32,
        longest_streak: i32,
        starmeter: f64,
    },
    Chart {
        index: usize,
    },
    Rejoin,
}

/// A player's ordered input stream and the unique charts selected during that stream.
pub struct GameRecorder {
    start: Instant,
    entries: Vec<Entry>,
    charts: Vec<ChartSelection>,
    last_score: f64,
    last_starmeter: f64,
    last_streak: i32,
    last_longest_streak: i32,
}

impl Default for GameRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl GameRecorder {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            entries: Vec::with_capacity(100_000),
            charts: Vec::new(),
            last_score: 0.0,
            last_starmeter: 0.0,
            last_streak: 0,
            last_longest_streak: 0,
        }
    }

    fn wall_time(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
    pub fn frame(&mut self, song_time: f64) {
        let wall_time = self.wall_time();
        self.entries.push(Entry::Frame {
            song_time,
            wall_time,
        });
    }
    pub fn pressed(&mut self, panel: u32, pressed: bool) {
        self.entries.push(Entry::Pressed { panel, pressed });
    }
    pub fn input(&mut self, button: u32, value: f64, whammy: f64) {
        self.entries.push(Entry::Input {
            button,
            value,
            whammy,
        });
    }
    pub fn draw(&mut self, song_time: f64) {
        let wall_time = self.wall_time();
        self.entries.push(Entry::Draw {
            song_time,
            wall_time,
        });
    }

    pub fn state(&mut self, score: f64, streak: i32, longest_streak: i32, starmeter: f64) {
        if score == self.last_score
            && streak == self.last_streak
            && longest_streak == self.last_longest_streak
            && starmeter == self.last_starmeter
        {
            return;
        }
        self.last_score = score;
        self.last_streak = streak;
        self.last_longest_streak = longest_streak;
        self.last_starmeter = starmeter;
        self.entries.push(Entry::State {
            score,
            streak,
            longest_streak,
            starmeter,
        });
    }

    pub fn chart(&mut self, track: impl Into<String>, level: u32) -> usize {
        let selection = ChartSelection {
            track: track.into(),
            level,
        };
        let index = self
            .charts
            .iter()
            .position(|existing| existing == &selection)
            .unwrap_or_else(|| {
                self.charts.push(selection);
                self.charts.len() - 1
            });
        self.entries.push(Entry::Chart { index });
        index
    }

    pub fn rejoin(&mut self) {
        self.entries.push(Entry::Rejoin);
    }
    pub fn charts(&self) -> &[ChartSelection] {
        &self.charts
    }
    pub fn recorded_entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Convert events to the compact array representation read by the C++ replay harness.
    pub fn entries_json(&self) -> Value {
        Value::Array(
            self.entries
                .iter()
                .map(|entry| match entry {
                    Entry::Frame {
                        song_time,
                        wall_time,
                    } => json!(["f", song_time, wall_time]),
                    Entry::Pressed { panel, pressed } => json!(["p", panel, pressed]),
                    Entry::Input {
                        button,
                        value,
                        whammy,
                    } => json!(["i", button, value, whammy]),
                    Entry::Draw {
                        song_time,
                        wall_time,
                    } => json!(["d", song_time, wall_time]),
                    Entry::State {
                        score,
                        streak,
                        longest_streak,
                        starmeter,
                    } => json!(["s", score, streak, longest_streak, starmeter]),
                    Entry::Chart { index } => json!(["c", index]),
                    Entry::Rejoin => json!(["j"]),
                })
                .collect(),
        )
    }
}

/// Serialize only the five difficulty frets and shared instrument metadata tracks.
pub fn instrument_chart_json(track: &InstrumentTrack, base_pitch: u8) -> Value {
    let pitches = (0..5)
        .map(|offset| u32::from(base_pitch) + offset)
        .chain([103, 110, 111, 112, 124]);
    let mut object = serde_json::Map::new();
    for pitch in pitches {
        let Some(notes) = u8::try_from(pitch)
            .ok()
            .and_then(|key| track.notes.get(&key))
        else {
            continue;
        };
        object.insert(pitch.to_string(), durations_json(notes));
    }
    Value::Object(object)
}

pub fn dance_chart_json(notes: &[DanceNote]) -> Value {
    Value::Array(
        notes
            .iter()
            .map(|note| {
                json!([
                    note.begin,
                    note.end,
                    note.panel,
                    note_type_code(note.kind).to_string(),
                ])
            })
            .collect(),
    )
}

pub fn stops_json(stops: &[(f64, f64)]) -> Value {
    Value::Array(
        stops
            .iter()
            .map(|&(time, duration)| json!([time, duration]))
            .collect(),
    )
}

fn durations_json(notes: &[Duration]) -> Value {
    Value::Array(
        notes
            .iter()
            .map(|note| json!([note.begin, note.end]))
            .collect(),
    )
}

fn note_type_code(kind: NoteType) -> char {
    match kind {
        NoteType::Freestyle => 'F',
        NoteType::Normal => ':',
        NoteType::Golden => '*',
        NoteType::GoldenRap => 'G',
        NoteType::Slide => '+',
        NoteType::Sleep => '-',
        NoteType::Rap => 'R',
        NoteType::Tap => '1',
        NoteType::HoldBegin => '2',
        NoteType::HoldEnd => '3',
        NoteType::Roll => '4',
        NoteType::Mine => 'M',
        NoteType::Lift => 'L',
    }
}

pub fn fnv1a64_fingerprint(bytes: &[u8]) -> String {
    let hash = bytes
        .iter()
        .fold(14_695_981_039_346_656_037_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211)
        });
    format!("fnv1a64:{hash:016x}")
}

pub fn song_fingerprint(notes_file: impl AsRef<Path>) -> io::Result<String> {
    Ok(fnv1a64_fingerprint(&fs::read(notes_file)?))
}

/// Return the source report's extension spelling, including its leading dot.
pub fn notes_file_format(notes_file: impl AsRef<Path>) -> String {
    notes_file
        .as_ref()
        .extension()
        .map_or_else(String::new, |extension| {
            format!(".{}", extension.to_string_lossy())
        })
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReportBase {
    pub version: String,
    pub operating_system: String,
    pub notes_fingerprint: String,
    pub notes_format: String,
}

impl ReportBase {
    pub fn to_json(&self) -> Value {
        json!({
            "format": "performous-game-report",
            "formatVersion": 1,
            "performous": self.version,
            "environment": { "os": self.operating_system },
            "song": { "fingerprint": self.notes_fingerprint, "format": self.notes_format },
        })
    }
}

/// Build one report player object; instrument-specific settings and flags are supplied in `details`.
pub fn player_json(
    instrument: &str,
    device: &str,
    details: Value,
    charts: Value,
    recorder: &GameRecorder,
) -> Value {
    let mut player = json!({
        "instrument": instrument,
        "device": device,
        "charts": charts,
        "events": recorder.entries_json(),
    });
    if let (Some(base), Some(extra)) = (player.as_object_mut(), details.as_object()) {
        base.extend(
            extra
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        );
    }
    player
}

pub fn report_json(base: &ReportBase, song_details: Value, players: Vec<Value>) -> Value {
    let mut report = base.to_json();
    if let (Some(song), Some(extra)) = (report["song"].as_object_mut(), song_details.as_object()) {
        song.extend(
            extra
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        );
    }
    report["players"] = Value::Array(players);
    report
}

/// Write a report into a directory using the same sequential filename pattern as the game.
pub fn save_game_report(report: &Value, report_directory: impl AsRef<Path>) -> io::Result<PathBuf> {
    let directory = report_directory.as_ref();
    fs::create_dir_all(directory)?;
    for sequence in 1_u64.. {
        let path = directory.join(format!("performous-report-{sequence}.json"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                serde_json::to_writer(&mut file, report).map_err(io::Error::other)?;
                file.write_all(b"\n")?;
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    unreachable!("u64 filenames cannot be exhausted")
}

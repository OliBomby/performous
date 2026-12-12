use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use performous::audio::{Analyzer, Microphone, PitchFrame, Tone};
use performous::gameplay::{dance, guitar, recording};
use performous::songs::{Note, NoteKind, Song};

use crate::lyric_lifecycle::{LyricLifecycle, LyricNote};
use crate::settings::Settings;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Vocals,
    Dance,
    Guitar,
    Bass,
    Drums,
}

pub struct ModeChoice {
    pub mode: Mode,
    pub name: String,
    track: String,
    difficulty: Option<guitar::Difficulty>,
}

pub fn choices(song: &Song) -> Vec<ModeChoice> {
    let mut choices = Vec::new();
    for (key, track) in &song.vocal_tracks {
        if !track.notes.is_empty() {
            choices.push(ModeChoice {
                mode: Mode::Vocals,
                name: track.name.clone(),
                track: key.clone(),
                difficulty: None,
            });
        }
    }
    for (name, track) in &song.instrument_tracks {
        let mode = if name.to_lowercase().contains("drum") {
            Mode::Drums
        } else if name.to_lowercase().contains("bass") {
            Mode::Bass
        } else {
            Mode::Guitar
        };
        let Ok(track) = guitar::InstrumentTrack::try_from(track) else {
            continue;
        };
        for difficulty in guitar::Difficulty::ALL {
            if guitar::GuitarEngine::<Feedback>::has_difficulty(&track, difficulty) {
                choices.push(ModeChoice {
                    mode,
                    name: format!("{name} - {}", difficulty.name()),
                    track: name.clone(),
                    difficulty: Some(difficulty),
                });
            }
        }
    }
    for (name, track) in &song.dance_tracks {
        if !track.notes.is_empty() {
            choices.push(ModeChoice {
                mode: Mode::Dance,
                name: name.clone(),
                track: name.clone(),
                difficulty: None,
            });
        }
    }
    choices
}

#[cfg(test)]
mod duet_track_choice_tests {
    use super::*;
    use performous::songs::Track;

    #[test]
    fn duet_choices_display_chart_names_and_keep_internal_track_keys() {
        let note = Note {
            kind: NoteKind::Normal,
            begin: 0.0,
            end: 1.0,
            pitch: 60,
            syllable: "test".into(),
        };
        let mut song = Song::default();
        song.vocal_tracks.insert(
            "Vocals".into(),
            Track {
                name: "Lead Singer".into(),
                notes: vec![note.clone()],
            },
        );
        song.vocal_tracks.insert(
            "Vocals backing".into(),
            Track {
                name: "Harmony Singer".into(),
                notes: vec![note],
            },
        );

        let choices = choices(&song);
        let vocal_choices: Vec<_> = choices
            .iter()
            .filter(|choice| choice.mode == Mode::Vocals)
            .collect();

        assert_eq!(
            vocal_choices
                .iter()
                .map(|choice| choice.name.as_str())
                .collect::<Vec<_>>(),
            ["Lead Singer", "Harmony Singer"]
        );
        assert_eq!(
            vocal_choices
                .iter()
                .map(|choice| choice.track.as_str())
                .collect::<Vec<_>>(),
            ["Vocals", "Vocals backing"]
        );
    }

    #[test]
    fn app_handoff_preserves_each_analyzer_track_selection() {
        let track = |name: &str, pitch| Track {
            name: name.into(),
            notes: vec![Note {
                kind: NoteKind::Normal,
                begin: 0.0,
                end: 1.0,
                pitch,
                syllable: name.into(),
            }],
        };
        let mut song = Song::default();
        song.vocal_tracks
            .insert("Together".into(), track("Together", 48));
        song.vocal_tracks
            .insert("Vocals".into(), track("Lead Singer", 60));
        song.vocal_tracks
            .insert("Vocals backing".into(), track("Harmony Singer", 72));

        let choices = choices(&song);
        let lead = choices
            .iter()
            .find(|choice| choice.track == "Vocals")
            .unwrap();
        let harmony = choices
            .iter()
            .find(|choice| choice.track == "Vocals backing")
            .unwrap();
        let together = choices
            .iter()
            .find(|choice| choice.track == "Together")
            .unwrap();
        // Player two shares the lead lane while player three sings harmony.
        // Scoring assignments must retain all three identities even when a
        // later rendering pass collapses duplicate visual lanes.
        let game = Performance::new(
            song.clone(),
            lead,
            &test_settings(),
            3,
            &[lead, lead, harmony],
        )
        .unwrap();

        assert_eq!(game.other_singers.len(), 2);
        assert_eq!(game.other_singers[0].notes[0].pitch, 60);
        assert_eq!(game.other_singers[1].notes[0].pitch, 72);
        assert_eq!(
            game.distinct_other_singers()
                .map(|singer| singer.notes[0].pitch)
                .collect::<Vec<_>>(),
            [72]
        );

        let normal = Performance::new(
            song.clone(),
            together,
            &test_settings(),
            3,
            &[together, together, together],
        )
        .unwrap();
        assert_eq!(normal.other_singers.len(), 2);
        assert!(
            normal
                .other_singers
                .iter()
                .all(|singer| singer.notes[0].pitch == 48)
        );
        assert_eq!(normal.distinct_other_singers().count(), 0);

        let normal_lead =
            Performance::new(song, lead, &test_settings(), 3, &[lead, lead, lead]).unwrap();
        assert!(
            normal_lead
                .other_singers
                .iter()
                .all(|singer| singer.notes[0].pitch == 60)
        );
    }

    #[test]
    fn parsed_duet_chart_queues_p2_harmony_lyrics_on_its_selected_track() {
        use performous::songs::LoadStatus;

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../testing/desktop-parity/playback/fixtures/duet-skip-status/song.txt");
        let fixture_dir = std::env::temp_dir().join(format!(
            "performous-parsed-duet-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&fixture_dir).unwrap();
        std::fs::copy(fixture, fixture_dir.join("song.txt")).unwrap();
        // The parser requires a discoverable background asset before it will
        // load note data; audio decoding is outside this chart characterization.
        std::fs::write(fixture_dir.join("song.wav"), []).unwrap();
        let mut song = Song::from_path(fixture_dir.join("song.txt")).unwrap();
        assert_ne!(song.status, LoadStatus::ParserError);
        song.load_notes().unwrap();
        std::fs::remove_dir_all(fixture_dir).unwrap();

        let choices = choices(&song);
        let lead = choices
            .iter()
            .find(|choice| choice.mode == Mode::Vocals && choice.name == "Lead Singer")
            .unwrap();
        let harmony = choices
            .iter()
            .find(|choice| choice.mode == Mode::Vocals && choice.name == "Harmony Singer")
            .unwrap();
        let mut game = Performance::new(
            song,
            lead,
            &test_settings(),
            2,
            &[lead, harmony],
        )
        .unwrap();

        let singer = &mut game.other_singers[0];
        for frame in 0..=450 {
            let time = frame as f64 / 60.0;
            singer
                .lyric_lifecycle
                .advance(&singer.notes, time, time, false);
        }
        let row = singer.lyric_lifecycle.rows().first().unwrap();
        let syllables: Vec<_> = singer.notes[row.note_start..row.note_end]
            .iter()
            .map(|note| note.syllable.as_str())
            .collect();

        assert_eq!(syllables, ["Harmony"]);
        assert_eq!(row.opacity, 1.0);
    }

    fn test_settings() -> Settings {
        let mut directories = crate::settings::Directories::discover().unwrap();
        directories.user = std::env::temp_dir().join(format!(
            "performous-handoff-settings-{}",
            std::process::id()
        ));
        Settings::load(&directories).unwrap()
    }
}

#[derive(Default)]
pub struct Feedback {
    pub streak: Option<i32>,
    pub miss: Option<i8>,
    pub kick: bool,
}

impl dance::Listener for Feedback {
    fn on_big_streak(&mut self, streak: i32) {
        self.streak = Some(streak);
    }
}

impl guitar::Listener for Feedback {
    fn on_big_streak(&mut self, streak: i32) {
        self.streak = Some(streak);
    }
    fn on_miss(&mut self, fret: i8) {
        self.miss = Some(fret);
    }
    fn on_drum_kick(&mut self) {
        self.kick = true;
    }
}

pub enum Chart {
    Vocals(Vocals),
    Dance(Box<dance::DanceEngine<Feedback>>),
    Guitar(Box<guitar::GuitarEngine<Feedback>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VocalStatus {
    Normal,
    InstrumentalBreak,
    Finished,
}

fn vocal_status(time: f64, notes: &[Note]) -> VocalStatus {
    let Some(note) = notes.iter().find(|note| note.end >= time) else {
        return VocalStatus::Finished;
    };
    if note.begin > time + 4.0 {
        VocalStatus::InstrumentalBreak
    } else {
        VocalStatus::Normal
    }
}

fn instrumental_skip<'a>(time: f64, tracks: impl IntoIterator<Item = &'a [Note]>) -> Option<f64> {
    let earliest = tracks
        .into_iter()
        .filter_map(|notes| {
            notes
                .iter()
                .find(|note| note.end >= time)
                .map(|note| note.begin)
        })
        .min_by(f64::total_cmp)?;
    let diff = earliest - 3.0 - time;
    (diff > 0.0).then_some(diff)
}

pub struct Performance {
    pub song: Song,
    pub fallback_background_seed: usize,
    pub chart: Chart,
    pub mode: Mode,
    pub track_name: String,
    pub track_key: String,
    pub time: f64,
    pub chart_time: f64,
    pub duration: f64,
    pub paused: bool,
    pub frets: [bool; guitar::MAX_PADS],
    pub other_singers: Vec<Vocals>,
    other_singer_track_keys: Vec<String>,
    singing_duet: bool,
    recording: Option<recording::GameRecorder>,
    recorded_chart: serde_json::Value,
    reported_device: &'static str,
}

impl Performance {
    /// Return the playback status used by the singing screen timer and START shortcut.
    pub fn vocal_status_at(&self, time: f64, menu_open: bool) -> VocalStatus {
        if menu_open {
            return VocalStatus::Normal;
        }
        let Chart::Vocals(vocals) = &self.chart else {
            return VocalStatus::Normal;
        };
        if self.singing_duet
            && let Some(together) = self.song.vocal_tracks.get("Together")
        {
            return vocal_status(time, &together.notes);
        }
        vocal_status(time, &vocals.notes)
    }

    /// Return the relative seek used to reach three seconds before the next lyric.
    pub fn instrumental_skip_at(&self, time: f64) -> Option<f64> {
        let Chart::Vocals(vocals) = &self.chart else {
            return None;
        };
        instrumental_skip(
            time,
            std::iter::once(vocals.notes.as_slice()).chain(
                self.other_singers
                    .iter()
                    .map(|singer| singer.notes.as_slice()),
            ),
        )
    }

    /// Return additional vocal score lanes after collapsing repeated selected track identities.
    pub fn distinct_other_singers(&self) -> impl Iterator<Item = &Vocals> {
        let mut shown = vec![self.track_key.as_str()];
        self.other_singer_track_keys
            .iter()
            .zip(&self.other_singers)
            .filter(move |(track, _)| {
                if shown.contains(&track.as_str()) {
                    false
                } else {
                    shown.push(track.as_str());
                    true
                }
            })
            .map(|(_, singer)| singer)
    }
    pub fn new(
        song: Song,
        choice: &ModeChoice,
        settings: &Settings,
        microphones: usize,
        selected_vocal_tracks: &[&ModeChoice],
    ) -> Option<Self> {
        let miss_penalty = settings.enabled("game/instrument_miss_penalty");
        let mut recorded_chart = serde_json::Value::Null;
        let mut recording = None;
        let chart = match choice.mode {
            Mode::Vocals => Chart::Vocals(Vocals::new(
                song.vocal_tracks.get(&choice.track)?.notes.clone(),
                settings.number("game/notegraphscalingmode") as u8,
            )),
            Mode::Dance => {
                let track = song.dance_tracks.get(&choice.track)?;
                let mut engine = dance::DanceEngine::new(Feedback::default(), song.stops.clone());
                engine.settings.miss_penalty = miss_penalty;
                let notes = dance::notes_from_song_track(track).ok()?;
                let mut recorder = recording::GameRecorder::new();
                let level = ["beginner", "easy", "medium", "hard", "challenge"]
                    .iter()
                    .position(|name| choice.track.to_lowercase().contains(name))
                    .unwrap_or(0) as u32;
                recorder.chart(&choice.track, level);
                recorded_chart = serde_json::json!({
                    "track": choice.track,
                    "difficulty": choice.name,
                    "level": level,
                    "notes": recording::dance_chart_json(&notes),
                });
                recording = Some(recorder);
                engine.set_notes(notes);
                Chart::Dance(Box::new(engine))
            }
            Mode::Guitar | Mode::Bass | Mode::Drums => {
                let mut engine = guitar::GuitarEngine::with_options(
                    Feedback::default(),
                    choice.mode == Mode::Drums,
                    settings.enabled("game/drum_promode"),
                    song.has_bre,
                );
                engine.settings.miss_penalty = miss_penalty;
                engine.settings.miss_volume_percent = [
                    "audio/miss_volume_kids",
                    "audio/miss_volume_easy",
                    "audio/miss_volume_medium",
                    "audio/miss_volume_hard",
                    "audio/miss_volume_expert",
                ]
                .map(|name| settings.number(name).clamp(0.0, 100.0) as u8);
                let track =
                    guitar::InstrumentTrack::try_from(song.instrument_tracks.get(&choice.track)?)
                        .ok()?;
                let difficulty = choice.difficulty?;
                engine.set_difficulty(&track, difficulty);
                let mut recorder = recording::GameRecorder::new();
                recorder.chart(&choice.track, difficulty as u32);
                recorded_chart = serde_json::json!({
                    "track": choice.track,
                    "difficulty": difficulty.name(),
                    "level": difficulty as u32,
                    "notes": recording::instrument_chart_json(&track, difficulty.base_pitch()),
                });
                recording = Some(recorder);
                Chart::Guitar(Box::new(engine))
            }
        };
        let vocal_tracks: Vec<_> = song
            .vocal_tracks
            .iter()
            .filter(|(_, track)| !track.notes.is_empty())
            .collect();
        let other_count = microphones.saturating_sub(usize::from(choice.mode == Mode::Vocals));
        let mut other_singer_track_keys = Vec::new();
        let other_singers = if vocal_tracks.is_empty() {
            Vec::new()
        } else {
            let count = other_count;
            (0..count)
                .map(|index| {
                    let selected = if choice.mode == Mode::Vocals
                        && let Some(selected_choice) = selected_vocal_tracks.get(index + 1)
                        && selected_choice.mode == Mode::Vocals
                        && let Some(selected) = song.vocal_tracks.get(&selected_choice.track)
                        && !selected.notes.is_empty()
                    {
                        Some((selected_choice.track.as_str(), selected))
                    } else {
                        None
                    };
                    let (key, pick) = selected.unwrap_or_else(|| {
                        let pick =
                            (index + usize::from(choice.mode == Mode::Vocals)) % vocal_tracks.len();
                        let (key, track) = vocal_tracks[pick];
                        (key.as_str(), track)
                    });
                    other_singer_track_keys.push(key.to_owned());
                    Vocals::new(
                        pick.notes.clone(),
                        settings.number("game/notegraphscalingmode") as u8,
                    )
                })
                .collect()
        };
        let name = choice.name.clone();
        let latest = song
            .vocal_tracks
            .values()
            .chain(song.instrument_tracks.values())
            .chain(song.dance_tracks.values())
            .flat_map(|track| track.notes.iter())
            .map(|note| note.end)
            .filter(|end| end.is_finite())
            .fold(0.0, f64::max);
        let selected_track_keys: std::collections::BTreeSet<_> = selected_vocal_tracks
            .iter()
            .filter(|selected| selected.mode == Mode::Vocals)
            .map(|selected| selected.track.as_str())
            .collect();
        let singing_duet = choice.mode == Mode::Vocals
            && song.vocal_tracks.contains_key("Together")
            && selected_vocal_tracks.len() > 1
            && selected_track_keys.len() > 1;
        Some(Self {
            song,
            fallback_background_seed: fastrand::usize(..),
            chart,
            mode: choice.mode,
            track_name: name,
            track_key: choice.track.clone(),
            time: 0.0,
            chart_time: 0.0,
            duration: latest + 3.0,
            paused: false,
            frets: [false; guitar::MAX_PADS],
            other_singers,
            other_singer_track_keys,
            singing_duet,
            recording,
            recorded_chart,
            reported_device: "keyboard",
        })
    }

    pub fn begin_frame(&mut self, time: f64, settings: &Settings) {
        self.time = time - settings.number("audio/video_delay");
        let input_time = time - settings.number("audio/controller_delay");
        if let Chart::Vocals(vocals) = &mut self.chart {
            vocals.update_graph_scale(self.time);
        }
        for singer in &mut self.other_singers {
            singer.update_graph_scale(self.time);
        }
        // C++ advances lyric rows during draw. Keep the queue on the
        // performance so the immutable view can read the matching row state.
        let wall_time = crate::desktop::window::get_time();
        if let Chart::Vocals(vocals) = &mut self.chart {
            vocals
                .lyric_lifecycle
                .advance(&vocals.notes, self.time, wall_time, self.paused);
        }
        for singer in &mut self.other_singers {
            singer
                .lyric_lifecycle
                .advance(&singer.notes, self.time, wall_time, self.paused);
        }
        if !self.paused
            && let Some(recording) = &mut self.recording
        {
            recording.frame(input_time);
        }
        self.chart_time = match &mut self.chart {
            Chart::Dance(engine) => engine.begin_frame(input_time),
            Chart::Guitar(engine) => {
                if !self.paused {
                    engine.set_wall_time(crate::desktop::window::get_time());
                    engine.begin_frame(input_time);
                }
                input_time
            }
            Chart::Vocals(_) => self.time,
        };
    }

    pub fn update(&mut self, settings: &Settings, pitch: Option<PitchFrame>) {
        if self.paused {
            return;
        }
        match &mut self.chart {
            Chart::Vocals(vocals) => vocals.score_until(
                self.time + settings.number("audio/video_delay")
                    - settings.number("audio/round-trip"),
                pitch,
                settings.number("game/difficulty") as u8,
            ),
            Chart::Dance(engine) => engine.update(self.chart_time),
            Chart::Guitar(engine) => engine.update(self.chart_time),
        }
        if let Some(recording) = &mut self.recording {
            match &self.chart {
                Chart::Dance(engine) => recording.state(
                    engine.score(),
                    engine.streak(),
                    engine.longest_streak(),
                    0.0,
                ),
                Chart::Guitar(engine) => recording.state(
                    engine.score(),
                    engine.streak(),
                    engine.longest_streak(),
                    engine.starmeter(),
                ),
                Chart::Vocals(_) => {}
            }
            if self.mode != Mode::Dance {
                recording.draw(self.time);
            }
        }
    }

    pub fn score_other_singers(&mut self, settings: &Settings, pitches: &[Option<PitchFrame>]) {
        if self.paused {
            return;
        }
        let offset = usize::from(self.mode == Mode::Vocals);
        let time =
            self.time + settings.number("audio/video_delay") - settings.number("audio/round-trip");
        for (index, singer) in self.other_singers.iter_mut().enumerate() {
            let pitch = pitches.get(index + offset).copied().flatten();
            singer.score_until(time, pitch, settings.number("game/difficulty") as u8);
        }
    }

    pub fn report_device(&mut self, device: &'static str) {
        self.reported_device = device;
    }

    pub fn save_report(
        &self,
        directory: &std::path::Path,
        settings: &Settings,
    ) -> std::io::Result<std::path::PathBuf> {
        let recorder = self
            .recording
            .as_ref()
            .ok_or_else(|| std::io::Error::other("No instrument or dance chart is active"))?;
        let path = self.song.midi.as_ref().unwrap_or(&self.song.filename);
        let base = recording::ReportBase {
            version: env!("CARGO_PKG_VERSION").into(),
            operating_system: std::env::consts::OS.into(),
            notes_format: recording::notes_file_format(path),
            notes_fingerprint: recording::song_fingerprint(path)?,
        };
        let details = serde_json::json!({
            "lefty": false,
            "proMode": settings.enabled("game/drum_promode"),
            "settings": {
                "audio/controller_delay": settings.number("audio/controller_delay"),
                "game/instrument_miss_penalty": settings.enabled("game/instrument_miss_penalty"),
                "audio/miss_volume_kids": settings.number("audio/miss_volume_kids") as u32,
                "audio/miss_volume_easy": settings.number("audio/miss_volume_easy") as u32,
                "audio/miss_volume_medium": settings.number("audio/miss_volume_medium") as u32,
                "audio/miss_volume_hard": settings.number("audio/miss_volume_hard") as u32,
                "audio/miss_volume_expert": settings.number("audio/miss_volume_expert") as u32,
            }
        });
        let instrument = match self.mode {
            Mode::Drums => "drums",
            Mode::Dance => "dance",
            _ => "guitar",
        };
        let player = recording::player_json(
            instrument,
            self.reported_device,
            details,
            serde_json::json!([self.recorded_chart]),
            recorder,
        );
        let report = recording::report_json(
            &base,
            serde_json::json!({ "hasBRE": self.song.has_bre, "stops": recording::stops_json(&self.song.stops) }),
            vec![player],
        );
        recording::save_game_report(&report, directory)
    }

    pub fn dance(&mut self, panel: usize, down: bool) {
        if let Chart::Dance(engine) = &mut self.chart {
            engine.input(self.chart_time, panel, down);
            if let Some(recording) = &mut self.recording {
                recording.input(panel as u32, f64::from(u8::from(down)), 0.0);
            }
        }
    }

    pub fn fret(&mut self, panel: usize, down: bool) {
        if let Some(value) = self.frets.get_mut(panel) {
            *value = down;
            if let Chart::Guitar(engine) = &mut self.chart {
                engine.set_pressed(panel + 1, down);
                if let Some(recording) = &mut self.recording {
                    recording.pressed((panel + 1) as u32, down);
                }
                self.instrument_button(panel as u16, f64::from(u8::from(down)));
            }
        }
    }

    pub fn strum(&mut self) {
        self.instrument_button(10, 1.0);
    }

    pub fn instrument_button(&mut self, button: u16, value: f64) {
        if let Chart::Guitar(engine) = &mut self.chart {
            engine.input(self.chart_time, button, value, 0.0);
            if let Some(recording) = &mut self.recording {
                let whammy = if button == 0x0f01 {
                    (1.0 + value) / 4.0
                } else {
                    0.0
                };
                recording.input(u32::from(button), value, whammy);
            }
        }
    }

    pub fn drum(&mut self, button: u16) {
        self.instrument_button(button, 1.0);
    }

    pub fn score(&self) -> u32 {
        match &self.chart {
            Chart::Vocals(vocals) => (10_000.0 * vocals.score) as u32,
            Chart::Dance(engine) => {
                (engine.score_factor() * engine.score()).clamp(0.0, 10_000.0) as u32
            }
            Chart::Guitar(engine) => {
                (engine.score_factor() * engine.score()).clamp(0.0, 10_000.0) as u32
            }
        }
    }
}

pub struct PitchInput {
    microphone: Microphone,
    capture_id: u64,
    route_version: u64,
    last_capture: Option<std::time::Instant>,
    pub device: Option<String>,
    tracks: Vec<(Option<usize>, PitchTrack)>,
}

static NEXT_CAPTURE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
pub struct PitchTrack {
    pub analyzer: Analyzer,
    pub pitch: Option<PitchFrame>,
    pub level: f32,
}

/// Note placement used by Performous' practice staff, matching `MusicalScale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PracticeNote {
    pub midi_note: i32,
    pub note_line: i32,
    pub note_offset: f64,
    pub name: &'static str,
    pub octave: i32,
    pub sharp: bool,
}

impl PitchInput {
    pub fn open() -> Option<Self> {
        Self::from_microphone(Microphone::new().ok()?, None, None)
    }

    pub fn with_device_channel(name: &str, channel: usize) -> Option<Self> {
        let microphone = Microphone::with_device(name).ok()?;
        Self::from_microphone(microphone, Some(name.into()), Some(channel))
    }

    pub fn with_device_channels(name: &str, channels: usize) -> Option<Self> {
        Self::with_device_channels_and_selection(name, channels, None)
    }

    pub fn with_device_channel_span(name: &str, channels: usize, channel: usize) -> Option<Self> {
        Self::with_device_channels_and_selection(name, channels, Some(channel))
    }

    pub fn with_device_default_channel(name: &str, channel: usize) -> Option<Self> {
        let microphone = Microphone::with_device(name).ok()?;
        Self::from_microphone(microphone, Some(name.into()), Some(channel))
    }

    fn with_device_channels_and_selection(
        name: &str,
        channels: usize,
        selected: Option<usize>,
    ) -> Option<Self> {
        let microphone = Microphone::with_device_channels(name, channels).ok()?;
        Self::from_microphone(microphone, Some(name.into()), selected)
    }

    fn from_microphone(
        microphone: Microphone,
        device: Option<String>,
        channel: Option<usize>,
    ) -> Option<Self> {
        if channel.is_some_and(|channel| channel >= microphone.channel_count()) {
            return None;
        }
        Some(Self {
            microphone,
            capture_id: NEXT_CAPTURE_ID.fetch_add(1, Ordering::Relaxed),
            route_version: 0,
            last_capture: None,
            device,
            tracks: vec![(channel, PitchTrack::default())],
        })
    }

    pub fn microphone(&self) -> &Microphone {
        &self.microphone
    }

    pub(crate) fn capture_id(&self) -> u64 {
        self.capture_id
    }

    pub(crate) fn route_version(&self) -> u64 {
        self.route_version
    }

    pub(crate) fn pass_through_channels(&self) -> Option<Vec<usize>> {
        if self.tracks.iter().any(|(channel, _)| channel.is_none()) {
            None
        } else {
            Some(
                self.tracks
                    .iter()
                    .filter_map(|(channel, _)| *channel)
                    .collect(),
            )
        }
    }

    pub fn toggle_channel(&mut self, channel: usize) -> bool {
        if let Some(index) = self
            .tracks
            .iter()
            .position(|(active, _)| *active == Some(channel))
        {
            self.tracks.remove(index);
            self.route_version = self.route_version.wrapping_add(1);
            false
        } else if channel < self.microphone.channel_count() {
            self.tracks.push((Some(channel), PitchTrack::default()));
            self.route_version = self.route_version.wrapping_add(1);
            true
        } else {
            false
        }
    }

    pub fn tracks(&self) -> impl Iterator<Item = &PitchTrack> {
        self.tracks.iter().map(|(_, track)| track)
    }

    pub fn update(&mut self) {
        let mut received = false;
        for _ in 0..8 {
            let Some(frame) = self.microphone.try_frame() else {
                break;
            };
            self.last_capture = Some(frame.captured_at);
            for (channel, track) in &mut self.tracks {
                let samples = if let Some(channel) = channel {
                    frame.channel_samples(*channel).unwrap_or_default()
                } else {
                    &frame.samples
                };
                track.analyzer.input(samples, frame.sample_rate);
            }
            received = true;
        }
        if received {
            for (_, track) in &mut self.tracks {
                track.analyzer.process();
                track.level = (1.0 + track.analyzer.peak_db() / 43.0).clamp(0.0, 1.0) as f32;
                track.pitch = track.analyzer.singing_tone().map(|tone| PitchFrame {
                    hz: tone.frequency as f32,
                    note: tone.note() as f32,
                    confidence: 1.0,
                    rms_db: tone.stable_db as f32,
                });
            }
        } else if self
            .last_capture
            .is_some_and(|last| last.elapsed().as_millis() > 150)
        {
            for (_, track) in &mut self.tracks {
                track.pitch = None;
                track.level = 0.0;
                track.analyzer.clear();
            }
        }
    }
}

impl PitchTrack {
    /// Stable, valid tones for the practice display, including their harmonics.
    pub fn stable_tones(&self) -> impl Iterator<Item = &Tone> {
        self.analyzer.tones().iter().filter(|tone| {
            if !tone.stable() || !tone.frequency.is_finite() || tone.frequency <= 0.0 {
                return false;
            }
            let midi = 69.0 + 12.0 * (tone.frequency / 440.0).log2();
            (0.0..=127.0).contains(&midi)
        })
    }

    /// Convert a stable analyzer tone to the original C-major practice staff.
    pub fn practice_note(tone: &Tone) -> Option<PracticeNote> {
        if !tone.stable() || !tone.frequency.is_finite() || tone.frequency <= 0.0 {
            return None;
        }
        let midi = 69.0 + 12.0 * (tone.frequency / 440.0).log2();
        if !(0.0..=127.0).contains(&midi) {
            return None;
        }
        const NAMES: [&str; 12] = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        const NOTE_LINES: [i32; 12] = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6];
        let midi_note = midi.round() as i32;
        let note_index = midi_note.rem_euclid(12) as usize;
        let octave = (midi_note as f64 / 12.0 - 1.0).floor() as i32;
        Some(PracticeNote {
            midi_note,
            note_line: (octave - 4) * 7 + NOTE_LINES[note_index],
            note_offset: midi - f64::from(midi_note),
            name: NAMES[note_index],
            octave,
            sharp: NAMES[note_index].contains('#'),
        })
    }
}

#[cfg(test)]
mod practice_note_tests {
    use super::*;

    fn tone(frequency: f64) -> Tone {
        Tone {
            frequency,
            db: -20.0,
            stable_db: -20.0,
            harmonics: [0.0; 48],
            age: 2,
        }
    }

    #[test]
    fn practice_note_matches_original_musical_scale() {
        let a4 = PitchTrack::practice_note(&tone(440.0)).unwrap();
        assert_eq!(
            (a4.name, a4.octave, a4.note_line, a4.sharp),
            ("A", 4, 5, false)
        );

        let c4 = PitchTrack::practice_note(&tone(261.625565)).unwrap();
        assert_eq!((c4.name, c4.octave, c4.note_line), ("C", 4, 0));

        let c_sharp = PitchTrack::practice_note(&tone(277.182631)).unwrap();
        assert_eq!(
            (
                c_sharp.name,
                c_sharp.octave,
                c_sharp.note_line,
                c_sharp.sharp
            ),
            ("C#", 4, 0, true)
        );
    }

    #[test]
    fn practice_note_rejects_unstable_or_out_of_range_tones() {
        let mut unstable = tone(440.0);
        unstable.age = 1;
        assert!(PitchTrack::practice_note(&unstable).is_none());
        assert!(PitchTrack::practice_note(&tone(1.0)).is_none());
    }
}

#[cfg(test)]
mod vocal_playback_status_tests {
    use super::*;

    fn note(begin: f64, end: f64) -> Note {
        Note {
            kind: NoteKind::Normal,
            begin,
            end,
            pitch: 60,
            syllable: String::new(),
        }
    }

    #[test]
    fn instrumental_break_status_matches_four_second_threshold() {
        assert_eq!(vocal_status(20.0, &[note(24.0, 25.0)]), VocalStatus::Normal);
        assert_eq!(
            vocal_status(20.0, &[note(24.01, 25.0)]),
            VocalStatus::InstrumentalBreak
        );
        assert_eq!(
            vocal_status(20.0, &[note(20.0, 20.0), note(27.0, 28.0)]),
            VocalStatus::Normal
        );
        assert_eq!(
            vocal_status(30.0, &[note(20.0, 28.0)]),
            VocalStatus::Finished
        );
    }

    #[test]
    fn instrumental_skip_uses_earliest_upcoming_vocal_track_and_three_second_anchor() {
        let lead = [note(30.0, 31.0)];
        let other = [note(27.0, 29.0)];
        assert_eq!(instrumental_skip(20.0, [&lead[..], &other[..]]), Some(4.0));
        assert_eq!(instrumental_skip(-1.0, [&lead[..]]), Some(28.0));
        // Song::status uses note.begin > time + 4.0: at t=25 the
        // t=30 note is an instrumental break, and START anchors at t=27.
        assert_eq!(vocal_status(25.0, &lead), VocalStatus::InstrumentalBreak);
        assert_eq!(instrumental_skip(25.0, [&lead[..]]), Some(2.0));
        // At the exact four-second boundary the source status is Normal.
        assert_eq!(vocal_status(26.0, &lead), VocalStatus::Normal);
        assert_eq!(instrumental_skip(27.0, [&other[..]]), None);
    }
}

#[derive(Clone, Copy)]
struct VocalGraphRange {
    min1: f64,
    min2: f64,
    max2: f64,
    max1: f64,
}

struct VocalGraphScale {
    current_bottom: f64,
    current_top: f64,
    target_bottom: f64,
    target_top: f64,
    last_update: Instant,
}

impl VocalGraphScale {
    fn new(notes: &[Note]) -> Self {
        let limits = pitch_limits(notes).unwrap_or((0, 0));
        Self {
            current_bottom: f64::from(limits.0),
            current_top: f64::from(limits.1),
            target_bottom: f64::from(limits.0),
            target_top: f64::from(limits.1),
            last_update: Instant::now(),
        }
    }

    fn update(&mut self, notes: &[Note], time: f64, mode: u8) {
        let now = Instant::now();
        let elapsed = now
            .saturating_duration_since(self.last_update)
            .as_secs_f64()
            .min(1.0);
        self.last_update = now;
        self.advance(notes, time, mode, elapsed);
    }

    fn advance(&mut self, notes: &[Note], time: f64, mode: u8, elapsed: f64) {
        if let Some(range) = vocal_graph_range(notes, time, mode) {
            self.target_bottom = self.target_bottom.clamp(range.min1, range.min2);
            self.target_top = self.target_top.clamp(range.max2, range.max1);
        }
        let distance = 4.0 * elapsed.clamp(0.0, 1.0);
        self.current_bottom = move_toward(self.current_bottom, self.target_bottom, distance);
        self.current_top = move_toward(self.current_top, self.target_top, distance);
    }

    fn bounds(&self) -> Option<(f32, f32)> {
        (self.current_bottom <= self.current_top)
            .then_some((self.current_bottom as f32, self.current_top as f32))
    }
}

fn move_toward(value: f64, target: f64, distance: f64) -> f64 {
    if value < target {
        (value + distance).min(target)
    } else {
        (value - distance).max(target)
    }
}

fn pitch_limits(notes: &[Note]) -> Option<(i32, i32)> {
    notes
        .iter()
        .filter(|note| note.kind != NoteKind::Sleep)
        .map(|note| note.pitch)
        .fold(None, |bounds, pitch| {
            Some(bounds.map_or((pitch, pitch), |(low, high)| {
                (low.min(pitch), high.max(pitch))
            }))
        })
}

fn vocal_graph_range(notes: &[Note], time: f64, mode: u8) -> Option<VocalGraphRange> {
    let (global_low, global_high) = pitch_limits(notes)?;
    let fixed = match mode {
        1 => true,
        2 => global_high - global_low <= 12,
        3 => global_high - global_low <= 18,
        4 => global_high - global_low <= 24,
        5 => global_high - global_low <= 30,
        _ => false,
    };
    if fixed {
        let low = f64::from(global_low);
        let high = f64::from(global_high);
        return Some(VocalGraphRange {
            min1: low,
            min2: low,
            max2: high,
            max1: high,
        });
    }

    let start = notes.partition_point(|note| note.end < time - 1.5);
    let mut extended: Option<(i32, i32)> = None;
    let mut near: Option<(i32, i32)> = None;
    for note in notes
        .iter()
        .skip(start)
        .take_while(|note| note.begin < time + 15.0)
        .filter(|note| note.kind != NoteKind::Sleep)
    {
        extend_pitch_limits(&mut extended, note.pitch);
        if note.begin <= time + 8.0 {
            extend_pitch_limits(&mut near, note.pitch);
        }
    }
    let ((min1, max1), (min2, max2)) = (extended?, near?);
    (min2 <= max2).then_some(VocalGraphRange {
        min1: f64::from(min1),
        min2: f64::from(min2),
        max2: f64::from(max2),
        max1: f64::from(max1),
    })
}

fn extend_pitch_limits(bounds: &mut Option<(i32, i32)>, pitch: i32) {
    *bounds = Some(bounds.map_or((pitch, pitch), |(low, high)| {
        (low.min(pitch), high.max(pitch))
    }));
}

pub struct Vocals {
    pub notes: Vec<Note>,
    pub lyric_lifecycle: LyricLifecycle,
    pub pitch_history: VecDeque<(f64, f32)>,
    pub powers: Vec<f32>,
    pub stars: Vec<bool>,
    pub score: f64,
    graph_scale: VocalGraphScale,
    graph_scaling_mode: u8,
    cursor: usize,
    frame: u64,
    end_frame: u64,
    factor: f64,
    note_score: f64,
    phrase_score: f64,
    phrase_max: f64,
    phrase_feedback: Option<(f64, f64)>,
    activity: u32,
}

impl Vocals {
    fn new(notes: Vec<Note>, graph_scaling_mode: u8) -> Self {
        let total: f64 = notes.iter().map(max_score).sum();
        let end_frame = notes.last().map_or(0, |note| (note.end / 0.01) as u64);
        let graph_scale = VocalGraphScale::new(&notes);
        Self {
            powers: vec![0.0; notes.len()],
            stars: vec![false; notes.len()],
            notes,
            lyric_lifecycle: LyricLifecycle::default(),
            pitch_history: VecDeque::new(),
            cursor: 0,
            frame: 0,
            end_frame,
            score: 0.0,
            graph_scale,
            graph_scaling_mode,
            factor: if total > 0.0 { 1.0 / total } else { 0.0 },
            note_score: 0.0,
            phrase_score: 0.0,
            phrase_max: 0.0,
            phrase_feedback: None,
            activity: 0,
        }
    }

    fn update_graph_scale(&mut self, time: f64) {
        self.graph_scale
            .update(&self.notes, time, self.graph_scaling_mode);
    }

    pub fn graph_bounds(&self) -> Option<(f32, f32)> {
        self.graph_scale.bounds()
    }

    fn score_until(&mut self, time: f64, pitch: Option<PitchFrame>, difficulty: u8) {
        if !time.is_finite() || time < 0.0 {
            return;
        }
        let target = ((time / 0.01) as u64).min(self.end_frame.saturating_sub(1));
        if target.saturating_sub(self.frame) > 500 {
            self.frame = target.saturating_sub(500);
            self.cursor = self
                .notes
                .partition_point(|note| note.end < self.frame as f64 * 0.01);
            self.note_score = 0.0;
            self.phrase_score = 0.0;
            self.phrase_max = 0.0;
        }
        let (full, partial) = match difficulty {
            2 => (0.2151, 0.5),
            1 => (0.5, 1.0),
            _ => (0.5, 1.5),
        };
        while self.frame <= target && self.frame < self.end_frame && self.cursor < self.notes.len()
        {
            let begin = self.frame as f64 * 0.01;
            self.frame += 1;
            let end = self.frame as f64 * 0.01;
            if let Some(pitch) = pitch {
                self.pitch_history.push_back((begin, pitch.note));
                self.activity = 1_000;
            } else {
                self.activity = self.activity.saturating_sub(1);
            }
            while self
                .pitch_history
                .front()
                .is_some_and(|(time, _)| *time < begin - 3.0)
            {
                self.pitch_history.pop_front();
            }
            while let Some(note) = self.notes.get(self.cursor) {
                if end < note.begin {
                    break;
                }
                let length = (end.min(note.end) - begin.max(note.begin)).max(0.0);
                if let Some(power) = self.powers.get_mut(self.cursor) {
                    *power *= 0.05_f64.powf(length) as f32;
                    if let Some(tone) = pitch {
                        let error = (f64::from(tone.note) - f64::from(note.pitch) + 6.0)
                            .rem_euclid(12.0)
                            - 6.0;
                        let accuracy = if note.kind == NoteKind::Freestyle {
                            1.0
                        } else {
                            ((partial - error.abs()) / (partial - full)).clamp(0.0, 1.0) as f32
                        };
                        let contribution = multiplier(note.kind) * f64::from(accuracy) * length;
                        self.score = (self.score + self.factor * contribution).min(1.0);
                        self.note_score += contribution;
                        self.phrase_score += contribution;
                        *power = power.max(accuracy);
                    }
                }
                if note.kind == NoteKind::Sleep {
                    self.complete_phrase(end);
                }
                let note = &self.notes[self.cursor];
                if end < note.end {
                    break;
                }
                let maximum = max_score(note);
                self.phrase_max += maximum;
                if let Some(star) = self.stars.get_mut(self.cursor) {
                    *star = matches!(
                        note.kind,
                        NoteKind::Normal | NoteKind::Golden | NoteKind::GoldenRap
                    ) && self.note_score > 0.8 * maximum;
                }
                if let Some(power) = self.powers.get_mut(self.cursor) {
                    *power = 0.0;
                }
                self.note_score = 0.0;
                self.cursor += 1;
            }
            if self.cursor == self.notes.len() || self.frame == self.end_frame {
                if let Some(note) = self.notes.get(self.cursor) {
                    self.phrase_max += max_score(note);
                }
                self.complete_phrase(end);
            }
        }
    }

    fn complete_phrase(&mut self, time: f64) {
        if self.phrase_max > 0.0 {
            self.phrase_feedback = Some(((self.phrase_score / self.phrase_max).min(1.0), time));
        }
        self.phrase_score = 0.0;
        self.phrase_max = 0.0;
    }

    pub fn activity(&self) -> f32 {
        (self.activity as f32 / 300.0).min(1.0)
    }

    pub fn phrase_rank(&self, time: f64) -> Option<(&'static str, f32)> {
        let (score, completed) = self.phrase_feedback?;
        let fade = (1.0 - 2.0 * (time - completed)).clamp(0.0, 1.0) as f32;
        let rank = if score > 0.95 {
            "Perfect"
        } else if score > 0.90 {
            "Excellent"
        } else if score > 0.80 {
            "Great"
        } else if score > 0.60 {
            "Good"
        } else if score > 0.50 {
            "OK"
        } else {
            return None;
        };
        (fade > 0.0).then_some((rank, fade))
    }
}

impl LyricNote for Note {
    fn lyric_begin(&self) -> f64 {
        self.begin
    }

    fn lyric_end(&self) -> f64 {
        self.end
    }

    fn lyric_is_sleep(&self) -> bool {
        self.kind == NoteKind::Sleep
    }
}

fn multiplier(kind: NoteKind) -> f64 {
    match kind {
        NoteKind::Golden | NoteKind::GoldenRap => 2.0,
        NoteKind::Sleep => 0.0,
        _ => 1.0,
    }
}

fn max_score(note: &Note) -> f64 {
    multiplier(note.kind) * (note.end - note.begin).max(0.0)
}

#[cfg(test)]
mod vocals_tests {
    use super::*;

    #[test]
    fn golden_notes_at_an_octave_award_double_and_complete_the_phrase() {
        let note = |kind, begin, end| Note {
            kind,
            begin,
            end,
            pitch: 60,
            syllable: String::new(),
        };
        let mut vocals = Vocals::new(
            vec![
                note(NoteKind::Golden, 0.0, 0.1),
                note(NoteKind::Sleep, 0.1, 0.2),
                note(NoteKind::Normal, 0.2, 0.3),
            ],
            0,
        );
        let pitch = PitchFrame {
            hz: 523.251,
            note: 72.0,
            confidence: 1.0,
            rms_db: -30.0,
        };
        vocals.score_until(0.12, Some(pitch), 2);
        assert!((vocals.score - 2.0 / 3.0).abs() < 1e-10);
        assert!(vocals.stars[0]);
        assert_eq!(vocals.phrase_rank(0.12).unwrap().0, "Perfect");
        assert_eq!(vocals.phrase_rank(0.7), None);
        vocals.score_until(0.31, None, 2);
        assert!((vocals.score - 2.0 / 3.0).abs() < 1e-10);
    }

    #[test]
    fn vocal_graph_scale_starts_at_song_range_and_moves_at_four_semitones_per_second() {
        let note = |begin, end, pitch| Note {
            kind: NoteKind::Normal,
            begin,
            end,
            pitch,
            syllable: String::new(),
        };
        let notes = vec![
            note(0.0, 1.0, 48),
            note(9.0, 10.5, 60),
            note(14.0, 15.5, 66),
            // Keep the song's low extreme outside the dynamic 15-second range
            // so the scaler has to move its lower target toward the near notes.
            note(30.0, 31.0, 43),
            note(30.0, 31.0, 80),
        ];
        let mut scale = VocalGraphScale::new(&notes);
        assert_eq!(scale.bounds(), Some((43.0, 80.0)));

        scale.advance(&notes, 10.0, 0, 0.5);
        assert_eq!(scale.bounds(), Some((45.0, 78.0)));
        scale.advance(&notes, 10.0, 0, 1.0);
        assert_eq!(scale.bounds(), Some((49.0, 74.0)));
    }

    #[test]
    fn vocal_graph_scale_keeps_fixed_modes_at_full_song_limits() {
        let note = |begin, end, pitch| Note {
            kind: NoteKind::Normal,
            begin,
            end,
            pitch,
            syllable: String::new(),
        };
        let notes = vec![note(0.0, 1.0, 48), note(20.0, 21.0, 60)];
        let mut scale = VocalGraphScale::new(&notes);
        scale.advance(&notes, 0.0, 1, 1.0);
        assert_eq!(scale.bounds(), Some((48.0, 60.0)));
    }

    #[test]
    fn automatic_fixed_mode_uses_cplusplus_span_threshold_and_eight_second_boundary() {
        let note = |begin, pitch| Note {
            kind: NoteKind::Normal,
            begin,
            end: begin + 1.0,
            pitch,
            syllable: String::new(),
        };
        let notes = vec![note(0.0, 48), note(8.0, 60), note(10.0, 67)];
        let range = vocal_graph_range(&notes, 0.0, 2).unwrap();
        assert_eq!(
            (range.min1, range.min2, range.max2, range.max1),
            (48.0, 48.0, 60.0, 67.0)
        );

        let wider = vec![note(0.0, 48), note(20.0, 61)];
        let range = vocal_graph_range(&wider, 0.0, 2).unwrap();
        assert_eq!(
            (range.min1, range.min2, range.max2, range.max1),
            (48.0, 48.0, 48.0, 48.0)
        );
    }

    #[test]
    fn automatic_fixed_mode_thresholds_match_cpp_scaler_factory() {
        let note = |pitch| Note {
            kind: NoteKind::Normal,
            begin: 0.0,
            end: 1.0,
            pitch,
            syllable: String::new(),
        };
        for (mode, span) in [(2, 12), (3, 18), (4, 24), (5, 30)] {
            let notes = vec![note(48), note(48 + span)];
            let range = vocal_graph_range(&notes, 0.0, mode).unwrap();
            assert_eq!(
                (range.min1, range.min2, range.max2, range.max1),
                (48.0, 48.0, f64::from(48 + span), f64::from(48 + span)),
                "mode {mode} must use its fixed threshold at exactly {span} semitones"
            );
        }
    }
}

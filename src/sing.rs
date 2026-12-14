//! Singing screen transitions and stream levels. The host samples the audio
//! clock, renders widgets and invokes the requested playback operations.
mod controls;
mod frame;
pub use controls::{join_attempt, shortcut_edit};
mod menu;
mod presentation;
use crate::input::{
    self,
    ffi::{DevType, NavButton},
};
use presentation::Timers;
pub use presentation::{backdrop, setup_delay, singer_position, voice_menu, voices};
use std::collections::HashMap;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "sing")]
pub mod ffi {
    extern "C++" {
        include!("performous-core/src/settings.rs.h");
        #[namespace = "settings"]
        type Edit = crate::settings::ffi::Edit;
        include!("performous-core/src/library.rs.h");
        #[namespace = "library"]
        type Music = crate::library::ffi::Music;
        #[namespace = "library"]
        type Chart = crate::library::ffi::Chart;
        include!("performous-core/src/charts.rs.h");
        #[namespace = "charts"]
        type SungNote = crate::charts::ffi::SungNote;
        #[namespace = "charts"]
        type VocalParts = crate::charts::ffi::VocalParts;
        include!("performous-core/src/menu.rs.h");
        #[namespace = "menus"]
        #[cxx_name = "Caption"]
        type MenuCaption = crate::menu::ffi::Caption;
        include!("performous-core/src/graph.rs.h");
        #[namespace = "notegraph"]
        type SingerPosition = crate::graph::ffi::SingerPosition;
        include!("performous-core/src/input.rs.h");
        #[namespace = "input"]
        type DevType = crate::input::ffi::DevType;
        #[namespace = "input"]
        type NavButton = crate::input::ffi::NavButton;
        #[namespace = "input"]
        type Action = crate::input::ffi::Action;
        #[namespace = "input"]
        type Claim = crate::input::ffi::Claim;
    }

    #[derive(Debug, Copy, Clone)]
    struct Span {
        begin: f64,
        end: f64,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Phase {
        Normal,
        Break,
        Finished,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum Command {
        Ignore,
        Fade,
        Advance,
        Last,
        Songs,
        Playlist,
        Open,
        Previous,
        Next,
        Decrease,
        Select,
        Start,
    }
    #[derive(Debug, Default, Copy, Clone)]
    struct Playback {
        time: f64,
        paused: bool,
        playing: bool,
        results: bool,
        menu: bool,
        autoplay: bool,
    }
    #[derive(Debug, Default, Copy, Clone)]
    struct Tracks {
        dance: bool,
        guitars: bool,
        drums: bool,
    }
    #[derive(Debug, PartialEq, Eq)]
    struct Control {
        command: Command,
        try_join: bool,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Join {
        Ignore,
        Accept,
        Hint,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Outcome {
        Continue,
        Playlist,
        Advance,
        Fade,
        Draw,
        Grade,
    }
    #[derive(Debug, Default, Copy, Clone)]
    struct Grading {
        karaoke: bool,
        controllers: bool,
        has_tracks: bool,
        length: f64,
        empty: bool,
        timeout: bool,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Prompt {
        None,
        Skip,
        Autoplay,
        Grading,
        Prepare,
        Choose,
    }
    #[derive(Debug, Default, Copy, Clone)]
    struct Scene {
        playback: Playback,
        length: f64,
        karaoke: bool,
        instruments: bool,
        singers: bool,
        microphones: bool,
    }

    struct Hud {
        scene: Scene,
        controllers: bool,
        phase: Phase,
        timer: Timer,
    }

    struct Status {
        clock: String,
        prompt: Prompt,
    }

    struct Caption {
        prompt: Prompt,
        restart_timer: bool,
    }
    struct Timer {
        seconds: u32,
        progress: f32,
        ready: bool,
    }
    struct Lane {
        center: f32,
        width: f32,
    }
    struct Stream {
        name: String,
        volume: f64,
        bend: f64,
        apply_bend: bool,
    }
    #[derive(Debug, Copy, Clone)]
    struct Mix {
        instrumental: bool,
        vocals: bool,
        mute: bool,
        single: bool,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Shortcut {
        Ignore,
        Suppress,
        Synth,
        Vocals,
        Karaoke,
        Text,
        Pitch,
        Webcam,
        VideoEarlier,
        VideoLater,
        RoundTripDown,
        RoundTripUp,
        ControllerEarlier,
        ControllerLater,
        Home,
        Backward,
        Forward,
        Reload,
        Restart,
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Voice {
        Default,
        Lead,
        Second,
        Together,
    }
    struct VoiceMenu {
        choose_mode: bool,
        start: bool,
        defaults: Vec<Voice>,
    }
    #[derive(Default)]
    struct Voices {
        selected: Vec<u16>,
        visible: Vec<u16>,
        combined: bool,
    }
    #[derive(Debug, Default)]
    struct VoiceLabels {
        start: MenuCaption,
        quit: MenuCaption,
        duet: String,
        normal: String,
        mode_help: String,
        track_help: String,
    }
    #[derive(Debug, Default)]
    struct PauseLabels {
        resume: MenuCaption,
        restart: MenuCaption,
        skip: MenuCaption,
        abort: MenuCaption,
        quit: MenuCaption,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum MenuAction {
        Idle,
        Begin,
        Mode,
        Track,
        Leave,
        Resume,
        Restart,
        Skip,
        Abort,
        Quit,
    }
    struct StageRow {
        caption: MenuCaption,
        action: MenuAction,
        player: usize,
    }
    struct Backdrop {
        aspect: f32,
        fill: bool,
        fill_aspect: f32,
    }

    extern "Rust" {
        fn setup_delay(controllers: bool) -> f64;
        fn singer_position(index: usize, count: usize, instruments: bool) -> SingerPosition;
        fn backdrop(image: bool, aspect: f32, video: bool) -> Backdrop;
        fn border(self: &Backdrop, video_aspect: f32) -> f32;
        fn start(self: &mut Stage);
        fn interact(self: &mut Stage);
        fn start_default(self: &Stage) -> bool;
        fn arm_results(self: &mut Stage, seconds: u32);
        fn hud(self: &Stage, chart: &Chart, scene: Scene) -> Hud;
        fn status(self: &mut Stage, chart: &Chart, hud: &Hud) -> Status;
        fn finish_frame(self: &mut Stage, hud: &Hud, empty: bool) -> Outcome;
        type Stage;
        fn stage() -> Box<Stage>;
        fn choose_parts(
            self: &mut Stage,
            players: usize,
            tracks: &VocalParts,
            labels: VoiceLabels,
        ) -> bool;
        fn selected_parts(self: &Stage) -> Voices;
        fn pause_options(self: &mut Stage, skip: bool, labels: PauseLabels);
        fn rows(self: &Stage) -> &[StageRow];
        fn cursor(self: &Stage) -> usize;
        fn menu_open(self: &Stage) -> bool;
        fn set_menu(self: &mut Stage, open: bool);
        fn activate(self: &mut Stage, decrease: bool) -> MenuAction;
        fn reset(self: &mut Stage);
        fn set_voice(self: &mut Stage, notes: &[SungNote]);
        fn control(
            self: &mut Stage,
            chart: &Chart,
            playback: Playback,
            event: &Action,
            timeout: u32,
        ) -> Control;
        fn phase(self: &Stage, time: f64, menu: bool) -> Phase;
        fn join_attempt(claim: &mut Claim) -> Join;
        fn shortcut_edit(key: Shortcut) -> Edit;
        fn shortcut(scancode: u32, shift: bool, dance: bool) -> Shortcut;
        fn skip(time: f64, next_lyrics: &[f64]) -> f64;
        fn lane(index: usize, count: usize) -> Lane;
        fn help_alpha(time: f64) -> f32;
        fn begin_mix(self: &mut Stage);
        fn instrument(self: &mut Stage, name: &str, correctness: f64, whammy: f64);
        fn vocal_mix(self: &Stage, music: &mut Music, mute: bool) -> Vec<Stream>;
        fn band_mix(
            self: &Stage,
            music: &mut Music,
            mute: bool,
            localized: &[String],
        ) -> Vec<Stream>;
    }
}

use ffi::*;

#[derive(Default)]
pub struct Stage {
    menu: menu::StageMenu,
    timers: Timers,
    interacted: bool,
    notes: Option<Vec<Span>>,
    fading: bool,
    show_autoplay: bool,
    levels: HashMap<String, Level>,
}

pub fn stage() -> Box<Stage> {
    Box::default()
}

impl Stage {
    pub fn reset(&mut self) {
        self.menu = menu::StageMenu::default();
        self.fading = false;
        self.notes = None;
        self.levels.clear();
        // The alternating autoplay message persists between songs.
    }

    pub fn set_voice(&mut self, syllables: &[crate::charts::ffi::SungNote]) {
        self.set_notes(
            syllables
                .iter()
                .map(|n| Span {
                    begin: n.begin,
                    end: n.end,
                })
                .collect(),
        );
    }

    pub fn set_notes(&mut self, notes: Vec<Span>) {
        self.notes = Some(notes);
    }

    pub fn phase(&self, time: f64, menu: bool) -> Phase {
        // An instrumental chart and a vocal track with zero notes differ.
        let Some(notes) = &self.notes else {
            return Phase::Normal;
        };
        if menu {
            return Phase::Normal;
        }
        let next = notes.partition_point(|n| n.end < time);
        match notes.get(next) {
            None => Phase::Finished,
            Some(n) if n.begin > time + 4.0 => Phase::Break,
            _ => Phase::Normal,
        }
    }

    pub fn navigation(&mut self, p: Playback, nav: NavButton, participant: bool) -> Command {
        use NavButton as B;
        if p.results {
            if !matches!(nav, B::START | B::CANCEL) {
                return Command::Ignore;
            }
            if !self.fading && p.playing && !p.paused {
                self.fading = true;
                return Command::Fade;
            }
            return Command::Advance;
        }
        if nav == B::CANCEL && p.time < 1.0 {
            return if p.menu {
                self.move_menu(Command::Last);
                Command::Last
            } else if p.autoplay {
                Command::Songs
            } else {
                Command::Playlist
            };
        }
        if !participant && matches!(nav, B::PAUSE | B::CANCEL) && !p.paused && !p.menu {
            return Command::Open;
        }
        if p.menu {
            let command = match nav {
                B::START => Command::Select,
                B::LEFT if self.adjustable() => Command::Decrease,
                B::RIGHT if self.adjustable() => Command::Select,
                B::LEFT | B::UP => Command::Previous,
                B::RIGHT | B::DOWN => Command::Next,
                _ => Command::Ignore,
            };
            self.move_menu(command);
            return command;
        }
        if nav == B::START && !p.paused {
            Command::Start
        } else {
            Command::Ignore
        }
    }

    pub fn outcome(&mut self, p: Playback, g: Grading, phase: Phase) -> Outcome {
        if g.karaoke && !g.controllers {
            return if p.playing {
                Outcome::Continue
            } else {
                Outcome::Playlist
            };
        }
        if !p.results {
            let tail = if g.has_tracks { 0.2 } else { 3.0 };
            return if !p.playing || (phase == Phase::Finished && g.length - p.time <= tail) {
                Outcome::Grade
            } else {
                Outcome::Continue
            };
        }
        if !p.playing && (self.fading || g.empty) {
            return Outcome::Advance;
        }
        if g.empty {
            return Outcome::Continue;
        }
        if g.timeout && !p.paused && !self.fading {
            if !p.playing {
                return Outcome::Advance;
            }
            self.fading = true;
            return Outcome::Fade;
        }
        Outcome::Draw
    }

    pub fn caption(
        &mut self,
        phase: Phase,
        karaoke: bool,
        autoplay: bool,
        microphones: bool,
        expired: bool,
    ) -> Caption {
        let prompt = match phase {
            Phase::Break => Prompt::Skip,
            Phase::Finished if autoplay && (karaoke || self.show_autoplay) => Prompt::Autoplay,
            Phase::Finished if !karaoke && microphones => Prompt::Grading,
            Phase::Finished if !karaoke && autoplay => Prompt::Prepare,
            Phase::Finished if !karaoke => Prompt::Choose,
            _ => Prompt::None,
        };
        let restart_timer = phase == Phase::Finished && !karaoke && autoplay && expired;
        if restart_timer {
            self.show_autoplay = !self.show_autoplay;
        }
        Caption {
            prompt,
            restart_timer,
        }
    }
}

impl Tracks {
    pub fn participates(&self, device: DevType) -> bool {
        match device {
            DevType::DANCEPAD => self.dance,
            DevType::GUITAR => self.guitars,
            DevType::DRUMS => self.drums,
            _ => false,
        }
    }
}

/// A wrong button in a batch takes precedence over a valid join. Whammy
/// and GodMode are neutral so that a resting guitar can still join.
pub fn join(device: DevType, button: u32, previous: Join) -> Join {
    if previous == Join::Hint {
        return previous;
    }
    match (device, button) {
        (DevType::DANCEPAD, input::DANCEPAD_UP)
        | (DevType::GUITAR, input::GUITAR_GREEN)
        | (DevType::DRUMS, input::DRUMS_KICK) => Join::Accept,
        (DevType::GUITAR, input::GUITAR_WHAMMY | input::GUITAR_GODMODE) => previous,
        (DevType::GUITAR | DevType::DANCEPAD | DevType::DRUMS, _) => Join::Hint,
        _ => previous,
    }
}

pub fn shortcut(scancode: u32, shift: bool, dance: bool) -> Shortcut {
    use Shortcut as S;
    match scancode {
        6 => S::Suppress,
        22 => S::Synth,
        25 => S::Vocals,
        14 => S::Karaoke,
        11 => S::Text,
        26 => S::Pitch,
        4 => S::Webcam,
        54 => S::VideoEarlier,
        55 => S::VideoLater,
        45 => S::RoundTripDown,
        46 => S::RoundTripUp,
        47 => S::ControllerEarlier,
        48 => S::ControllerLater,
        74 if !dance => S::Home,
        80 if !dance => S::Backward,
        79 => S::Forward,
        21 if shift => S::Reload,
        21 => S::Restart,
        _ => S::Ignore,
    }
}

pub fn skip(time: f64, next_lyrics: &[f64]) -> f64 {
    if time < 0.0 {
        return 0.0;
    }
    let delta = next_lyrics
        .iter()
        .map(|begin| begin - 3.0 - time)
        .fold(f64::INFINITY, f64::min);
    if delta.is_finite() && delta > 0.0 {
        delta
    } else {
        f64::NAN
    }
}

pub fn timer(time: f64, length: f64) -> Timer {
    // Preloading publishes NaN until a stream is ready.
    let seconds = if time < 0.0 {
        0.0
    } else if time > length {
        length
    } else {
        time
    };
    let progress = (time / length).clamp(0.0, 1.0);
    Timer {
        seconds: seconds as u32,
        ready: !progress.is_nan(),
        progress: if progress.is_nan() {
            0.0
        } else {
            progress as f32
        },
    }
}

pub fn lane(index: usize, count: usize) -> Lane {
    let width = (1.0 / count as f64).min(0.5);
    let offset = 0.5 + index as f32 - 0.5 * count as f32;
    Lane {
        center: (f64::from(offset) * width) as f32,
        width: width as f32,
    }
}

pub fn help_alpha(time: f64) -> f32 {
    (-1.0 - 2.0 * time).clamp(0.0, 1.0) as f32
}

#[derive(Default)]
struct Level {
    count: u32,
    volume: f64,
    bend: f64,
}

impl Stage {
    pub fn begin_mix(&mut self) {
        for level in self.levels.values_mut() {
            *level = Level::default();
        }
    }

    pub fn instrument(&mut self, name: &str, correctness: f64, whammy: f64) {
        let level = match self.levels.get_mut(name) {
            Some(level) => level,
            None => self.levels.entry(name.into()).or_default(),
        };
        level.count += 1;
        level.volume += correctness;
        level.bend += whammy;
    }

    pub fn vocal_mix(&self, music: &mut Music, mute: bool) -> Vec<Stream> {
        if music.entry("Instrumental").is_empty() {
            return Vec::new();
        }
        let mix = Mix {
            instrumental: true,
            vocals: !music.entry("Vocals").is_empty(),
            mute,
            single: false,
        };
        ["background", "Instrumental", "Vocals"]
            .into_iter()
            .map(|name| self.stream(mix, name, name))
            .collect()
    }

    pub fn band_mix(&self, music: &mut Music, mute: bool, localized: &[String]) -> Vec<Stream> {
        let mix = Mix {
            instrumental: !music.track("Instrumental").is_empty(),
            vocals: !music.track("Vocals").is_empty(),
            mute,
            single: music.stems.len() <= 1,
        };
        let streams = music
            .stems
            .iter()
            .enumerate()
            .map(|(i, stem)| {
                let label = localized.get(i).unwrap_or(&stem.name);
                self.stream(mix, &stem.name, label)
            })
            .collect();
        // Looking up the instrumental while processing the last (background)
        // entry in the original map adds a missing key for the next frame.
        if music.stems.last().is_some_and(|s| s.name == "background") {
            music.entry("Instrumental");
        }
        streams
    }

    pub fn stream(&self, mix: Mix, name: &str, localized: &str) -> Stream {
        let mut result = Stream {
            name: name.into(),
            volume: 1.0,
            bend: 0.0,
            apply_bend: false,
        };
        if let Some(level) = self.levels.get(localized).filter(|level| level.count > 0) {
            result.volume = level.volume / f64::from(level.count);
            if mix.single {
                result.volume = result.volume.max(0.333);
            }
            result.apply_bend = true;
            result.bend = level.bend;
        }
        let background = !mix.vocals && !mix.mute;
        match name {
            "Vocals" => result.volume = f64::from(!mix.mute),
            "background" if mix.instrumental && !background => result.volume = 0.0,
            "Instrumental" if background => result.volume = 0.0,
            _ => {}
        }
        result
    }
}

#[cfg(feature = "desktop-smoke")]
mod smoke;

use std::cell::Cell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use crate::desktop::prelude::*;
use gilrs::{Button, EventType, GamepadId, Gilrs};
use performous::database::Database;
use performous::songs::{Song, SongFormat, SongLibrary};
use regex::Regex;

use crate::audio_devices::AudioDeviceModel;
use crate::background_video::BackgroundVideo;
use crate::camera_background::CameraBackground;
use crate::controllers::{
    Action as Control, ControllerMapper, DeviceType, MappedEvent, MenuDirection, MidiReceiver,
    Nav as ControllerNav, RawJoystick, SourceId, SourceType,
};
use crate::loading::LoadingOverlay;
use crate::performance::{Mode, ModeChoice, Performance, PitchInput, choices};
use crate::settings::{Directories, MenuEntry, Settings};
use crate::song_background::{SongBackground, should_switch};
use crate::theme::Theme;
use crate::transport::Transport;
use crate::view;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Intro,
    Songs,
    Practice,
    Configure,
    Group,
    Paths,
    AudioDevices,
    Join,
    Perform,
    Results,
    Playlist,
    Players,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Nav {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    First,
    Last,
    Start,
    Back,
    Pause,
}

#[derive(Clone)]
enum PathAction {
    ShowHidden,
    ToggleFolder,
    Open(PathBuf),
}

pub struct PlayerScore {
    pub mode: Mode,
    pub track: String,
    pub score: u32,
}

#[derive(Clone, Copy)]
enum SongLoadStage {
    Webcam,
    Video,
    Parse,
    Menu,
    Complete,
}

struct PendingSongLoad {
    song: Song,
    stage: SongLoadStage,
}

pub const MAIN_MENU: [(&str, &str, &str); 4] = [
    ("Perform", "Start performing!", "intro_sing.svg"),
    (
        "Practice",
        "Check your skills or test the microphones.",
        "intro_practice.svg",
    ),
    (
        "Configure",
        "Configure audio and game options.",
        "intro_configure.svg",
    ),
    ("Quit", "Leave the game.", "intro_quit.svg"),
];

const SORTS: [&str; 11] = [
    "random order",
    "sorted by song",
    "sorted by artist",
    "sorted by edition",
    "sorted by genre",
    "sorted by path",
    "sorted by language",
    "sorted by score",
    "sort by most sung",
    "sort by file time",
    "sorted by creator",
];
const TYPES: [&str; 5] = ["All songs", "Dance", "Vocals", "Guitar", "Drums"];
// Matches AUDIO_MAX_ANALYZERS in the C++ chooser and audio setup.
const MAX_VOCAL_ANALYZERS: usize = 11;

fn default_vocal_track_selections(
    analyzer_count: usize,
    lead: usize,
    harmony: usize,
) -> Vec<usize> {
    (0..analyzer_count)
        .map(|player| if player % 2 == 0 { lead } else { harmony })
        .collect()
}
pub const PAUSE_MENU: [&str; 4] = ["Resume", "Restart", "Quit", "Save for a bug report"];
const VOCAL_PAUSE_MENU: [&str; 4] = ["Resume", "Restart", "Abort", "Quit"];
const VOCAL_PAUSE_MENU_WITH_SKIP: [&str; 5] = ["Resume", "Restart", "Skip", "Abort", "Quit"];
const VOCAL_PAUSE_COMMENTS: [&str; 4] = [
    "Back to performing!",
    "Start the song\nfrom the beginning",
    "Exit to song browser and mark song broken",
    "Exit to song browser",
];
const VOCAL_PAUSE_COMMENTS_WITH_SKIP: [&str; 5] = [
    "Back to performing!",
    "Start the song\nfrom the beginning",
    "Skip current song",
    "Exit to song browser and mark song broken",
    "Exit to song browser",
];

pub fn pause_items(mode: Mode, include_skip: bool) -> &'static [&'static str] {
    match (mode, include_skip) {
        (Mode::Vocals, true) => &VOCAL_PAUSE_MENU_WITH_SKIP,
        (Mode::Vocals, false) => &VOCAL_PAUSE_MENU,
        (_, _) => &PAUSE_MENU,
    }
}

pub fn pause_comment(mode: Mode, selection: usize, include_skip: bool) -> &'static str {
    if mode != Mode::Vocals {
        return "";
    }
    let comments = if include_skip {
        &VOCAL_PAUSE_COMMENTS_WITH_SKIP[..]
    } else {
        &VOCAL_PAUSE_COMMENTS[..]
    };
    comments.get(selection).copied().unwrap_or("")
}

pub struct App {
    pub screen: Screen,
    pub selection: usize,
    pub settings: Settings,
    pub directories: Directories,
    pub library: SongLibrary,
    pub filtered: Vec<usize>,
    pub selected_song: usize,
    pub song_position: f32,
    pub search: String,
    pub jukebox: bool,
    pub sort: usize,
    pub filter: usize,
    pub song_menu: usize,
    pub menu: Vec<MenuEntry>,
    pub playlist: VecDeque<usize>,
    pub selected_track: usize,
    pub vocal_setup_focus: usize,
    pub vocal_setup_duet: bool,
    pub vocal_setup_tracks: Vec<usize>,
    pub(crate) vocal_chooser_width: Cell<f32>,
    vocal_setup_duet_tracks: Vec<usize>,
    pub track_choices: Vec<ModeChoice>,
    pub performance: Option<Performance>,
    pub ensemble: Vec<(SourceId, Performance)>,
    primary_controller: Option<SourceId>,
    primary_track: usize,
    joining: Option<SourceId>,
    join_device: Option<DeviceType>,
    profiles: Option<RawJoystick>,
    midi: Option<MidiReceiver>,
    midi_filter: Option<Regex>,
    pub inputs: Vec<PitchInput>,
    /// Microphone color IDs in the order their active pitch tracks are exposed.
    analyzer_ids: Vec<String>,
    pub selected_mics: Vec<(String, usize)>,
    allow_default_microphone: bool,
    pub transport: Transport,
    pub database: Option<Database>,
    pub player_name: String,
    pub pending_scores: VecDeque<PlayerScore>,
    players_interacted: bool,
    pub video: BackgroundVideo,
    pub camera: CameraBackground,
    pub pause_selection: usize,
    pub message: Option<(String, Instant)>,
    pub loading: Option<LoadingOverlay>,
    pub folders: Vec<PathBuf>,
    current_directory: PathBuf,
    path_actions: Vec<PathAction>,
    pub audio_devices: Option<AudioDeviceModel>,
    active_output: Option<String>,
    pub entered: Instant,
    browser_background_clock: Cell<f64>,
    browser_background_clock_time: Cell<Instant>,
    scan: Option<Receiver<SongLibrary>>,
    pub done_loading_dialog: Option<(String, Instant)>,
    displayed_done_loading: bool,
    shuffle: Vec<u32>,
    song_to_start: Option<Song>,
    pending_song_load: Option<PendingSongLoad>,
    previewed: Option<BTreeMap<String, PathBuf>>,
    pub(crate) browser_background: Option<SongBackground>,
    last_navigation: Instant,
    theme_names: Vec<String>,
    quit: bool,
    take_screenshot: bool,
}

pub fn run(
    config: crate::desktop::window::Conf,
    directories: Directories,
    mut settings: Settings,
    folders: Vec<PathBuf>,
    joystick_test: bool,
    #[cfg(feature = "desktop-smoke")] desktop_smoke: bool,
) -> Result<(), String> {
    if joystick_test {
        return joystick(config);
    }
    let paths = directories.data_paths(&settings);
    let themes = Theme::names(&paths);
    settings.set_labels("game/theme", themes.clone());
    settings.set_labels("songs/sort-order", SORTS.map(str::to_owned).into());
    settings.set_labels(
        "game/language",
        crate::catalog::LANGUAGES.map(str::to_owned).into(),
    );
    let mut theme = Theme::new(
        paths,
        theme_name(&settings, &themes),
        settings.number("graphic/svg_lod") as f32,
        settings.number("graphic/text_lod") as f32,
    );
    let mut app = App::new(directories, settings, folders, themes);
    let mut controllers = Gilrs::new().ok();
    let mut raw = app
        .profiles
        .as_ref()
        .and_then(|_| gilrs_core::Gilrs::new().ok());
    // Keep source startup ordering visible in native frames: sample loading is
    // delayed until after its 50% overlay has been presented, and Intro is not
    // entered until after the 80% stage has been presented.
    let mut startup_stage = 0_u8;
    #[cfg(feature = "desktop-smoke")]
    let mut smoke_test = desktop_smoke.then(smoke::DesktopSmoke::new);
    #[cfg(feature = "desktop-smoke")]
    let mut packed_layout_reported = false;
    #[cfg(feature = "desktop-smoke")]
    let (smoke_result, result) = mpsc::channel();
    crate::desktop::window::run(
        config,
        || {},
        move || {
            if app.quit || is_quit_requested() {
                if let Err(error) = app.settings.save(&app.directories, false) {
                    eprintln!("Could not save settings: {error}");
                }
                return false;
            }
            crate::desktop::window::set_benchmark_mode(app.settings.enabled("graphic/fps"));
            let startup_frame = startup_stage < 5;
            match startup_stage {
                0 => {
                    app.loading = Some(LoadingOverlay {
                        status: "Loading audio samples...".into(),
                        progress: 0.5,
                    });
                    startup_stage = 1;
                }
                1 => {
                    if let Some(engine) = &mut app.transport.engine {
                        load_audio_samples(&theme, engine);
                    }
                    app.loading = Some(LoadingOverlay {
                        status: "Creating screens...".into(),
                        progress: 0.7,
                    });
                    startup_stage = 2;
                }
                2 => {
                    // Screens are represented by the native Screen enum, so
                    // there is no separate construction call at this point.
                    app.loading = Some(LoadingOverlay {
                        status: "Entering main menu...".into(),
                        progress: 0.8,
                    });
                    startup_stage = 3;
                }
                3 => {
                    app.open(Screen::Intro, &theme);
                    app.update(&mut theme);
                    app.loading = Some(LoadingOverlay {
                        status: "Loading complete!".into(),
                        progress: 1.0,
                    });
                    startup_stage = 4;
                }
                4 => {
                    app.loading = None;
                    startup_stage = 5;
                }
                _ => {}
            }
            if !startup_frame {
                app.advance_song_loading(&theme);
                app.update(&mut theme);
                app.events(&theme, controllers.as_mut(), raw.as_mut());
            }
            #[cfg(feature = "desktop-smoke")]
            if !startup_frame && let Some(smoke) = &mut smoke_test {
                match smoke.advance(&mut app, &theme) {
                    Ok(true) => {}
                    Ok(false) => {
                        let _ = smoke_result.send(Ok(()));
                        return false;
                    }
                    Err(error) => {
                        let _ = smoke_result.send(Err(error));
                        return false;
                    }
                }
            }
            app.finish_frame();
            #[cfg(feature = "desktop-smoke")]
            let draw_start = Instant::now();
            let stereo_mode = match app.settings.number("graphic/stereo3dtype") as u32 {
                1 => crate::desktop::render::StereoMode::GreenMagenta,
                2 => crate::desktop::render::StereoMode::OverUnder,
                _ => crate::desktop::render::StereoMode::RedCyan,
            };
            let stereo = crate::desktop::render::StereoSettings {
                enabled: app.settings.enabled("graphic/stereo3d"),
                mode: stereo_mode,
                separation: (app.settings.number("graphic/stereo3dseparation") as f32 * 0.001)
                    .clamp(0.0, 0.1),
                fullscreen: app.settings.enabled("graphic/fullscreen"),
            };
            // These screens draw only 2D assets. Add a screen to HasDepth if it
            // gains cover meshes, perspective instruments, or far-plane media.
            let scene_depth = if matches!(
                app.screen,
                Screen::Intro
                    | Screen::Configure
                    | Screen::Group
                    | Screen::Practice
                    | Screen::Paths
                    | Screen::AudioDevices
                    | Screen::Players
            ) {
                crate::desktop::render::StereoSceneDepth::Flat2d
            } else {
                crate::desktop::render::StereoSceneDepth::HasDepth
            };
            let physical_width = crate::desktop::render::screen_width() as usize;
            let physical_height = crate::desktop::render::screen_height() as usize;
            let packed_layout = (stereo.active()
                && stereo.mode == crate::desktop::render::StereoMode::OverUnder)
                .then(|| {
                    crate::desktop::render::frame_packed_over_under_layout(
                        physical_width,
                        physical_height,
                    )
                })
                .flatten();
            let render_height = packed_layout.map_or(physical_height, |layout| layout.eye_height);
            let prepared = packed_layout.map_or(Ok(()), |layout| {
                crate::desktop::render::resize_framebuffer(
                    physical_width as u32,
                    layout.eye_height as u32,
                )
            });
            let render_result = prepared.and_then(|()| {
                crate::desktop::render::render_frame(
                    stereo,
                    physical_width,
                    render_height,
                    scene_depth,
                    |_| view::draw(&mut theme, &app),
                    crate::desktop::render::snapshot_framebuffer_into,
                    |left, mode, width, height| {
                        if let Some(layout) = packed_layout {
                            crate::desktop::render::resize_framebuffer(
                                width as u32,
                                physical_height as u32,
                            )?;
                            return crate::desktop::render::with_framebuffer_pixels_mut(|output| {
                                crate::desktop::render::compose_frame_packed_over_under_in_place(
                                    width,
                                    physical_height,
                                    layout.eye_height,
                                    layout.gap,
                                    left.ok_or_else(|| {
                                        "packed over/under needs the left eye".to_owned()
                                    })?,
                                    output,
                                )
                                .map_err(str::to_owned)
                            });
                        }
                        crate::desktop::render::with_framebuffer_pixels_mut(|right| {
                            if let Some(left) = left {
                                crate::desktop::render::compose_in_place(
                                    width, height, left, right, mode,
                                )
                            } else {
                                crate::desktop::render::compose_identical_anaglyph_in_place(
                                    width, height, right, mode,
                                )
                            }
                            .map_err(str::to_owned)
                        })
                    },
                )
            });
            let restored = packed_layout.map_or(Ok(()), |_| {
                crate::desktop::render::resize_framebuffer(
                    physical_width as u32,
                    physical_height as u32,
                )
            });
            #[cfg(feature = "desktop-smoke")]
            if !packed_layout_reported {
                if let Some(layout) = packed_layout
                    && restored.is_ok()
                    && render_result.is_ok()
                {
                    println!(
                        "Frame-packed output selected: {}x{}, eyes {}x{} with {}-line gap",
                        physical_width,
                        physical_height,
                        physical_width,
                        layout.eye_height,
                        layout.gap
                    );
                }
                packed_layout_reported = true;
            }
            if let Err(error) = restored {
                app.flash(error);
            } else if let Err(error) = render_result {
                app.flash(error);
            }
            #[cfg(feature = "desktop-smoke")]
            if !startup_frame && let Some(smoke) = &mut smoke_test {
                smoke.rendered(app.screen, draw_start.elapsed());
            }
            if std::mem::take(&mut app.take_screenshot) {
                match save_screenshot(&app.directories.home) {
                    Ok(path) => println!("Screenshot saved to {}", path.display()),
                    Err(error) => app.flash(error),
                }
            }
            true
        },
    )?;
    #[cfg(feature = "desktop-smoke")]
    if desktop_smoke {
        return result
            .try_recv()
            .map_err(|_| "Window closed before desktop smoke finished")?;
    }
    Ok(())
}

fn load_audio_samples(theme: &Theme, engine: &mut performous::audio::AudioEngine) {
    for sample in [
        "drum_bass",
        "drum_snare",
        "drum_hi-hat",
        "drum_tom1",
        "drum_cymbal",
        "guitar_fail1",
        "guitar_fail2",
        "guitar_fail3",
        "guitar_fail4",
        "guitar_fail5",
        "guitar_fail6",
    ] {
        if let Some(path) = theme.file(format!("sounds/{sample}.ogg"))
            && let Err(error) = engine.load_sample(sample, &path)
        {
            eprintln!("{}: {error}", path.display());
        }
    }
    if let Some(path) = theme.file("notice.ogg") {
        let _ = engine.load_sample("notice", path);
    }
}

impl App {
    fn new(
        directories: Directories,
        settings: Settings,
        folders: Vec<PathBuf>,
        theme_names: Vec<String>,
    ) -> Self {
        let entered = Instant::now();
        let sort = (settings.number("songs/sort-order") as usize).min(SORTS.len() - 1);
        let scan = Some(scan_songs(folders.clone(), directories.song_cache()));
        let outputs = performous::audio::AudioEngine::list_devices().unwrap_or_default();
        let requested_output = settings
            .list("audio/devices")
            .iter()
            .find_map(|option| audio_value(option, "out").and_then(|_| audio_value(option, "dev")));
        let output = requested_output.and_then(|requested| select_device(&outputs, requested));
        let active_output = output.map(str::to_owned);
        let transport = Transport::with_latency(output, settings.number("audio/latency"));
        let profiles = ControllerMapper::load_profiles(
            &directories.share.join("config/controllers.xml"),
            Some(&directories.user.join("controllers.xml")),
        )
        .map_err(|error| eprintln!("Controller profiles: {error}"))
        .ok()
        .map(RawJoystick::new);
        let midi_filter = match Regex::new(settings.string("game/midi_input")) {
            Ok(filter) => Some(filter),
            Err(error) => {
                eprintln!("Invalid MIDI input filter: {error}");
                None
            }
        };
        let midi = MidiReceiver::open()
            .map_err(|error| eprintln!("MIDI input: {error}"))
            .ok();
        let allow_default_microphone = has_microphone_routes(settings.list("audio/devices"));

        let database = Database::load(directories.user.join("database.xml"))
            .map_err(|error| {
                eprintln!("{error}");
            })
            .ok();
        let missing_audio = transport.engine.is_none();
        Self {
            directories,
            settings,
            folders,
            transport,
            theme_names,
            scan,
            done_loading_dialog: None,
            displayed_done_loading: false,
            video: BackgroundVideo::new(),
            camera: CameraBackground::default(),
            database,
            player_name: String::new(),
            pending_scores: VecDeque::new(),
            players_interacted: false,
            screen: Screen::Intro,
            selection: 0,
            selected_song: 0,
            song_position: 0.0,
            library: SongLibrary::default(),
            filtered: Vec::new(),
            search: String::new(),
            sort,
            shuffle: Vec::new(),
            filter: 0,
            song_menu: 1,
            jukebox: false,
            menu: Vec::new(),
            playlist: VecDeque::new(),
            selected_track: 0,
            vocal_setup_focus: 0,
            vocal_setup_duet: true,
            vocal_setup_tracks: Vec::new(),
            vocal_chooser_width: Cell::new(0.5),
            vocal_setup_duet_tracks: Vec::new(),
            track_choices: Vec::new(),
            performance: None,
            ensemble: Vec::new(),
            primary_controller: None,
            primary_track: 0,
            joining: None,
            join_device: None,
            profiles,
            midi,
            midi_filter,
            inputs: Vec::new(),
            analyzer_ids: Vec::new(),
            selected_mics: Vec::new(),
            allow_default_microphone,
            pause_selection: 0,
            current_directory: PathBuf::new(),
            path_actions: Vec::new(),
            audio_devices: None,
            active_output,
            entered,
            browser_background_clock: Cell::new(0.0),
            browser_background_clock_time: Cell::new(entered),
            song_to_start: None,
            pending_song_load: None,
            loading: None,
            message: missing_audio.then(|| {
                (
                    "No playback devices could be used.\n\nPlease configure some before playing."
                        .into(),
                    entered,
                )
            }),
            previewed: None,
            browser_background: None,
            last_navigation: entered,
            quit: false,
            take_screenshot: false,
        }
    }

    pub fn song(&self) -> Option<&Song> {
        self.filtered
            .get(self.selected_song)
            .and_then(|index| self.library.songs.get(*index))
    }

    pub fn idle_seconds(&self) -> f64 {
        self.last_navigation.elapsed().as_secs_f64()
    }

    /// Sample the songs screen's animation timer. Like C++ AnimValue, each read advances
    /// by the elapsed wall time since its previous read, capped to one second.
    pub(crate) fn browser_background_clock(&self) -> f64 {
        let now = Instant::now();
        let elapsed = now
            .saturating_duration_since(self.browser_background_clock_time.get())
            .as_secs_f64()
            .clamp(0.0, 1.0);
        self.browser_background_clock_time.set(now);
        let value = self.browser_background_clock.get() + elapsed;
        self.browser_background_clock.set(value);
        value
    }

    pub fn song_hint(&self) -> String {
        match self.song_menu {
            0 if self.playlist.is_empty() => "↵ start a playlist with this song!".into(),
            0 => "↵ open the playlist menu".into(),
            2 => format!("↔ sort order: {}", SORTS[self.sort]),
            3 => format!("↔ type filter: {}", TYPES[self.filter]),
            4 => "↔ hiscores   ↵ jukebox mode".into(),
            _ if !self.search.is_empty() => self.search.clone(),
            _ if self.filter != 0 => TYPES[self.filter].into(),
            _ if self.sort != 0 => SORTS[self.sort].into(),
            _ => "<type in to search>   ↔ songs    ↕ options".into(),
        }
    }

    fn open(&mut self, screen: Screen, theme: &Theme) {
        self.screen = screen;
        self.entered = Instant::now();
        self.selection = 0;
        match screen {
            Screen::Intro | Screen::Practice => {
                let name = if screen == Screen::Practice {
                    "practice.ogg"
                } else {
                    "menu.ogg"
                };
                if let Some(path) = theme.file(name) {
                    self.transport
                        .play(vec![("background".into(), path)], 0.0, true, true);
                }
                if screen == Screen::Practice {
                    self.ensure_microphone();
                }
            }
            Screen::Songs => {
                self.previewed = None;
                self.browser_background = None;
                self.song_menu = 1;
                self.jukebox = false;
                self.last_navigation = Instant::now();
                self.transport.stop();
            }
            Screen::Paths => self.open_directory(self.directories.home.clone()),
            Screen::AudioDevices => {
                match performous::audio::AudioEngine::list_devices_with_channels() {
                    Ok(devices) => {
                        self.audio_devices = Some(AudioDeviceModel::from_config(
                            devices,
                            self.settings.list("audio/devices"),
                        ));
                    }
                    Err(error) => {
                        self.audio_devices = None;
                        self.flash(format!("Unable to enumerate audio devices: {error}"));
                    }
                }
            }
            Screen::Players => {
                self.player_name.clear();
                self.players_interacted = false;
                if let Some(database) = &mut self.database {
                    database.set_player_filter("");
                }
            }
            Screen::Results
            | Screen::Playlist
            | Screen::Join
            | Screen::Perform
            | Screen::Configure
            | Screen::Group => {}
        }
    }

    fn ensure_microphone(&mut self) {
        if !self.inputs.is_empty() {
            return;
        }
        self.analyzer_ids.clear();
        self.selected_mics.clear();
        let devices =
            performous::audio::Microphone::list_devices_with_channels().unwrap_or_default();
        let names: Vec<_> = devices.iter().map(|(name, _)| name.clone()).collect();
        for option in self.settings.list("audio/devices") {
            let Some(channels) = audio_value(option, "mics") else {
                continue;
            };
            let Some(requested) = audio_value(option, "dev") else {
                continue;
            };
            let Some(name) = select_device(&names, requested) else {
                continue;
            };
            if self
                .inputs
                .iter()
                .any(|input| input.device.as_deref() == Some(name))
            {
                continue;
            }
            let Some((_, available)) = devices.iter().find(|(device, _)| device == name) else {
                continue;
            };
            let count = if channels == "*" {
                1
            } else {
                channels
                    .split(',')
                    .count()
                    .min(*available)
                    .min(MAX_VOCAL_ANALYZERS)
            };
            let analyzer_ids = analyzer_ids_for_channels(channels, count);
            let opened = if channels == "*" {
                PitchInput::with_device_default_channel(name, 0)
            } else {
                PitchInput::with_device_channel_span(name, count, 0)
            };
            if let Some(mut input) = opened {
                for (channel, id) in analyzer_ids.into_iter().enumerate() {
                    if channel == 0 || input.toggle_channel(channel) {
                        self.selected_mics.push((name.into(), channel));
                        self.analyzer_ids.push(id);
                    }
                }
                self.inputs.push(input);
            }
        }
        if self.inputs.is_empty() && self.allow_default_microphone {
            if let Some(input) = PitchInput::open() {
                self.inputs.push(input);
                // A fallback input has no configured analyzer id in Rust.
                // Keep it visibly unknown so C++'s gray fallback tint is used.
                self.analyzer_ids.push(String::new());
            }
        }
    }

    pub fn microphone_tracks(&self) -> impl Iterator<Item = &crate::performance::PitchTrack> {
        self.inputs.iter().flat_map(PitchInput::tracks)
    }

    fn save_audio_devices(&mut self, theme: &Theme) {
        let Some(model) = &self.audio_devices else {
            self.flash("No audio device configuration is available.".into());
            return;
        };
        let output_name = model
            .columns()
            .last()
            .and_then(|column| column.device)
            .and_then(|row| model.devices().get(row))
            .map(|device| device.name.clone());
        let serialized = model.serialize();
        let old_routes = self.settings.list("audio/devices").to_vec();
        let routes_changed = serialized != old_routes;
        let mut desired_mics: Vec<_> = model
            .microphone_assignments()
            .into_iter()
            .filter_map(|assignment| {
                model
                    .devices()
                    .get(assignment.device)
                    .map(|device| (device.name.clone(), assignment.channel))
            })
            .collect();
        desired_mics.sort();
        let has_microphone_routes = !desired_mics.is_empty();
        let mut current_mics = self.selected_mics.clone();
        current_mics.sort();
        let microphones_changed = desired_mics != current_mics;
        let inputs = if microphones_changed {
            match build_microphone_inputs(model) {
                Ok(inputs) => Some(inputs),
                Err(error) => {
                    self.flash(format!(
                        "{error} The current microphone routes are still active; some devices cannot be reopened while already in use."
                    ));
                    return;
                }
            }
        } else {
            None
        };
        let old_output = self.active_output.clone();
        let had_engine = self.transport.engine.is_some();
        let changed_output = output_name != old_output;
        let needs_open = changed_output || !had_engine;
        if needs_open && let Err(error) = self.transport.replace_output(output_name.as_deref()) {
            self.flash(format!("Unable to open playback device: {error}"));
            return;
        }

        if routes_changed {
            self.settings.set_list("audio/devices", serialized);
            if let Err(error) = self.settings.save(&self.directories, false) {
                self.settings.set_list("audio/devices", old_routes);
                let rollback_error = if changed_output {
                    self.transport
                        .replace_output(old_output.as_deref())
                        .err()
                        .map(|error| format!(" Playback rollback also failed: {error}"))
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                self.flash(format!(
                    "Unable to save audio configuration: {error}.{rollback_error}"
                ));
                return;
            }
        }

        self.active_output = output_name;
        if let Some((inputs, analyzer_ids)) = inputs {
            self.inputs = inputs;
            self.analyzer_ids = analyzer_ids;
            self.selected_mics = desired_mics;
        }
        self.allow_default_microphone = has_microphone_routes;
        if !had_engine && let Some(engine) = &mut self.transport.engine {
            load_audio_samples(theme, engine);
        }
        self.message = None;
        self.open(Screen::Intro, theme);
    }

    fn open_directory(&mut self, path: PathBuf) {
        let path = if path.as_os_str().is_empty() {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        } else {
            path
        };
        self.current_directory = path.clone();
        let hidden = self.settings.enabled("paths/showhiddenfolders");
        let selected = self
            .settings
            .list("paths/songs")
            .iter()
            .any(|folder| std::path::Path::new(folder) == path);
        let mut contents = vec![
            (
                if hidden {
                    "Hide hidden folders"
                } else {
                    "Show hidden folders"
                }
                .to_owned(),
                if hidden {
                    "Hide hidden folders"
                } else {
                    "Show hidden folders"
                },
                PathAction::ShowHidden,
            ),
            (
                if selected {
                    "Remove this folder"
                } else {
                    "Add this folder"
                }
                .to_owned(),
                if selected {
                    "Remove current folder from song folders"
                } else {
                    "Add current folder to song folders"
                },
                PathAction::ToggleFolder,
            ),
        ];
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            contents.push((
                "..".into(),
                "Go to parent folder",
                PathAction::Open(parent.to_owned()),
            ));
        }
        let mut directories = std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .filter(|entry| hidden || !entry.file_name().to_string_lossy().starts_with('.'))
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        directories.sort();
        contents.extend(directories.into_iter().map(|directory| {
            (
                directory.to_string_lossy().into_owned(),
                "Open folder",
                PathAction::Open(directory),
            )
        }));
        self.menu = contents
            .iter()
            .map(|(label, help, _)| MenuEntry {
                name: String::new(),
                label: label.clone(),
                help: (*help).into(),
            })
            .collect();
        self.path_actions = contents.into_iter().map(|(_, _, action)| action).collect();
        self.selection = 0;
    }

    fn set_song_folder(&mut self) {
        let mut folders = self.settings.list("paths/songs").to_vec();
        let name = self.current_directory.to_string_lossy().into_owned();
        if folders.contains(&name) {
            folders.retain(|entry| entry != &name);
            self.folders
                .retain(|entry| entry != &self.current_directory);
        } else {
            folders.push(name);
            self.folders.push(self.current_directory.clone());
        }
        self.settings.set_list("paths/songs", folders);
        self.open_directory(self.current_directory.clone());
    }

    fn refresh_filter(&mut self) {
        let selected = self.filtered.get(self.selected_song).copied();
        let query = self.search.to_lowercase();
        self.filtered = self
            .library
            .songs
            .iter()
            .enumerate()
            .filter(|(_, song)| {
                query.is_empty() || song.search_text().to_lowercase().contains(&query)
            })
            .filter(|(_, song)| match self.filter {
                1 => song.has_dance(),
                2 => song.has_vocals(),
                3 => song
                    .instrument_tracks
                    .keys()
                    .any(|name| !name.to_lowercase().contains("drum")),
                4 => song
                    .instrument_tracks
                    .keys()
                    .any(|name| name.to_lowercase().contains("drum")),
                _ => true,
            })
            .map(|(index, _)| index)
            .collect();
        let trim = |value: &str| {
            let lower = value.to_lowercase();
            let ignored = self.settings.list("game/sorting_ignore");
            if let Some((word, rest)) = lower.split_once(' ')
                && ignored.iter().any(|item| item.to_lowercase() == word)
            {
                rest.to_string()
            } else {
                lower
            }
        };
        let scores = |song: &Song| {
            let Some(database) = &self.database else {
                return (0, 0);
            };
            let Some(entry) = database
                .songs()
                .iter()
                .find(|entry| entry.artist == song.artist && entry.title == song.title)
            else {
                return (0, 0);
            };
            let count = database
                .highscores()
                .iter()
                .filter(|score| score.song_id == entry.id)
                .count();
            (database.best_score(entry.id, 0), count)
        };
        match self.sort {
            0 => self
                .filtered
                .sort_by_key(|index| self.shuffle.get(*index).copied().unwrap_or_default()),
            7 | 8 => self.filtered.sort_by_cached_key(|index| {
                let (score, sung) = scores(&self.library.songs[*index]);
                std::cmp::Reverse(if self.sort == 7 { score as usize } else { sung })
            }),
            9 => self.filtered.sort_by_cached_key(|index| {
                std::cmp::Reverse(
                    std::fs::metadata(&self.library.songs[*index].filename)
                        .and_then(|file| file.modified())
                        .ok(),
                )
            }),
            _ => self.filtered.sort_by_cached_key(|index| {
                let song = &self.library.songs[*index];
                match self.sort {
                    2 => trim(&song.artist),
                    3 => trim(&song.edition),
                    4 => trim(&song.genre),
                    5 => song.path.to_string_lossy().to_lowercase(),
                    6 => trim(&song.language),
                    10 => trim(&song.creator),
                    _ => trim(&song.title),
                }
            }),
        }
        self.selected_song = selected
            .and_then(|selected| self.filtered.iter().position(|index| *index == selected))
            .unwrap_or(
                self.selected_song
                    .min(self.filtered.len().saturating_sub(1)),
            );
        self.song_position = self.selected_song as f32;
        self.last_navigation = Instant::now();
    }

    fn change_sort(&mut self, direction: isize) {
        cycle(&mut self.sort, SORTS.len(), direction);
        self.settings
            .set_number("songs/sort-order", self.sort as f64);
        self.refresh_filter();
    }

    fn refresh_library(&mut self) {
        self.scan = Some(scan_songs(
            self.folders.clone(),
            self.directories.song_cache(),
        ));
    }

    fn update(&mut self, theme: &mut Theme) {
        theme.set_language(self.settings.number("game/language") as usize);
        theme.select(
            theme_name(&self.settings, &self.theme_names),
            self.settings.number("graphic/svg_lod") as f32,
        );
        if let Some(library) = self.scan.as_ref().and_then(|scan| scan.try_recv().ok()) {
            let cache = self.directories.song_cache();
            let loaded_songs = library.songs.len();
            if let Some(directory) = cache.parent() {
                let _ =
                    std::fs::create_dir_all(directory).and_then(|()| library.write_cache(cache));
            }
            self.library = library;
            self.shuffle = (0..self.library.songs.len())
                .map(|_| fastrand::u32(..))
                .collect();
            self.playlist.clear();
            self.scan = None;
            self.refresh_filter();
            if !self.displayed_done_loading {
                self.done_loading_dialog = Some((
                    format!("Done Loading!\n Loaded {loaded_songs} songs."),
                    Instant::now(),
                ));
                self.displayed_done_loading = true;
            }
        }
        if self
            .done_loading_dialog
            .as_ref()
            .is_some_and(|(_, shown)| shown.elapsed() >= std::time::Duration::from_secs(10))
        {
            self.done_loading_dialog = None;
        }
        self.transport.configure_audio(&self.settings, &self.inputs);
        let music = (self.settings.number("audio/music_volume") / 100.0) as f32;
        let preview = (self.settings.number("audio/preview_volume") / 100.0) as f32;
        if let Some(engine) = &self.transport.engine {
            engine.set_volume(if self.screen == Screen::Perform {
                music
            } else {
                preview
            });
        }
        if let Some(error) = self.transport.poll(music, preview) {
            self.flash(error);
        }
        for pitch in &mut self.inputs {
            pitch.update();
        }
        match self.screen {
            Screen::Songs => {
                if self.last_navigation.elapsed().as_secs_f64() >= 0.3 {
                    let idle = self.last_navigation.elapsed().as_secs_f64();
                    let finished_or_stopped = self.transport.preview_finished_or_stopped();
                    let advance_on_finished =
                        !self.transport.paused() && idle > 1.0 && finished_or_stopped;
                    if crate::browser::should_advance_song(
                        idle,
                        self.transport.paused(),
                        self.jukebox,
                        finished_or_stopped,
                    ) {
                        self.advance_song(1);
                        if advance_on_finished {
                            // EOF forces a reload even when wrapping preserves
                            // the same selected index or ordered music files.
                            self.previewed = None;
                        }
                    }
                    // Auto-advance resets the idle timer and selection. Start
                    // that newly selected song's preview in this same update.
                    let desired = self
                        .filtered
                        .get(self.selected_song)
                        .and_then(|index| self.library.songs.get(*index));
                    if self.previewed.as_ref() != desired.map(|song| &song.music) {
                        let identity = desired.map(|song| song.music.clone());
                        let request = desired.map(|song| {
                            (
                                preview_stems(song, self.jukebox),
                                if self.jukebox || song.music.contains_key("Preview") {
                                    (0.0, None)
                                } else if let Some(start) = song.preview_start {
                                    (start, None)
                                } else {
                                    (0.0, Some(song.format == SongFormat::FretsOnFire))
                                },
                                !self.jukebox,
                            )
                        });
                        if let Some((tracks, (start, preview_ini), stream_preview)) = request {
                            self.transport.play_preview(
                                tracks,
                                start,
                                false,
                                stream_preview,
                                preview_ini,
                            );
                        } else {
                            self.transport.stop();
                        }
                        // Keep the ordered stem labels as well as paths, matching
                        // Song::MusicFiles equality in ScreenSongs.
                        self.previewed = identity;
                    }
                    // C++ ScreenSongs retains its currently displayed media while
                    // browsing and switches only after the idle gate when the
                    // ordered music-file identity changes. An ended preview is
                    // the source's explicit same-music force-reload case.
                    let empty_music = BTreeMap::new();
                    let selected = self
                        .filtered
                        .get(self.selected_song)
                        .and_then(|index| self.library.songs.get(*index));
                    let selected_music = selected.map_or(&empty_music, |song| &song.music);
                    let current_music = self
                        .browser_background
                        .as_ref()
                        .map_or(&empty_music, |background| &background.music);
                    let ended_force = idle > 1.0 && !self.transport.paused() && finished_or_stopped;
                    if should_switch(current_music, selected_music, ended_force) {
                        self.browser_background = selected.map(|song| SongBackground {
                            music: song.music.clone(),
                            art: song.background.clone().or_else(|| song.cover.clone()),
                            video: song.video.clone(),
                            video_gap: song.video_gap,
                        });
                    }
                }
            }
            Screen::Perform => {
                let mut finished = false;
                if let Some(game) = &mut self.performance {
                    if let Some(duration) = self.transport.duration() {
                        game.duration = if game.song.end > 0.0 {
                            game.song.end.min(duration)
                        } else {
                            duration
                        };
                    }
                    let time = self.transport.position();
                    game.begin_frame(time, &self.settings);
                    for (_, partner) in &mut self.ensemble {
                        partner.paused = game.paused;
                        partner.begin_frame(time, &self.settings);
                    }
                    finished = !self.transport.loading() && !game.paused && time >= game.duration;
                }
                if finished {
                    if self.settings.number("game/karaoke_mode") > 0.0
                        && self
                            .performance
                            .as_ref()
                            .is_some_and(|game| game.mode == Mode::Vocals)
                    {
                        self.after_song(theme);
                    } else {
                        self.open(Screen::Results, theme);
                    }
                }
            }
            Screen::Results => {
                let seconds = self.settings.number("game/results_timeout");
                if seconds > 0.0 && self.entered.elapsed().as_secs_f64() >= seconds {
                    self.after_score(theme);
                }
            }
            Screen::Players
                if players_timeout_expired(
                    self.settings.number("game/highscore_timeout"),
                    self.entered.elapsed().as_secs_f64(),
                    self.players_interacted,
                ) =>
            {
                self.next_score(theme);
            }
            Screen::Playlist => {
                let seconds = self.settings.number("game/playlist_screen_timeout");
                if seconds > 0.0 && self.entered.elapsed().as_secs_f64() >= seconds {
                    self.resume_playlist(theme);
                }
            }
            _ => {}
        }
        let target = if self.settings.enabled("graphic/video") {
            self.pending_song_load
                .as_ref()
                .map(|pending| pending.song.video.clone())
                .or_else(|| self.song_to_start.as_ref().map(|song| song.video.clone()))
                .unwrap_or_else(|| match self.screen {
                    Screen::Perform | Screen::Results | Screen::Join => self
                        .performance
                        .as_ref()
                        .and_then(|game| game.song.video.clone()),
                    Screen::Songs => self
                        .browser_background
                        .as_ref()
                        .and_then(|background| background.video.clone()),
                    _ => None,
                })
        } else {
            None
        };
        self.video
            .update(target.as_deref(), self.video_time(), self.loading.is_none());
        let camera_index = ((matches!(
            self.screen,
            Screen::Perform | Screen::Results | Screen::Playlist
        ) || self.pending_song_load.is_some())
            && self.settings.enabled("graphic/webcam"))
        .then(|| self.settings.number("graphic/webcamid") as usize);
        self.camera.update(
            camera_index,
            self.transport.paused() && self.screen == Screen::Perform,
        );
    }

    fn finish_frame(&mut self) {
        if self.screen == Screen::Perform
            && let Some(game) = &mut self.performance
        {
            let mut pitches = [None; 8];
            for (slot, input) in pitches
                .iter_mut()
                .zip(self.inputs.iter().flat_map(PitchInput::tracks))
            {
                *slot = input.pitch;
            }
            game.update(&self.settings, pitches[0]);
            game.score_other_singers(&self.settings, &pitches);
            for (_, partner) in &mut self.ensemble {
                partner.paused = game.paused;
                partner.update(&self.settings, None);
            }
            if let Some(audio) = &self.transport.engine {
                let mute = self.settings.enabled("audio/mute_vocals_track");
                audio.set_stem_gain("Vocals", if mute { 0.0 } else { 1.0 });
                audio.set_stem_gain(
                    "Instrumental",
                    if mute || game.song.music.contains_key("Vocals") {
                        1.0
                    } else {
                        0.0
                    },
                );
                let instrumental = game.song.music.contains_key("Instrumental");
                if instrumental {
                    audio.set_stem_gain(
                        "background",
                        if mute || game.song.music.contains_key("Vocals") {
                            0.0
                        } else {
                            1.0
                        },
                    );
                }
                let mut gains = std::collections::BTreeMap::<&str, (f64, u32)>::new();
                for player in
                    std::iter::once(game).chain(self.ensemble.iter_mut().map(|(_, player)| player))
                {
                    if let crate::performance::Chart::Guitar(engine) = &mut player.chart {
                        let gain = gains.entry(&player.track_key).or_default();
                        gain.0 += engine.read_correctness();
                        gain.1 += 1;
                        if let Some(fret) = engine.listener_mut().miss.take() {
                            let samples: &[&str] = if player.mode == Mode::Drums {
                                &[
                                    "drum_bass",
                                    "drum_snare",
                                    "drum_hi-hat",
                                    "drum_tom1",
                                    "drum_cymbal",
                                ]
                            } else {
                                &[
                                    "guitar_fail1",
                                    "guitar_fail2",
                                    "guitar_fail3",
                                    "guitar_fail4",
                                    "guitar_fail5",
                                    "guitar_fail6",
                                ]
                            };
                            let select = if fret < 0 {
                                (get_time() * 1000.0) as usize
                            } else {
                                fret as usize
                            };
                            audio.play_sample_at_gain(
                                samples[select % samples.len()],
                                (self.settings.number("audio/fail_volume") / 100.0) as f32,
                            );
                        }
                    }
                }
                for (track, (sum, count)) in gains {
                    audio.set_stem_gain(track, (sum / f64::from(count)) as f32);
                }
            }
        }
    }

    pub fn video_time(&self) -> f64 {
        let gap = self
            .pending_song_load
            .as_ref()
            .map(|pending| pending.song.video_gap)
            .or_else(|| self.song_to_start.as_ref().map(|song| song.video_gap))
            .or_else(|| match self.screen {
                Screen::Perform | Screen::Results | Screen::Join => {
                    self.performance.as_ref().map(|game| game.song.video_gap)
                }
                Screen::Songs => self
                    .browser_background
                    .as_ref()
                    .map(|background| background.video_gap),
                _ => None,
            });
        self.transport.position() - self.settings.number("audio/video_delay") + gap.unwrap_or(0.0)
    }

    fn choose_song(&mut self, song: Song, _theme: &Theme) {
        // C++ constructs a new ScreenSing::Video during selected-song loading,
        // even when its path matches the browser preview's video.
        self.video.new_instance();
        self.loading = Some(LoadingOverlay {
            status: "Initializing webcam...".into(),
            progress: 0.1,
        });
        self.pending_song_load = Some(PendingSongLoad {
            song,
            stage: SongLoadStage::Webcam,
        });
    }

    fn advance_song_loading(&mut self, theme: &Theme) {
        let Some(mut pending) = self.pending_song_load.take() else {
            return;
        };
        match pending.stage {
            SongLoadStage::Webcam => {
                pending.stage = SongLoadStage::Video;
                self.loading = Some(LoadingOverlay {
                    status: "Loading video...".into(),
                    progress: 0.2,
                });
                self.pending_song_load = Some(pending);
            }
            SongLoadStage::Video => {
                pending.stage = SongLoadStage::Parse;
                self.loading = Some(LoadingOverlay {
                    status: "Loading song...".into(),
                    progress: 0.4,
                });
                self.pending_song_load = Some(pending);
            }
            SongLoadStage::Parse => {
                if let Err(error) = pending.song.load_notes() {
                    self.loading = None;
                    self.flash(format!("{}: {error}", pending.song.filename.display()));
                    return;
                }
                pending.stage = SongLoadStage::Menu;
                self.loading = Some(LoadingOverlay {
                    status: "Loading menu...".into(),
                    progress: 0.7,
                });
                self.pending_song_load = Some(pending);
            }
            SongLoadStage::Menu => {
                self.initialize_song_entry(&pending.song);
                pending.stage = SongLoadStage::Complete;
                self.loading = Some(LoadingOverlay {
                    status: "Loading complete".into(),
                    progress: 1.0,
                });
                self.pending_song_load = Some(pending);
            }
            SongLoadStage::Complete => {
                self.loading = None;
                match self.track_choices.len() {
                    0 => self.flash("No playable tracks found.".into()),
                    1 => self.perform(pending.song, theme, false),
                    _ => {
                        self.song_to_start = Some(pending.song);
                        if self.vocal_setup_active() {
                            let song = self.song_to_start.as_ref().expect("song was just stored");
                            if !self
                                .transport
                                .prepare_song_entry(stems(song), gameplay_lead_in(song))
                            {
                                self.transport.stop();
                            }
                        } else {
                            self.transport.stop();
                        }
                        self.open(Screen::Join, theme);
                    }
                }
            }
        }
    }

    fn perform(&mut self, song: Song, theme: &Theme, vocal_setup: bool) {
        if song.has_vocals() && self.settings.number("game/karaoke_mode") == 0.0 {
            self.ensure_microphone();
        }
        let Some(choice) = self.track_choices.get(self.selected_track) else {
            return;
        };
        let selected_vocal_tracks: Vec<_> = if vocal_setup && choice.mode == Mode::Vocals {
            let count = self.vocal_setup_player_count();
            (0..count)
                .filter_map(|player| {
                    let index = if self.vocal_setup_duet {
                        self.vocal_setup_tracks[player]
                    } else {
                        self.vocal_setup_tracks[0]
                    };
                    self.track_choices.get(index)
                })
                .collect()
        } else {
            Vec::new()
        };
        let Some(game) = Performance::new(
            song,
            choice,
            &self.settings,
            self.microphone_tracks().count(),
            &selected_vocal_tracks,
        ) else {
            return;
        };
        let lead_in = gameplay_lead_in(&game.song);
        let tracks = stems(&game.song);
        if !vocal_setup || !self.transport.start_prepared_song(&tracks, lead_in) {
            self.transport.play(tracks, lead_in, false, false);
        }
        self.performance = Some(game);
        self.ensemble.clear();
        self.primary_controller = None;
        self.primary_track = self.selected_track;
        self.joining = None;
        self.join_device = None;
        self.pause_selection = 0;
        self.open(Screen::Perform, theme);
    }

    fn initialize_song_entry(&mut self, song: &Song) {
        if song.has_vocals() {
            // C++ has opened analyzers by the time ScreenSing builds its menu.
            self.ensure_microphone();
        }
        self.track_choices = choices(song);
        self.selected_track = 0;
        self.vocal_setup_focus = 0;
        self.vocal_setup_duet = true;
        let vocal_tracks: Vec<_> = self
            .track_choices
            .iter()
            .enumerate()
            .filter(|(_, choice)| choice.mode == Mode::Vocals)
            .map(|(index, _)| index)
            .collect();
        let lead = vocal_tracks
            .iter()
            .copied()
            .find(|index| {
                matches!(
                    self.track_choices[*index].name.as_str(),
                    "Lead" | "Player1" | "Vocals"
                )
            })
            .or_else(|| {
                vocal_tracks
                    .iter()
                    .copied()
                    .find(|index| self.track_choices[*index].name != "Together")
            })
            .or_else(|| vocal_tracks.first().copied())
            .unwrap_or(0);
        let harmony = vocal_tracks
            .iter()
            .copied()
            .find(|index| {
                matches!(
                    self.track_choices[*index].name.as_str(),
                    "Harmony" | "Player2"
                )
            })
            .or_else(|| {
                vocal_tracks
                    .iter()
                    .copied()
                    .find(|index| *index != lead && self.track_choices[*index].name != "Together")
            })
            .unwrap_or(lead);
        let analyzer_count = self.vocal_setup_player_count();
        self.vocal_setup_duet_tracks =
            default_vocal_track_selections(analyzer_count, lead, harmony);
        self.vocal_setup_tracks
            .clone_from(&self.vocal_setup_duet_tracks);
    }

    pub fn all_scores(&self) -> Vec<PlayerScore> {
        let Some(game) = &self.performance else {
            return Vec::new();
        };
        let mut scores: Vec<_> = std::iter::once(game)
            .chain(self.ensemble.iter().map(|(_, player)| player))
            .map(|player| PlayerScore {
                mode: player.mode,
                track: player.track_name.clone(),
                score: player.score(),
            })
            .chain(game.other_singers.iter().map(|singer| PlayerScore {
                mode: Mode::Vocals,
                track: "Vocals".into(),
                score: (singer.score * 10_000.0) as u32,
            }))
            .collect();
        scores.sort_by_key(|player| std::cmp::Reverse(player.score));
        scores
    }

    fn after_score(&mut self, theme: &Theme) {
        let scores = self.all_scores();
        let minimum_score = highscore_minimum(self.settings.number("game/highscore_minimum"));
        if let Some(game) = &self.performance
            && let Some(database) = &mut self.database
        {
            let id = database.add_song(&game.song.artist, &game.song.title, false);
            self.pending_scores = scores
                .into_iter()
                .filter(|score| {
                    database
                        .reached_highscore(score.score, id, 0, &score.track, minimum_score)
                        .unwrap_or(false)
                })
                .collect();
            if !self.pending_scores.is_empty() {
                self.open(Screen::Players, theme);
                return;
            }
        }
        self.after_song(theme);
    }

    fn save_score(&mut self, theme: &Theme) {
        let Some(game) = &self.performance else {
            return;
        };
        let Some(database) = &mut self.database else {
            return;
        };
        let Some(score) = self.pending_scores.front() else {
            return;
        };
        let player = selected_or_new_player(database, self.player_name.clone());
        let song = database.add_song(&game.song.artist, &game.song.title, false);
        let minimum_score = highscore_minimum(self.settings.number("game/highscore_minimum"));
        match database
            .record_score(score.score, player, song, 0, &score.track, minimum_score)
            .and_then(|_| database.save())
        {
            Ok(()) => self.next_score(theme),
            Err(error) => self.flash(error.to_string()),
        }
    }

    fn next_score(&mut self, theme: &Theme) {
        self.pending_scores.pop_front();
        if self.pending_scores.is_empty() {
            self.after_song(theme);
        } else {
            self.open(Screen::Players, theme);
        }
    }

    fn after_song(&mut self, theme: &Theme) {
        self.transport.stop();
        self.performance = None;
        self.ensemble.clear();
        self.pending_scores.clear();
        self.joining = None;
        self.join_device = None;
        if self.playlist.is_empty()
            && self.settings.enabled("game/autoplay")
            && !self.filtered.is_empty()
        {
            self.advance_song(1);
            if let Some(index) = self.filtered.get(self.selected_song) {
                self.playlist.push_back(*index);
            }
        }
        self.open(
            if self.playlist.is_empty() {
                Screen::Songs
            } else {
                Screen::Playlist
            },
            theme,
        );
    }

    fn leave_performance_for_songs(&mut self, theme: &Theme) {
        self.transport.stop();
        self.performance = None;
        self.ensemble.clear();
        self.pending_scores.clear();
        self.joining = None;
        self.join_device = None;
        self.open(Screen::Songs, theme);
    }

    fn resume_playlist(&mut self, theme: &Theme) {
        if let Some(index) = self.playlist.pop_front()
            && let Some(song) = self.library.songs.get(index)
        {
            self.choose_song(song.clone(), theme);
        } else {
            self.open(Screen::Songs, theme);
        }
    }

    fn flash(&mut self, text: String) {
        self.message = Some((text, Instant::now()));
    }

    fn advance_song(&mut self, direction: isize) {
        let size = self.filtered.len();
        if size == 0 {
            return;
        }

        // Songs::advance wraps its filtered-list target in both directions.
        self.selected_song =
            ((self.selected_song as i128 + direction as i128).rem_euclid(size as i128)) as usize;
        self.song_position = self.selected_song as f32;
        self.last_navigation = Instant::now();
    }

    fn change_value(&mut self, direction: i32) {
        if let Some(item) = self.menu.get(self.selection) {
            let name = &item.name;
            self.settings.change(name, direction);
            if name == "graphic/fullscreen" {
                set_fullscreen(self.settings.enabled(name));
            }
        }
    }

    fn events(
        &mut self,
        theme: &Theme,
        controller: Option<&mut Gilrs>,
        mut raw: Option<&mut gilrs_core::Gilrs>,
    ) {
        let primary_modifiers = if cfg!(target_os = "macos") {
            [KeyCode::LeftSuper, KeyCode::RightSuper]
        } else {
            [KeyCode::LeftControl, KeyCode::RightControl]
        };
        let modifier = primary_modifiers.iter().any(|key| is_key_down(*key))
            || primary_modifiers
                .iter()
                .any(|key| is_key_pressed_with_any_modifier(*key));
        let alt_modifiers = [KeyCode::LeftAlt, KeyCode::RightAlt];
        let alt = alt_modifiers.iter().any(|key| is_key_down(*key))
            || alt_modifiers
                .iter()
                .any(|key| is_key_pressed_with_any_modifier(*key));
        if self.screen == Screen::Players
            && (modifier
                || alt
                || [
                    KeyCode::F1,
                    KeyCode::F2,
                    KeyCode::F3,
                    KeyCode::F4,
                    KeyCode::F5,
                    KeyCode::F6,
                    KeyCode::F7,
                    KeyCode::F8,
                    KeyCode::F9,
                    KeyCode::F10,
                    KeyCode::F11,
                    KeyCode::F12,
                    KeyCode::PrintScreen,
                    KeyCode::Tab,
                    KeyCode::Pause,
                ]
                .iter()
                .any(|key| is_key_pressed(*key)))
        {
            self.players_interacted = true;
        }
        if alt_modifiers
            .iter()
            .any(|key| is_key_pressed_with_modifier(KeyCode::F4, *key))
        {
            self.quit = true;
            return;
        }
        if is_key_pressed(KeyCode::PrintScreen)
            || primary_modifiers
                .iter()
                .any(|key| is_key_pressed_with_modifier(KeyCode::F12, *key))
        {
            self.take_screenshot = true;
            return;
        }
        let mac_fullscreen = cfg!(target_os = "macos")
            && primary_modifiers
                .iter()
                .any(|key| is_key_pressed_with_modifier(KeyCode::F, *key))
            && [KeyCode::LeftControl, KeyCode::RightControl]
                .iter()
                .any(|key| is_key_pressed_with_modifier(KeyCode::F, *key));
        if is_key_pressed(KeyCode::F11)
            || [KeyCode::Enter, KeyCode::KpEnter].iter().any(|key| {
                alt_modifiers
                    .iter()
                    .any(|modifier| is_key_pressed_with_modifier(*key, *modifier))
            })
            || mac_fullscreen
        {
            self.settings.change("graphic/fullscreen", 1);
            set_fullscreen(self.settings.enabled("graphic/fullscreen"));
            return;
        }
        if self.pending_song_load.is_some() {
            return;
        }
        if modifier {
            self.shortcuts(theme, alt);
        } else {
            self.keyboard_instruments();
            self.keyboard_navigation(theme);
            self.text_input();
        }
        let now = get_time();
        let midi_filter = &self.midi_filter;
        let inputs = self.midi.as_ref().map_or_else(Vec::new, |midi| {
            midi.poll(now)
                .into_iter()
                .filter(|event| {
                    let name = format!("{}: {}", event.source.device, event.device_name);
                    midi_device_matches(midi_filter.as_ref(), &name)
                })
                .collect()
        });
        let actions = if let Some(profiles) = &mut self.profiles {
            let mut actions = inputs
                .into_iter()
                .flat_map(|event| profiles.mapper_mut().process(event))
                .collect::<Vec<_>>();
            if let Some(raw) = raw.as_deref_mut() {
                while let Some(event) = raw.next_event() {
                    actions.extend(profiles.process(raw, event, now));
                }
            }
            actions
        } else {
            Vec::new()
        };
        self.mapped_events(actions, theme);
        if let Some(controller) = controller {
            while let Some(event) = controller.next_event() {
                if raw.is_some()
                    && self.profiles.as_ref().is_some_and(|profiles| {
                        profiles
                            .mapper()
                            .has_joystick_profile(controller.gamepad(event.id).os_name())
                    })
                {
                    continue;
                }
                match event.event {
                    EventType::ButtonPressed(button, _) => {
                        self.controller_button(event.id, button, true, theme)
                    }
                    EventType::ButtonReleased(button, _) => {
                        self.controller_button(event.id, button, false, theme)
                    }
                    _ => {}
                }
            }
        }
    }

    fn shortcuts(&mut self, theme: &Theme, alt: bool) {
        if is_key_pressed(KeyCode::P) {
            self.navigate(Nav::Pause, theme);
        }
        match self.screen {
            Screen::Configure | Screen::Group | Screen::Paths | Screen::AudioDevices => {
                if is_key_pressed(KeyCode::S) {
                    match self.settings.save(&self.directories, alt) {
                        Ok(()) => self.flash("Settings saved.".into()),
                        Err(error) => self.flash(error.to_string()),
                    }
                }
                if is_key_pressed(KeyCode::R) {
                    if self.screen == Screen::Paths {
                        let previous = self.directories.song_paths(&self.settings);
                        self.folders.retain(|folder| !previous.contains(folder));
                        self.settings.reset("paths/songs", alt);
                        self.settings.reset("paths/system", alt);
                        self.folders
                            .extend(self.directories.song_paths(&self.settings));
                        self.open_directory(self.current_directory.clone());
                    } else if let Some(item) = self.menu.get(self.selection) {
                        self.settings.reset(&item.name, alt);
                    }
                }
            }
            Screen::Songs if is_key_pressed(KeyCode::R) => self.refresh_library(),
            Screen::Perform => {
                if is_key_pressed(KeyCode::S)
                    && let (Some(game), Some(engine)) = (&self.performance, &self.transport.engine)
                {
                    if let crate::performance::Chart::Vocals(vocals) = &game.chart {
                        engine.toggle_guide_tone(&vocals.notes);
                    } else if let Some(vocals) = game.song.vocal_tracks.values().next() {
                        engine.toggle_guide_tone(&vocals.notes);
                    }
                }
                for (key, setting) in [
                    (KeyCode::C, "audio/suppress_center_channel"),
                    (KeyCode::V, "audio/mute_vocals_track"),
                    (KeyCode::K, "game/karaoke_mode"),
                    (KeyCode::H, "game/Textstyle"),
                    (KeyCode::W, "game/pitch"),
                    (KeyCode::A, "graphic/webcam"),
                ] {
                    if is_key_pressed(key) {
                        let amount = if setting == "game/karaoke_mode"
                            && self.settings.number(setting) >= 2.0
                        {
                            -2
                        } else if setting == "game/Textstyle" && self.settings.number(setting) > 0.0
                        {
                            -1
                        } else {
                            1
                        };
                        self.settings.change(setting, amount);
                        self.flash(self.settings.display(setting));
                    }
                }
                for (key, name, direction) in [
                    (KeyCode::LeftBracket, "audio/controller_delay", -1),
                    (KeyCode::RightBracket, "audio/controller_delay", 1),
                    (KeyCode::Comma, "audio/video_delay", -1),
                    (KeyCode::Period, "audio/video_delay", 1),
                    (KeyCode::Minus, "audio/round-trip", -1),
                    (KeyCode::Equal, "audio/round-trip", 1),
                ] {
                    if is_key_pressed(key) {
                        self.settings.change(name, direction);
                        self.flash(self.settings.display(name));
                    }
                }
            }
            _ => {}
        }
    }

    fn text_input(&mut self) {
        if self.screen == Screen::Songs && !self.jukebox {
            let mut changed = false;
            while let Some(character) = get_char_pressed() {
                if !character.is_control() && self.search.len() < 1024 {
                    self.search.push(character);
                    changed = true;
                }
            }
            changed |= is_key_pressed(KeyCode::Backspace) && self.search.pop().is_some();
            if changed {
                self.refresh_filter();
            }
        } else if self.screen == Screen::Players {
            let mut changed = false;
            while let Some(character) = get_char_pressed() {
                if !character.is_control() && self.player_name.len() < 512 {
                    self.player_name.push(character);
                    changed = true;
                }
            }
            if is_key_pressed(KeyCode::Backspace) {
                self.player_name.pop();
                changed = true;
            }
            if changed {
                self.players_interacted = true;
                if let Some(database) = &mut self.database {
                    database.set_player_filter(&self.player_name);
                }
            }
        }
    }

    fn keyboard_navigation(&mut self, theme: &Theme) {
        if self.screen == Screen::Songs {
            if is_key_pressed(KeyCode::F4) {
                self.jukebox = !self.jukebox && self.song().is_some();
            }
            if is_key_pressed(KeyCode::Tab) {
                self.change_sort(1);
            }
            for (key, filter) in [
                (KeyCode::F5, 2),
                (KeyCode::F6, 3),
                (KeyCode::F7, 4),
                (KeyCode::F8, 1),
            ] {
                if is_key_pressed(key) {
                    self.filter = if self.filter == filter { 0 } else { filter };
                    self.refresh_filter();
                }
            }
        }
        for (key, nav) in [
            (KeyCode::Up, Nav::Up),
            (KeyCode::Down, Nav::Down),
            (KeyCode::Left, Nav::Left),
            (KeyCode::Right, Nav::Right),
            (KeyCode::PageUp, Nav::PageUp),
            (KeyCode::PageDown, Nav::PageDown),
            (KeyCode::Home, Nav::First),
            (KeyCode::End, Nav::Last),
            (KeyCode::Enter, Nav::Start),
            (KeyCode::KpEnter, Nav::Start),
            (KeyCode::Escape, Nav::Back),
            (KeyCode::Pause, Nav::Pause),
        ] {
            if is_key_pressed(key) {
                self.navigate(nav, theme);
            }
        }
    }

    fn keyboard_instruments(&mut self) {
        let Some(game) = &mut self.performance else {
            return;
        };
        if self.screen != Screen::Perform || game.paused {
            return;
        }
        match game.mode {
            Mode::Dance if self.settings.enabled("game/keyboard_dancepad") => {
                let keys: &[&[KeyCode]] = &[
                    &[KeyCode::Left, KeyCode::Kp4],
                    &[KeyCode::Down, KeyCode::Kp2, KeyCode::Kp5],
                    &[KeyCode::Up, KeyCode::Kp8],
                    &[KeyCode::Right, KeyCode::Kp6],
                    &[KeyCode::Kp1],
                    &[KeyCode::Kp3],
                    &[KeyCode::Kp7],
                    &[KeyCode::Kp9],
                ];
                for (panel, keys) in keys.iter().enumerate() {
                    if keys.iter().any(|key| is_key_pressed(*key)) {
                        game.dance(panel, true);
                    }
                    if keys.iter().any(|key| is_key_released(*key))
                        && !keys.iter().any(|key| is_key_down(*key))
                    {
                        game.dance(panel, false);
                    }
                }
            }
            Mode::Guitar | Mode::Bass if self.settings.enabled("game/keyboard_guitar") => {
                let keys = [
                    [KeyCode::F1, KeyCode::Key1, KeyCode::Z],
                    [KeyCode::F2, KeyCode::Key2, KeyCode::X],
                    [KeyCode::F3, KeyCode::Key3, KeyCode::C],
                    [KeyCode::F4, KeyCode::Key4, KeyCode::V],
                    [KeyCode::F5, KeyCode::Key5, KeyCode::B],
                ];
                for (panel, keys) in keys.iter().enumerate() {
                    if keys.iter().any(|key| is_key_pressed(*key)) {
                        game.fret(panel, true);
                    }
                    if keys.iter().any(|key| is_key_released(*key))
                        && !keys.iter().any(|key| is_key_down(*key))
                    {
                        game.fret(panel, false);
                    }
                }
                if [KeyCode::Enter, KeyCode::KpEnter, KeyCode::RightShift]
                    .into_iter()
                    .any(is_key_pressed)
                {
                    game.strum();
                }
                if is_key_pressed(KeyCode::Slash) || is_key_pressed(KeyCode::Backslash) {
                    game.instrument_button(0x0f00, 1.0);
                }
                if is_key_down(KeyCode::Backspace) {
                    game.instrument_button(0x0f01, 1.0);
                }
            }
            Mode::Drums if self.settings.enabled("game/keyboard_drumkit") => {
                for (key, panel) in [
                    (KeyCode::Space, 0),
                    (KeyCode::U, 1),
                    (KeyCode::I, 0x102),
                    (KeyCode::O, 0x103),
                    (KeyCode::P, 0x104),
                    (KeyCode::Key8, 0x202),
                    (KeyCode::Key9, 0x203),
                    (KeyCode::Key0, 0x204),
                ] {
                    if is_key_pressed(key) {
                        game.drum(panel);
                    }
                }
            }
            _ => {}
        }
    }

    fn controller_button(&mut self, id: GamepadId, button: Button, pressed: bool, theme: &Theme) {
        let id = SourceId {
            kind: SourceType::Joystick,
            device: usize::from(id).try_into().unwrap_or(u32::MAX),
            channel: 0,
        };
        if self.screen == Screen::Perform
            && let Some(game) = &mut self.performance
            && !game.paused
        {
            if let Some((_, player)) = self
                .ensemble
                .iter_mut()
                .find(|(controller, _)| *controller == id)
            {
                if controller_input(player, button, pressed) {
                    return;
                }
            } else if game.mode != Mode::Vocals
                && self.primary_controller.is_none_or(|owner| owner == id)
                && controller_input(game, button, pressed)
            {
                self.primary_controller = Some(id);
                return;
            } else if button == Button::Start
                && pressed
                && self.primary_controller != Some(id)
                && self.ensemble.len() < 3
                && let Some(choice) = self
                    .track_choices
                    .iter()
                    .position(|choice| choice.mode != Mode::Vocals)
            {
                game.paused = true;
                self.transport.pause(true);
                self.joining = Some(id);
                self.join_device = None;
                self.selected_track = choice;
                self.open(Screen::Join, theme);
                return;
            }
        }
        if self.screen == Screen::Join && self.joining.is_some_and(|joining| joining != id) {
            return;
        }
        if !pressed {
            return;
        }
        if let Some(nav) = match button {
            Button::South | Button::Start => Some(Nav::Start),
            Button::East | Button::Select => Some(Nav::Back),
            Button::DPadLeft => Some(Nav::Left),
            Button::DPadRight => Some(Nav::Right),
            Button::DPadDown => Some(Nav::Down),
            Button::DPadUp => Some(Nav::Up),
            _ => None,
        } {
            self.navigate(nav, theme);
        }
    }

    fn mapped_events(&mut self, actions: Vec<MappedEvent>, theme: &Theme) {
        let navigation = self.profiles.as_mut().map_or_else(Vec::new, |profiles| {
            profiles.mapper_mut().drain_navigation(get_time())
        });
        let mut used = Vec::new();
        for action in actions {
            if self.screen == Screen::Practice
                && action.value > 0.0
                && let Some(engine) = &self.transport.engine
                && let Some(sample) = match action.action {
                    Control::DrumKick => Some("drum_bass"),
                    Control::DrumRed => Some("drum_snare"),
                    Control::DrumYellow | Control::DrumYellowTom | Control::DrumYellowCymbal => {
                        Some("drum_hi-hat")
                    }
                    Control::DrumBlue | Control::DrumBlueTom | Control::DrumBlueCymbal => {
                        Some("drum_tom1")
                    }
                    Control::DrumGreen | Control::DrumGreenTom | Control::DrumGreenCymbal => {
                        Some("drum_cymbal")
                    }
                    _ => None,
                }
            {
                engine.play_sample(sample);
            }
            if self.instrument_event(&action, theme) {
                used.push(action.source);
            }
        }
        for event in navigation {
            if self.joining.is_some_and(|source| source != event.source)
                || (self.screen == Screen::Perform && used.contains(&event.source))
                || (self.screen == Screen::Join && used.contains(&event.source))
            {
                continue;
            }
            if matches!(
                event.button,
                ControllerNav::VolumeUp | ControllerNav::VolumeDown
            ) {
                let key = if self.screen == Screen::Perform {
                    "audio/music_volume"
                } else {
                    "audio/preview_volume"
                };
                self.settings.change(
                    key,
                    if event.button == ControllerNav::VolumeUp {
                        1
                    } else {
                        -1
                    },
                );
                self.flash(self.settings.display(key));
                continue;
            }
            let nav = if self.screen == Screen::Songs
                && let Some(menu) = event.menu
            {
                Some(match menu {
                    MenuDirection::APrevious => Nav::Left,
                    MenuDirection::ANext => Nav::Right,
                    MenuDirection::BPrevious => Nav::Up,
                    MenuDirection::BNext => Nav::Down,
                })
            } else {
                match event.button {
                    ControllerNav::Start => Some(Nav::Start),
                    ControllerNav::Cancel => Some(Nav::Back),
                    ControllerNav::Pause => Some(Nav::Pause),
                    ControllerNav::Up => Some(Nav::Up),
                    ControllerNav::Down => Some(Nav::Down),
                    ControllerNav::Left => Some(Nav::Left),
                    ControllerNav::Right => Some(Nav::Right),
                    ControllerNav::MoreUp => Some(Nav::PageUp),
                    ControllerNav::MoreDown => Some(Nav::PageDown),
                    ControllerNav::Home => Some(Nav::First),
                    ControllerNav::End => Some(Nav::Last),
                    _ => None,
                }
            };
            if let Some(nav) = nav {
                self.navigate(nav, theme);
            }
        }
    }

    fn instrument_event(&mut self, event: &MappedEvent, theme: &Theme) -> bool {
        if self.screen != Screen::Perform {
            return false;
        }
        let Some(game) = &mut self.performance else {
            return false;
        };
        if game.paused {
            return false;
        }
        let MappedEvent {
            source,
            device_type,
            value,
            ..
        } = *event;
        if let Some((_, player)) = self.ensemble.iter_mut().find(|(owner, _)| *owner == source) {
            return apply_instrument_action(player, event);
        }
        if controller_matches(game.mode, device_type)
            && self.primary_controller.is_none_or(|owner| owner == source)
            && apply_instrument_action(game, event)
        {
            self.primary_controller = Some(source);
            return true;
        }
        if self.primary_controller == Some(source) || value == 0.0 || self.ensemble.len() >= 3 {
            return false;
        }
        let joinable = !matches!(device_type, DeviceType::Generic | DeviceType::Vocals)
            && event.action != Control::Cancel
            && event.action != Control::Pause;
        if joinable
            && let Some(choice) = self
                .track_choices
                .iter()
                .position(|choice| controller_matches(choice.mode, device_type))
        {
            game.paused = true;
            self.transport.pause(true);
            self.selected_track = choice;
            self.join_device = Some(device_type);
            self.joining = Some(source);
            self.open(Screen::Join, theme);
            return true;
        }
        false
    }

    pub fn join_choices(&self) -> impl Iterator<Item = (usize, &ModeChoice)> {
        self.track_choices.iter().enumerate().filter(|(_, track)| {
            self.joining.is_none()
                || (track.mode != Mode::Vocals
                    && self
                        .join_device
                        .is_none_or(|device_type| controller_matches(track.mode, device_type)))
        })
    }

    fn move_join_selection(&mut self, direction: isize) {
        let options: Vec<_> = self.join_choices().map(|(index, _)| index).collect();
        if let Some(mut index) = options
            .iter()
            .position(|index| *index == self.selected_track)
        {
            cycle(&mut index, options.len(), direction);
            self.selected_track = options[index];
        }
    }

    fn close_join_menu(&mut self, confirm: bool, theme: &Theme) {
        if let Some(id) = self.joining.take() {
            if let Some(game) = &mut self.performance {
                if confirm
                    && let Some(choice) = self.track_choices.get(self.selected_track)
                    && let Some(mut player) =
                        Performance::new(game.song.clone(), choice, &self.settings, 0, &[])
                {
                    player.report_device(if id.kind == SourceType::Midi {
                        "midi"
                    } else {
                        "joystick"
                    });
                    player.begin_frame(self.transport.position(), &self.settings);
                    self.ensemble.push((id, player));
                }
                game.paused = false;
            }
            self.join_device = None;
            self.selected_track = self.primary_track;
            self.transport.pause(false);
            self.open(Screen::Perform, theme);
        } else if confirm {
            let vocal_setup = self.vocal_setup_active();
            if vocal_setup {
                self.selected_track = self.vocal_setup_tracks[0];
            }
            if let Some(song) = self.song_to_start.take() {
                self.perform(song, theme, vocal_setup);
            }
        } else {
            self.song_to_start = None;
            self.open(Screen::Songs, theme);
        }
    }

    pub fn vocal_setup_active(&self) -> bool {
        self.song_to_start.is_some()
            && self
                .track_choices
                .iter()
                .all(|choice| choice.mode == Mode::Vocals)
    }

    pub fn vocal_setup_rows(&self) -> Vec<(String, String)> {
        let mut rows = vec![("Start".into(), "Start performing".into())];
        let has_duet_toggle = self.vocal_setup_has_duet_toggle();
        if has_duet_toggle {
            rows.push((
                if self.vocal_setup_duet {
                    "Duet mode".into()
                } else {
                    "Normal mode".into()
                },
                "Switch between duet and regular singing mode".into(),
            ));
        }
        let player_count = if self.vocal_setup_duet {
            self.vocal_setup_player_count()
        } else {
            1
        };
        for player in 0..player_count {
            let name = self
                .track_choices
                .get(self.vocal_setup_tracks[player])
                .map_or("", |choice| choice.name.as_str());
            rows.push((name.into(), "Change vocal track".into()));
        }
        rows.push(("Quit".into(), "Exit to song browser".into()));
        rows
    }

    /// Count the player slots represented by the currently opened analyzers,
    /// with the single logical singer used by C++ when no microphone is open.
    pub fn vocal_setup_player_count(&self) -> usize {
        self.analyzer_ids.len().clamp(1, MAX_VOCAL_ANALYZERS)
    }

    pub fn vocal_setup_has_duet_toggle(&self) -> bool {
        self.vocal_setup_player_count() > 1
    }

    /// Return the exact analyzer IDs at the chooser's visible player selector rows.
    pub fn vocal_setup_marker_colors(&self) -> Vec<Option<&str>> {
        let rows = self.vocal_setup_rows();
        let selector_start = if self.vocal_setup_has_duet_toggle() {
            2
        } else {
            1
        };
        let selector_count = if self.vocal_setup_duet {
            self.vocal_setup_player_count()
        } else {
            1
        };
        (0..rows.len())
            .map(|row| {
                let player = row.checked_sub(selector_start)?;
                (player < selector_count)
                    .then(|| self.analyzer_ids.get(player).map(String::as_str))
                    .flatten()
            })
            .collect()
    }

    fn move_vocal_setup(&mut self, direction: isize) {
        let len = self.vocal_setup_rows().len();
        self.vocal_setup_focus =
            (self.vocal_setup_focus as isize + direction).rem_euclid(len as isize) as usize;
    }

    fn change_vocal_setup(&mut self, direction: isize) {
        let has_duet_toggle = self.vocal_setup_has_duet_toggle();
        if has_duet_toggle && self.vocal_setup_focus == 1 {
            self.vocal_setup_duet = !self.vocal_setup_duet;
            if self.vocal_setup_duet {
                self.vocal_setup_tracks
                    .clone_from(&self.vocal_setup_duet_tracks);
            } else if let Some(index) = self
                .track_choices
                .iter()
                .position(|choice| choice.mode == Mode::Vocals && choice.name == "Together")
            {
                self.vocal_setup_tracks.fill(index);
            }
        } else {
            let selector_start = if has_duet_toggle { 2 } else { 1 };
            let player = self.vocal_setup_focus.checked_sub(selector_start);
            let Some(player) = player.filter(|player| {
                *player
                    < if self.vocal_setup_duet {
                        self.vocal_setup_player_count()
                    } else {
                        1
                    }
            }) else {
                return;
            };
            let tracks: Vec<_> = self
                .track_choices
                .iter()
                .enumerate()
                .filter(|(_, choice)| choice.mode == Mode::Vocals)
                .map(|(index, _)| index)
                .collect();
            if let Some(position) = tracks
                .iter()
                .position(|index| *index == self.vocal_setup_tracks[player])
            {
                let next =
                    (position as isize + direction).rem_euclid(tracks.len() as isize) as usize;
                self.vocal_setup_tracks[player] = tracks[next];
            }
        }
    }

    fn navigate_vocal_setup(&mut self, nav: Nav, theme: &Theme) {
        match nav {
            Nav::Back => self.close_join_menu(false, theme),
            Nav::Up => self.move_vocal_setup(-1),
            Nav::Down => self.move_vocal_setup(1),
            Nav::Left => self.change_vocal_setup(-1),
            Nav::Right => self.change_vocal_setup(1),
            Nav::Start if self.vocal_setup_focus == 0 => self.close_join_menu(true, theme),
            Nav::Start if self.vocal_setup_focus + 1 == self.vocal_setup_rows().len() => {
                self.close_join_menu(false, theme)
            }
            _ => {}
        }
    }

    fn navigate(&mut self, nav: Nav, theme: &Theme) {
        self.done_loading_dialog = None;
        if self.screen == Screen::Players {
            self.players_interacted = true;
        }
        if nav == Nav::Pause {
            let paused = !self.transport.paused();
            self.transport.pause(paused);
            if let Some(game) = &mut self.performance {
                game.paused = paused;
            }
            return;
        }
        match self.screen {
            Screen::Intro => match nav {
                Nav::Up | Nav::Left | Nav::PageUp => {
                    cycle(&mut self.selection, MAIN_MENU.len(), -1)
                }
                Nav::Down | Nav::Right | Nav::PageDown => {
                    cycle(&mut self.selection, MAIN_MENU.len(), 1)
                }
                Nav::Back => self.selection = MAIN_MENU.len() - 1,
                Nav::Start => match self.selection {
                    0 => self.open(Screen::Songs, theme),
                    1 => self.open(Screen::Practice, theme),
                    2 => self.open(Screen::Configure, theme),
                    _ => self.quit = true,
                },
                _ => {}
            },
            Screen::Configure => match nav {
                Nav::Up | Nav::Left => cycle(&mut self.selection, self.settings.menu.len(), -1),
                Nav::Down | Nav::Right => cycle(&mut self.selection, self.settings.menu.len(), 1),
                Nav::Back => self.open(Screen::Intro, theme),
                Nav::Start => {
                    if let Some(item) = self.settings.menu.get(self.selection) {
                        match item.name.as_str() {
                            "Paths" => self.open(Screen::Paths, theme),
                            "AudioDevices" => self.open(Screen::AudioDevices, theme),
                            group => {
                                self.menu = self.settings.group(group);
                                self.open(Screen::Group, theme);
                            }
                        }
                    }
                }
                _ => {}
            },
            Screen::Group => match nav {
                Nav::Up => cycle(&mut self.selection, self.menu.len(), -1),
                Nav::Down => cycle(&mut self.selection, self.menu.len(), 1),
                Nav::Left => self.change_value(-1),
                Nav::Right | Nav::Start => self.change_value(1),
                Nav::Back => self.open(Screen::Configure, theme),
                _ => {}
            },
            Screen::AudioDevices => match nav {
                Nav::Left => {
                    if let Some(model) = &mut self.audio_devices {
                        model.move_column(-1);
                    }
                }
                Nav::Right => {
                    if let Some(model) = &mut self.audio_devices {
                        model.move_column(1);
                    }
                }
                Nav::Up => {
                    if let Some(model) = &mut self.audio_devices {
                        model.move_route(-1);
                    }
                }
                Nav::Down => {
                    if let Some(model) = &mut self.audio_devices {
                        model.move_route(1);
                    }
                }
                Nav::Start => self.save_audio_devices(theme),
                Nav::Back => self.open(Screen::Configure, theme),
                _ => {}
            },
            Screen::Paths => match nav {
                Nav::Start => match self.path_actions.get(self.selection).cloned() {
                    Some(PathAction::ShowHidden) => {
                        self.settings.change("paths/showhiddenfolders", 1);
                        self.open_directory(self.current_directory.clone());
                    }
                    Some(PathAction::ToggleFolder) => self.set_song_folder(),
                    Some(PathAction::Open(path)) => self.open_directory(path),
                    None => {}
                },
                Nav::Up | Nav::Left => cycle(&mut self.selection, self.menu.len(), -1),
                Nav::Down | Nav::Right => cycle(&mut self.selection, self.menu.len(), 1),
                Nav::PageUp => cycle(&mut self.selection, self.menu.len(), -5),
                Nav::PageDown => cycle(&mut self.selection, self.menu.len(), 5),
                Nav::Back => {
                    self.refresh_library();
                    self.open(Screen::Intro, theme);
                }
                _ => {}
            },
            Screen::Practice => {
                if matches!(nav, Nav::Back | Nav::Start) {
                    self.open(Screen::Intro, theme);
                } else if nav == Nav::Pause {
                    self.transport.pause(!self.transport.paused());
                }
            }
            Screen::Songs => self.songs_navigation(nav, theme),
            Screen::Join if self.vocal_setup_active() => self.navigate_vocal_setup(nav, theme),
            Screen::Join => match nav {
                Nav::Back => self.close_join_menu(false, theme),
                Nav::Up | Nav::Left => self.move_join_selection(-1),
                Nav::Down | Nav::Right => self.move_join_selection(1),
                Nav::Start => self.close_join_menu(true, theme),
                _ => {}
            },
            Screen::Perform => self.perform_navigation(nav, theme),
            Screen::Results => {
                if matches!(nav, Nav::Back | Nav::Start) {
                    self.after_score(theme);
                }
            }
            Screen::Players => match nav {
                Nav::Up | Nav::Left => {
                    if let Some(database) = &mut self.database {
                        database.advance_player(-1);
                    }
                }
                Nav::Down | Nav::Right => {
                    if let Some(database) = &mut self.database {
                        database.advance_player(1);
                    }
                }
                Nav::Start => self.save_score(theme),
                Nav::Back => self.next_score(theme),
                _ => {}
            },
            Screen::Playlist => match nav {
                Nav::Up | Nav::Left => cycle(&mut self.selection, self.playlist.len(), -1),
                Nav::Down | Nav::Right => cycle(&mut self.selection, self.playlist.len(), 1),
                Nav::Start => {
                    self.playlist
                        .rotate_left(self.selection.min(self.playlist.len().saturating_sub(1)));
                    self.resume_playlist(theme);
                }
                Nav::Back => self.open(Screen::Songs, theme),
                _ => {}
            },
        }
    }

    fn songs_navigation(&mut self, nav: Nav, theme: &Theme) {
        self.last_navigation = Instant::now();
        match nav {
            Nav::Left | Nav::Right => {
                let direction = if nav == Nav::Left { -1 } else { 1 };
                match self.song_menu {
                    1 => self.advance_song(direction),
                    2 => self.change_sort(direction),
                    3 => {
                        cycle(&mut self.filter, TYPES.len(), direction);
                        self.refresh_filter();
                    }
                    _ => {}
                }
            }
            Nav::Up | Nav::Down if self.jukebox => {
                self.transport
                    .seek(self.transport.position() + if nav == Nav::Up { 5.0 } else { -5.0 });
            }
            Nav::Up => self.song_menu = (self.song_menu + 1).min(4),
            Nav::Down => self.song_menu = self.song_menu.saturating_sub(1),
            Nav::PageUp => self.advance_song(-10),
            Nav::PageDown => self.advance_song(10),
            Nav::First => {
                self.selected_song = 0;
                self.song_position = self.selected_song as f32;
            }
            Nav::Last => {
                self.selected_song = self.filtered.len().saturating_sub(1);
                self.song_position = self.selected_song as f32;
            }
            Nav::Start if self.song_menu == 4 => {
                self.jukebox = self.song().is_some();
                self.song_menu = 1;
            }
            Nav::Start => {
                if self.song_menu == 0 && !self.playlist.is_empty() {
                    self.open(Screen::Playlist, theme);
                } else if matches!(self.song_menu, 0 | 1)
                    && let Some(index) = self.filtered.get(self.selected_song).copied()
                {
                    if self.song_menu == 0 || !self.playlist.is_empty() {
                        self.playlist.push_back(index);
                        self.song_menu = 1;
                    } else if let Some(song) = self.library.songs.get(index).cloned() {
                        self.choose_song(song, theme);
                    }
                }
            }
            Nav::Back if self.jukebox => {
                self.jukebox = false;
            }
            Nav::Back if self.song_menu != 1 => self.song_menu = 1,
            Nav::Back if !self.search.is_empty() => {
                self.search.clear();
                self.refresh_filter();
            }
            Nav::Back if self.filter != 0 => {
                self.filter = 0;
                self.refresh_filter();
            }
            Nav::Back => self.open(Screen::Intro, theme),
            Nav::Pause => {}
        }
    }

    fn perform_navigation(&mut self, nav: Nav, theme: &Theme) {
        let include_skip = !self.playlist.is_empty() || self.settings.enabled("game/autoplay");
        let Some(game) = &mut self.performance else {
            return;
        };
        if nav == Nav::Back {
            game.paused = !game.paused;
            self.transport.pause(game.paused);
            self.pause_selection = 0;
        } else if game.paused {
            match nav {
                Nav::Up | Nav::Left => cycle(
                    &mut self.pause_selection,
                    pause_items(game.mode, include_skip).len(),
                    -1,
                ),
                Nav::Down | Nav::Right => cycle(
                    &mut self.pause_selection,
                    pause_items(game.mode, include_skip).len(),
                    1,
                ),
                Nav::Start => match (game.mode, self.pause_selection, include_skip) {
                    (Mode::Vocals, 0, _) => {
                        game.paused = false;
                        self.transport.pause(false);
                    }
                    (Mode::Vocals, 1, _) => {
                        let song = game.song.clone();
                        self.restart_vocal(song, theme);
                    }
                    (Mode::Vocals, 2, true) => self.after_song(theme),
                    (Mode::Vocals, 2, false) | (Mode::Vocals, 3, true) => {
                        let filename = game.song.filename.clone();
                        if let Some(song) = self
                            .library
                            .songs
                            .iter_mut()
                            .find(|song| song.filename == filename)
                        {
                            song.broken = Some("Marked broken from the pause menu".into());
                        }
                        self.leave_performance_for_songs(theme);
                    }
                    (Mode::Vocals, 3, false) | (Mode::Vocals, 4, true) => {
                        self.leave_performance_for_songs(theme);
                    }
                    (_, 0, _) => {
                        game.paused = false;
                        self.transport.pause(false);
                    }
                    (_, 1, _) => {
                        let song = game.song.clone();
                        self.perform(song, theme, false);
                    }
                    (_, 3, _) => {
                        let message = match game.save_report(&self.directories.user, &self.settings)
                        {
                            Ok(path) => format!(
                                "Saved for a bug report:\n{}",
                                path.file_name().unwrap_or_default().to_string_lossy()
                            ),
                            Err(error) => format!("Cannot save the game report: {error}"),
                        };
                        self.flash(message);
                    }
                    (_, 2, _) => self.after_song(theme),
                    _ => self.after_song(theme),
                },
                _ => {}
            }
        } else if nav == Nav::Start && game.mode == Mode::Vocals {
            let time = self.transport.position();
            if game.vocal_status_at(time, game.paused)
                == crate::performance::VocalStatus::InstrumentalBreak
            {
                if time < 0.0 {
                    self.transport.seek(0.0);
                } else if let Some(diff) = game.instrumental_skip_at(time) {
                    self.transport.seek(time + diff);
                }
            }
        }
    }

    fn restart_vocal(&mut self, song: Song, theme: &Theme) {
        self.initialize_song_entry(&song);
        self.song_to_start = None;
        let vocal_count = self
            .track_choices
            .iter()
            .filter(|choice| choice.mode == Mode::Vocals)
            .count();
        if vocal_count > 1 {
            self.song_to_start = Some(song);
            if self.vocal_setup_active() {
                let song = self.song_to_start.as_ref().expect("song was just stored");
                if !self
                    .transport
                    .prepare_song_entry(stems(song), gameplay_lead_in(song))
                {
                    self.transport.stop();
                }
            } else {
                self.transport.stop();
            }
            self.open(Screen::Join, theme);
        } else {
            self.perform(song, theme, false);
        }
    }
}

fn select_device<'a>(devices: &'a [String], requested: &str) -> Option<&'a str> {
    if let Ok(index) = requested.parse::<usize>() {
        return devices.get(index).map(String::as_str);
    }
    let requested = requested.to_lowercase();
    devices
        .iter()
        .find(|device| device.to_lowercase() == requested)
        .or_else(|| {
            devices
                .iter()
                .find(|device| device.to_lowercase().contains(&requested))
        })
        .map(String::as_str)
}

fn analyzer_ids_for_channels(channels: &str, count: usize) -> Vec<String> {
    if channels == "*" {
        return vec![channels.to_owned()];
    }
    channels
        .split(',')
        .take(count)
        .map(str::trim)
        .map(str::to_owned)
        .collect()
}

fn build_microphone_inputs(
    model: &AudioDeviceModel,
) -> Result<(Vec<PitchInput>, Vec<String>), String> {
    let channels_by_device = group_microphone_routes(
        model
            .microphone_assignments()
            .into_iter()
            .map(|assignment| (assignment.device, assignment.channel, assignment.color)),
    );

    let groups: Vec<_> = channels_by_device
        .into_iter()
        .map(|(device_row, routes)| {
            let name = &model
                .devices()
                .get(device_row)
                .ok_or_else(|| "Selected microphone device is no longer available.".to_owned())?
                .name;
            let span = routes
                .iter()
                .map(|(channel, _)| *channel)
                .max()
                .map(|channel| channel + 1)
                .ok_or_else(|| "Selected microphone route has no input channels.".to_owned())?;
            let first = routes.first().map(|(channel, _)| *channel).unwrap_or(0);
            let mut input = PitchInput::with_device_channel_span(name, span, first)
                .ok_or_else(|| format!("Unable to open microphone {name}."))?;
            for (channel, _) in routes.iter().skip(1) {
                if !input.toggle_channel(*channel) {
                    return Err(format!(
                        "Microphone {name} does not provide input channel {}.",
                        channel + 1
                    ));
                }
            }
            let colors: Vec<String> = routes
                .into_iter()
                .map(|(_, color)| color.to_owned())
                .collect();
            Ok((input, colors))
        })
        .collect::<Result<_, String>>()?;
    let (inputs, colors): (Vec<_>, Vec<_>) = groups.into_iter().unzip();
    Ok((inputs, colors.into_iter().flatten().collect()))
}

fn group_microphone_routes(
    assignments: impl IntoIterator<Item = (usize, usize, &'static str)>,
) -> BTreeMap<usize, Vec<(usize, &'static str)>> {
    let mut routes_by_device = BTreeMap::<usize, Vec<(usize, &'static str)>>::new();
    for (device, channel, color) in assignments {
        routes_by_device
            .entry(device)
            .or_default()
            .push((channel, color));
    }
    for routes in routes_by_device.values_mut() {
        routes.sort_unstable_by_key(|(channel, _)| *channel);
        routes.dedup_by_key(|(channel, _)| *channel);
    }
    routes_by_device
}

#[cfg(test)]
mod microphone_route_span_tests {
    use super::group_microphone_routes;

    #[test]
    fn grouped_routes_keep_order_and_open_sparse_highest_channel_span() {
        let grouped = group_microphone_routes([(0, 3, "blue"), (0, 0, "red"), (0, 2, "green")]);
        let routes = &grouped[&0];
        assert_eq!(
            routes
                .iter()
                .map(|(channel, _)| *channel)
                .collect::<Vec<_>>(),
            [0, 2, 3]
        );
        assert_eq!(
            routes.iter().map(|(channel, _)| *channel).max().unwrap() + 1,
            4
        );
    }
}

fn audio_value<'a>(options: &'a str, key: &str) -> Option<&'a str> {
    let mut tail = options.trim();
    while let Some((name, value)) = tail.split_once('=') {
        let (token, rest) = if let Some(value) = value.trim_start().strip_prefix('"') {
            value.split_once('"')?
        } else {
            let value = value.trim_start();
            value.split_at(value.find(char::is_whitespace).unwrap_or(value.len()))
        };
        if name.trim() == key {
            return Some(token);
        }
        tail = rest.trim_start();
    }
    None
}

fn has_microphone_routes(options: &[String]) -> bool {
    options
        .iter()
        .any(|option| audio_value(option, "mics").is_some())
}

fn controller_matches(mode: Mode, device: DeviceType) -> bool {
    match device {
        DeviceType::Dancepad => mode == Mode::Dance,
        DeviceType::Guitar | DeviceType::Keytar | DeviceType::Piano => {
            matches!(mode, Mode::Guitar | Mode::Bass)
        }
        DeviceType::Drums => mode == Mode::Drums,
        DeviceType::Vocals => mode == Mode::Vocals,
        DeviceType::Generic => false,
    }
}

fn highscore_minimum(setting: f64) -> u32 {
    setting.clamp(0.0, performous::database::MAX_SCORE as f64) as u32
}

fn selected_or_new_player(database: &mut Database, name: String) -> u32 {
    if let Some(id) = database.current_player().map(|player| player.id) {
        id
    } else {
        database.add_player(name, "", None)
    }
}

fn players_timeout_expired(timeout: f64, elapsed: f64, interacted: bool) -> bool {
    !interacted && elapsed >= timeout.max(0.0)
}

fn midi_device_matches(filter: Option<&Regex>, device_name: &str) -> bool {
    filter.is_some_and(|filter| filter.is_match(device_name))
}

fn apply_instrument_action(game: &mut Performance, event: &MappedEvent) -> bool {
    let pressed = event.value != 0.0;
    match event.action {
        Control::DanceLeft => game.dance(0, pressed),
        Control::DanceDown => game.dance(1, pressed),
        Control::DanceUp => game.dance(2, pressed),
        Control::DanceRight => game.dance(3, pressed),
        Control::DanceDownLeft => game.dance(4, pressed),
        Control::DanceDownRight => game.dance(5, pressed),
        Control::DanceUpLeft => game.dance(6, pressed),
        Control::DanceUpRight => game.dance(7, pressed),
        Control::GuitarGreen | Control::KeyC => game.fret(0, pressed),
        Control::GuitarRed | Control::KeyD => game.fret(1, pressed),
        Control::GuitarYellow | Control::KeyE => game.fret(2, pressed),
        Control::GuitarBlue | Control::KeyF => game.fret(3, pressed),
        Control::GuitarOrange | Control::KeyG => game.fret(4, pressed),
        Control::GuitarPickDown => game.instrument_button(10, event.value),
        Control::GuitarPickUp => game.instrument_button(11, event.value),
        Control::GuitarGodMode | Control::KeytarGodMode => {
            game.instrument_button(0x0f00, event.value)
        }
        Control::GuitarWhammy | Control::KeytarWhammy => {
            game.instrument_button(0x0f01, event.value)
        }
        Control::DrumKick => game.instrument_button(0, event.value),
        Control::DrumRed => game.instrument_button(1, event.value),
        Control::DrumYellow => game.instrument_button(2, event.value),
        Control::DrumBlue => game.instrument_button(3, event.value),
        Control::DrumGreen => game.instrument_button(4, event.value),
        Control::DrumYellowTom => game.instrument_button(0x102, event.value),
        Control::DrumBlueTom => game.instrument_button(0x103, event.value),
        Control::DrumGreenTom => game.instrument_button(0x104, event.value),
        Control::DrumYellowCymbal => game.instrument_button(0x202, event.value),
        Control::DrumBlueCymbal => game.instrument_button(0x203, event.value),
        Control::DrumGreenCymbal => game.instrument_button(0x204, event.value),
        _ => return false,
    }
    game.report_device(if event.source.kind == SourceType::Midi {
        "midi"
    } else {
        "joystick"
    });
    true
}

fn controller_input(game: &mut Performance, button: Button, pressed: bool) -> bool {
    match game.mode {
        Mode::Dance => {
            let panel = match button {
                Button::DPadLeft => 0,
                Button::DPadDown => 1,
                Button::DPadUp => 2,
                Button::DPadRight => 3,
                Button::South => 4,
                Button::East => 5,
                Button::West => 6,
                Button::North => 7,
                _ => return false,
            };
            game.dance(panel, pressed);
        }
        Mode::Drums | Mode::Guitar | Mode::Bass => {
            let fret = match button {
                Button::South => 0,
                Button::East => 1,
                Button::North => 2,
                Button::West => 3,
                Button::LeftTrigger => 4,
                Button::DPadUp | Button::DPadDown if game.mode != Mode::Drums => {
                    if pressed {
                        game.strum();
                    }
                    return true;
                }
                Button::Select if game.mode != Mode::Drums => {
                    if pressed {
                        game.instrument_button(0x0f00, 1.0);
                    }
                    return true;
                }
                _ => return false,
            };
            if game.mode == Mode::Drums {
                if pressed {
                    game.drum(fret);
                }
            } else {
                game.fret(usize::from(fret), pressed);
            }
        }
        Mode::Vocals => return false,
    }
    game.report_device("joystick");
    true
}

fn stems(song: &Song) -> Vec<(String, PathBuf)> {
    song.music
        .iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("preview"))
        .map(|(name, path)| (name.clone(), path.clone()))
        .collect()
}

fn gameplay_lead_in(song: &Song) -> f64 {
    if song.has_dance() || song.has_instruments() {
        -5.0
    } else {
        -1.0
    }
}

fn preview_stems(song: &Song, jukebox: bool) -> Vec<(String, PathBuf)> {
    if !jukebox && let Some(path) = song.music.get("Preview") {
        vec![("Preview".into(), path.clone())]
    } else {
        stems(song)
    }
}

fn scan_songs(folders: Vec<PathBuf>, cache: PathBuf) -> Receiver<SongLibrary> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(SongLibrary::discover_cached(folders, cache));
    });
    receiver
}

fn theme_name(settings: &Settings, names: &[String]) -> String {
    names
        .get(settings.number("game/theme") as usize)
        .cloned()
        .unwrap_or_else(|| "default".into())
}

fn cycle(selection: &mut usize, length: usize, delta: isize) {
    if length != 0 {
        *selection = (*selection as isize + delta).rem_euclid(length as isize) as usize;
    }
}

fn joystick(config: crate::desktop::window::Conf) -> Result<(), String> {
    let mut controller = gilrs_core::Gilrs::new().ok();
    crate::desktop::window::run(
        config,
        || {},
        move || {
            if is_key_pressed(KeyCode::Escape) || is_quit_requested() {
                return false;
            }
            clear_background(BLACK);
            draw_text(
                "Touch your joystick to see buttons here",
                20.0,
                35.0,
                26.0,
                WHITE,
            );
            if let Some(controller) = &mut controller {
                while let Some(event) = controller.next_event() {
                    println!("{event:?}");
                }
            }
            true
        },
    )
}

#[cfg(test)]
mod highscore_and_midi_setting_tests {
    use super::{
        has_microphone_routes, highscore_minimum, midi_device_matches, players_timeout_expired,
        selected_or_new_player,
    };
    use performous::database::Database;
    use regex::Regex;
    use std::{fs, time::SystemTime};

    #[test]
    fn empty_saved_microphone_routes_do_not_enable_default_input_fallback() {
        assert!(has_microphone_routes(&[
            "dev=\"USB Mic\" mics=blue".to_owned()
        ]));
        assert!(!has_microphone_routes(&[
            "dev=\"Speakers\" out=2".to_owned()
        ]));
        assert!(!has_microphone_routes(&[]));
    }

    #[test]
    fn highscore_minimum_uses_setting_value_with_database_score_bounds() {
        assert_eq!(highscore_minimum(2_000.0), 2_000);
        assert_eq!(highscore_minimum(-1.0), 0);
        assert_eq!(highscore_minimum(12_000.0), 10_000);
    }

    #[test]
    fn player_highscore_screen_times_out_only_without_input() {
        assert!(!players_timeout_expired(5.0, 4.99, false));
        assert!(players_timeout_expired(5.0, 5.0, false));
        assert!(players_timeout_expired(0.0, 0.0, false));
        assert!(!players_timeout_expired(5.0, 60.0, true));
    }

    #[test]
    fn midi_device_filter_uses_regex_search_and_invalid_filter_disables_events() {
        let filter = Regex::new("Launchkey|MPK").expect("valid MIDI regex");
        assert!(midi_device_matches(Some(&filter), "2: USB Launchkey Mini"));
        assert!(!midi_device_matches(Some(&filter), "1: USB Piano"));
        assert!(!midi_device_matches(None, "2: USB Launchkey Mini"));
    }

    #[test]
    fn player_picker_reuses_filtered_profiles_and_creates_only_when_no_match() {
        let id = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("performous-player-picker-{id}.xml"));
        let mut database = Database::load(&path).expect("load empty database");
        let existing = database.add_player("Ari", "", None);
        database.set_player_filter("ar");
        assert_eq!(selected_or_new_player(&mut database, "ar".into()), existing);

        database.set_player_filter("new");
        let created = selected_or_new_player(&mut database, "new player".into());
        assert_eq!(
            database
                .players()
                .iter()
                .find(|player| player.id == created)
                .map(|player| player.name.as_str()),
            Some("new player")
        );
        let _ = fs::remove_file(path);
    }
}

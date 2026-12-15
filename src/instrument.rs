//! Shared participation, countdown and menu presentation for dance and band players.
mod band;
pub use band::{BandSession, band_session};
mod controls;
mod overlay;
mod panel;
pub use overlay::{Overlay, overlay};
pub use panel::panel;
mod tracks;
pub use crate::game::miss_sample;
use crate::input::ffi::DevType;
use ffi::{Menu, Participation, Popup};
pub use tracks::{Tracks, level_name, tracks};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "instrument")]
pub mod ffi {
    extern "C++" {
        include!("performous-core/src/menu.rs.h");
        #[namespace = "menus"]
        type Caption = crate::menu::ffi::Caption;
        #[namespace = "menus"]
        type State = crate::menu::ffi::State;
        include!("performous-core/src/charts.rs.h");
        #[namespace = "charts"]
        type DanceTracks = crate::charts::ffi::DanceTracks;
        include!("performous-core/src/guitar.rs.h");
        type Band = crate::guitar::ffi::Band;
        type Part = crate::guitar::ffi::Part;
        type Guitar = crate::guitar::Guitar;
        type Effects = crate::guitar::Effects;
        type Settings = crate::guitar::ffi::Settings;
        type Tint = crate::guitar::ffi::Tint;
        type TailRow = crate::guitar::ffi::TailRow;
        include!("performous-core/src/recording.rs.h");
        #[namespace = "recording"]
        type Recorder = crate::recording::Recorder;
        include!("performous-core/src/input.rs.h");
        #[namespace = "input"]
        type DevType = crate::input::ffi::DevType;
        #[namespace = "input"]
        type NavButton = crate::input::ffi::NavButton;
        #[namespace = "input"]
        type SourceType = crate::input::ffi::SourceType;
        #[namespace = "input"]
        type Claim = crate::input::ffi::Claim;
    }
    #[derive(Debug)]
    struct Participation {
        join_time: f64,
        passed: u32,
        countdown: i32,
        ready: bool,
    }

    #[derive(Debug)]
    struct Popup {
        alpha: f32,
        depth: f32,
        y: f32,
        reverse: bool,
    }
    #[derive(Debug)]
    struct Menu {
        scale: f32,
        height: f32,
        step: f32,
        margin: f32,
        text: f32,
        left: f32,
        right: f32,
        vertical: f32,
        hint_left: f32,
        hint_right: f32,
        left_key: u8,
        right_key: u8,
        up_down: bool,
        drum_keys: bool,
        y: f32,
    }
    #[derive(Debug, Clone, Copy)]
    struct Control {
        device: DevType,
        keyboard: bool,
        lefty: bool,
        menu: bool,
        source: SourceType,
        nav: NavButton,
        button: u32,
        value: f64,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Action {
        Idle,
        Open,
        Close,
        Previous,
        Next,
        Decrease,
        Increase,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Dispatch {
        Play,
        Skip,
        Reopen,
        Adjust,
    }
    #[derive(Debug)]
    struct Route {
        button: u32,
        panel: u32,
        hold: bool,
        flash: bool,
        action: Action,
        fret_action: i32,
        dispatch: Dispatch,
    }
    #[derive(Debug)]
    struct Track {
        name: String,
        levels: Vec<i32>,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Search {
        Initial,
        Keep,
        Step,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Choice {
        Keep,
        Track,
        Level,
        Rejoin,
    }
    #[derive(Debug)]
    struct Change {
        choice: Choice,
        level: i32,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum Item {
        Close,
        Track,
        Difficulty,
        Lefty,
        Rejoin,
        Report,
        Restart,
        Quit,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum MarkKind {
        Up,
        Down,
        Left,
        Right,
        LeftKey,
        RightKey,
    }
    #[derive(Debug)]
    struct Mark {
        kind: MarkKind,
        x: f32,
        y: f32,
        key: u8,
    }
    #[derive(Debug)]
    struct PanelRow {
        selected: bool,
        alpha: f32,
        y: f32,
        caption: Caption,
        item: Item,
        enabled: bool,
    }
    #[derive(Debug, Default)]
    struct JoinLabels {
        ready: Caption,
        track: Caption,
        level: Caption,
        lefty: Caption,
        quit: Caption,
    }
    #[derive(Debug, Default)]
    struct PauseLabels {
        resume: Caption,
        report: Caption,
        rejoin: Caption,
        restart: Caption,
        quit: Caption,
    }
    #[derive(Debug)]
    struct Panel {
        nav: State,
        rows: Vec<PanelRow>,
        marks: Vec<Mark>,
        width: f32,
        track: u16,
        difficulty: u16,
        lefty: bool,
        rejoin: bool,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum PanelEffect {
        Idle,
        Changed,
        Report,
        Restart,
        Quit,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum BatchEnd {
        Drained,
        Adjust,
        Reopen,
    }
    #[derive(Debug, Default)]
    struct Response {
        effect: PanelEffect,
        name: String,
    }
    struct EventBatch {
        end: BatchEnd,
        responses: [Response; 2],
    }
    #[derive(Default)]
    struct Counter {
        text: Vec<u8>,
        x: f32,
        bottom: f32,
        height: f32,
        color: Tint,
    }
    struct Hint<'a> {
        label: &'a str,
        x: f32,
        alpha: f32,
    }

    struct NeckScene {
        time: f64,
        joining: bool,
        menu: bool,
        lefty: bool,
    }

    // SAFETY: the painter borrows window and theme resources on the
    // drawing thread. It never keeps a label or layout after the call.
    unsafe extern "C++" {
        include!("performous-core/src/textures.rs.h");
        #[namespace = "textures"]
        type Layout = crate::textures::ffi::Layout;
        #[namespace = "textures"]
        type Vertex = crate::textures::ffi::Vertex;
        include!("instruments.hh");
        // SAFETY: vertex and row slices live only for a single call.
        // The painter uses the window, audio clock and textures exclusively.
        type NeckPainter;
        fn board(self: Pin<&mut NeckPainter>, vertices: &[Vertex]) -> Result<()>;
        fn bar(self: Pin<&mut NeckPainter>, color: Tint, vertices: &[Vertex]) -> Result<()>;
        fn button(
            self: Pin<&mut NeckPainter>,
            x: f32,
            y: f32,
            color: Tint,
            brightness: f32,
        ) -> Result<()>;
        fn begin_notes(self: Pin<&mut NeckPainter>) -> Result<()>;
        fn fill(self: Pin<&mut NeckPainter>, vertices: &[Vertex]) -> Result<()>;
        fn begin_tail(self: Pin<&mut NeckPainter>, glow: bool) -> Result<f64>;
        fn shake(self: &NeckPainter, rows: &mut [TailRow]);
        fn tail(self: Pin<&mut NeckPainter>, vertices: &[Vertex]) -> Result<()>;
        fn head(self: Pin<&mut NeckPainter>, x: f32, y: f32, scale: f32, color: Tint)
        -> Result<()>;
        fn cap(
            self: Pin<&mut NeckPainter>,
            x: f32,
            y: f32,
            scale: f32,
            brightness: f32,
        ) -> Result<()>;
        fn end_notes(self: Pin<&mut NeckPainter>);
        fn flames(self: Pin<&mut NeckPainter>, powered: bool, vertices: &[Vertex]) -> Result<()>;
        fn begin_meter(self: Pin<&mut NeckPainter>) -> Result<()>;
        fn meter(self: Pin<&mut NeckPainter>, vertices: &[Vertex]) -> Result<()>;
        // SAFETY: the signal adapter only reads the audio pause flag,
        // samples the platform RNG, translates text, queues a sound,
        // or logs a drum hit. It never accesses the session or overlay.
        type BandSignals;
        fn paused(self: &BandSignals) -> bool;
        fn noise(self: &BandSignals) -> f64;
        fn random_index(self: &BandSignals) -> u32;
        fn sample(self: &BandSignals, name: &str) -> Result<()>;
        fn message(self: &BandSignals, key: &str) -> Result<String>;
        fn drum_hit(self: &BandSignals, time: f64, layer: u32, fret: u32) -> Result<()>;
        // SAFETY: a batch owns its responses. No session, menu, or queue
        // is borrowed when a callback replaces the track or rebuilds a menu.
        type MenuActions;
        #[cxx_name = "saveReport"]
        fn save_report(self: Pin<&mut MenuActions>) -> Result<()>;
        fn activate(self: Pin<&mut MenuActions>, screen: &str) -> Result<()>;
        fn adjustment(self: Pin<&mut MenuActions>) -> Result<Change>;
        #[cxx_name = "finalizeTrackChange"]
        fn finalize_track_change(self: Pin<&mut MenuActions>) -> Result<()>;
        #[cxx_name = "selectLevel"]
        fn select_level(self: Pin<&mut MenuActions>, level: i32) -> Result<bool>;
        fn rejoin(self: Pin<&mut MenuActions>) -> Result<()>;
        #[cxx_name = "updateJoinMenu"]
        fn update_join_menu(self: Pin<&mut MenuActions>) -> Result<()>;
        type PopupPainter;
        fn show_popup(
            self: Pin<&mut PopupPainter>,
            frame: &Popup,
            color: Tint,
            message: &[u8],
            info: &[u8],
        ) -> Result<()>;
        type MenuPainter;
        fn key_hint(self: Pin<&mut MenuPainter>, text: &[u8], area: &Layout) -> Result<()>;
        fn arrow(self: Pin<&mut MenuPainter>, index: usize, area: &Layout) -> Result<()>;
        fn label(
            self: Pin<&mut MenuPainter>,
            text: &[u8],
            area: &Layout,
            alpha: f32,
            selected: bool,
        ) -> Result<f32>;
        fn comment(self: Pin<&mut MenuPainter>, text: &[u8]) -> Result<()>;
    }

    extern "Rust" {
        fn deliver(self: &EventBatch, target: Pin<&mut MenuActions>) -> Result<()>;
        fn unjoin(self: &mut Participation, menu: &mut Panel);
        type BandSession;
        fn band_session(drums: bool, pro: bool, bre: bool) -> Box<BandSession>;
        fn select_part(self: &mut BandSession, part: &Part, level: u32) -> bool;
        fn game(self: &BandSession) -> &Guitar;
        fn effects(self: &mut BandSession) -> &mut Effects;
        fn report(self: &BandSession) -> &Recorder;
        fn start_frame(self: &mut BandSession, time: f64, settings: Settings) -> f64;
        fn events(
            self: &mut BandSession,
            device: &mut Claim,
            player: &mut Participation,
            menu: &mut Panel,
            tracks: &Tracks,
            overlay: &mut Overlay,
            signals: &BandSignals,
        ) -> Result<EventBatch>;
        fn finish(
            self: &mut BandSession,
            player: &mut Participation,
            overlay: &mut Overlay,
            signals: &BandSignals,
        ) -> Result<()>;
        fn rejoin(self: &mut BandSession);
        fn displayed_score(self: &BandSession) -> u32;
        fn draw_neck(
            self: &mut BandSession,
            scene: NeckScene,
            beats: &[f64],
            painter: Pin<&mut NeckPainter>,
        ) -> Result<()>;
        fn record_draw(self: &mut BandSession, time: f64);
        fn hint(self: &BandSession, time: f64) -> Hint<'static>;
        fn counters(self: &mut BandSession, width: f32) -> &[Counter];
        fn panel() -> Panel;
        fn join(self: &mut Panel, tracks: &Tracks, level: i32, labels: JoinLabels) -> bool;
        fn pause(self: &mut Panel, report: bool, labels: PauseLabels);
        fn refresh(self: &mut Panel, track: String, level: String, lefty: String);
        fn adjust(self: &mut Tracks, panel: &Panel, current: i32) -> Change;

        #[derive(ExternType)]
        type Tracks;
        fn tracks(device: DevType) -> Box<Tracks>;
        fn add_band(self: &mut Tracks, band: &Band);
        fn add_dance(self: &mut Tracks, charts: &DanceTracks);
        fn start(self: &mut Tracks, number: usize) -> bool;
        fn cycle(self: &mut Tracks, delta: i32);
        fn choose(self: &mut Tracks, name: &str) -> bool;
        fn index(self: &Tracks) -> usize;
        fn entries(self: &Tracks) -> &[Track];
        fn current(self: &Tracks) -> &str;
        fn levels(self: &Tracks) -> &[i32];
        fn neck(self: &Tracks) -> &'static str;
        fn alternate_neck(self: &Tracks) -> &'static str;
        fn candidates(self: &Tracks, search: Search, current: i32, delta: i32) -> Vec<i32>;
        fn mode_name(self: &Tracks, level: i32, keyboard: bool) -> String;
        fn level_name(device: DevType, level: i32) -> &'static str;
        fn participate(time: f64) -> Participation;
        fn dead(self: &Participation) -> bool;
        fn joining(self: &Participation, time: f64) -> bool;
        fn note_passed(self: &mut Participation, time: f64);
        fn active(self: &mut Participation);
        fn show_pause_menu(self: &mut Participation, open: bool) -> bool;
        fn displayed_score(raw: f64, factor: f64) -> u32;
        #[derive(ExternType)]
        type Overlay;
        fn overlay() -> Box<Overlay>;
        fn position(self: &mut Overlay, center: f32, width: f32);
        fn center(self: &Overlay) -> f32;
        fn width(self: &Overlay) -> f64;
        fn neck_width(self: &Overlay) -> f32;
        fn countdown(self: &mut Overlay, player: &mut Participation, time: f64, first_note: f64);
        fn stopped(self: &mut Overlay, message: String);
        fn streak(self: &mut Overlay, count: u32, label: &str);
        fn paint_popups(self: &mut Overlay, painter: Pin<&mut PopupPainter>) -> Result<()>;
        fn arrange(
            self: &mut Panel,
            device: DevType,
            keyboard: bool,
            available: f64,
            text_height: f32,
        ) -> Menu;
        fn paint(self: &mut Panel, menu: &Menu, painter: Pin<&mut MenuPainter>) -> Result<()>;
    }
}

pub fn participate(time: f64) -> Participation {
    Participation {
        join_time: if time < 0.0 { -1.0 } else { time + 3.0 },
        passed: 0,
        countdown: 3,
        ready: false,
    }
}

impl Participation {
    pub fn dead(&self) -> bool {
        self.join_time.is_nan() || self.passed >= 20
    }
    pub fn joining(&self, time: f64) -> bool {
        time < self.join_time
    }
    pub fn note_passed(&mut self, time: f64) {
        if !self.joining(time) {
            self.passed = self.passed.saturating_add(1);
        }
    }
    pub fn active(&mut self) {
        self.passed = 0;
    }
    pub fn show_pause_menu(&mut self, open: bool) -> bool {
        if self.ready || open {
            return false;
        }
        self.ready = true;
        true
    }
    pub fn count(&mut self, time: f64, first_note: f64) -> &'static str {
        let start = if time < first_note {
            first_note
        } else {
            self.join_time + 1.0
        };
        if !self.dead() && time < start && time >= start - f64::from(self.countdown) - 1.0 {
            let text = match self.countdown {
                3 => "- 3 -",
                2 => "- 2 -",
                1 => "- 1 -",
                _ => "Rock On!",
            };
            self.countdown -= 1;
            return text;
        }
        ""
    }
}

pub fn displayed_score(raw: f64, factor: f64) -> u32 {
    (raw * factor).clamp(0.0, 10000.0) as u32
}

pub fn popup(animation: f64) -> Popup {
    Popup {
        alpha: (1.0 - animation) as f32,
        depth: (0.5 * animation) as f32,
        y: (f64::from(0.1f32) - f64::from(0.03f32) * animation) as f32,
        reverse: animation > 0.999,
    }
}

pub fn menu(
    device: DevType,
    keyboard: bool,
    lefty: bool,
    width: f32,
    available: f64,
    text_height: f32,
    count: usize,
) -> Menu {
    let hints = keyboard && device != DevType::DANCEPAD;
    let drums = device == DevType::DRUMS;
    let guitar = device == DevType::GUITAR;
    let (left_key, right_key) = match (hints, guitar, lefty) {
        (false, _, _) => (0, 0),
        (true, true, true) => (b'Z', b'X'),
        (true, true, false) => (b'1', b'2'),
        _ => (b'U', b'P'),
    };
    let margin = if hints { 0.1 } else { 0.05 };
    let step = text_height * 0.7;
    let height = count as f32 * step + step;
    let x = -width * 0.5 + step + margin;
    let end = width * 0.5 - step - margin;
    let left = x - margin;
    let right = end + margin;
    Menu {
        // The first draw measures the text before we have a menu width.
        scale: if width > 0.0 {
            (available.min(0.5) / f64::from(width)) as f32
        } else {
            0.0
        },
        height,
        step,
        margin,
        text: x,
        left: if drums { right } else { left },
        right: if drums { left } else { right },
        vertical: left,
        hint_left: x - margin * 0.75,
        hint_right: end + margin * 0.25,
        left_key,
        right_key,
        up_down: !guitar,
        drum_keys: hints && drums,
        y: -height * 0.5 + step,
    }
}

impl Menu {
    fn measured_width(&self, text_width: f32) -> f32 {
        text_width + 2.0 * self.step + self.margin * 2.0
    }
}

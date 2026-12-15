//! Menu navigation and the scrolling lists in the intro, path picker and playlist.
//! A submenu is addressed by its path from the root, never by a pointer into
//! the host's resizable vector of translated options.
mod folders;
use folders::{FolderPicker, folder_picker};
mod intro;
mod paint;
pub(crate) use paint::paint_overlay;
use paint::{paint_captions, paint_titles};
mod preferences;
use preferences::paths_key;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "menus")]
pub mod ffi {
    extern "C++" {
        include!("performous-core/src/game.rs.h");
        #[namespace = "desktop"]
        type ScreenInput<'a> = crate::game::ffi::ScreenInput<'a>;
        include!("performous-core/src/input.rs.h");
        #[namespace = "input"]
        type NavButton = crate::input::ffi::NavButton;
        include!("performous-core/src/settings.rs.h");
        #[namespace = "settings"]
        type Menu = crate::settings::ffi::Menu;
        #[namespace = "settings"]
        type Control = crate::settings::ffi::Control;
        #[namespace = "settings"]
        type Item = crate::settings::ffi::Item;
        #[namespace = "settings"]
        type Registry = crate::settings::Registry;
        include!("performous-core/src/display.rs.h");
        #[namespace = "display"]
        type Matrix = crate::display::ffi::Matrix;
    }

    // SAFETY: The desktop owns the theme for the entire draw. Each call
    // consumes its borrowed text before returning and never re-enters the menu.
    unsafe extern "C++" {
        include!("introhost.hh");
        type OverlayPainter;
        fn line_height(self: &OverlayPainter) -> Result<f32>;
        fn backdrop(self: Pin<&mut OverlayPainter>, width: f32, height: f32) -> Result<()>;
        fn label(
            self: Pin<&mut OverlayPainter>,
            text: &[u8],
            selected: bool,
            x: f32,
            y: f32,
        ) -> Result<f32>;
        fn icon(
            self: Pin<&mut OverlayPainter>,
            color: [f32; 4],
            x: f32,
            y: f32,
            height: f32,
        ) -> Result<()>;
        fn hint(self: Pin<&mut OverlayPainter>, text: &[u8], bottom: f32) -> Result<()>;
    }

    // SAFETY: The intro and its bindings outlive the painter. The painter
    // neither calls back into Intro nor retains the rows it receives.
    unsafe extern "C++" {
        include!("introhost.hh");
        type IntroPainter;
        fn background(self: Pin<&mut IntroPainter>, matrix: &Matrix) -> Result<()>;
        fn artwork(self: Pin<&mut IntroPainter>, index: usize) -> Result<()>;
        fn comment(self: Pin<&mut IntroPainter>, text: &str) -> Result<()>;
        fn help(self: Pin<&mut IntroPainter>) -> Result<()>;
        fn size_highlight(self: Pin<&mut IntroPainter>, width: f32, height: f32) -> Result<()>;
        fn formatted(self: &IntroPainter, item: &Item) -> Result<Vec<u8>>;
        fn begin_row(self: Pin<&mut IntroPainter>, alpha: f32) -> Result<()>;
        fn highlight(self: Pin<&mut IntroPainter>, x: f32, y: f32) -> Result<()>;
        fn option(
            self: Pin<&mut IntroPainter>,
            title: &[u8],
            row: &Row,
            x: f32,
            opacity: f32,
        ) -> Result<f32>;
        fn value(self: Pin<&mut IntroPainter>, item: &Item, x: f32, y: f32) -> Result<()>;
        fn end_row(self: Pin<&mut IntroPainter>);
    }

    // SAFETY: A binding addresses one live configuration item. Its
    // mutable borrow ends before any operation that can reload settings.
    unsafe extern "C++" {
        type Preferences;
        fn item(self: Pin<&mut Preferences>, binding: &str) -> Result<&mut Item>;
        fn display(self: &Preferences, binding: &str) -> Result<String>;
        fn language(self: Pin<&mut Preferences>, binding: &str) -> Result<()>;
        fn reset_shaders(self: Pin<&mut Preferences>) -> Result<()>;
        fn save(self: Pin<&mut Preferences>, system: bool) -> Result<()>;
        fn reset_paths(self: Pin<&mut Preferences>, system: bool) -> Result<()>;
        fn pause(self: Pin<&mut Preferences>) -> Result<()>;
        fn activate(self: Pin<&mut Preferences>, name: &str) -> Result<()>;
        fn finish(self: Pin<&mut Preferences>) -> Result<()>;
    }

    struct Location {
        root: Vec<u8>,
        parent: Vec<u8>,
        native: Vec<u8>,
    }
    #[derive(Default)]
    struct FolderLabels {
        hide: Caption,
        show: Caption,
        add: Caption,
        remove: Caption,
        parent: Caption,
        child: String,
    }

    // SAFETY: FolderHost borrows the active screen for one call. The
    // configuration list is never held across a label or rendering callback.
    unsafe extern "C++" {
        type FolderHost;
        fn location(self: &FolderHost, path: &[u8]) -> Result<Location>;
        fn display_name(self: &FolderHost, path: &[u8]) -> Result<String>;
        fn warning(self: &FolderHost, path: &[u8], message: &str, display: bool) -> Result<()>;
        fn folders(self: Pin<&mut FolderHost>) -> Result<&mut Control>;
        fn hidden(self: &FolderHost) -> Result<bool>;
        fn show_hidden(self: Pin<&mut FolderHost>, enabled: bool) -> Result<()>;
        fn pause(self: Pin<&mut FolderHost>) -> Result<()>;
        fn intro(self: Pin<&mut FolderHost>) -> Result<()>;
        fn selected(self: &FolderHost, name: &str) -> Result<()>;
        fn background(self: Pin<&mut FolderHost>, height: f32) -> Result<()>;
        fn highlight(self: Pin<&mut FolderHost>, x: f32, y: f32) -> Result<()>;
        fn title(
            self: Pin<&mut FolderHost>,
            row: &Row,
            name: &str,
            x: f32,
            alpha: f32,
        ) -> Result<()>;
        fn comment(self: Pin<&mut FolderHost>, text: &str) -> Result<()>;
    }

    #[derive(Clone, Debug, Default)]
    struct Caption {
        name: String,
        comment: String,
    }
    impl Vec<Caption> {}
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum ItemKind {
        Group,
        Screen,
        Setting,
    }
    #[derive(Debug)]
    struct IntroItem {
        caption: Caption,
        kind: ItemKind,
        image: usize,
        binding: usize,
        screen: String,
        enabled: bool,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum IntroAction {
        Idle,
        Pause,
        Enter,
        Activate,
        Change,
        Quit,
    }
    #[derive(Debug)]
    struct IntroCommand {
        action: IntroAction,
        name: String,
        binding: usize,
        direction: i32,
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Action {
        Idle,
        Activate,
        Decrease,
        Pause,
        ReturnHome,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Shortcut {
        Ignore,
        Save,
        Reset,
    }
    #[derive(Debug)]
    struct SettingsKey {
        action: Shortcut,
        system: bool,
    }
    #[derive(Debug)]
    struct State {
        open: bool,
        parents: Vec<u32>,
        selected: u32,
    }
    #[derive(Copy, Clone, PartialEq, Eq)]
    enum Style {
        Intro,
        Playlist,
        Paths,
        Audio,
    }
    #[derive(Copy, Clone, Default, Debug)]
    struct Row {
        index: usize,
        selected: bool,
        y: f32,
    }
    #[derive(Default, Debug)]
    struct Layout {
        rows: [Row; 13],
        count: usize,
        x: f32,
        margin: f32,
        alpha: f32,
        highlight: f32,
        value_y: f32,
    }

    struct Overlay {
        x: f32,
        y: f32,
        step: f32,
        height: f32,
        next_width: f32,
    }

    extern "Rust" {
        fn paint_titles(
            painter: Pin<&mut OverlayPainter>,
            width: f32,
            titles: &[String],
            selected: usize,
        ) -> Result<f32>;
        fn paint_captions(
            painter: Pin<&mut OverlayPainter>,
            width: f32,
            captions: &[Caption],
            selected: usize,
        ) -> Result<f32>;
        type Intro;
        type FolderPicker;
        fn folder_picker() -> Box<FolderPicker>;
        fn open(
            self: &mut FolderPicker,
            host: Pin<&mut FolderHost>,
            home: Location,
            labels: FolderLabels,
        ) -> Result<()>;
        fn control(
            self: &mut FolderPicker,
            host: Pin<&mut FolderHost>,
            button: NavButton,
        ) -> Result<()>;
        fn paint(self: &FolderPicker, host: Pin<&mut FolderHost>) -> Result<()>;
        fn intro() -> Box<Intro>;
        fn start(self: &mut Intro, playback: bool) -> bool;
        fn bind(self: &mut Intro, captions: [Caption; 4], sections: &[Menu], registry: &Registry);
        fn unbind(self: &mut Intro);
        fn selected(self: &Intro) -> usize;
        fn level(self: &Intro) -> u32;
        fn paint(self: &mut Intro, painter: Pin<&mut IntroPainter>, ticks: u32) -> Result<()>;
        fn handle(self: &mut Intro, button: NavButton) -> IntroCommand;
        fn notice(self: &mut Intro, access: u32) -> bool;
        fn navigate(self: &mut State, style: Style, button: NavButton, count: usize) -> Action;
        fn paths_key(host: Pin<&mut Preferences>, event: &ScreenInput) -> Result<()>;
        fn key(self: &Intro, host: Pin<&mut Preferences>, event: &ScreenInput) -> Result<()>;
        fn dispatch(self: &mut Intro, host: Pin<&mut Preferences>, button: NavButton)
        -> Result<()>;

        fn state() -> State;
        fn reset(self: &mut State);
        fn step(self: &mut State, direction: i32, count: usize);
        fn select(self: &mut State, index: u32, count: usize);
        fn last(self: &mut State, count: usize);
        fn enter(self: &mut State, children: usize);
        fn back(self: &mut State);
        fn layout(
            self: &State,
            style: Style,
            count: usize,
            show_value: bool,
            depth_animation: f64,
            selection_animation: f64,
        ) -> Layout;
    }
}

use crate::{animation::Animation, input::ffi::NavButton};
use ffi::{Action, Layout, Row, ScreenInput, SettingsKey, Shortcut, State, Style};

pub struct Intro {
    nav: State,
    pages: Vec<Vec<ffi::IntroItem>>,
    bindings: Vec<(String, cxx::SharedPtr<ffi::Item>)>,
    first: bool,
    selection: Animation,
    depth: Animation,
    timeout: Animation,
    showing: bool,
    width: f32,
}

pub fn intro() -> Box<Intro> {
    Box::new(Intro {
        nav: state(),
        pages: Vec::new(),
        bindings: Vec::new(),
        first: true,
        selection: Animation::new(0.0, 10.0),
        depth: Animation::new(0.0, 3.0),
        timeout: Animation::new(0.0, 1.0),
        showing: false,
        width: 0.,
    })
}

impl Intro {
    pub fn start(&mut self, playback: bool) -> bool {
        self.nav = state();
        self.selection = Animation::new(0.0, 10.0);
        self.depth = Animation::new(0.0, 3.0);
        std::mem::take(&mut self.first) && !playback
    }

    pub fn target(&mut self, selection: u32, depth: u32) {
        self.selection.target = f64::from(selection);
        self.depth.target = f64::from(depth);
    }

    pub fn selection(&self) -> f64 {
        self.selection.get()
    }
    pub fn depth(&self) -> f64 {
        self.depth.get()
    }

    pub fn notice(&mut self, access: u32) -> bool {
        // This timeout survives leaving the intro, including while disabled.
        if self.timeout.get() == 0.0 {
            self.showing = !self.showing;
            self.timeout.value.set(5.0);
        }
        matches!(access, 1 | 2) && self.showing
    }
}

pub fn rotation(ticks: u32) -> f32 {
    let fraction = (f64::from(ticks % 20000) / 20000.0) as f32;
    (std::f64::consts::TAU * f64::from(fraction)) as f32
}

pub fn practice_action(button: NavButton) -> Action {
    match button {
        NavButton::CANCEL | NavButton::START => Action::ReturnHome,
        NavButton::PAUSE => Action::Pause,
        _ => Action::Idle,
    }
}

pub fn settings_key(style: Style, depth: u32, event: &ScreenInput<'_>) -> SettingsKey {
    let enabled =
        matches!(style, Style::Paths | Style::Audio) || (style == Style::Intro && depth > 0);
    let action = match event.code {
        _ if !enabled || !event.modified => Shortcut::Ignore,
        21 => Shortcut::Reset,                         // SDL_SCANCODE_R
        22 if style != Style::Audio => Shortcut::Save, // SDL_SCANCODE_S
        _ => Shortcut::Ignore,
    };
    SettingsKey {
        action,
        system: event.alt,
    }
}

pub fn state() -> State {
    State {
        open: true,
        parents: Vec::new(),
        selected: 0,
    }
}

impl State {
    pub fn navigate(&mut self, style: Style, button: NavButton, count: usize) -> Action {
        use NavButton as B;
        if style != Style::Intro && style != Style::Paths {
            return Action::Idle;
        }
        let intro = style == Style::Intro;
        let editing = intro && self.parents.len() >= 2;
        match button {
            B::CANCEL if !intro => return Action::ReturnHome,
            B::CANCEL if self.parents.is_empty() => self.last(count),
            B::CANCEL => self.back(),
            B::PAUSE => return Action::Pause,
            B::START => return Action::Activate,
            B::LEFT if editing => return Action::Decrease,
            B::RIGHT if editing => return Action::Activate,
            B::LEFT if intro => self.step(-1, count),
            B::RIGHT if intro => self.step(1, count),
            // Menu::move only used the sign, even for the folder picker's +/-5.
            B::UP | B::MOREUP => self.step(-1, count),
            B::DOWN | B::MOREDOWN => self.step(1, count),
            _ => {}
        }
        Action::Idle
    }

    pub fn reset(&mut self) {
        self.parents.clear();
        self.selected = 0;
    }

    pub fn step(&mut self, direction: i32, count: usize) {
        if direction < 0 {
            self.selected = self.selected.saturating_sub(1);
        } else if direction > 0 {
            self.select(self.selected.saturating_add(1), count);
        }
    }

    pub fn select(&mut self, index: u32, count: usize) {
        if (index as usize) < count {
            self.selected = index;
        }
    }

    pub fn last(&mut self, count: usize) {
        self.selected = count.saturating_sub(1).try_into().unwrap_or(u32::MAX);
    }

    pub fn enter(&mut self, children: usize) {
        if children > 0 {
            self.parents.push(self.selected);
            self.selected = 0;
        }
    }

    pub fn back(&mut self) {
        if let Some(parent) = self.parents.pop() {
            self.selected = parent;
        } else {
            self.open = false;
        }
    }

    pub fn layout(
        &self,
        style: Style,
        count: usize,
        show_value: bool,
        depth_animation: f64,
        selection_animation: f64,
    ) -> Layout {
        let (slots, x, margin, top, step, selected_step) = match style {
            Style::Playlist => (7, -0.35, 0.04, -0.15_f32, 0.05, 0.049),
            Style::Paths => (13, -0.45, 0.04, -0.15, 0.03, 0.03),
            _ => (5, -0.35, 0.03, -0.1, 0.065, 0.065),
        };
        let depth = self.parents.len();
        let selected = self.selected as usize;
        // Level two reserves an extra line for the current config value.
        // A list exactly as long as the viewport always starts at zero.
        let first = if count > slots {
            selected
                .saturating_sub(1)
                .min(count - slots + usize::from(depth == 2))
        } else {
            0
        };
        let cursor = (selection_animation - first as f64).max(0.0);
        let mut layout = Layout {
            x,
            margin,
            alpha: (1.0 - (depth_animation - depth as f64).abs().min(1.0)) as f32,
            highlight: (f64::from(top)
                + cursor
                    * if style == Style::Paths {
                        f64::from(0.08_f32)
                    } else {
                        0.065
                    }) as f32,
            value_y: (-0.1
                + (cursor + 1.0)
                    * if style == Style::Playlist {
                        0.08
                    } else {
                        0.065
                    }) as f32,
            ..Layout::default()
        };
        let mut slot = 0;
        for index in first..count {
            if slot >= slots {
                break;
            }
            let selected = index == selected;
            layout.rows[layout.count] = Row {
                index,
                selected,
                y: top + slot as f32 * if selected { selected_step } else { step },
            };
            layout.count += 1;
            slot += 1 + usize::from(selected && show_value && style != Style::Paths);
        }
        layout
    }
}

// The backdrop is drawn before the text is measured. A new widest label
// affects horizontal centering on the following frame.
pub fn overlay(width: f32, text_height: f32, count: usize) -> ffi::Overlay {
    let step = text_height * 0.85;
    let height = count as f32 * step + step;
    ffi::Overlay {
        x: -width * 0.5 + step,
        y: -height * 0.5 + step,
        step,
        height,
        next_width: 0.0,
    }
}

impl ffi::Overlay {
    pub fn measure(&mut self, width: f32) {
        self.next_width = self.next_width.max(width + 2.0 * self.step);
        self.y += self.step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::WALL;
    use NavButton as B;

    #[test]
    fn configuration_arrows_change_only_values_at_depth_two() {
        let mut menu = state();
        let style = Style::Intro;
        menu.navigate(style, B::CANCEL, 4);
        assert_eq!(menu.selected, 3);
        menu.navigate(style, B::LEFT, 4);
        assert_eq!(menu.selected, 2);
        menu.enter(8);
        menu.navigate(style, B::RIGHT, 8);
        menu.enter(6);
        assert_eq!(menu.navigate(style, B::LEFT, 6), Action::Decrease);
        assert_eq!(menu.navigate(style, B::RIGHT, 6), Action::Activate);
        assert_eq!(menu.selected, 0);
        menu.navigate(style, B::CANCEL, 6);
        assert_eq!(menu.selected, 1);
        menu.navigate(style, B::CANCEL, 8);
        assert_eq!(menu.selected, 2);
        assert!(menu.open);
    }

    #[test]
    fn path_and_practice_actions() {
        let mut menu = state();
        let style = Style::Paths;
        menu.navigate(style, B::MOREDOWN, 10);
        menu.navigate(style, B::RIGHT, 10);
        assert_eq!(menu.selected, 1);
        assert_eq!(menu.navigate(style, B::START, 10), Action::Activate);
        assert_eq!(menu.navigate(style, B::CANCEL, 10), Action::ReturnHome);
        assert_eq!(practice_action(B::START), Action::ReturnHome);
        assert_eq!(practice_action(B::CANCEL), Action::ReturnHome);
        assert_eq!(practice_action(B::PAUSE), Action::Pause);
        assert_eq!(practice_action(B::UP), Action::Idle);
    }

    #[test]
    fn reset_and_save_require_a_platform_shortcut_in_settings() {
        let ctrl = 0xc0;
        let mut game = crate::game::desktop();
        let mut key = |style, depth, code, mods, mask| {
            let press = game.screen_input(0x300, code, mods, mask, &[]);
            settings_key(style, depth, &press)
        };
        let gui = 0xc00;
        assert_eq!(key(Style::Intro, 0, 21, 64, ctrl).action, Shortcut::Ignore);
        assert_eq!(key(Style::Intro, 1, 21, 64, ctrl).action, Shortcut::Reset);
        assert_eq!(key(Style::Paths, 0, 22, 64, gui).action, Shortcut::Ignore);
        let cmd = key(Style::Paths, 0, 22, 0x900, gui);
        assert_eq!(cmd.action, Shortcut::Save);
        assert!(cmd.system);
    }

    #[test]
    fn intro_warning_runs_once_and_server_notice_keeps_its_phase() {
        WALL.set(0);
        let mut screen = intro();
        assert!(screen.start(false));
        assert!(!screen.notice(0));
        screen.target(3, 1);
        WALL.set(100_000_000);
        assert_eq!(screen.selection(), 1.0);
        assert!((screen.depth() - 0.3).abs() < 1e-14);
        assert!(!screen.start(false));
        assert_eq!(screen.depth(), 0.0);
        for second in 1..=10 {
            WALL.set(second * 1_000_000_000);
            assert_eq!(screen.notice(2), second < 5 || second == 10);
        }
        assert_eq!(rotation(10_000), std::f32::consts::PI);
        assert_eq!(rotation(20_000), 0.0);
    }
}

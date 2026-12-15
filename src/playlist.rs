//! Queue operations from the song browser, playlist menu and web server.
//! Frames keep a shared snapshot until all titles and covers have been drawn.

mod art;
pub use art::{Art, art};
mod queue;
pub use queue::{Queue, new_queue};
mod screen;
mod view;
pub use view::{List, list};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "playlist")]
pub mod ffi {
    extern "C++" {
        include!("performous-core/src/input.rs.h");
        #[namespace = "input"]
        type NavButton = crate::input::ffi::NavButton;
        #[namespace = "input"]
        type NavMenu = crate::input::ffi::NavMenu;
        include!("performous-core/src/menu.rs.h");
        #[namespace = "menus"]
        type Layout = crate::menu::ffi::Layout;
        #[namespace = "menus"]
        type Caption = crate::menu::ffi::Caption;
        include!("performous-core/src/graph.rs.h");
        #[namespace = "notegraph"]
        type Painter = crate::graph::ffi::Painter;
        #[namespace = ""]
        type Window = crate::graph::ffi::Window;
        include!("performous-core/src/library.rs.h");
        #[namespace = "library"]
        type Chart = crate::library::ffi::Chart;
    }

    struct Snapshot {
        items: Vec<Entry>,
    }

    #[derive(Clone)]
    struct Entry {
        song: SharedPtr<Chart>,
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum Action {
        Idle,
        Close,
        Options,
        Pause,
        Activate,
        Previous,
        Next,
    }
    #[derive(Default)]
    struct Viewer {
        interrupted: bool,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum Choice {
        Continue,
        Add,
        Shuffle,
        Clear,
        Start,
        PlayFirst,
        Remove,
        MoveUp,
        MoveDown,
        Back,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum Update {
        Idle,
        Show,
        Pause,
        Browse,
        Shuffle,
        PlayNext,
        Play,
        Rebuild,
    }

    struct Selection {
        update: Update,
        changed: bool,
        song: SharedPtr<Chart>,
    }
    #[derive(Default)]
    struct Schedule {
        seconds: f32,
    }
    #[derive(Default)]
    struct Covers {
        x: [f32; 9],
        count: usize,
    }

    struct MenuFrame<'a> {
        layout: Layout,
        titles: &'a [String],
        captions: &'a [Caption],
        selected: usize,
    }

    struct TrackInfo<'a> {
        artist: &'a str,
        title: &'a str,
        duration: f64,
    }

    // SAFETY: track strings borrow the current snapshot and are consumed
    // before the next host call. The adapter does not touch the List.
    unsafe extern "C++" {
        include!("playlisthost.hh");
        fn shuffle_entries(songs: &mut [Entry]) -> Result<()>;
        type ScreenHost;
        fn progress(self: Pin<&mut ScreenHost>, message: &str, value: f32) -> Result<()>;
        fn camera(self: Pin<&mut ScreenHost>) -> Result<bool>;
        fn autoplay(self: &ScreenHost) -> Result<bool>;
        fn empty(self: &ScreenHost) -> Result<bool>;
        fn graphics(self: Pin<&mut ScreenHost>) -> Result<()>;
        fn release_theme(self: Pin<&mut ScreenHost>);
        fn release_sources(self: Pin<&mut ScreenHost>);
        fn snapshot(self: Pin<&mut ScreenHost>) -> Result<usize>;
        fn track<'a>(self: Pin<&'a mut ScreenHost>, index: usize) -> Result<TrackInfo<'a>>;
        fn timeout(self: &ScreenHost) -> Result<u32>;
        fn translate(self: &ScreenHost, key: &str) -> Result<String>;
        fn toggle_pause(self: Pin<&mut ScreenHost>) -> Result<()>;
        fn shuffle(self: Pin<&mut ScreenHost>) -> Result<()>;
        fn has_stage(self: &ScreenHost) -> Result<bool>;
        fn take_next(self: Pin<&mut ScreenHost>) -> Result<SharedPtr<Chart>>;
        fn reset_filter(self: Pin<&mut ScreenHost>) -> Result<usize>;
        fn random_index(self: &ScreenHost) -> u32;
        fn pick(self: &ScreenHost, index: usize) -> Result<SharedPtr<Chart>>;
        fn set_song(self: Pin<&mut ScreenHost>, song: SharedPtr<Chart>) -> Result<()>;
        fn activate(self: Pin<&mut ScreenHost>, screen: &str) -> Result<()>;
        fn background(self: Pin<&mut ScreenHost>) -> Result<()>;
        fn webcam(self: Pin<&mut ScreenHost>) -> Result<()>;
        fn menu(self: Pin<&mut ScreenHost>, frame: &MenuFrame) -> Result<()>;
        fn edited(self: Pin<&mut ScreenHost>) -> bool;
        fn covers(self: Pin<&mut ScreenHost>, positions: &Covers) -> Result<()>;
    }

    extern "Rust" {
        type Art;
        fn art() -> Box<Art>;
        fn reload(self: &mut Art, painter: &Painter) -> Result<()>;
        fn clear(self: &mut Art);
        fn menu(
            self: &mut Art,
            painter: &Painter,
            window: Pin<&mut Window>,
            frame: &MenuFrame,
        ) -> Result<()>;
        fn covers(
            self: &mut Art,
            painter: &Painter,
            window: Pin<&mut Window>,
            songs: &Snapshot,
            positions: &Covers,
        ) -> Result<()>;
        type List;
        fn list() -> Box<List>;
        fn start(self: &mut List, host: Pin<&mut ScreenHost>) -> Result<()>;
        fn leave(self: &mut List, host: Pin<&mut ScreenHost>) -> Result<()>;
        fn apply(self: &mut List, host: Pin<&mut ScreenHost>, selection: Selection) -> Result<()>;
        fn draw(self: &mut List, host: Pin<&mut ScreenHost>) -> Result<()>;
        fn dispatch(self: &Queue, list: &mut List, button: NavButton, axis: NavMenu) -> Selection;
        #[derive(ExternType)]
        type Queue;
        fn new_queue() -> Box<Queue>;
        fn push(self: &Queue, song: SharedPtr<Chart>);
        fn size(self: &Queue) -> usize;
        fn empty(self: &Queue) -> bool;
        fn snapshot(self: &Queue) -> SharedPtr<Snapshot>;
        fn shuffle(self: &Queue) -> Result<()>;
        fn notify_edit(self: &Queue);
        fn take_edit(self: &Queue) -> bool;
        fn take(self: &Queue, index: usize) -> SharedPtr<Chart>;
        fn remove(self: &Queue, index: usize) -> bool;
        fn swap(self: &Queue, from: usize, to: usize);
        fn move_song(self: &Queue, from: usize, to: usize);
        fn clear(self: &Queue);
    }
}

use crate::input::ffi::{NavButton, NavMenu};
use ffi::{Action, Covers, Schedule, Viewer};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Effect {
    Idle,
    Show,
    Pause,
    Browse,
    Shuffle,
    Clear,
    PlayNext,
    Play,
    Remove,
    Swap,
}
#[derive(Debug)]
pub struct Command {
    pub effect: Effect,
    pub index: u32,
    pub other: u32,
}

impl Viewer {
    pub fn handle(&mut self, button: NavButton, axis: NavMenu, overlay: bool) -> Action {
        // Every navigation event cancels auto-advance, even an unmapped button.
        self.interrupted = true;
        match button {
            NavButton::CANCEL if overlay => Action::Close,
            NavButton::CANCEL => Action::Options,
            NavButton::PAUSE => Action::Pause,
            NavButton::START => Action::Activate,
            _ if matches!(axis, NavMenu::A_PREV | NavMenu::B_PREV) => Action::Previous,
            _ if matches!(axis, NavMenu::A_NEXT | NavMenu::B_NEXT) => Action::Next,
            _ => Action::Idle,
        }
    }

    pub fn timed_out(&self, remaining: f64) -> bool {
        !self.interrupted && remaining == 0.0
    }
}

impl Schedule {
    pub fn caption(
        &mut self,
        number: u32,
        artist: &str,
        title: &str,
        duration: f64,
        timeout: u32,
    ) -> String {
        // fmt's %T truncates fractions and wraps at midnight. The extra spaces
        // are part of the text measured by the theme for long captions.
        let start = self.seconds as u32;
        let mut label = format!(
            "#{number}: {artist} - {title} +{:02}:{:02}:{:02}",
            start / 3600 % 24,
            start / 60 % 60,
            start % 60
        );
        if label.len() > 20 {
            label.push_str("                           >");
        }
        // Keep the host's two single-precision additions and prevent bad
        // media durations from poisoning every later timestamp.
        let length = duration as f32;
        if length.is_finite() && length >= 0.0 {
            self.seconds += length;
        }
        self.seconds += timeout as f32;
        label
    }
}

pub fn covers(length: usize) -> Covers {
    let mut result = Covers::default();
    result.count = length.min(result.x.len());
    for (i, x) in result.x[..result.count].iter_mut().enumerate() {
        *x = -0.4 + 0.9 * (i as f32 / 9.0);
    }
    result
}

impl Covers {
    fn layers(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.x[..self.count].iter().copied().enumerate().rev()
    }
}

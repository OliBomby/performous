//! Queue operations from the song browser, playlist menu and web server.
//! The host locks the queue and keeps song objects opaque to Rust.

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
        #[namespace = "menus"]
        type Row = crate::menu::ffi::Row;
        include!("performous-core/src/display.rs.h");
        #[namespace = "display"]
        type Matrix = crate::display::ffi::Matrix;
        include!("performous-core/src/library.rs.h");
        #[namespace = "library"]
        type Chart = crate::library::ffi::Chart;
    }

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

    struct TrackInfo<'a> {
        artist: &'a str,
        title: &'a str,
        duration: f64,
    }

    // SAFETY: track strings borrow the current snapshot and are consumed
    // before the next host call. The adapter does not touch the List.
    unsafe extern "C++" {
        include!("playlisthost.hh");
        type ScreenHost;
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
        fn title(self: Pin<&mut ScreenHost>, title: &[u8], x: f32, row: &Row) -> Result<()>;
        fn popup(self: Pin<&mut ScreenHost>, captions: &[Caption], selected: u32) -> Result<()>;
        fn edited(self: Pin<&mut ScreenHost>) -> bool;
        fn cover(self: Pin<&mut ScreenHost>, index: usize, transform: &Matrix) -> Result<()>;
    }

    extern "Rust" {
        type List;
        fn list() -> Box<List>;
        fn enter(self: &mut List, timeout: u32, autoplay: bool, empty: bool) -> bool;
        fn clear(self: &mut List);
        fn rebuild(self: &mut List, titles: Vec<String>);
        fn refresh(self: &mut List, host: Pin<&mut ScreenHost>) -> Result<()>;
        fn apply(self: &mut List, host: Pin<&mut ScreenHost>, selection: Selection) -> Result<()>;
        fn draw(self: &mut List, host: Pin<&mut ScreenHost>) -> Result<()>;
        fn dispatch(
            self: &mut Queue,
            list: &mut List,
            button: NavButton,
            axis: NavMenu,
        ) -> Selection;
        type Queue;
        fn new_queue() -> Box<Queue>;
        fn push(self: &mut Queue, song: SharedPtr<Chart>);
        fn entries(self: &Queue) -> &[Entry];
        fn shuffle_range(self: &mut Queue) -> &mut [Entry];
        fn take(self: &mut Queue, index: usize) -> SharedPtr<Chart>;
        fn remove(self: &mut Queue, index: usize) -> bool;
        fn swap(self: &mut Queue, from: usize, to: usize);
        fn move_song(self: &mut Queue, from: usize, to: usize);
        fn clear(self: &mut Queue);
    }
}

use crate::input::ffi::{NavButton, NavMenu};
use cxx::SharedPtr;
use ffi::{Action, Chart, Covers, Entry, Schedule, Viewer};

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
pub struct Queue {
    songs: Vec<Entry>,
    current: SharedPtr<Chart>,
}

pub fn new_queue() -> Box<Queue> {
    Box::new(Queue {
        songs: Vec::new(),
        current: SharedPtr::null(),
    })
}

impl Queue {
    /// Resolve a popup against the current queue under the same lock as
    /// its edit. The popup can still name an entry that has disappeared.
    pub fn dispatch(
        &mut self,
        list: &mut List,
        button: NavButton,
        axis: NavMenu,
    ) -> ffi::Selection {
        use ffi::Update;
        let command = list.navigate(button, axis, self.songs.len());
        let index = command.index as usize;
        let mut song = SharedPtr::null();
        let mut changed = false;
        let update = match command.effect {
            Effect::Idle => Update::Idle,
            Effect::Pause => Update::Pause,
            Effect::Show => Update::Show,
            Effect::PlayNext => Update::PlayNext,
            Effect::Shuffle => Update::Shuffle,
            Effect::Browse => Update::Browse,
            Effect::Play => {
                song = self.take(index);
                changed = !song.is_null();
                if changed { Update::Play } else { Update::Idle }
            }
            Effect::Swap => {
                self.swap(index, command.other as usize);
                changed = true;
                Update::Rebuild
            }
            Effect::Remove => {
                changed = self.remove(index);
                if self.songs.is_empty() {
                    Update::Browse
                } else {
                    Update::Rebuild
                }
            }
            Effect::Clear => {
                self.clear();
                changed = true;
                Update::Browse
            }
        };
        ffi::Selection {
            update,
            changed,
            song,
        }
    }

    pub fn push(&mut self, song: SharedPtr<Chart>) {
        if !song.is_null() {
            self.songs.push(Entry { song });
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.songs
    }

    // Shuffle uses the same standard library implementation and RNG as the host.
    pub fn shuffle_range(&mut self) -> &mut [Entry] {
        &mut self.songs
    }

    pub fn take(&mut self, index: usize) -> SharedPtr<Chart> {
        if index >= self.songs.len() {
            return SharedPtr::null();
        }
        self.current = self.songs.remove(index).song;
        self.current.clone()
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.songs.len() {
            return false;
        }
        self.songs.remove(index);
        true
    }

    pub fn clear(&mut self) {
        self.songs.clear();
    }

    pub fn swap(&mut self, from: usize, to: usize) {
        if from.max(to) < self.songs.len() {
            self.songs.swap(from, to);
        }
    }

    pub fn move_song(&mut self, from: usize, to: usize) {
        if let Some(range) = self.songs.get_mut(from.min(to)..=from.max(to)) {
            if from < to {
                range.rotate_left(1);
            } else if from > to {
                range.rotate_right(1);
            }
        }
    }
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

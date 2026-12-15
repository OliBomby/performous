//! Song list navigation, filtering and ordering. The browser owns a snapshot of
//! the live songs. The host supplies ICU matching, file times and database scores.
mod controls;
mod input;
mod layout;
mod paint;
mod preview;
mod prompts;
mod view;
use crate::animation::Animation;
use ffi::{Chart, Key, Order};
pub use layout::{covers, icons, jukebox_cover, jukebox_title, pulse, queued_cover};
pub use preview::{Artwork, artwork, background, cover_art, poll_library};
pub use prompts::{Screen, screen};
use std::cmp::Reverse;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "browser")]
pub mod ffi {
    #[repr(u16)]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum Order {
        Random,
        Title,
        Artist,
        Edition,
        Genre,
        Path,
        Language,
        Score,
        MostSung,
        FileTime,
        Creator,
    }
    struct WebOrder {
        valid: bool,
        order: Order,
        descending: bool,
    }
    struct Key<'a> {
        index: usize,
        selected: bool,
        number: i64,
        text: &'a [u8],
    }
    #[derive(Copy, Clone, Default, Debug)]
    struct Cover {
        index: usize,
        x: f32,
        y: f32,
        z: f32,
        angle: f32,
        brightness: f32,
    }
    #[derive(Default)]
    struct Carousel {
        current: usize,
        total: usize,
        height: f32,
        seconds: f64,
        controllers: bool,
        quarter: f64,
    }
    #[derive(Default)]
    struct Covers {
        entries: [Cover; 8],
        count: usize,
        queue_brightness: f32,
    }
    #[derive(Copy, Clone, Default, Debug)]
    struct Icon {
        sprite: u8,
        x: f32,
    }
    #[derive(Default)]
    struct Icons {
        entries: [Icon; 8],
        count: usize,
    }
    #[derive(Default, Debug)]
    struct Labels {
        no_search: String,
        no_filter: String,
        no_songs: String,
        website: String,
        search: String,
        songs: String,
        options: String,
        sort: String,
        filter: String,
        scores: String,
        jukebox: String,
        start: String,
        open: String,
        kinds: [String; 7],
        orders: [String; 11],
        playlist: [String; 5],
    }
    extern "C++" {
        include!("performous-core/src/textures.rs.h");
        #[namespace = "textures"]
        type Vertex = crate::textures::ffi::Vertex;
        #[namespace = "textures"]
        type Layout = crate::textures::ffi::Layout;
        include!("performous-core/src/playback.rs.h");
        #[namespace = "playback"]
        type Output = crate::playback::Output;
        include!("performous-core/src/display.rs.h");
        #[namespace = "display"]
        type Matrix = crate::display::ffi::Matrix;
        include!("performous-core/src/library.rs.h");
        #[namespace = "library"]
        type Music = crate::library::ffi::Music;
        #[namespace = "library"]
        type Chart = crate::library::ffi::Chart;
        #[namespace = "library"]
        type Live = crate::library::ffi::Live;
        #[namespace = ""]
        type Song = crate::library::ffi::Song;
        include!("performous-core/src/game.rs.h");
        #[namespace = "desktop"]
        type ScreenInput<'a> = crate::game::ffi::ScreenInput<'a>;
        include!("performous-core/src/input.rs.h");
        #[namespace = "input"]
        type NavButton = crate::input::ffi::NavButton;
        #[namespace = "input"]
        type NavMenu = crate::input::ffi::NavMenu;
    }
    // SAFETY: calls are synchronous under the browser lock. Native code
    // borrows each row for the call. Returned metadata and path bytes are
    // owned by that row's live song and remain immutable during sorting.
    unsafe extern "C++" {
        include!("songview.hh");
        type SongAccess;
        fn store_order(self: Pin<&mut SongAccess>, order: u16) -> Result<()>;
        fn reload(self: Pin<&mut SongAccess>) -> Result<()>;
        fn changed(self: &SongAccess) -> Result<bool>;
        fn snapshot(self: Pin<&mut SongAccess>, consume: bool) -> Result<Vec<Live>>;
        fn prepare_filter(self: Pin<&mut SongAccess>, query: &str) -> Result<()>;
        fn metadata<'a>(self: &SongAccess, song: &'a Song) -> &'a Chart;
        fn matches(self: Pin<&mut SongAccess>, song: &Song) -> Result<bool>;
        fn set_strength(self: &SongAccess) -> Result<()>;
        fn number(self: &SongAccess, row: &Live, mode: Order) -> Result<i64>;
        fn log_times(self: &SongAccess, rows: &[Live], keys: &[Key]) -> Result<()>;
        #[cfg(windows)]
        fn compare_paths(self: &SongAccess, left: &Live, right: &Live) -> i32;
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Shortcut {
        Ignore,
        Backspace,
        Reload,
        Sort,
        Vocals,
        Band,
        FullBand,
        Dance,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Preview {
        Keep,
        Advance,
        Restart,
    }
    struct PreviewChange {
        replace: bool,
        notes: bool,
        song: SharedPtr<Song>,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum CoverArt {
        Cover,
        Background,
        Dance,
        Band,
        Instrument,
        Singing,
    }
    struct Background {
        zoom: bool,
        scale: f32,
        left: f32,
        right: f32,
    }
    #[derive(Copy, Clone, Debug, Default)]
    struct Context {
        empty: bool,
        filtered: bool,
        playlist_empty: bool,
    }
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    enum Action {
        Idle,
        Pause,
        PlayQueue,
        Shuffle,
        ViewQueue,
        ClearQueue,
        Back,
        Select,
        Advance,
        Sort,
        Filter,
        Seek,
        Play,
        Queue,
        ClearSearch,
        Intro,
    }
    #[derive(Debug)]
    struct Command {
        action: Action,
        amount: i32,
    }
    struct Frame {
        current: usize,
        total: usize,
        height: f32,
        image: bool,
        video: bool,
        kind: u16,
        order: u16,
    }
    struct ImageSize {
        width: f32,
        aspect: f32,
    }

    // SAFETY: Calls run synchronously on the screen thread. Controls
    // pins the preview while its chart is borrowed and never re-enters
    // the borrowed browser or picker during a command.
    unsafe extern "C++" {
        type Controls;
        fn queue_size(self: &Controls) -> Result<usize>;
        fn append(self: Pin<&mut Controls>, song: SharedPtr<Song>) -> Result<()>;
        fn load_error(self: Pin<&mut Controls>) -> Result<()>;
        fn start_queue(self: Pin<&mut Controls>) -> Result<()>;
        fn shuffle(self: Pin<&mut Controls>) -> Result<()>;
        fn clear_queue(self: Pin<&mut Controls>) -> Result<()>;
        fn selected_option(self: Pin<&mut Controls>, label: &str) -> Result<()>;
        fn activate(self: Pin<&mut Controls>, name: &str) -> Result<()>;
        fn save_order(self: Pin<&mut Controls>) -> Result<()>;
        fn logo(self: Pin<&mut Controls>, show: bool) -> Result<()>;
        fn has_preview(self: &Controls) -> bool;
        fn preview_chart(self: Pin<&mut Controls>) -> Result<&mut Chart>;
        fn load_notes(self: Pin<&mut Controls>, song: &SharedPtr<Song>) -> Result<()>;
        fn replace_media(self: Pin<&mut Controls>, song: SharedPtr<Song>) -> Result<()>;
        fn suppress_center(self: &Controls) -> Result<bool>;
        fn videos_enabled(self: &Controls) -> Result<bool>;
        fn background(self: Pin<&mut Controls>, path: &[u8]) -> Result<()>;
        fn start_video(self: Pin<&mut Controls>) -> Result<()>;
    }

    // SAFETY: the desktop holds the browser lock throughout this pass.
    // The painter never touches the screen state or keeps borrowed titles.
    unsafe extern "C++" {
        type Painter;
        fn frame(self: &Painter) -> Frame;
        fn chart(self: &Painter) -> Result<&Chart>;
        fn output(self: &Painter) -> &Output;
        fn video_delay(self: &Painter) -> Result<f64>;
        fn prepare_video(self: Pin<&mut Painter>, time: f64) -> Result<()>;
        fn begin_media(self: Pin<&mut Painter>) -> Result<()>;
        fn default_layer(self: Pin<&mut Painter>) -> Result<()>;
        fn image_size(self: &Painter) -> Result<ImageSize>;
        fn image(self: Pin<&mut Painter>, bg: &Background) -> Result<()>;
        fn video(self: Pin<&mut Painter>, time: f64) -> Result<()>;
        fn end_media(self: Pin<&mut Painter>);
        fn ground(self: Pin<&mut Painter>) -> Result<()>;
        fn cover(
            self: Pin<&mut Painter>,
            index: usize,
            matrix: &Matrix,
            brightness: f32,
        ) -> Result<()>;
        fn begin_queue(self: Pin<&mut Painter>, brightness: f32) -> Result<usize>;
        fn queued(self: Pin<&mut Painter>, index: usize, matrix: &Matrix) -> Result<()>;
        fn end_queue(self: Pin<&mut Painter>);
        fn queue_empty(self: &Painter) -> Result<bool>;
        fn scores(self: &Painter) -> Result<String>;
        fn jukebox_art(self: Pin<&mut Painter>) -> Result<()>;
        fn title(self: Pin<&mut Painter>, text: &[u8]) -> Result<()>;
        fn order_label(self: Pin<&mut Painter>, text: &[u8]) -> Result<()>;
        fn instruments(self: Pin<&mut Painter>, vertices: &[Vertex]) -> Result<()>;
        fn high_scores(self: Pin<&mut Painter>, text: &[u8]) -> Result<()>;
        fn popup(self: Pin<&mut Painter>, titles: &[String], selected: usize) -> Result<()>;
    }

    extern "Rust" {
        type Artwork;
        fn artwork() -> Box<Artwork>;
        fn slot(self: &mut Artwork, file: &[u8]) -> Result<usize>;
        fn clear(self: &mut Artwork);
        type Screen;
        fn screen() -> Box<Screen>;
        fn enter(self: &mut Screen, labels: Labels);
        fn search(self: &Screen) -> &str;
        fn prepare_media(self: &Screen, painter: Pin<&mut Painter>) -> Result<()>;
        fn paint(self: &mut Screen, painter: Pin<&mut Painter>) -> Result<()>;
        fn select_preview(self: &mut Screen, action: Preview, files: &Music) -> bool;
        fn playing(self: &Screen) -> &Music;
        fn stop_preview(self: &mut Screen);
        fn collect_beats(self: &Screen, chart: &mut Chart);
        fn play_preview(
            self: &mut Screen,
            chart: &mut Chart,
            output: &Output,
            suppress: bool,
        ) -> Result<()>;
        fn cover_art(chart: &Chart) -> CoverArt;
        fn jukebox_cover(cover: &mut Layout, label: &Layout, height: f32);

        type Browser;
        fn new_browser(order: u16) -> Box<Browser>;
        fn set_filter(self: &mut Browser, filter: &str) -> bool;
        fn order(self: &Browser) -> Order;
        fn kind(self: &Browser) -> u16;
        fn change_kind(self: &mut Browser, direction: i32);
        fn dispatch(
            self: &mut Browser,
            picker: &mut Screen,
            access: Pin<&mut SongAccess>,
            host: Pin<&mut Controls>,
            output: &Output,
            button: NavButton,
            axis: NavMenu,
        ) -> Result<()>;
        fn update_player(
            self: &mut Browser,
            picker: &mut Screen,
            access: Pin<&mut SongAccess>,
            host: Pin<&mut Controls>,
            output: &Output,
        ) -> Result<()>;
        fn control(
            self: &mut Browser,
            picker: &mut Screen,
            access: Pin<&mut SongAccess>,
            button: NavButton,
            axis: NavMenu,
            playlist_empty: bool,
        ) -> Result<Command>;
        fn key_input(
            self: &mut Browser,
            picker: &mut Screen,
            access: Pin<&mut SongAccess>,
            event: &ScreenInput,
        ) -> Result<bool>;
        fn sort_specific(
            self: &mut Browser,
            access: Pin<&mut SongAccess>,
            order: u16,
            descending: bool,
        ) -> Result<()>;
        fn update(self: &mut Browser, access: Pin<&mut SongAccess>) -> Result<()>;
        fn preview(
            self: &mut Browser,
            picker: &mut Screen,
            access: Pin<&mut SongAccess>,
            output: &Output,
        ) -> Result<PreviewChange>;
        fn refresh(self: &mut Browser, access: Pin<&mut SongAccess>) -> Result<()>;
        fn sort_view(self: &mut Browser, access: &SongAccess, descending: bool) -> Result<()>;
        fn rows(self: &Browser) -> &[Live];
        fn selected(self: &Browser) -> SharedPtr<Song>;
        fn visible(self: &Browser) -> &[usize];
        fn target(self: &Browser) -> usize;
        fn navigate(self: &mut Browser, amount: i32, relative: bool);
    }
}

const CATEGORIES: [u16; 7] = [0, 1, 2, 2, 3, 3, 4];
const ORDERS: [Order; 11] = [
    Order::Random,
    Order::Title,
    Order::Artist,
    Order::Edition,
    Order::Genre,
    Order::Path,
    Order::Language,
    Order::Score,
    Order::MostSung,
    Order::FileTime,
    Order::Creator,
];

pub struct Browser {
    refresh: Animation,
    first: bool,
    filter: String,
    order: Order,
    kind: u16,
    rows: Vec<ffi::Live>,
    visible: Vec<usize>,
    target: usize,
}

pub fn new_browser(order: u16) -> Box<Browser> {
    Box::new(Browser {
        refresh: Animation::timer(),
        first: true,
        filter: String::new(),
        order: ORDERS.get(order as usize).copied().unwrap_or(Order::Random),
        kind: 0,
        rows: Vec::new(),
        visible: Vec::new(),
        target: 0,
    })
}

fn cycle_index(index: u16, direction: i32, size: usize) -> usize {
    if direction == 0 {
        0
    } else {
        (i64::from(index) + i64::from(direction)).rem_euclid(size as i64) as usize
    }
}

impl Browser {
    pub fn refresh_due(&self, changed: bool) -> bool {
        changed && self.refresh.get() > 0.5
    }

    pub fn begin_filter(&self) {
        // Reset the value only. The original timer measures from its last read.
        self.refresh.value.set(0.0);
    }

    pub fn first_update(&mut self) -> bool {
        std::mem::take(&mut self.first)
    }

    pub fn set_filter(&mut self, filter: &str) -> bool {
        if self.filter == filter {
            return false;
        }
        filter.clone_into(&mut self.filter);
        true
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn order(&self) -> Order {
        self.order
    }

    pub fn set_order(&mut self, order: u16) {
        self.order = ORDERS.get(order as usize).copied().unwrap_or(Order::Random);
    }

    pub fn change_order(&mut self, direction: i32) {
        self.order = ORDERS[cycle_index(self.order.repr, direction, ORDERS.len())];
    }

    pub fn kind(&self) -> u16 {
        self.kind
    }

    pub fn change_kind(&mut self, direction: i32) {
        self.kind = cycle_index(self.kind, direction, CATEGORIES.len()) as u16;
    }

    pub fn cycle(&mut self, category: u16) {
        let start = if CATEGORIES[self.kind as usize] == category {
            self.kind as usize + 1
        } else {
            0
        };
        self.kind = (start..CATEGORIES.len())
            .find(|&i| CATEGORIES[i] == category)
            .unwrap_or(0) as u16;
    }

    pub fn accepts(&self, chart: &Chart) -> bool {
        let rhythm = || chart.band.has("Drums") || chart.band.has("Keyboard");
        let vocals = chart.vocals.tracks.len();
        match self.kind {
            1 => !chart.dance.tracks.is_empty(),
            2 => vocals > 0,
            3 => vocals > 1,
            4 => chart.band.has_guitars(),
            5 => rhythm(),
            6 => vocals > 0 && chart.band.has_guitars() && rhythm(),
            _ => true,
        }
    }

    pub fn arrange(&mut self, keys: &mut [Key<'_>], descending: bool) {
        // The text comparators use std::string byte order. ICU is used for
        // search and XML export.
        match self.order {
            Order::Title | Order::Artist | Order::Creator => {
                // Artist and title lists have long runs of equal prefixes.
                // Group those using compact keys first, then compare full
                // strings only within runs. Both passes preserve tie order.
                let mut short = self.order == Order::Creator;
                let mut ranks: Vec<_> = keys
                    .iter()
                    .enumerate()
                    .map(|(i, key)| {
                        short = short && key.text.len() <= 8 && key.text.last() != Some(&0);
                        let bytes = match key.text.first_chunk::<8>() {
                            Some(prefix) => *prefix,
                            None => {
                                let mut bytes = [0; 8];
                                bytes[..key.text.len()].copy_from_slice(key.text);
                                bytes
                            }
                        };
                        (u64::from_be_bytes(bytes), i)
                    })
                    .collect();
                ranks.sort_by_key(|&(prefix, _)| prefix);
                if !short {
                    // Zero padding can also tie distinct short binary keys.
                    for run in ranks.chunk_by_mut(|a, b| a.0 == b.0) {
                        if run.len() > 1 {
                            run.sort_by_key(|&(_, i)| keys[i].text);
                        }
                    }
                }
                self.store(ranks.iter().map(|&(_, i)| &keys[i]), descending);
                return;
            }
            #[cfg(unix)]
            Order::Path => {
                // Pack the component keys once so comparisons never rescan
                // path separators or cross into the native filesystem API.
                let mut paths = Vec::with_capacity(keys.iter().map(|k| k.text.len() + 1).sum());
                let mut ranks = Vec::with_capacity(keys.len());
                for (i, key) in keys.iter().enumerate() {
                    let start = paths.len();
                    path_key(key.text, &mut paths);
                    ranks.push((start..paths.len(), i));
                }
                ranks.sort_by_key(|(range, _)| &paths[range.clone()]);
                self.store(ranks.iter().map(|&(_, i)| &keys[i]), descending);
                return;
            }
            // Windows retains its native root-name and wide string comparator.
            #[cfg(not(unix))]
            Order::Path => (),
            Order::Random => keys.sort_by_key(|key| key.number),
            Order::Score | Order::MostSung | Order::FileTime => {
                keys.sort_by_key(|key| Reverse(key.number))
            }
            _ => keys.sort_by_key(|key| key.text),
        }
        self.store(keys.iter(), descending);
    }

    fn store<'a, 'b: 'a>(
        &mut self,
        rows: impl DoubleEndedIterator<Item = &'a Key<'b>>,
        descending: bool,
    ) {
        self.visible.clear();
        let mut target = None;
        let mut append = |key: &Key<'_>| {
            if key.selected {
                target.get_or_insert(self.visible.len());
            }
            self.visible.push(key.index);
        };
        // Descending reverses even equal-key runs in the original browser.
        if descending {
            rows.rev().for_each(&mut append);
        } else {
            rows.for_each(append);
        }
        self.target = target.unwrap_or_default();
    }

    pub fn visible(&self) -> &[usize] {
        &self.visible
    }
    pub fn target(&self) -> usize {
        self.target
    }

    pub fn navigate(&mut self, amount: i32, relative: bool) {
        if !self.visible.is_empty() {
            let from = if relative { self.target as i64 } else { 0 };
            self.target = (from + i64::from(amount)).rem_euclid(self.visible.len() as i64) as usize;
        }
    }
}

/// POSIX filesystem paths compare by root, then lexicographically by
/// component, with an empty final component for a trailing separator.
/// NUL sorts below every filename byte and cannot occur in a POSIX path.
#[cfg(unix)]
fn path_key(text: &[u8], output: &mut Vec<u8>) {
    output.push(u8::from(text.first() == Some(&b'/')));
    let mut separator = true;
    for &byte in text {
        if byte == b'/' {
            if !separator {
                output.push(0);
            }
            separator = true;
        } else {
            output.push(byte);
            separator = false;
        }
    }
}

pub fn web_order(query: &str) -> ffi::WebOrder {
    let invalid = ffi::WebOrder {
        valid: false,
        order: Order::Random,
        descending: false,
    };
    let Some((field, direction)) = query.split_once("&order=") else {
        return invalid;
    };
    let order = match field {
        "sort=artist" => Order::Artist,
        "sort=title" => Order::Title,
        "sort=language" => Order::Language,
        "sort=edition" => Order::Edition,
        "sort=creator" => Order::Creator,
        _ => return invalid,
    };
    ffi::WebOrder {
        valid: matches!(direction, "ascending" | "descending"),
        order,
        descending: direction == "descending",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::WALL;

    #[test]
    fn refresh_clock_advances_only_when_changes_are_pending() {
        WALL.set(0);
        let mut browser = new_browser(0);
        assert!(browser.first_update());
        assert!(!browser.first_update());
        WALL.set(500_000_000);
        assert!(!browser.refresh_due(true));
        WALL.set(500_000_001);
        assert!(browser.refresh_due(true));
        browser.begin_filter();
        WALL.set(900_000_000);
        assert!(!browser.refresh_due(false));
        browser.begin_filter();
        WALL.set(1_100_000_000);
        assert!(browser.refresh_due(true));
    }
}

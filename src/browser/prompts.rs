//! Text entry survives leaving the song screen. The library's active filter
//! can change independently when the playlist or a remote client uses it.
use super::{ffi::Labels, preview::Timers};

#[derive(Default)]
pub struct Screen {
    pub(super) sprites: Vec<crate::textures::ffi::Vertex>,
    pub(super) cue: super::preview::Cue,
    pub(super) playing: crate::library::ffi::Music,
    pub(super) timers: Timers,
    pub(super) popup: Option<crate::menu::ffi::State>,
    pub menu: u32,
    pub info: i32,
    pub jukebox: bool,
    pub(super) search: String,
    labels: Labels,
    sort: [String; 11],
    filter: [String; 7],
}

pub fn screen() -> Box<Screen> {
    Box::new(Screen {
        menu: 1,
        ..Default::default()
    })
}

impl Screen {
    pub fn enter(&mut self, mut labels: Labels) {
        self.close_menu();
        self.info = 0;
        self.leave_jukebox();
        // Keep spacing, including trailing spaces in translated labels.
        self.sort = labels
            .orders
            .each_ref()
            .map(|name| format!("↔ {} {name}", labels.sort));
        self.filter = labels
            .kinds
            .each_ref()
            .map(|name| format!("↔ {} {name}", labels.filter));
        labels.search = format!(
            "{}   ↔ {}    ↕ {}",
            labels.search, labels.songs, labels.options
        );
        labels.scores = format!("↔ {}   ↵ {}", labels.scores, labels.jukebox);
        labels.start.insert_str(0, "↵ ");
        labels.open.insert_str(0, "↵ ");
        self.labels = labels;
    }

    pub fn menu(&self) -> u32 {
        self.menu
    }
    pub fn jukebox(&self) -> bool {
        self.jukebox
    }
    pub fn popup_open(&self) -> bool {
        self.popup.is_some()
    }

    pub fn popup_index(&self) -> usize {
        self.popup.as_ref().map_or(0, |nav| nav.selected as usize)
    }

    pub fn playlist_titles(&self) -> &[String] {
        &self.labels.playlist
    }

    pub fn close_menu(&mut self) {
        self.popup = None;
        self.menu = 1;
    }
    pub fn leave_jukebox(&mut self) {
        self.jukebox = false;
    }

    pub fn edit(&mut self, text: &[u8]) {
        if let Ok(text) = std::str::from_utf8(text) {
            self.search.push_str(text);
        }
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn empty_message(&self, kind: u16) -> &str {
        if !self.search.is_empty() {
            &self.labels.no_search
        } else if kind != 0 {
            &self.labels.no_filter
        } else {
            &self.labels.no_songs
        }
    }

    pub fn prompt(&self, empty: bool, kind: u16, order: u16, playlist_empty: bool) -> &str {
        let labels = &self.labels;
        let kind = usize::from(kind);
        let order = usize::from(order);
        match if empty { 1 } else { self.menu } {
            0 if playlist_empty => &labels.start,
            0 => &labels.open,
            1 if !self.search.is_empty() => &self.search,
            1 if kind != 0 => labels.kinds.get(kind).map_or("", String::as_str),
            1 if empty => &labels.website,
            1 if order != 0 => labels.orders.get(order).map_or("", String::as_str),
            1 => &labels.search,
            2 => self.sort.get(order).map_or("", String::as_str),
            3 => self.filter.get(kind).map_or("", String::as_str),
            4 => &labels.scores,
            _ => "",
        }
    }
}

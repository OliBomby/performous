//! Saved player profiles and the circular selection shown after a song.
//! Visible indices remain valid across insertions until the next UI update.
use crate::{animation::Animation, input::ffi::NavButton};
use ffi::{Action, Avatar, Avatars, Profile, Prompt};
use std::collections::BTreeMap;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "profiles")]
pub mod ffi {
    struct Lookup {
        found: bool,
        id: u32,
    }
    struct Profile {
        id: u32,
        name: String,
        picture: String,
    }

    extern "C++" {
        include!("performous-core/src/database.rs.h");
        #[namespace = "saved"]
        type Player = crate::database::ffi::Player;
        include!("performous-core/src/input.rs.h");
        #[namespace = "input"]
        type NavButton = crate::input::ffi::NavButton;
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Action {
        Idle,
        Songs,
        Filter,
        Save,
        Create,
        Pause,
        Previous,
        Next,
        PageUp,
        PageDown,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Prompt {
        Empty,
        NewPlayer,
        NoScore,
        Player,
    }
    #[derive(Copy, Clone, Default, Debug)]
    struct Avatar {
        index: isize,
        x: f32,
        bottom: f32,
        top: f32,
        size: f32,
    }
    #[derive(Default, Debug)]
    struct Avatars {
        count: usize,
        items: [Avatar; 7],
    }

    extern "Rust" {
        type ScoreEntry;
        fn score_entry() -> Box<ScoreEntry>;
        fn start(self: &mut ScoreEntry, timeout: u32);
        fn expired(self: &ScoreEntry) -> bool;
        fn edit(self: &mut ScoreEntry, text: &[u8], backspace: bool) -> bool;
        fn search(self: &ScoreEntry) -> &str;
        fn prompt(self: &ScoreEntry, empty: bool, score: bool) -> Prompt;
        fn navigate(self: &mut ScoreEntry, button: NavButton, empty: bool, score: bool) -> Action;
        fn next_score(self: &mut ScoreEntry, qualifies: bool) -> bool;
        fn avatars(position: f64, count: usize) -> Avatars;

        type Profiles;
        fn new_profiles() -> Box<Profiles>;
        fn restore(self: &mut Profiles, players: Vec<Player>) -> &[Profile];
        fn saved_players(self: &Profiles) -> Vec<Player>;
        fn add(
            self: &mut Profiles,
            name: String,
            picture: String,
            has_id: bool,
            requested: u32,
        ) -> u32;
        fn dirty(self: &Profiles) -> bool;
        fn entries(self: &Profiles) -> &[Profile];
        fn ordered(self: &Profiles) -> Vec<usize>;
        fn named(self: &Profiles, name: &str) -> Lookup;
        fn find(self: &Profiles, id: u32) -> &[Profile];
        fn apply_filter(self: &mut Profiles, indices: &[usize]) -> usize;
        fn count(self: &Profiles) -> usize;
        fn at(self: &Profiles, position: isize) -> &[Profile];
        fn advance(self: &mut Profiles, delta: isize) -> usize;
        fn selection(self: &Profiles) -> usize;
    }
}

#[derive(Default)]
pub struct Profiles {
    entries: Vec<Profile>,
    by_id: BTreeMap<u32, usize>,
    visible: Vec<usize>,
    selection: usize,
    dirty: bool,
}

pub fn new_profiles() -> Box<Profiles> {
    Box::default()
}

impl Profiles {
    /// Only newly admitted profiles need native picture resolution.
    pub fn restore(&mut self, players: Vec<ffi::Player>) -> &[Profile] {
        let start = self.entries.len();
        self.entries.reserve(players.len());
        for player in players {
            self.add(player.name, player.picture, player.has_id, player.id);
        }
        &self.entries[start..]
    }

    pub fn saved_players(&self) -> Vec<ffi::Player> {
        self.by_id
            .values()
            .map(|&i| {
                let profile = &self.entries[i];
                ffi::Player {
                    id: profile.id,
                    has_id: true,
                    name: profile.name.clone(),
                    picture: profile.picture.clone(),
                }
            })
            .collect()
    }

    pub fn add(&mut self, name: String, picture: String, has_id: bool, requested: u32) -> u32 {
        self.dirty = true;
        let id = if has_id && !self.by_id.contains_key(&requested) {
            requested
        } else {
            // The original allocator only increments a nonzero highest ID.
            match self.by_id.last_key_value() {
                Some((&last, _)) if last != 0 => last.wrapping_add(1),
                _ => 0,
            }
        };
        if let std::collections::btree_map::Entry::Vacant(slot) = self.by_id.entry(id) {
            slot.insert(self.entries.len());
            self.entries.push(Profile { id, name, picture });
        }
        id
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn entries(&self) -> &[Profile] {
        &self.entries
    }

    pub fn ordered(&self) -> Vec<usize> {
        self.by_id.values().copied().collect()
    }

    pub fn named(&self, name: &str) -> ffi::Lookup {
        let found = self
            .by_id
            .values()
            .map(|&i| &self.entries[i])
            .find(|p| p.name == name);
        ffi::Lookup {
            found: found.is_some(),
            id: found.map_or(0, |p| p.id),
        }
    }

    pub fn find(&self, id: u32) -> &[Profile] {
        self.by_id
            .get(&id)
            .map_or(&[], |&i| std::slice::from_ref(&self.entries[i]))
    }

    // ICU returns matching indices in ID order. Preserve the old selection
    // by display name, taking the first match if several names are equal.
    pub fn apply_filter(&mut self, indices: &[usize]) -> usize {
        let old = self
            .visible
            .get(self.selection)
            .map(|&i| self.entries[i].name.as_str());
        self.visible.clear();
        self.visible
            .extend(indices.iter().copied().filter(|&i| i < self.entries.len()));
        self.selection = old
            .filter(|s| !s.is_empty())
            .and_then(|name| {
                self.visible
                    .iter()
                    .position(|&i| self.entries[i].name == name)
            })
            .unwrap_or(0);
        self.dirty = false;
        self.selection
    }

    pub fn count(&self) -> usize {
        self.visible.len()
    }

    pub fn at(&self, position: isize) -> &[Profile] {
        if self.visible.is_empty() {
            return &[];
        }
        let pos = position.rem_euclid(self.visible.len() as isize) as usize;
        std::slice::from_ref(&self.entries[self.visible[pos]])
    }

    pub fn advance(&mut self, delta: isize) -> usize {
        if !self.visible.is_empty() {
            self.selection = (self.selection as i128 + delta as i128)
                .rem_euclid(self.visible.len() as i128) as usize;
        }
        self.selection
    }

    pub fn selection(&self) -> usize {
        self.selection
    }
}

/// Entering a score starts one countdown. Any event, even one that does
/// not edit the text, cancels automatic dismissal for the rest of the screen.
pub struct ScoreEntry {
    search: String,
    timeout: Animation,
    interacted: bool,
}

pub fn score_entry() -> Box<ScoreEntry> {
    Box::new(ScoreEntry {
        search: String::new(),
        timeout: Animation::new(0.0, 1.0),
        interacted: false,
    })
}

impl ScoreEntry {
    pub fn start(&mut self, timeout: u32) {
        self.search.clear();
        self.interacted = false;
        self.timeout.value.set(f64::from(timeout));
    }

    pub fn expired(&self) -> bool {
        self.timeout.get() == 0.0 && !self.interacted
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn edit(&mut self, text: &[u8], backspace: bool) -> bool {
        self.interacted = true;
        if backspace {
            self.search.pop().is_some()
        } else if let Ok(text) = std::str::from_utf8(text) {
            self.search.push_str(text);
            !text.is_empty()
        } else {
            false
        }
    }

    pub fn prompt(&self, empty: bool, score: bool) -> Prompt {
        match (empty, self.search.is_empty(), score) {
            (true, true, _) => Prompt::Empty,
            (true, false, _) => Prompt::NewPlayer,
            (_, _, false) => Prompt::NoScore,
            _ => Prompt::Player,
        }
    }

    pub fn navigate(&mut self, button: NavButton, empty: bool, score: bool) -> Action {
        use NavButton as B;
        self.interacted = true;
        match button {
            B::CANCEL if self.search.is_empty() => Action::Songs,
            B::CANCEL => {
                self.search.clear();
                Action::Filter
            }
            // Events may still arrive after the last score was committed.
            B::START if !score => Action::Idle,
            B::START if empty => Action::Create,
            B::START => Action::Save,
            _ if empty => Action::Idle,
            B::PAUSE => Action::Pause,
            B::LEFT | B::UP => Action::Previous,
            B::RIGHT | B::DOWN => Action::Next,
            B::MOREUP => Action::PageUp,
            B::MOREDOWN => Action::PageDown,
            _ => Action::Idle,
        }
    }

    pub fn next_score(&mut self, qualifies: bool) -> bool {
        if qualifies {
            self.search.clear();
        }
        qualifies
    }
}

pub fn avatars(position: f64, count: usize) -> Avatars {
    let mut list = Avatars::default();
    list.count = count.min(list.items.len());
    // The integer truncation happens after the subtraction in the original.
    let base = (position + 1.5) - 1.0;
    let shift = position - base;
    for (i, avatar) in list.items[..list.count].iter_mut().enumerate() {
        let offset = i as isize - 2;
        let slot = offset + 3_usize.saturating_sub(count) as isize;
        let diff = if slot == 0 {
            ((0.5 - shift.abs()) * 0.07) as f32
        } else {
            0.0
        };
        let y = 0.27 + 0.5 * diff;
        *avatar = Avatar {
            index: (base as isize).saturating_add(offset),
            x: (f64::from(-0.2_f32) + f64::from(0.17_f32) * (slot as f64 - shift)) as f32,
            bottom: y - 0.2 * diff,
            top: y + 0.2 * diff,
            size: 0.14 + diff,
        };
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::WALL;
    use NavButton as B;

    #[test]
    fn score_entry_filters_one_unicode_scalar_at_a_time() {
        let mut entry = score_entry();
        entry.start(10);
        assert_eq!(entry.prompt(true, true), Prompt::Empty);
        assert!(entry.edit("Zoë夏".as_bytes(), false));
        assert!(entry.edit(&[], true));
        assert!(!entry.edit(&[0x80], false));
        assert_eq!(entry.search(), "Zoë");
        assert_eq!(entry.prompt(true, true), Prompt::NewPlayer);
        assert_eq!(entry.navigate(B::START, true, true), Action::Create);
        assert!(entry.next_score(true));
        assert_eq!(entry.search(), "");
        assert_eq!(entry.prompt(false, true), Prompt::Player);
        assert_eq!(entry.navigate(B::START, false, true), Action::Save);
        assert!(!entry.next_score(false));
        assert_eq!(entry.prompt(false, false), Prompt::NoScore);
        assert_eq!(entry.navigate(B::START, false, false), Action::Idle);
        assert_eq!(entry.navigate(B::START, true, false), Action::Idle);
    }

    #[test]
    fn entry_timeout_cancels_on_any_event_and_restarts_on_entry() {
        WALL.set(0);
        let mut entry = score_entry();
        entry.start(2);
        WALL.set(1_000_000_000);
        assert!(!entry.expired());
        WALL.set(2_000_000_000);
        assert!(entry.expired());
        entry.start(0);
        assert!(!entry.edit(&[], false));
        assert!(!entry.expired());
        entry.start(0);
        assert_eq!(entry.navigate(B::PAUSE, true, true), Action::Idle);
        assert!(!entry.expired());
        entry.edit(b"ab", false);
        assert_eq!(entry.navigate(B::CANCEL, true, true), Action::Filter);
        assert_eq!(entry.navigate(B::CANCEL, false, true), Action::Songs);
    }

    #[test]
    fn avatar_slots_cover_negative_wrap_and_short_lists() {
        let row = avatars(-1.25, 12);
        assert_eq!(row.count, 7);
        assert_eq!(row.items[0].index, -2);
        assert_eq!(row.items[6].index, 4);
        let single = avatars(0.0, 1);
        assert_eq!(single.count, 1);
        assert_eq!(single.items[0].index, -2);
        assert_eq!(single.items[0].x, -0.115);
        assert_eq!(single.items[0].top, 0.27);
        let pair = avatars(1.0, 2);
        assert_eq!(pair.items[1].x, single.items[0].x);
        assert_eq!(avatars(0.0, 0).count, 0);
    }
}

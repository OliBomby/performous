//! Saved player profiles and the circular selection shown after a song.
//! Visible indices remain valid across insertions until the next UI update.
use crate::{animation::Animation, input::ffi::NavButton};
use ffi::{Action, Avatar, Avatars, Profile, Prompt};
use std::collections::BTreeMap;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "profiles")]
pub mod ffi {
    // SAFETY: desktop calls borrow the strings synchronously. Each search
    // owns its term and is used exclusively on the calling thread.
    unsafe extern "C++" {
        include!("scorehost.hh");
        type Resources;
        type NameSearch;
        fn search(self: &Resources, text: &str) -> Result<UniquePtr<NameSearch>>;
        fn matches(self: Pin<&mut NameSearch>, name: &str) -> Result<bool>;
        fn image(self: &Resources, name: &str, id: u32, picture: &str) -> Result<Vec<u8>>;
        fn minimum_score(self: &Resources) -> Result<u32>;
        fn number(self: &Resources, score: u32) -> Result<String>;
        fn date(self: &Resources, timestamp: i64, format: &str) -> Result<String>;
    }
    struct Lookup {
        found: bool,
        id: u32,
    }
    struct Profile {
        id: u32,
        name: String,
        picture: String,
        path: Vec<u8>,
    }

    extern "C++" {
        include!("performous-core/src/textures.rs.h");
        #[namespace = "textures"]
        type Layout = crate::textures::ffi::Layout;
        #[namespace = "textures"]
        type Uv = crate::textures::ffi::Uv;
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
        Save,
        Create,
        Pause,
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
        #[derive(ExternType)]
        type ScoreEntry;
        fn score_entry() -> Box<ScoreEntry>;
        fn start(self: &mut ScoreEntry, timeout: u32, players: &mut Profiles);
        fn expired(self: &ScoreEntry) -> bool;
        fn type_name(
            self: &mut ScoreEntry,
            players: &mut Profiles,
            resources: &Resources,
            text: &[u8],
            backspace: bool,
        );
        fn search(self: &ScoreEntry) -> &str;
        fn prompt(self: &ScoreEntry, empty: bool, score: bool) -> Prompt;
        fn control(
            self: &mut ScoreEntry,
            button: NavButton,
            players: &mut Profiles,
            resources: &Resources,
            score: bool,
        ) -> Action;
        fn place(self: &Avatar, image: &mut Layout);
        fn reflect(self: &Avatar, image: &mut Layout) -> Uv;
        fn avatars(self: &Profiles) -> Avatars;
        fn selected_id(self: &Profiles) -> Lookup;
        fn current_name(self: &Profiles) -> &str;
        fn picture(self: &Profiles, position: isize) -> &[u8];

        #[derive(ExternType)]
        type Profiles;
        fn new_profiles() -> Box<Profiles>;
        fn load(self: &mut Profiles, players: Vec<Player>, resources: &Resources) -> Result<()>;
        fn count(self: &Profiles) -> usize;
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
    pub fn load(
        &mut self,
        players: Vec<ffi::Player>,
        resources: &ffi::Resources,
    ) -> Result<(), cxx::Exception> {
        let start = self.entries.len();
        self.restore(players);
        for player in &mut self.entries[start..] {
            if !player.picture.is_empty() {
                player.path = resources.image(&player.name, player.id, &player.picture)?;
            }
        }
        self.show_all();
        Ok(())
    }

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
            self.entries.push(Profile {
                id,
                name,
                picture,
                path: Vec::new(),
            });
        }
        id
    }

    /// The resolved image path is only valid on this installation.
    /// The XML file retains the original picture name.
    pub fn resolve_picture(&mut self, id: u32, path: &[u8]) {
        if let Some(&i) = self.by_id.get(&id) {
            self.entries[i].path = path.to_vec();
        }
    }

    pub fn picture(&self, position: isize) -> &[u8] {
        self.at(position).first().map_or(&[], |p| p.path.as_slice())
    }

    pub fn current_name(&self) -> &str {
        self.visible
            .get(self.selection)
            .map_or("", |&i| self.entries[i].name.as_str())
    }

    /// The game credits the first ID with this name even if another
    /// profile with the same name was highlighted.
    pub fn selected_id(&self) -> ffi::Lookup {
        self.named(self.current_name())
    }

    pub fn avatars(&self) -> Avatars {
        avatars(self.selection as f64, self.count())
    }

    fn filter_by<E>(&mut self, mut matches: impl FnMut(&str) -> Result<bool, E>) {
        let mut visible = Vec::with_capacity(self.by_id.len());
        for &i in self.by_id.values() {
            match matches(&self.entries[i].name) {
                Ok(true) => visible.push(i),
                Ok(false) => (),
                Err(_) => return self.show_all(),
            }
        }
        self.apply_filter(&visible);
    }

    fn filter(&mut self, text: &str, resources: &ffi::Resources) {
        if text.is_empty() {
            return self.show_all();
        }
        match resources.search(text) {
            Ok(mut search) if !search.is_null() => {
                self.filter_by(|name| search.pin_mut().matches(name));
            }
            _ => self.show_all(),
        }
    }

    pub fn show_all(&mut self) {
        self.apply_filter(&self.ordered());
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

    // Restore the selection by display name, taking the first match on ties.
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
    fn clear_filter(&mut self, players: &mut Profiles) {
        if !self.search.is_empty() {
            self.search.clear();
            players.show_all();
        }
    }

    pub fn start(&mut self, timeout: u32, players: &mut Profiles) {
        self.clear_filter(players);
        self.interacted = false;
        self.timeout.value.set(f64::from(timeout));
    }

    pub fn expired(&self) -> bool {
        self.timeout.get() == 0.0 && !self.interacted
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn type_name(
        &mut self,
        players: &mut Profiles,
        resources: &ffi::Resources,
        text: &[u8],
        backspace: bool,
    ) {
        if self.edit(text, backspace) {
            players.filter(&self.search, resources);
        }
    }

    pub fn control(
        &mut self,
        button: NavButton,
        players: &mut Profiles,
        resources: &ffi::Resources,
        score: bool,
    ) -> Action {
        let action = self.navigate(button, players, score);
        if action == Action::Create {
            players.filter(&self.search, resources);
        }
        action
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

    pub fn navigate(&mut self, button: NavButton, players: &mut Profiles, score: bool) -> Action {
        use NavButton as B;
        self.interacted = true;
        let empty = players.count() == 0;
        let delta = match button {
            B::CANCEL if self.search.is_empty() => return Action::Songs,
            B::CANCEL => {
                self.clear_filter(players);
                return Action::Idle;
            }
            // Events may still arrive after the last score was committed.
            B::START if !score => return Action::Idle,
            B::START if empty => {
                players.add(self.search.clone(), String::new(), false, 0);
                return Action::Create;
            }
            B::START => return Action::Save,
            _ if empty => return Action::Idle,
            B::PAUSE => return Action::Pause,
            B::LEFT | B::UP => -1,
            B::RIGHT | B::DOWN => 1,
            B::MOREUP => -10,
            B::MOREDOWN => 10,
            _ => return Action::Idle,
        };
        players.advance(delta);
        Action::Idle
    }

    pub fn next_score(&mut self, qualifies: bool, players: &mut Profiles) -> bool {
        if qualifies {
            self.clear_filter(players);
        }
        qualifies
    }
}

impl Avatar {
    pub fn place(&self, image: &mut ffi::Layout) {
        image
            .middle(self.x)
            .bottom_at(self.bottom)
            .fit_inside(self.size, self.size);
    }

    pub fn reflect(&self, image: &mut ffi::Layout) -> ffi::Uv {
        image.top_at(self.top);
        ffi::Uv {
            left: 0.,
            top: 1.,
            right: 1.,
            bottom: 0.,
        }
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
        let mut players = new_profiles();
        entry.start(10, &mut players);
        assert_eq!(entry.prompt(true, true), Prompt::Empty);
        assert!(entry.edit("Zoë夏".as_bytes(), false));
        assert!(entry.edit(&[], true));
        assert!(!entry.edit(&[0x80], false));
        assert_eq!(entry.search(), "Zoë");
        assert_eq!(entry.prompt(true, true), Prompt::NewPlayer);
        assert_eq!(entry.navigate(B::START, &mut players, true), Action::Create);
        assert!(entry.next_score(true, &mut players));
        assert_eq!(players.current_name(), "Zoë");
        assert_eq!(entry.search(), "");
        assert_eq!(entry.prompt(false, true), Prompt::Player);
        assert_eq!(entry.navigate(B::START, &mut players, true), Action::Save);
        assert!(!entry.next_score(false, &mut players));
        assert_eq!(entry.prompt(false, false), Prompt::NoScore);
        assert_eq!(entry.navigate(B::START, &mut players, false), Action::Idle);
        players.apply_filter(&[]);
        assert_eq!(entry.navigate(B::START, &mut players, false), Action::Idle);
    }

    #[test]
    fn entry_timeout_cancels_on_any_event_and_restarts_on_entry() {
        WALL.set(0);
        let mut entry = score_entry();
        let mut players = new_profiles();
        entry.start(2, &mut players);
        WALL.set(1_000_000_000);
        assert!(!entry.expired());
        WALL.set(2_000_000_000);
        assert!(entry.expired());
        entry.start(0, &mut players);
        assert!(!entry.edit(&[], false));
        assert!(!entry.expired());
        entry.start(0, &mut players);
        assert_eq!(entry.navigate(B::PAUSE, &mut players, true), Action::Idle);
        assert!(!entry.expired());
        entry.edit(b"ab", false);
        assert_eq!(entry.navigate(B::CANCEL, &mut players, true), Action::Idle);
        assert_eq!(entry.navigate(B::CANCEL, &mut players, true), Action::Songs);
    }

    #[test]
    fn player_navigation_wraps_single_steps_and_pages() {
        let mut entry = score_entry();
        let mut players = new_profiles();
        for n in 1..=12 {
            players.add(n.to_string(), String::new(), true, n);
        }
        players.show_all();
        for (button, id) in [
            (B::LEFT, 12),
            (B::MOREDOWN, 10),
            (B::DOWN, 11),
            (B::MOREUP, 1),
            (B::RIGHT, 2),
            (B::UP, 1),
        ] {
            assert_eq!(entry.navigate(button, &mut players, true), Action::Idle);
            assert_eq!(players.selected_id().id, id);
        }
        entry.edit(b"2", false);
        players.apply_filter(&[1, 11]);
        assert_eq!(entry.navigate(B::CANCEL, &mut players, true), Action::Idle);
        assert_eq!(players.count(), 12);
        assert_eq!(players.selected_id().id, 2);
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

#[cfg(test)]
mod matching {
    use super::*;

    #[test]
    fn search_visits_names_in_id_order_and_preserves_a_matching_selection() {
        let mut players = Profiles::default();
        for (id, name) in [(12, "Ada"), (5, "Ava"), (4, "Kai")] {
            players.add(name.into(), String::new(), true, id);
        }
        players.show_all();
        players.advance(-1);
        let mut visited = Vec::new();
        players.filter_by(|name| {
            visited.push(name.to_owned());
            Ok::<_, ()>(name.starts_with('A'))
        });
        assert_eq!(visited, ["Kai", "Ava", "Ada"]);
        assert_eq!(players.count(), 2);
        assert_eq!(players.current_name(), "Ada");
        assert_eq!(players.selection(), 1);
    }

    #[test]
    fn locale_failure_restores_the_full_list_instead_of_retaining_a_partial_result() {
        let mut players = Profiles::default();
        for id in 1..=4 {
            players.add(id.to_string(), String::new(), true, id);
        }
        players.apply_filter(&[1]);
        players.filter_by(|name| match name {
            "1" => Ok(true),
            "2" => Ok(false),
            "3" => Err(()),
            _ => panic!("stop on conversion error"),
        });
        assert_eq!(players.count(), 4);
        assert_eq!(players.current_name(), "2");
    }
}

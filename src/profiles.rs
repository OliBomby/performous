//! Saved player profiles and the circular selection shown after a song.
//! Visible indices remain valid across insertions until the next UI update.
use ffi::Profile;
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

    extern "Rust" {
        type Profiles;
        fn new_profiles() -> Box<Profiles>;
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

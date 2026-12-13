//! Queue operations from the song browser, playlist menu and web server.
//! The host locks the queue and keeps song objects opaque to Rust.

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "playlist")]
pub mod ffi {
    extern "C++" {
        include!("song_fwd.hh");
        #[namespace = ""]
        type Song;
    }

    struct Entry {
        song: SharedPtr<Song>,
    }

    extern "Rust" {
        type Queue;
        fn new_queue() -> Box<Queue>;
        fn push(self: &mut Queue, song: SharedPtr<Song>);
        fn entries(self: &Queue) -> &[Entry];
        fn shuffle_range(self: &mut Queue) -> &mut [Entry];
        fn take(self: &mut Queue, index: usize) -> SharedPtr<Song>;
        fn remove(self: &mut Queue, index: usize) -> bool;
        fn swap(self: &mut Queue, from: usize, to: usize);
        fn move_song(self: &mut Queue, from: usize, to: usize);
        fn clear(self: &mut Queue);
    }
}

use cxx::SharedPtr;
use ffi::{Entry, Song};

pub struct Queue {
    songs: Vec<Entry>,
    current: SharedPtr<Song>,
}

pub fn new_queue() -> Box<Queue> {
    Box::new(Queue {
        songs: Vec::new(),
        current: SharedPtr::null(),
    })
}

impl Queue {
    pub fn push(&mut self, song: SharedPtr<Song>) {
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

    pub fn take(&mut self, index: usize) -> SharedPtr<Song> {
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

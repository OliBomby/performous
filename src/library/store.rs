//! A reload owns its cache index, independent of the last browser snapshot.
//! Only the loader accesses Refresh. The desktop holds its list lock across
//! Store calls, and its browser lock while using a published song's metadata.
use super::{
    ffi::{Cache, Cached, Entry, Event, Header, Live, Song},
    save_cache,
};
use cxx::SharedPtr;
use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicU8, Ordering};

// Only one scan can be active. A single atomic transition publishes completion
// and arms one notification, so a new scan cannot inherit an old alert.
const IDLE: u8 = 0;
const SCANNING: u8 = 1;
const FINISHED: u8 = 2;
const NOTIFIED: u8 = 3;
const CANCELLED: u8 = 4;

pub struct Progress(AtomicU8);

pub fn progress() -> Box<Progress> {
    Box::new(Progress(AtomicU8::new(IDLE)))
}

impl Progress {
    pub fn start(&self) -> bool {
        let mut state = self.0.load(Ordering::Acquire);
        while matches!(state, IDLE | FINISHED | NOTIFIED) {
            match self
                .0
                .compare_exchange(state, SCANNING, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => return true,
                Err(actual) => state = actual,
            }
        }
        false
    }
    pub fn running(&self) -> bool {
        self.0.load(Ordering::Acquire) == SCANNING
    }
    pub fn cancel(&self) {
        self.0.store(CANCELLED, Ordering::Release);
    }
    pub fn finish(&self) {
        let _ = self
            .0
            .compare_exchange(SCANNING, FINISHED, Ordering::Release, Ordering::Relaxed);
    }
    pub fn done(&self) -> bool {
        matches!(self.0.load(Ordering::Acquire), FINISHED | NOTIFIED)
    }
    pub fn take_notice(&self) -> bool {
        self.0.load(Ordering::Acquire) == FINISHED
            && self
                .0
                .compare_exchange(FINISHED, NOTIFIED, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
    }
}

pub struct Refresh {
    previous: HashMap<Vec<u8>, Cached>,
    headers: Vec<Header>,
}

pub fn refresh(capacity: usize) -> Box<Refresh> {
    Box::new(Refresh {
        previous: HashMap::with_capacity(capacity),
        headers: Vec::with_capacity(capacity),
    })
}

impl Refresh {
    pub fn remember(&mut self, header: Header, random_index: i32) {
        // The last occurrence wins. The native RNG still advances once for
        // every cache entry, including duplicates and stale entries.
        self.previous.insert(
            header.filename.as_bytes().to_vec(),
            Cached {
                header,
                random_index,
                live: SharedPtr::null(),
            },
        );
    }

    pub fn lookup(&self, filename: &[u8]) -> Option<&Cached> {
        self.previous.get(filename)
    }

    pub fn capture(&mut self, header: Header) {
        self.headers.push(header);
    }

    pub fn save(&mut self, path: &str, state: &Progress) -> io::Result<()> {
        if state.running() {
            save_cache(path, std::mem::take(&mut self.headers))?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Store {
    songs: Vec<Live>,
    changed: bool,
}

pub fn store() -> Box<Store> {
    Box::default()
}

impl Store {
    pub fn clear(&mut self) {
        self.songs.clear();
        self.changed = true;
    }
    pub fn publish(&mut self, song: SharedPtr<Song>) {
        if !song.is_null() {
            self.songs.push(Live { song });
            self.changed = true;
        }
    }
    pub fn changed(&self) -> bool {
        self.changed
    }
    pub fn count(&self) -> usize {
        self.songs.len()
    }
    pub fn snapshot(&self) -> Vec<Live> {
        self.songs.clone()
    }
    pub fn read_changes(&mut self) -> Vec<Live> {
        self.changed = false;
        self.snapshot()
    }
}

impl Progress {
    pub fn index_cache(&self, cache: Cache, mut random: impl FnMut() -> i32) -> Box<Refresh> {
        let mut index = refresh(cache.songs.len());
        for header in cache.songs {
            if !self.running() {
                break;
            }
            index.remember(header, random());
        }
        index
    }

    pub(super) fn begin_refresh(&self, cache: Cache) -> Box<Refresh> {
        self.index_cache(cache, super::ffi::song_random_index)
    }
}

impl Refresh {
    /// Match each chart before publishing its live object. A repeated root
    /// sees the same cached object but still contributes a row to the output.
    pub fn walk(
        &mut self,
        root: &[u8],
        progress: &Progress,
        mut visit: impl FnMut(&Entry, Option<&mut Cached>, &mut Vec<Header>) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut files = super::scan(root)?;
        while progress.running() {
            let entry = files.step();
            let cached = match entry.event {
                Event::Done => break,
                Event::Continue => continue,
                Event::File => self.previous.get_mut(&entry.path),
                _ => None,
            };
            visit(&entry, cached, &mut self.headers)?;
        }
        Ok(())
    }

    pub(super) fn visit_folder(
        &mut self,
        root: &[u8],
        progress: &Progress,
        mut visitor: std::pin::Pin<&mut super::ffi::Visitor>,
    ) -> io::Result<()> {
        self.walk(root, progress, |entry, cached, headers| {
            visitor
                .as_mut()
                .visit(entry, cached.map_or(&mut [], std::slice::from_mut), headers)
                .map_err(io::Error::other)
        })
    }
}

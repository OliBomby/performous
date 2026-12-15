//! A reload owns its cache index, independent of the last browser snapshot.
//! Only the loader accesses Refresh. The desktop holds its list lock across
//! Store calls, and its browser lock while using a published song's metadata.
use super::{
    Entry, Event,
    ffi::{Cache, Cached, Chart, Header, Live},
    save_cache,
};
use crate::{assets::ffi::Name, settings::ffi::Field};
use cxx::SharedPtr;
use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

// Only one scan can be active. A single atomic transition publishes completion
// and arms one notification, so a new scan cannot inherit an old alert.
const IDLE: u8 = 0;
const SCANNING: u8 = 1;
const FINISHED: u8 = 2;
const NOTIFIED: u8 = 3;
const CANCELLED: u8 = 4;

pub struct Progress(Arc<AtomicU8>);

pub fn progress() -> Box<Progress> {
    Box::new(Progress(Arc::new(AtomicU8::new(IDLE))))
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

/// The desktop moves this value into the loading thread. Dropping it
/// also completes the attempt if thread creation fails or the worker exits
/// early. A rejected request never owns the active scan's completion.
pub struct Reload {
    pub(super) state: Option<Progress>,
    pub(super) folders: Vec<Name>,
}

impl Progress {
    pub fn begin(&self, system: &[Field], user: &[Field]) -> Box<Reload> {
        let state = self.start().then(|| Progress(Arc::clone(&self.0)));
        let mut request = Box::new(Reload {
            state,
            folders: Vec::new(),
        });
        if request.accepted() {
            request.folders = system
                .iter()
                .chain(user)
                .map(|field| Name {
                    bytes: field.bytes.clone(),
                })
                .collect();
        }
        request
    }
}

impl Reload {
    pub fn accepted(&self) -> bool {
        self.state.is_some()
    }
}

impl Drop for Reload {
    fn drop(&mut self) {
        if let Some(state) = &self.state {
            state.finish();
        }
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

    pub fn save(&mut self, path: impl AsRef<std::path::Path>, state: &Progress) -> io::Result<()> {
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
    pub fn publish(&mut self, song: SharedPtr<Chart>) {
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
}

#[cfg(test)]
mod reload_tests {
    use super::*;

    #[test]
    fn loader_owns_both_lists_and_rejected_reloads_cannot_finish_the_active_one() {
        let state = progress();
        let system = [Field {
            bytes: b"DATADIR/songs".to_vec(),
        }];
        let mut user = [
            Field {
                bytes: b"/songs".to_vec(),
            },
            Field {
                bytes: b"/songs".to_vec(),
            },
        ];
        let request = state.begin(&system, &user);
        user[0].bytes.clear();
        assert!(request.accepted());
        assert_eq!(
            request
                .folders
                .iter()
                .map(|name| name.bytes.as_slice())
                .collect::<Vec<_>>(),
            [b"DATADIR/songs".as_slice(), b"/songs", b"/songs"]
        );
        assert!(!state.begin(&[], &[]).accepted());
        assert!(state.running());
        assert!(!state.take_notice());
        std::thread::spawn(move || drop(request)).join().unwrap();
        assert!(state.done());
        assert!(state.take_notice());
        assert!(!state.take_notice());
    }

    #[test]
    fn failed_thread_start_releases_the_scan_and_shutdown_suppresses_completion() {
        let state = progress();
        let first = state.begin(&[], &[]);
        assert!(first.accepted());
        drop(first);
        let second = state.begin(&[], &[]);
        assert!(second.accepted());
        state.cancel();
        drop(second);
        assert!(!state.done());
        assert!(!state.take_notice());
        assert!(!state.begin(&[], &[]).accepted());
    }
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;
    #[test]
    fn published_charts_keep_identity_and_survive_a_rescan() {
        let mut store = Store::default();
        let chart = SharedPtr::new(crate::library::empty_chart(42));
        store.publish(chart.clone());
        store.publish(chart);
        let rows = store.read_changes();
        store.clear();
        assert_eq!(rows.len(), 2);
        assert!(std::ptr::eq(
            rows[0].song.as_ref().unwrap(),
            rows[1].song.as_ref().unwrap()
        ));
        assert_eq!(rows[0].song.random_index, 42);
    }
}

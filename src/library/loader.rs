//! Only the loading thread owns the cache index. The UI can retain live songs
//! from an earlier scan until it is ready to switch to the new snapshot.
use super::{
    Progress,
    ffi::{Cached, Entry, Header, Visitor, song_random_index},
    native_path, read_cache,
};
use crate::{
    assets::ffi::Name,
    logging::{
        ffi::{Level, System},
        record,
    },
    profiler::ffi::Profile,
};
use std::{io, path::Path, pin::Pin, time::Instant};

trait Host {
    fn display_path(&self, path: &[u8]) -> io::Result<Vec<u8>>;
    fn visit(
        &mut self,
        root: &[u8],
        entry: &Entry,
        cached: Option<&mut Cached>,
        headers: &mut Vec<Header>,
    ) -> io::Result<bool>;
    fn export_list(&mut self) -> io::Result<()>;
}

impl Host for Pin<&mut Visitor> {
    fn display_path(&self, path: &[u8]) -> io::Result<Vec<u8>> {
        self.as_ref()
            .get_ref()
            .display_path(path)
            .map_err(io::Error::other)
    }

    fn visit(
        &mut self,
        root: &[u8],
        entry: &Entry,
        cached: Option<&mut Cached>,
        headers: &mut Vec<Header>,
    ) -> io::Result<bool> {
        self.as_mut()
            .visit(
                root,
                entry,
                cached.map_or(&mut [], std::slice::from_mut),
                headers,
            )
            .map_err(io::Error::other)
    }

    fn export_list(&mut self) -> io::Result<()> {
        self.as_mut().export_list().map_err(io::Error::other)
    }
}

// Directory names in log messages can contain non-UTF-8 bytes.
fn report(system: System, level: Level, prefix: &str, path: &[u8], suffix: &str) {
    record(
        system,
        level,
        &[prefix.as_bytes(), path, suffix.as_bytes()].concat(),
    );
}

impl Progress {
    pub(super) fn reload(
        &self,
        cache: &[u8],
        folders: &[Name],
        mut visitor: Pin<&mut Visitor>,
    ) -> io::Result<()> {
        self.load(
            native_path(cache)?,
            folders,
            &mut visitor,
            song_random_index,
        )
    }

    fn load(
        &self,
        cache: &Path,
        folders: &[Name],
        host: &mut impl Host,
        random: impl FnMut() -> i32,
    ) -> io::Result<()> {
        const NEXT_LINE: &str = "\n             └---";
        record(
            System::SONGCACHE,
            Level::Notice,
            b"Reading song cache file...",
        );
        let start = Instant::now();
        let mut profile = Profile::default();
        let cache_name = || host.display_path(cache.as_os_str().as_encoded_bytes());
        let data = match read_cache(cache) {
            Ok(data) => {
                if data.skipped != 0 {
                    report(
                        System::SONGCACHE,
                        Level::Warning,
                        &format!("Ignoring {} invalid entries in ", data.skipped),
                        &cache_name()?,
                        "",
                    );
                }
                data
            }
            Err(error) => {
                report(
                    System::SONGCACHE,
                    Level::Warning,
                    "Cannot read ",
                    &cache_name()?,
                    &format!(". Rebuilding cache: {error}"),
                );
                Default::default()
            }
        };
        let mut index = self.index_cache(data, random);
        profile.checkpoint("load-cache", start.elapsed().as_nanos() as i64);
        record(System::SONGCACHE, Level::Notice, b"Finished reading the song cache. Will now check songs on disk to update it if necessary.");

        let mut total = 0usize;
        for folder in folders {
            if !self.running() {
                break;
            }
            let root = &folder.bytes;
            let name = host.display_path(root)?;
            let mut count = 0usize;
            let result = match native_path(root)?.metadata() {
                Ok(meta) if meta.is_dir() => index.walk(root, self, |entry, cached, rows| {
                    count += usize::from(host.visit(root, entry, cached, rows)?);
                    Ok(())
                }),
                Err(error)
                    if !matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                    ) =>
                {
                    Err(error)
                }
                _ => {
                    report(
                        System::SONGS,
                        Level::Info,
                        "Not scanning directory=",
                        &name,
                        " (no such directory).",
                    );
                    continue;
                }
            };
            total += count;
            if let Err(error) = result {
                report(
                    System::SONGS,
                    Level::Error,
                    "Scanning directory=",
                    &name,
                    &format!(".{NEXT_LINE}Error scanning folder. Exception={error}"),
                );
            } else if count > 0 && self.running() {
                report(
                    System::SONGS,
                    Level::Info,
                    "Scanning directory=",
                    &name,
                    &format!(".{NEXT_LINE}Loaded {count} songs."),
                );
            }
        }
        profile.checkpoint("build-list", start.elapsed().as_nanos() as i64);

        // A cancelled scan cannot replace the previous complete cache.
        let result = if self.running() {
            host.export_list().and_then(|()| {
                record(
                    System::SONGS,
                    Level::Notice,
                    format!("Done. Loaded {total} songs.").as_bytes(),
                );
                index.save(cache, self)?;
                record(System::SONGS, Level::Notice, b"Done updating cache.");
                Ok(())
            })
        } else {
            Ok(())
        };
        record(
            System::PROFILER,
            Level::Debug,
            profile.report("songloader").as_bytes(),
        );
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::roots,
        library::{ffi::Event, progress},
    };
    use std::{fs, path::PathBuf};

    struct Reader<'a> {
        state: &'a Progress,
        stop: bool,
        rows: usize,
        exported: bool,
    }

    impl Host for Reader<'_> {
        fn display_path(&self, root: &[u8]) -> io::Result<Vec<u8>> {
            Ok(root.to_vec())
        }

        fn visit(
            &mut self,
            _root: &[u8],
            entry: &Entry,
            cached: Option<&mut Cached>,
            headers: &mut Vec<Header>,
        ) -> io::Result<bool> {
            assert_eq!(entry.event, Event::File);
            self.rows += 1;
            if self.stop {
                assert_eq!(cached.unwrap().random_index, 7);
                self.state.cancel();
            } else {
                assert!(cached.is_none());
            }
            headers.push(Header {
                filename: String::from_utf8(entry.path.clone()).unwrap(),
                ..Header::default()
            });
            Ok(true)
        }

        fn export_list(&mut self) -> io::Result<()> {
            self.exported = true;
            Ok(())
        }
    }

    #[test]
    fn rebuilds_corrupt_cache_then_preserves_it_on_cancelled_rescan() {
        let root = std::env::temp_dir().join(format!("performous-refresh-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        struct Clean(PathBuf);
        impl Drop for Clean {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _dir = Clean(root.clone());
        fs::write(root.join("song.txt"), "").unwrap();
        let cache = root.join("songs.json");
        fs::write(&cache, "[invalid").unwrap();
        let paths = roots(
            root.as_os_str().as_encoded_bytes(),
            vec![root.clone().into()],
        )
        .unwrap();
        let folders = paths
            .song_folders(
                &[root.join("missing").into(), PathBuf::from("DATADIR").into()],
                &[PathBuf::from("~").into()],
            )
            .unwrap();
        let state = progress();
        for stop in [false, true] {
            assert!(state.start());
            let mut reader = Reader {
                state: &state,
                stop,
                rows: 0,
                exported: false,
            };
            state.load(&cache, &folders, &mut reader, || 7).unwrap();
            state.finish();
            assert_eq!(reader.rows, if stop { 1 } else { 2 });
            assert_eq!(reader.exported, !stop);
            assert_eq!(state.take_notice(), !stop);
            assert_eq!(read_cache(&cache).unwrap().songs.len(), 2);
        }
    }
}

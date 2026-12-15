//! Installation paths are fixed before logging starts. Resource directories
//! can change after configuration is read. Hold a snapshot only for one
//! operation, without locking out path changes during directory walks.
use super::{Backgrounds, Lookup, Name, Roots, backgrounds, ffi::SystemPaths, roots, system_paths};
use std::io;
use std::sync::{Arc, OnceLock, RwLock};

pub struct Installation {
    paths: SystemPaths,
    active: RwLock<Arc<Roots>>,
}

static INSTALLATION: OnceLock<Installation> = OnceLock::new();

pub fn bootstrap(shared: &str, locale: &str, roaming: &[u8]) -> io::Result<bool> {
    if INSTALLATION.get().is_some() {
        return Ok(false);
    }
    let app = Installation::new(system_paths(shared, locale, roaming)?)?;
    Ok(INSTALLATION.set(app).is_ok())
}

pub fn installation() -> io::Result<&'static Installation> {
    INSTALLATION
        .get()
        .ok_or_else(|| io::Error::other("Performous data paths have not been initialized."))
}

// Early diagnostics can format paths before bootstrap.
pub fn locations() -> &'static SystemPaths {
    static EMPTY: OnceLock<SystemPaths> = OnceLock::new();
    INSTALLATION
        .get()
        .map_or_else(|| EMPTY.get_or_init(SystemPaths::default), |app| &app.paths)
}

impl Installation {
    fn new(paths: SystemPaths) -> io::Result<Self> {
        let initial = roots(&paths.home.bytes, Vec::new())?;
        Ok(Self {
            paths,
            active: RwLock::new(Arc::new(initial)),
        })
    }

    fn snapshot(&self) -> Arc<Roots> {
        Arc::clone(&self.active.read().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn candidates(&self, extra: Vec<Name>) -> io::Result<Vec<Name>> {
        self.snapshot()
            .directories(&self.paths.data.bytes, &self.paths.share.bytes, extra)
    }

    pub fn refresh(&self, extra: Vec<Name>) -> io::Result<Vec<Name>> {
        let ordered = super::resolve_roots(self.candidates(extra)?)?;
        self.publish(&ordered)?;
        Ok(ordered)
    }

    pub fn publish(&self, directories: impl AsRef<[Name]>) -> io::Result<()> {
        let next = roots(&self.paths.home.bytes, directories)?;
        *self.active.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(next);
        Ok(())
    }

    pub fn lookup(&self, theme: &str, file: &[u8]) -> io::Result<Lookup> {
        self.snapshot().lookup(theme, file)
    }

    pub fn files(&self, theme: &str, directory: &[u8]) -> io::Result<Vec<Name>> {
        self.snapshot().files(theme, directory)
    }

    pub fn themes(&self) -> io::Result<Vec<Name>> {
        self.snapshot().themes()
    }

    pub fn song_folders(&self, system: &[Name], user: &[Name]) -> io::Result<Vec<Name>> {
        self.snapshot().song_folders(system, user)
    }

    pub fn backgrounds(&self) -> io::Result<Box<Backgrounds>> {
        backgrounds(&self.snapshot())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn name(s: &str) -> Name {
        PathBuf::from(s).into()
    }

    #[test]
    fn held_snapshot_stays_valid_while_new_paths_are_published() {
        let search = Installation::new(SystemPaths {
            home: name("home"),
            data: name("data"),
            share: name("share"),
            ..Default::default()
        })
        .unwrap();
        search.publish(vec![name("old"), name("extra")]).unwrap();
        let held = search.snapshot();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let dirs = search.candidates(vec![name("DATADIR/new")]).unwrap();
                assert_eq!(&dirs[..2], &[name("data"), name("share")]);
                assert_eq!(
                    &dirs[dirs.len() - 2..],
                    &[
                        PathBuf::from("old").join("new").into(),
                        PathBuf::from("extra").join("new").into(),
                    ]
                );
                search.publish(vec![name("new")]).unwrap();
            });
        });
        assert_eq!(
            held.directories,
            [PathBuf::from("old"), PathBuf::from("extra")]
        );
        assert_eq!(search.snapshot().directories, [PathBuf::from("new")]);
        assert_eq!(search.snapshot().home, PathBuf::from("home"));
    }
}

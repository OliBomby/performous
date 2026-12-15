//! Share parent directory resolution across a single search or file-time
//! sort. Never cache resolved paths across changes to the library.
use super::{Name, path};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

pub struct LogPaths {
    base: PathBuf,
    parents: HashMap<PathBuf, PathBuf>,
}

pub fn log_paths(base: &[u8]) -> io::Result<Box<LogPaths>> {
    Ok(Box::new(LogPaths {
        base: path(base)?,
        parents: HashMap::new(),
    }))
}

impl LogPaths {
    pub(crate) fn label(&mut self, directory: &[u8]) -> io::Result<Vec<u8>> {
        let mut label = self.folder(directory);
        if label.bytes.is_empty() {
            label = super::display_path(directory, self.base.as_os_str().as_encoded_bytes())?;
        }
        super::narrow(label)
    }

    /// Missing directories and symlink leaves need full path resolution.
    pub fn folder(&mut self, directory: &[u8]) -> Name {
        path(directory)
            .ok()
            .and_then(|dir| self.resolve(&dir))
            .map(Name::from)
            .unwrap_or_default()
    }

    fn resolve(&mut self, dir: &Path) -> Option<PathBuf> {
        let parent = dir.parent()?;
        let leaf = dir.file_name()?;
        if parent.as_os_str().is_empty() || self.base.as_os_str().is_empty() {
            return None;
        }
        // Check the final component without following a possible link. A
        // trailing slash or dot can force traversal even with symlink_metadata.
        if !dir
            .as_os_str()
            .as_encoded_bytes()
            .ends_with(leaf.as_encoded_bytes())
            || dir.symlink_metadata().ok()?.is_symlink()
        {
            return None;
        }
        if !self.parents.contains_key(parent) {
            self.parents
                .insert(parent.into(), dunce::canonicalize(parent).ok()?);
        }
        let target = self.parents.get(parent)?.join(leaf);
        if target != self.base && target.starts_with(&self.base) {
            Some(target.strip_prefix(self.base.parent()?).ok()?.into())
        } else {
            Some(target)
        }
    }
}

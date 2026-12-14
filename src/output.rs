//! Publish complete files by renaming a sibling temporary file.
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

pub(crate) fn replace_file(
    dest: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    replace(dest, true, write)
}

// Cached data can always be regenerated. Avoid waiting for a disk sync per texture.
pub(crate) fn replace_cache(
    dest: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    replace(dest, false, write)
}

fn replace(
    dest: &Path,
    sync: bool,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut temp = dest.as_os_str().to_os_string();
    temp.push(format!(".{}.tmp", std::process::id()));
    let file = File::create_new(&temp)?;
    let result = (|| {
        let mut out = BufWriter::new(file);
        write(&mut out)?;
        out.flush()?;
        if sync {
            out.get_ref().sync_all()?;
        }
        drop(out);
        fs::rename(&temp, dest)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

/// Reserve the lowest free number without racing another instance of the game.
pub(crate) fn numbered(
    directory: &Path,
    name: impl Fn(u32) -> String,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<std::path::PathBuf> {
    for index in 1..=u32::MAX {
        let filename = directory.join(name(index));
        let file = match File::create_new(&filename) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        let mut out = BufWriter::new(file);
        let result = write(&mut out).and_then(|()| out.flush());
        drop(out);
        if result.is_err() {
            let _ = fs::remove_file(&filename);
        }
        return result.map(|()| filename);
    }
    Err(io::Error::other("No available filename"))
}

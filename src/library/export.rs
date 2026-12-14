//! --songlist exports the artist-sorted rows supplied by the ICU adapter.
use super::{
    ffi::{CoverError, ExportSong},
    path,
};
use crate::output::replace_file;
use crate::xml::escape;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

fn cover_link(target: &Path, index: usize) -> io::Result<Option<String>> {
    if !target.exists() {
        return Ok(None);
    }
    // Keep the relative link location and .jpg suffix used by existing exports.
    let link = format!("covers/{index:04}.jpg");
    if Path::new(&link).is_symlink() {
        fs::remove_file(&link)?;
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, &link)?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(target, &link)?;
    Ok(Some(link))
}

fn element(out: &mut impl Write, indent: &str, name: &str, text: &str) -> io::Result<()> {
    write!(out, "{indent}<{name}>")?;
    escape(out, text, false)?;
    writeln!(out, "</{name}>")
}

pub fn export_songs(folder: &[u8], songs: &[ExportSong]) -> io::Result<Vec<CoverError>> {
    let dir = path(folder)?;
    fs::create_dir_all(dir.join("covers"))?;
    let file = dir.join("songlist.xml");
    let mut errors = Vec::new();
    replace_file(&file, |out| {
        writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>")?;
        if songs.is_empty() {
            return writeln!(out, "<songlist size=\"0\"/>");
        }
        writeln!(out, "<songlist size=\"{}\">", songs.len())?;
        for (index, song) in songs.iter().enumerate() {
            writeln!(out, "  <song num=\"{}\">\n    <collate>", index + 1)?;
            element(out, "      ", "artist", &song.artist_key)?;
            element(out, "      ", "title", &song.title_key)?;
            writeln!(out, "    </collate>")?;
            element(out, "    ", "artist", &song.artist)?;
            element(out, "    ", "title", &song.title)?;
            if !song.cover.is_empty() {
                match path(&song.cover).and_then(|target| cover_link(&target, index + 1)) {
                    Ok(Some(link)) => element(out, "    ", "cover", &link)?,
                    Ok(None) => {}
                    Err(e) => errors.push(CoverError {
                        index,
                        message: e.to_string(),
                    }),
                }
            }
            writeln!(out, "  </song>")?;
        }
        writeln!(out, "</songlist>")
    })?;
    Ok(errors)
}

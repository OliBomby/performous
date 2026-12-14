//! Shared XML input, libxml-compatible escaping, and replacement on successful write.
use crate::library::path;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};

pub fn read_xml(filename: &[u8]) -> io::Result<Vec<u8>> {
    let path = path(filename)?;
    if !path.is_file() {
        return Err(io::Error::other("Expected a regular XML file"));
    }
    fs::read(path)
}

// Match libxml's UTF-8 output, including whitespace references in attributes.
pub(crate) fn escape(out: &mut impl Write, text: &str, attribute: bool) -> io::Result<()> {
    let mut start = 0;
    for (index, byte) in text.bytes().enumerate() {
        let entity = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' if attribute => "&quot;",
            b'\r' => "&#13;",
            b'\t' if attribute => "&#9;",
            b'\n' if attribute => "&#10;",
            b'\t' | b'\n' => continue,
            0..=31 => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid XML control character",
                ));
            }
            _ => continue,
        };
        out.write_all(&text.as_bytes()[start..index])?;
        out.write_all(entity.as_bytes())?;
        start = index + 1;
    }
    out.write_all(&text.as_bytes()[start..])
}

pub(crate) fn replace(
    filename: &[u8],
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    let dest = path(filename)?;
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
        out.get_ref().sync_all()?;
        drop(out);
        fs::rename(&temp, dest)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

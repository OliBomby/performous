//! Shared XML input and libxml-compatible escaping.
use crate::library::path;
use std::fs;
use std::io::{self, Write};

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

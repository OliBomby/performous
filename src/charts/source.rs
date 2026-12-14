//! Read through a bounded stream even if a chart grows while being scanned.
use super::{ffi::Format, is_ini};
use crate::library::path;
use std::fs::File;
use std::io::Read;

pub fn read_chart(filename: &[u8]) -> Result<Vec<u8>, &'static str> {
    const OPEN: &str = "Could not open song file";
    const SIZE: &str = "Does not look like a song file (wrong size)";
    const MAX: u64 = 100_000;
    let name = path(filename).map_err(|_| OPEN)?;
    // A named pipe with a .txt suffix must not stall the scanner.
    if !name.is_file() {
        return Err(OPEN);
    }
    let file = File::open(name).map_err(|_| OPEN)?;
    let len = file.metadata().map_err(|_| OPEN)?.len();
    if len > MAX {
        return Err(SIZE);
    }
    let mut bytes = Vec::with_capacity(len as usize + 1);
    file.take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| OPEN)?;
    if !(10..=MAX as usize).contains(&bytes.len()) {
        return Err(SIZE);
    }
    Ok(bytes)
}

pub fn format(raw: &[u8], text: &str) -> Result<Format, &'static str> {
    if text
        .bytes()
        .take(32)
        .any(|b| b < 32 && !matches!(b, b'\t'..=b'\r'))
    {
        return Err("Does not look like a song file (binary)");
    }
    if raw.starts_with(b"<?") {
        return Ok(Format::Xml);
    }
    if matches!(text.as_bytes(), [b'#', b'A'..=b'Z', ..]) {
        // A semicolon before the first newline takes precedence over TXT.
        return Ok(
            if text.split('\n').next().is_some_and(|s| s.contains(';')) {
                Format::Sm
            } else {
                Format::Txt
            },
        );
    }
    if is_ini(text) {
        return Ok(Format::Ini);
    }
    Err("Does not look like a song file (wrong header)")
}

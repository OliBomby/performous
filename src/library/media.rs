//! Companion-file lookup in the same order as the desktop parser.
use super::ffi::{Asset, Discovery, MediaPath};
use super::scan::path;
use std::fs;
use std::io;
use std::path::PathBuf;

const AUDIO: &[&str] = &["mp3", "m4a", "ogg", "opus", "aac"];
const PICTURES: &[&str] = &["png", "jpeg", "jpg", "webp", "svg"];
const MOVIES: &[&str] = &[
    "avi", "mpg", "mpeg", "flv", "mov", "mp4", "mkv", "m4v", "webm",
];

// Repeated fields are deliberate. A more specific rule gets first pick of
// the available files, and explicit paths are retired at their own turn.
enum Pattern {
    Image(&'static [&'static str]),
    Audio(&'static [&'static str]),
    Midi(bool),
    Video,
}
use Pattern::*;

const MATCHES: &[(usize, Pattern)] = &[
    (
        0,
        Image(&["cover", "album", "label", "banner", "bn", "[co]"]),
    ),
    (1, Image(&["background", "bg", "[bg]"])),
    (0, Image(&[])),
    (1, Image(&[])),
    (2, Video),
    (3, Midi(true)),
    (3, Midi(false)),
    (4, Audio(&["preview"])),
    (5, Audio(&["guitar"])),
    (6, Audio(&["bass", "rhythm"])),
    (7, Audio(&["drums", "drums_1"])),
    (8, Audio(&["drums_2"])),
    (9, Audio(&["drums_3"])),
    (10, Audio(&["drums_4"])),
    (11, Audio(&["keyboard", "keys"])),
    (12, Audio(&["guitar_coop"])),
    (13, Audio(&["guitar_rhythm"])),
    (14, Audio(&["vocals_1"])),
    (14, Audio(&["vocals"])),
    (15, Audio(&["vocals_2"])),
    (16, Audio(&["song", "songs"])),
    (16, Audio(&[])),
];

struct Candidate {
    file: PathBuf,
    name: Vec<u8>,
}

impl Candidate {
    fn matches(&self, pattern: &Pattern) -> bool {
        let Some(dot) = self.name.iter().rposition(|&b| b == b'.') else {
            return false;
        };
        let stem = &self.name[..dot];
        let ext = &self.name[dot + 1..];
        let has_extension = |list: &[&str]| list.iter().any(|e| ext == e.as_bytes());
        match pattern {
            Image(names) => {
                has_extension(PICTURES)
                    && (names.is_empty() || names.iter().any(|n| stem.ends_with(n.as_bytes())))
            }
            Audio(names) => {
                has_extension(AUDIO)
                    && (names.is_empty() || names.iter().any(|n| stem == n.as_bytes()))
            }
            Midi(notes) => ext == b"mid" && (!notes || stem == b"notes"),
            Video => has_extension(MOVIES),
        }
    }
}

pub fn discover(root: &[u8], fields: &[MediaPath<'_>]) -> io::Result<Discovery> {
    if fields.len() != 17 {
        return Err(io::Error::other("Invalid media field count"));
    }
    let mut result = Discovery::default();
    let mut chosen: Vec<_> = fields
        .iter()
        .map(|field| path(field.bytes))
        .collect::<io::Result<_>>()?;
    for &(slot, _) in MATCHES {
        let file = &chosen[slot];
        if file.as_os_str().is_empty() {
            result.scanned = true;
        } else if !file.is_file() {
            result.scanned = true;
            result.missing.push(slot);
        }
    }
    if !result.scanned {
        return Ok(result);
    }

    let mut files = fs::read_dir(path(root)?)?
        .map(|entry| {
            let entry = entry?;
            Ok(Candidate {
                file: entry.path(),
                name: entry.file_name().as_encoded_bytes().to_ascii_lowercase(),
            })
        })
        .collect::<io::Result<Vec<_>>>()?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        files.sort_unstable_by(|a, b| {
            a.file
                .as_os_str()
                .encode_wide()
                .cmp(b.file.as_os_str().encode_wide())
        });
    }
    #[cfg(not(windows))]
    files.sort_unstable_by(|a, b| a.file.cmp(&b.file));
    for (slot, rule) in MATCHES {
        let field = &mut chosen[*slot];
        if field.as_os_str().is_empty() {
            // The original loop overwrites on every match, so the last
            // matching basename wins and earlier ones remain available.
            if let Some(i) = files.iter().rposition(|file| file.matches(rule)) {
                *field = files.remove(i).file;
                result.found.push(Asset {
                    slot: *slot,
                    file: field.as_os_str().as_encoded_bytes().to_vec(),
                });
            }
        } else if let Some(i) = files.iter().position(|f| f.file == *field) {
            files.remove(i);
        }
    }
    Ok(result)
}

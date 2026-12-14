//! Standard MIDI files used by Frets on Fire and Rock Band charts.
//! Text stays in its original encoding until the desktop charset detector runs.
use std::collections::BTreeMap;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "midi")]
pub mod ffi {
    #[derive(Default)]
    struct File {
        format: u16,
        division: u16,
        ts_last: u32,
        tempochanges: Vec<Tempo>,
        tracks: Vec<Track>,
        sections: Vec<Section>,
        has_bre: bool,
    }

    struct Tempo {
        tick: u32,
        value: u32,
        // Accumulated microseconds times division, before integer rounding.
        elapsed: u64,
    }

    struct Section {
        name: Vec<u8>,
        begin: f64,
    }

    struct Track {
        name: String,
        vocal: bool,
        lanes: Vec<Lane>,
        lyrics: Vec<Lyric>,
    }

    struct Lane {
        pitch: u8,
        notes: Vec<Note>,
    }

    struct Note {
        begin: u32,
        end: u32,
    }

    struct Lyric {
        text: Vec<u8>,
        pitch: u8,
        begin: u32,
        end: u32,
    }

    extern "C++" {
        include!("performous-core/src/charts.rs.h");
        #[namespace = "charts"]
        type Voice = crate::charts::ffi::Voice;
    }

    extern "Rust" {
        fn parse(data: &[u8]) -> Result<File>;
        fn seconds(self: &File, tick: u32) -> f64;
        fn voice(self: &File, track: &Track, text: Vec<String>, start: f64) -> Result<Voice>;
    }
}

use crate::charts::ffi::{Syllable, Voice};
use ffi::{File, Lane, Lyric, Note, Section, Tempo, Track};

const DEFAULT_TEMPO: u32 = 500_000;
type Parsed<T> = Result<T, &'static str>;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Parsed<&'a [u8]> {
        let (head, rest) = self
            .0
            .split_at_checked(n)
            .ok_or("Read past the end of RIFF chunk")?;
        self.0 = rest;
        Ok(head)
    }
    fn bytes<const N: usize>(&mut self) -> Parsed<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| "Truncated MIDI event")
    }
    fn byte(&mut self) -> Parsed<u8> {
        Ok(self.bytes::<1>()?[0])
    }
    fn word(&mut self) -> Parsed<u16> {
        Ok(u16::from_be_bytes(self.bytes()?))
    }

    fn chunk(&mut self, name: &[u8; 4]) -> Parsed<Reader<'a>> {
        let id = self.take(4)?;
        if !id.iter().all(u8::is_ascii_alphabetic) {
            return Err("Invalid RIFF chunk name");
        }
        if id != name {
            return Err(if name == b"MThd" {
                "Header not found"
            } else {
                "Chunk MTrk not found"
            });
        }
        let length = u32::from_be_bytes(self.bytes()?);
        Ok(Reader(self.take(length as usize)?))
    }

    fn varlen(&mut self) -> Parsed<u32> {
        let mut value = 0;
        for _ in 0..4 {
            let b = self.byte()?;
            value = (value << 7) | u32::from(b & 0x7f);
            if b < 0x80 {
                return Ok(value);
            }
        }
        Err("Too long varlen sequence")
    }
    fn payload(&mut self) -> Parsed<&'a [u8]> {
        let n = self.varlen()?;
        self.take(n as usize)
    }
}

pub fn parse(data: &[u8]) -> Parsed<File> {
    let mut stream = Reader(data);
    let mut header = stream.chunk(b"MThd")?;
    let format = header.word()?;
    if format > 1 {
        return Err("Unsupported MIDI format (only 0 and 1 are supported)");
    }
    let count = header.word()?;
    if (format == 0 && count != 1) || (format == 1 && count < 2) {
        return Err("Invalid number of tracks");
    }
    let division = header.word()?;
    if division & 0x8000 != 0 {
        return Err("SMPTE type divisions not supported");
    }
    if division == 0 {
        return Err("Invalid MIDI division (zero ticks per quarter note)");
    }
    let mut file = File {
        format,
        division,
        ..Default::default()
    };
    let mut lyric = Vec::new();
    for index in 0..count {
        let mut track = file.read_track(stream.chunk(b"MTrk")?, &mut lyric)?;
        if index == 0 && format == 1 {
            continue;
        } // control track
        if track.name.is_empty() && count - format == 1 {
            track.name = "Guitar".into();
        }
        file.tracks.push(track);
    }
    if file.tempochanges.is_empty() {
        file.add_tempo(0, DEFAULT_TEMPO)?;
    }
    // Beat markers are expanded by the renderer. A single seven-byte event
    // can otherwise request two GiB even for an almost empty file.
    let beats = file.ts_last.div_ceil(u32::from(division));
    const MAX_BEATS: u32 = 8 * 1024 * 1024;
    if beats >= MAX_BEATS || beats.checked_mul(u32::from(division)).is_none() {
        return Err("MIDI beat timeline too large");
    }
    Ok(file)
}

fn track_name(name: &[u8]) -> (&'static str, bool) {
    match name {
        b"T1 GEMS" | b"PART GUITAR" => ("Guitar", false),
        b"PART GUITAR COOP" => ("Coop guitar", false),
        b"PART RHYTHM" => ("Rhythm guitar", false),
        b"PART DRUM" | b"PART DRUMS" => ("Drums", false),
        b"PART BASS" => ("Bass", false),
        b"PART VOCALS" => ("Vocals", true),
        b"PART HARM1" | b"HARM1" => ("Harmonic 1", true),
        b"PART HARM2" | b"HARM2" => ("Harmonic 2", true),
        b"PART HARM3" | b"HARM3" => ("Harmonic 3", true),
        _ => ("", false),
    }
}

impl File {
    fn elapsed(&self, tick: u32) -> u64 {
        // Look up the tempo segment in logarithmic time even for dense tempo maps.
        let i = self.tempochanges.partition_point(|t| t.tick <= tick);
        if i == 0 {
            return u64::from(tick) * u64::from(DEFAULT_TEMPO);
        }
        let change = &self.tempochanges[i - 1];
        change.elapsed + u64::from(tick - change.tick) * u64::from(change.value)
    }

    pub fn seconds(&self, tick: u32) -> f64 {
        let us = self.elapsed(tick) / u64::from(self.division.max(1));
        1e-6 * us as f64
    }

    fn add_tempo(&mut self, tick: u32, value: u32) -> Parsed<()> {
        if value == 0 {
            return Err("Invalid MIDI file (tempo is zero)");
        }
        if let Some(last) = self.tempochanges.last() {
            if tick == last.tick && value == last.value {
                return Ok(());
            }
            if tick <= last.tick {
                return Err("Invalid MIDI file (unexpected tempo change)");
            }
        } else if tick > 0 {
            self.tempochanges.push(Tempo {
                tick: 0,
                value: DEFAULT_TEMPO,
                elapsed: 0,
            });
        }
        self.tempochanges.push(Tempo {
            tick,
            value,
            elapsed: self.elapsed(tick),
        });
        Ok(())
    }

    fn read_track(&mut self, mut reader: Reader<'_>, lyric: &mut Vec<u8>) -> Parsed<Track> {
        let mut notes: BTreeMap<u8, Vec<Note>> = BTreeMap::new();
        let mut lyrics: Vec<Lyric> = Vec::new();
        let (mut name, mut vocal) = ("", false);
        let mut tick = 0u32;
        let mut running = None;
        loop {
            tick = tick
                .checked_add(reader.varlen()?)
                .ok_or("MIDI timestamp overflow")?;
            let first = reader.byte()?;
            let status = match first {
                0..=0x7f => running.ok_or(
                    "Invalid MIDI file (first MIDI Event of a track wants running status)",
                )?,
                0x80..=0xef => {
                    running = Some(first);
                    first
                }
                0xf0..=0xf7 => {
                    running = None;
                    first
                }
                _ => first,
            };
            match status {
                0xff => {
                    let kind = reader.byte()?;
                    let bytes = reader.payload()?;
                    match kind {
                        1 if !bytes.starts_with(b"[") => *lyric = bytes.to_vec(),
                        1 if bytes == b"[section big_rock_ending]" => self.has_bre = true,
                        1 => {
                            if let Some(raw) = bytes.strip_prefix(b"[section ") {
                                let name = raw[..raw.len().saturating_sub(1)].to_vec();
                                self.sections.push(Section {
                                    name,
                                    begin: self.seconds(tick),
                                });
                            }
                        }
                        3 => (name, vocal) = track_name(bytes),
                        5 => *lyric = bytes.to_vec(),
                        0x2f => break,
                        0x51 => {
                            let [a, b, c] = *bytes else {
                                return Err("Invalid tempo change event");
                            };
                            self.add_tempo(tick, u32::from_be_bytes([0, a, b, c]))?;
                        }
                        0x58 if bytes.len() != 4 => return Err("Invalid time signature event"),
                        _ => {}
                    }
                }
                0xf0 | 0xf7 => {
                    reader.payload()?;
                }
                0x80..=0xef => {
                    let pitch = if first < 0x80 { first } else { reader.byte()? };
                    let kind = status >> 4;
                    let velocity = if matches!(kind, 12 | 13) {
                        0
                    } else {
                        reader.byte()?
                    };
                    let off = kind == 8 || (kind == 9 && velocity == 0);
                    let lane = notes.entry(pitch).or_default();
                    if off {
                        if let Some(n) = lane.last_mut().filter(|n| n.end == 0) {
                            n.end = tick;
                        }
                    } else {
                        lane.push(Note {
                            begin: tick,
                            end: 0,
                        });
                    }
                    if !vocal || pitch < 20 {
                        continue;
                    }
                    if !off {
                        lyrics.push(Lyric {
                            text: Vec::new(),
                            pitch,
                            begin: tick,
                            end: tick,
                        });
                    } else {
                        if let Some(last) = lyrics.last_mut() {
                            if !lyric.is_empty() {
                                last.text = std::mem::take(lyric);
                                last.end = tick;
                            } else if last.text.is_empty() {
                                lyrics.pop();
                            }
                        }
                        lyric.clear();
                    }
                }
                _ => return Err("Unknown MIDI event"),
            }
        }
        self.ts_last = self.ts_last.max(tick);
        let lanes = notes
            .into_iter()
            .map(|(pitch, notes)| Lane { pitch, notes })
            .collect();
        Ok(Track {
            name: name.into(),
            vocal,
            lanes,
            lyrics,
        })
    }

    pub fn voice(&self, track: &Track, text: Vec<String>, start: f64) -> Parsed<Voice> {
        let mut voice = Voice {
            notes: self.syllables(track, text, start)?,
            ..Voice::default()
        };
        for note in &voice.notes {
            if note.kind != b'-' {
                voice.low = voice.low.min(note.pitch);
                voice.high = voice.high.max(note.pitch);
            }
        }
        Ok(voice)
    }

    pub fn syllables(&self, track: &Track, text: Vec<String>, start: f64) -> Parsed<Vec<Syllable>> {
        let mut out: Vec<Syllable> = Vec::new();
        for (lyric, mut text) in track.lyrics.iter().zip(text) {
            let pitch = lyric.pitch;
            if matches!(pitch, 103 | 116 | 124) {
                continue;
            }
            let pitch = f32::from(pitch);
            let begin = self.seconds(lyric.begin) + start;
            let end = self.seconds(lyric.end) + start;
            let mut kind = b':';
            if pitch > 100.0 {
                let Some(prev) = out.last_mut().filter(|s| s.kind != b'-') else {
                    continue;
                };
                trim_space(&mut prev.text);
                kind = b'-';
            } else {
                match text.as_bytes().last() {
                    Some(b'#') => {
                        kind = b'F';
                        text.pop();
                    }
                    Some(b'^') => {
                        kind = b'*';
                        text.pop();
                    }
                    Some(b'+') => {
                        let prev = out
                            .iter_mut()
                            .rev()
                            .find(|s| s.kind != b'-')
                            .ok_or("The song begins with a slide note")?;
                        trim_space(&mut prev.text);
                        let (previous, from) = (prev.pitch, prev.end);
                        out.push(Syllable {
                            text: "~".into(),
                            pitch,
                            previous,
                            kind: b'+',
                            begin: from,
                            end: begin,
                        });
                        text.pop();
                        text.push('~');
                    }
                    _ => {}
                }
                match text.as_bytes().last() {
                    Some(b'-') => {
                        text.pop();
                    }
                    Some(b'=') => {
                        text.pop();
                        text.push('-');
                    }
                    Some(b'~') | None => {}
                    _ => text.push(' '),
                }
            }
            out.push(Syllable {
                text,
                pitch,
                previous: pitch,
                kind,
                begin,
                end,
            });
        }
        for marker in track
            .lyrics
            .iter()
            .filter(|l| matches!(l.pitch, 103 | 116 | 124))
        {
            let time = self.seconds(marker.begin) + start;
            if let Some(s) = out.iter_mut().find(|s| {
                let tolerance = 4.0 * f64::EPSILON * time.abs().max(s.begin.abs()).max(1.0);
                s.kind == b':' && (time - s.begin).abs() <= tolerance
            }) {
                s.kind = if marker.pitch == 124 { b'F' } else { b'*' };
            }
        }
        Ok(out)
    }
}

fn trim_space(s: &mut String) {
    if s.ends_with(' ') {
        s.pop();
    }
}

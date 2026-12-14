//! Header fields, decimal parsing, and StepMania tempo and stop maps.
use super::ffi::{DanceChart, Metadata, Stop, Tempo};
use super::{ini_fields, seconds, steps, tempo};

fn numeric_prefix(value: &str, decimal: bool) -> Option<&str> {
    let value = value.trim_ascii_start();
    let mut tail = value.strip_prefix(['+', '-']).unwrap_or(value);
    let digits = |s: &str| {
        s.as_bytes()
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let before = digits(tail);
    tail = &tail[before..];
    if decimal && tail.starts_with('.') {
        tail = &tail[1..];
        let after = digits(tail);
        if after == 0 && before == 0 {
            return None;
        }
        tail = &tail[after..];
    } else if before == 0 {
        return None;
    }
    if decimal && tail.starts_with(['e', 'E']) {
        tail = &tail[1..];
        tail = tail.strip_prefix(['+', '-']).unwrap_or(tail);
        let exponent = digits(tail);
        if exponent == 0 {
            return None;
        }
        tail = &tail[exponent..];
    }
    Some(&value[..value.len() - tail.len()])
}

pub(super) fn integer(value: &str) -> Result<i32, String> {
    numeric_prefix(value, false)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("\"{value}\" is not valid integer value"))
}

pub(super) fn number<T: std::str::FromStr + Into<f64> + Copy>(value: &str) -> Result<T, String> {
    let replaced;
    let input = if value.contains(',') {
        replaced = value.replace(',', ".");
        &replaced
    } else {
        value
    };
    numeric_prefix(input, true)
        .and_then(|s| s.parse::<T>().ok())
        .filter(|&n| n.into().is_finite())
        .ok_or_else(|| format!("\"{value}\" is not valid floating point value"))
}

pub fn ini_header(input: &str, line: &mut u32) -> Result<Metadata, String> {
    let mut info = Metadata::default();
    let mut end = 0;
    for field in ini_fields(input, &mut end) {
        *line = field.line;
        let v = field.value;
        match field.key.as_str() {
            "name" => info.title = v,
            "artist" => info.artist = v,
            "cover" => info.cover = v,
            "background" => info.background = v,
            "video" => info.video = v,
            "genre" => info.genre = v,
            "frets" => info.creator = v,
            "delay" => info.start = number::<f64>(&v)? / 1000.0,
            "video_start_time" => info.video_gap = number::<f64>(&v)? / 1000.0,
            "preview_start_time" => info.preview_start = number::<f64>(&v)? / 1000.0,
            _ => (),
        }
    }
    *line = end;
    Ok(info)
}

impl Default for Metadata {
    fn default() -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            edition: String::new(),
            genre: String::new(),
            creator: String::new(),
            language: String::new(),
            provider: String::new(),
            comment: String::new(),
            tags: String::new(),
            cover: String::new(),
            background: String::new(),
            video: String::new(),
            audio: String::new(),
            instrumental: String::new(),
            vocals: String::new(),
            first: String::new(),
            second: String::new(),
            year: 0,
            start: 0.0,
            end: 0.0,
            video_gap: 0.0,
            preview_start: f64::NAN,
            bpm: 0.0,
            gap: 0.0,
            relative: false,
            body: 0,
        }
    }
}

pub fn txt_header(
    input: &str,
    line: &mut u32,
    full: bool,
    turkic: bool,
) -> Result<Metadata, String> {
    let mut info = Metadata::default();
    for row in input.split_inclusive('\n') {
        *line += 1;
        let raw = row.strip_suffix('\n').unwrap_or(row);
        if !raw.is_empty() && !raw.starts_with('#') {
            return Ok(info);
        }
        info.body += row.len();
        if raw.is_empty() {
            continue;
        }
        let (key, value) = raw[1..]
            .split_once(':')
            .ok_or("Invalid txt format, should be #key:value")?;
        let v = value.trim_ascii();
        if v.is_empty() || (turkic && key.contains('i')) {
            continue;
        }
        match key.trim_ascii().to_uppercase().as_str() {
            "BPM" => info.bpm = number(v)?,
            "RELATIVE" => {
                info.relative = match v.to_ascii_lowercase().as_str() {
                    "yes" | "1" => true,
                    "no" | "0" => false,
                    _ => return Err(format!("Invalid boolean value: {v}")),
                }
            }
            "GAP" => info.gap = number::<f64>(v)? * 1e-3,
            "DUETSINGERP1" | "P1" => info.first = v.to_owned(),
            "DUETSINGERP2" | "P2" => info.second = v.to_owned(),
            _ if full => (),
            "TITLE" => info.title = v.trim_start_matches([' ', ':']).into(),
            "ARTIST" => info.artist = v.into(),
            "EDITION" => info.edition = v.into(),
            "GENRE" => info.genre = v.into(),
            "CREATOR" => info.creator = v.into(),
            "LANGUAGE" => info.language = v.into(),
            "PROVIDEDBY" => info.provider = v.into(),
            "COMMENT" => info.comment = v.into(),
            "TAGS" => info.tags = v.into(),
            "COVER" => info.cover = v.into(),
            "MP3" | "AUDIO" => info.audio = v.into(),
            "INSTRUMENTAL" => info.instrumental = v.into(),
            "VOCALS" => info.vocals = v.into(),
            "VIDEO" => info.video = v.into(),
            "BACKGROUND" => info.background = v.into(),
            "START" => info.start = number(v)?,
            "END" => info.end = number(v)?,
            "YEAR" => info.year = integer(v)?,
            "VIDEOGAP" => info.video_gap = number(v)?,
            "PREVIEWSTART" => info.preview_start = number(v)?,
            _ => (),
        }
    }
    *line += 1;
    Ok(info)
}

// StepMania uses pairs of stream-extracted numbers separated by one
// non-space character. The reference stops reading at the first bad pair.
fn pairs(mut text: &str) -> impl Iterator<Item = (f64, f64)> + '_ {
    fn read(s: &mut &str) -> Option<f64> {
        let field = numeric_prefix(s, true)?;
        *s = &s.trim_ascii_start()[field.len()..];
        field.parse::<f64>().ok().filter(|n| n.is_finite())
    }
    fn skip(s: &str) -> Option<&str> {
        let mut chars = s.trim_ascii_start().chars();
        chars.next()?;
        Some(chars.as_str())
    }
    std::iter::from_fn(move || {
        let a = read(&mut text)?;
        text = skip(text)?;
        let b = read(&mut text)?;
        text = skip(text).unwrap_or_default();
        Some((a * 4.0, b))
    })
}

pub fn stepmania(
    input: &str,
    line: &mut u32,
    cached: &[Tempo],
    full: bool,
) -> Result<DanceChart, String> {
    let mut meta = Metadata::default();
    let mut tempos = cached.to_vec();
    let mut stops = Vec::new();
    let mut last = 0;
    let mut rest = input;
    let mut tracks = Vec::new();
    fn get<'a>(input: &mut &'a str, line: &mut u32) -> Option<&'a str> {
        *line += 1;
        if input.is_empty() {
            return None;
        }
        let (row, rest) = input.split_once('\n').unwrap_or((*input, ""));
        *input = rest;
        Some(row.trim_ascii())
    }
    while let Some(row) = get(&mut rest, line) {
        if row.is_empty() || row.starts_with("//") || row.starts_with(';') {
            continue;
        }
        let (key, value) = row
            .split_once(':')
            .ok_or("Invalid sm format, should be #key:value")?;
        let key = key.get(1..).unwrap_or("").trim_ascii();
        if key == "NOTES" {
            tracks = steps(rest, &tempos, line, &mut last)?;
            break;
        }
        let mut value = value.trim_ascii().to_owned();
        while !value.ends_with(';') {
            value.push_str(get(&mut rest, line).ok_or_else(|| {
                format!("Invalid format, semicolon missing after value of {key}")
            })?);
        }
        value.pop();
        if value.is_empty() {
            continue;
        }
        match key {
            "OFFSET" => meta.gap = -number::<f64>(&value)?,
            "BPMS" => {
                for (tick, bpm) in pairs(&value) {
                    // Performous uses the zero-beat rate for later changes too.
                    if tick == 0.0 {
                        meta.bpm = bpm as f32;
                    }
                    tempo(&mut tempos, tick, meta.bpm, meta.gap)?;
                }
            }
            "STOPS" => {
                stops.extend(pairs(&value).map(|(begin, duration)| Stop { begin, duration }))
            }
            _ if full => (),
            "TITLE" => meta.title = value.trim_start_matches([' ', ':']).into(),
            "ARTIST" => meta.artist = value.trim_start_matches(' ').into(),
            "BANNER" => meta.cover = value,
            "MUSIC" => meta.audio = value,
            "BACKGROUND" => meta.background = value,
            "SAMPLESTART" => meta.preview_start = number(&value)?,
            _ => (),
        }
    }
    if tracks.is_empty() {
        return Err("No note data in the file".into());
    }
    for stop in &mut stops {
        stop.begin = if tempos.is_empty() && stop.begin == 0.0 {
            meta.gap
        } else {
            seconds(&tempos, stop.begin)?
        };
    }
    let mut beats = Vec::new();
    if full {
        for tick in (0..last).step_by(4) {
            beats.push(seconds(&tempos, f64::from(tick))?);
        }
    }
    Ok(DanceChart {
        meta,
        tempos,
        stops,
        beats,
        tracks,
    })
}

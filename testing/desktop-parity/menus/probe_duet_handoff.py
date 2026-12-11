#!/usr/bin/env python3
"""Compile the current chooser-to-performance handoff against a two-singer chart."""

from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[3]


def between(source: str, start: str, end: str) -> str:
    begin = source.index(start)
    finish = source.index(end, begin)
    return source[begin:finish]


app = (ROOT / "rust/src/app.rs").read_text()
performance = (ROOT / "rust/src/performance.rs").read_text()
handoff = between(
    app,
    "self.track_choices\n                .get(self.vocal_setup_tracks[1])",
    "),\n        ) else {",
).strip()
handoff += ")"
fallback = between(
    performance,
    "let pick = if index == 0",
    "\n                    Vocals::new(",
).strip()

program = f'''\
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)] enum Mode {{ Vocals, Other }}
struct Choice {{ mode: Mode, name: String, track: &'static str }}
struct App {{
    track_choices: Vec<Choice>, vocal_setup_tracks: [usize; 2],
    vocal_setup_duet: bool,
}}
impl App {{
    fn vocal_setup_player_count(&self) -> usize {{ 2 }}
    fn handoff(&self, choice: &Choice) -> Option<&Choice> {{ {handoff} }}
}}
#[derive(Clone)] struct Note {{ pitch: i32 }}
struct Track {{ notes: Vec<Note> }}
struct Song {{ vocal_tracks: BTreeMap<&'static str, Track> }}
struct Vocals {{ notes: Vec<Note> }}

fn second_singer<'a>(
    song: &'a Song, choice: &Choice, selected_other_vocal_track: Option<&Choice>,
) -> Vocals {{
    let vocal_tracks: Vec<_> = song.vocal_tracks.values()
        .filter(|track| !track.notes.is_empty()).collect();
    let index = 0;
    {fallback}
    Vocals {{ notes: pick.notes.clone() }}
}}

fn main() {{
    let app = App {{
        track_choices: vec![
            Choice {{ mode: Mode::Vocals, name: "Together".into(), track: "Together" }},
            Choice {{ mode: Mode::Vocals, name: "Lead Singer".into(), track: "Vocals" }},
            Choice {{ mode: Mode::Vocals, name: "Harmony Singer".into(), track: "Vocals backing" }},
        ],
        vocal_setup_tracks: [1, 2], vocal_setup_duet: true,
    }};
    let lead = &app.track_choices[1];
    let mut tracks = BTreeMap::new();
    tracks.insert("Together", Track {{ notes: vec![Note {{ pitch: 48 }}] }});
    tracks.insert("Vocals", Track {{ notes: vec![Note {{ pitch: 60 }}] }});
    tracks.insert("Vocals backing", Track {{ notes: vec![Note {{ pitch: 72 }}] }});
    let song = Song {{ vocal_tracks: tracks }};
    let other = second_singer(&song, lead, app.handoff(lead));
    assert_eq!(other.notes[0].pitch, 72, "P2 should receive Harmony Singer");
    let instrument = Choice {{ mode: Mode::Other, name: "Guitar".into(), track: "Guitar" }};
    assert!(app.handoff(&instrument).is_none(), "duet handoff must not affect instrument play");
}}
'''

with tempfile.TemporaryDirectory(prefix="performous-duet-handoff-") as temp:
    source = Path(temp) / "probe.rs"
    binary = Path(temp) / "probe"
    source.write_text(program)
    built = subprocess.run(["rustc", "--edition=2024", str(source), "-o", str(binary)], check=False)
    if built.returncode:
        raise SystemExit(built.returncode)
    run = subprocess.run([str(binary)], check=False, capture_output=True, text=True)

if run.returncode != 0:
    print(run.stderr, end="")
    raise SystemExit("compiled source-extract probe failed")
print("compiled source-extract probe confirms P2 receives the selected Harmony Singer track")

#!/usr/bin/env python3
"""Compile the production chooser-to-performance handoff for selected tracks."""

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
handoff = between(app, "let selected_vocal_tracks: Vec<_> =", "\n        let Some(game)").strip()
selected = between(performance, "let selected = if choice.mode == Mode::Vocals", "\n                    let (key, pick)").strip()
active_predicate = between(app, "pub fn vocal_setup_active(&self) -> bool {", "\n    }").removeprefix("pub fn vocal_setup_active(&self) -> bool {").strip()
close_order = between(app, "let vocal_setup = self.vocal_setup_active();", "\n            }\n        } else {").strip() + "\n            }"

program = f'''\
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)] enum Mode {{ Vocals, Other }}
#[derive(Clone)] struct Choice {{ mode: Mode, name: String, track: String }}
#[derive(Clone)]
struct App {{
    track_choices: Vec<Choice>, vocal_setup_tracks: Vec<usize>,
    vocal_setup_duet: bool, analyzer_ids: Vec<String>,
    song_to_start: Option<Song>,
    result: Vec<String>,
    selected_track: usize,
}}
impl App {{
    fn vocal_setup_active(&self) -> bool {{
        {active_predicate}
    }}
    fn vocal_setup_player_count(&self) -> usize {{ self.analyzer_ids.len().clamp(1, 11) }}
    fn selected_tracks(&self, choice: &Choice) -> Vec<&Choice> {{
        let vocal_setup = self.vocal_setup_active();
        {handoff}
        selected_vocal_tracks
    }}
    fn close_menu_and_select(&mut self, choice: &Choice) -> Vec<String> {{
        let theme = Theme;
        let theme = &theme;
        {{
            {close_order}
        }}
        self.result.clone()
    }}
    fn perform(&mut self, _song: Song, _theme: &Theme, vocal_setup: bool) {{
        let choices = &self.track_choices;
        self.result = if vocal_setup && self.track_choices.get(self.vocal_setup_tracks[0]).is_some() {{
            let count = self.vocal_setup_player_count();
            (0..count).filter_map(|player| {{
                let choice = self.track_choices.get(*self.vocal_setup_tracks.get(player).unwrap_or(&self.vocal_setup_tracks[0]))?;
                Some(choice.track.clone())
            }}).collect()
        }} else if let Some(choice) = choices.get(self.vocal_setup_tracks[0]) {{
            vec![choice.track.clone(); self.analyzer_ids.len()]
        }} else {{ Vec::new() }};
    }}
}}
#[derive(Clone)] struct Note {{ pitch: i32 }}
#[derive(Clone)] struct Track {{ notes: Vec<Note> }}
#[derive(Clone)] struct Song {{ vocal_tracks: BTreeMap<String, Track> }}
struct Vocals {{ notes: Vec<Note> }}
struct Theme;

fn second_singer<'a>(
    song: &'a Song, choice: &Choice, selected_vocal_tracks: &[&Choice], index: usize,
) -> Vocals {{
    let vocal_tracks: Vec<_> = song.vocal_tracks.iter()
        .filter(|(_, track)| !track.notes.is_empty()).collect();
    {selected}
    let (_, pick) = selected.unwrap_or_else(|| {{
        let pick = (index + usize::from(choice.mode == Mode::Vocals)) % vocal_tracks.len();
        let (_, track) = vocal_tracks[pick];
        ("", track)
    }});
    Vocals {{ notes: pick.notes.clone() }}
}}

fn main() {{
    let app = App {{
        track_choices: vec![
            Choice {{ mode: Mode::Vocals, name: "Together".into(), track: "Together".into() }},
            Choice {{ mode: Mode::Vocals, name: "Lead Singer".into(), track: "Vocals".into() }},
            Choice {{ mode: Mode::Vocals, name: "Harmony Singer".into(), track: "Vocals backing".into() }},
        ],
        vocal_setup_tracks: vec![1, 2], vocal_setup_duet: true,
        analyzer_ids: vec!["red".into(), "blue".into()],
        song_to_start: Some(Song {{ vocal_tracks: BTreeMap::new() }}),
        result: Vec::new(),
        selected_track: 0,
    }};
    let lead = &app.track_choices[1];
    let mut handoff_app = app.clone();
    let selected = handoff_app.close_menu_and_select(lead);
    assert_eq!(selected, ["Vocals", "Vocals backing"]);
    let selected_choices: Vec<_> = selected.iter().filter_map(|track|
        handoff_app.track_choices.iter().find(|choice| &choice.track == track)
    ).collect();
    let normal = App {{
        vocal_setup_tracks: vec![0, 1], vocal_setup_duet: false,
        song_to_start: Some(Song {{ vocal_tracks: BTreeMap::new() }}),
        ..app.clone()
    }};
    let together = &normal.track_choices[0];
    assert_eq!(
        normal.selected_tracks(together).iter().map(|choice| choice.track.as_str()).collect::<Vec<_>>(),
        ["Together", "Together"],
        "Normal mode repeats its one selected track for every analyzer",
    );
    let mut tracks = BTreeMap::new();
    tracks.insert("Together".into(), Track {{ notes: vec![Note {{ pitch: 48 }}] }});
    tracks.insert("Vocals".into(), Track {{ notes: vec![Note {{ pitch: 60 }}] }});
    tracks.insert("Vocals backing".into(), Track {{ notes: vec![Note {{ pitch: 72 }}] }});
    let song = Song {{ vocal_tracks: tracks }};
    let other = second_singer(&song, lead, &selected_choices, 0);
    assert_eq!(other.notes[0].pitch, 72, "P2 should receive Harmony Singer");
    let instrument = Choice {{ mode: Mode::Other, name: "Guitar".into(), track: "Guitar".into() }};
    assert!(app.selected_tracks(&instrument).is_empty(), "vocal selections must not affect instrument play");
}}
'''

with tempfile.TemporaryDirectory(prefix="performous-duet-handoff-") as temp:
    def build_and_run(label: str, source_text: str):
        source = Path(temp) / f"{label}.rs"
        binary = Path(temp) / label
        source.write_text(source_text)
        built = subprocess.run([
            "rustc", "--edition=2024", "-O", "-C", "strip=symbols", "-C", "panic=abort",
            str(source), "-o", str(binary),
        ], check=False)
        if built.returncode:
            raise SystemExit(built.returncode)
        return subprocess.run([str(binary)], check=False, capture_output=True, text=True)

    run = build_and_run("probe", program)
    if run.returncode:
        print(run.stderr, end="")
        raise SystemExit(run.returncode)
print("production chooser handoff preserves chooser state and assigns P2 by selected track key")

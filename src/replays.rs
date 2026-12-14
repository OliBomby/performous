//! Exact traces from d7ed6e21, using the Linux replay clock. Every entry
//! hashes all frames, including frames whose state did not change.
use crate::{animation::WALL, dance, guitar};
use serde_json::Value;
use std::fs;

const RECORDINGS: &[(&str, usize, u64)] = &[
    ("A-bass-medium-sloppy.json", 1498, 0x09d31d612b8c8229),
    ("A-drums-expert-good.json", 1593, 0x11b7379ed3562033),
    ("A-drums-hard-sloppy.json", 1601, 0x3e3da042bc84cf4c),
    ("A-guitar-expert-good.json", 1601, 0x445401c194b35f57),
    ("B-drums-easy-sloppy.json", 1695, 0x08d9bd1afd15c6e4),
    ("B-drums-expert-good-lefty.json", 1544, 0x10b49242d06988eb),
    ("B-guitar-hard-sloppy.json", 1322, 0xcf7962662c601e90),
    ("B-guitar-kids-sloppy.json", 1485, 0x50ce5fbb8b392b86),
    ("C-dance-double-medium-good.json", 2492, 0xfedb17ea0b7c3ec7),
    (
        "C-dance-single-challenge-sloppy.json",
        1430,
        0xb8eeb0023e427b22,
    ),
    ("C-dance-single-hard-good.json", 1393, 0xfb43985227704f8a),
    (
        "D-dance-single-beginner-sloppy.json",
        1060,
        0xfc73b8bbab96986b,
    ),
    ("D-dance-single-hard-fast.json", 908, 0x6ba1a505d1f8c41b),
    ("D-dance-solo-medium-sloppy.json", 1317, 0x9431b18d84a02121),
];

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn index(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

fn replay(report: &Value) -> (usize, u64) {
    let player = &report["players"][0];
    let song = &report["song"];
    let config = &player["settings"];
    let penalty = config["game/instrument_miss_penalty"].as_bool().unwrap();
    let dancing = player["instrument"] == "dance";
    WALL.set(0);
    let mut guitar = guitar::new_guitar(
        player["instrument"] == "drums",
        player["proMode"].as_bool().unwrap_or(false),
        song["hasBRE"].as_bool().unwrap_or(false),
    );
    let mut dance = dance::new_dance(
        song["stops"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| dance::ffi::Stop {
                time: number(&s[0]),
                duration: number(&s[1]),
            })
            .collect(),
    );
    let mut settings = guitar::ffi::Settings {
        miss_penalty: penalty,
        ..Default::default()
    };
    let mut frame = None;
    let mut frames = 0;
    let mut hash = 0xcbf29ce484222325u64;
    let end = serde_json::json!(["end"]);
    for event in player["events"].as_array().unwrap().iter().chain([&end]) {
        let kind = event[0].as_str().unwrap();
        if matches!(kind, "f" | "s" | "d" | "end")
            && let Some(time) = frame.take()
        {
            let (score, streak, longest, meter) = if dancing {
                dance.update(time, penalty);
                let s = dance.score();
                (s.points, s.streak, s.longest, 0.0)
            } else {
                guitar.update(time, settings);
                let s = guitar.state();
                (s.score, s.streak, s.longest, s.meter)
            };
            for b in score
                .to_le_bytes()
                .into_iter()
                .chain(streak.to_le_bytes())
                .chain(longest.to_le_bytes())
                .chain(meter.to_le_bytes())
            {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
            frames += 1;
        }
        match kind {
            "c" => {
                let chart = &player["charts"][index(&event[1])];
                if dancing {
                    dance.set_steps(
                        chart["notes"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|n| dance::ffi::Step {
                                begin: number(&n[0]),
                                end: number(&n[1]),
                                panel: index(&n[2]) as u32,
                                mine: n[3] == "M",
                                ..Default::default()
                            })
                            .collect(),
                    );
                } else {
                    let level = index(&chart["level"]);
                    let name = ["kids", "easy", "medium", "hard", "expert"][level];
                    settings.miss_volume_percent[level] =
                        index(&config[format!("audio/miss_volume_{name}")]) as u32;
                    let lanes: Vec<_> = chart["notes"]
                        .as_object()
                        .unwrap()
                        .iter()
                        .map(|(pitch, notes)| guitar::ffi::Lane {
                            pitch: pitch.parse().unwrap(),
                            notes: notes
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|n| guitar::ffi::Span {
                                    begin: number(&n[0]),
                                    end: number(&n[1]),
                                })
                                .collect(),
                        })
                        .collect();
                    assert!(guitar.select(&lanes, level as u32));
                }
            }
            "f" if dancing => frame = Some(dance.begin_frame(number(&event[1])).time),
            "f" => {
                WALL.set((number(&event[2]) * 1e9) as i64);
                let t = number(&event[1]);
                guitar.begin_frame(t);
                frame = Some(t);
            }
            "p" => guitar.set_pressed(index(&event[1]) as u32, event[2].as_bool().unwrap()),
            "i" if dancing => dance.input(
                frame.unwrap(),
                index(&event[1]) as u32,
                number(&event[2]) != 0.0,
                penalty,
            ),
            "i" => {
                let value = number(&event[2]);
                let noise = (4.0 * number(&event[3]) - 1.0 - value) / 2.0;
                guitar.input(
                    frame.unwrap(),
                    index(&event[1]) as u32,
                    value,
                    noise,
                    settings,
                );
            }
            "d" => {
                WALL.set((number(&event[2]) * 1e9) as i64);
                guitar.correctness();
            }
            "j" if dancing => dance.reset_score(),
            "j" => guitar.reset_score(),
            "s" | "end" => {}
            _ => panic!("unexpected event {event}"),
        }
    }
    (frames, hash)
}

#[test]
fn matches_every_cpp_frame() {
    for &(name, frames, hash) in RECORDINGS {
        let bytes = fs::read(format!("testing/replays/{name}")).unwrap();
        let report = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(replay(&report), (frames, hash), "{name}");
    }
}

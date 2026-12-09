use performous::gameplay::guitar::{Difficulty, Duration, GuitarEngine, InstrumentTrack, Listener};
use serde_json::Value;

struct NullListener;
impl Listener for NullListener {}

fn replay(report: &Value) -> (usize, usize) {
    let player = &report["players"][0];
    let drums = player["instrument"] == "drums";
    let mut engine = GuitarEngine::with_options(
        NullListener,
        drums,
        player["proMode"].as_bool().unwrap(),
        report["song"]["hasBRE"].as_bool().unwrap(),
    );
    engine.settings.miss_penalty = player["settings"]["game/instrument_miss_penalty"]
        .as_bool()
        .unwrap();
    for (index, setting) in ["kids", "easy", "medium", "hard", "expert"]
        .iter()
        .enumerate()
    {
        let key = format!("audio/miss_volume_{setting}");
        engine.settings.miss_volume_percent[index] =
            player["settings"][key].as_u64().unwrap_or(0) as u8;
    }
    let charts: Vec<_> = player["charts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|chart| {
            let mut track = InstrumentTrack::default();
            for (pitch, notes) in chart["notes"].as_object().unwrap() {
                let pitch: u8 = pitch.parse().unwrap();
                track.notes.insert(
                    pitch,
                    notes
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|note| Duration {
                            begin: note[0].as_f64().unwrap(),
                            end: note[1].as_f64().unwrap(),
                        })
                        .collect(),
                );
            }
            track
        })
        .collect();

    let mut frame_time = 0.0;
    let mut frame_open = false;
    let mut expected = (0.0, 0.0, 0, 0);
    let mut checks = 0;
    let mut mismatches = 0;
    for (index, entry) in player["events"].as_array().unwrap().iter().enumerate() {
        match entry[0].as_str().unwrap() {
            "f" => {
                if frame_open {
                    engine.update(frame_time);
                    checks += 1;
                    if !same_state(&engine, expected) {
                        mismatches += 1;
                        if mismatches <= 5 {
                            log_mismatch(index, frame_time, &engine, expected);
                        }
                    }
                }
                frame_time = entry[1].as_f64().unwrap();
                engine.set_wall_time(entry[2].as_f64().unwrap());
                engine.begin_frame(frame_time);
                frame_open = true;
            }
            "p" => engine.set_pressed(
                entry[1].as_u64().unwrap() as usize,
                entry[2].as_bool().unwrap(),
            ),
            "i" => {
                let value = entry[2].as_f64().unwrap();
                let whammy_noise = (4.0 * entry[3].as_f64().unwrap() - 1.0 - value) / 2.0;
                engine.input(
                    frame_time,
                    entry[1].as_u64().unwrap() as u16,
                    value,
                    whammy_noise,
                );
            }
            "s" => {
                if frame_open {
                    engine.update(frame_time);
                    frame_open = false;
                }
                expected = (
                    entry[1].as_f64().unwrap(),
                    entry[4].as_f64().unwrap(),
                    entry[2].as_i64().unwrap() as i32,
                    entry[3].as_i64().unwrap() as i32,
                );
                checks += 1;
                if !same_state(&engine, expected) {
                    mismatches += 1;
                    if mismatches <= 5 {
                        log_mismatch(index, frame_time, &engine, expected);
                    }
                }
            }
            "d" => {
                if frame_open {
                    engine.update(frame_time);
                    frame_open = false;
                }
                engine.set_wall_time(entry[2].as_f64().unwrap());
                engine.read_correctness();
            }
            "c" => {
                let index = entry[1].as_u64().unwrap() as usize;
                let chart = &player["charts"][index];
                let difficulty = match chart["level"].as_i64().unwrap() {
                    0 => Difficulty::Kids,
                    1 => Difficulty::Easy,
                    2 => Difficulty::Medium,
                    3 => Difficulty::Hard,
                    4 => Difficulty::Expert,
                    level => panic!("invalid difficulty level {level}"),
                };
                assert!(
                    engine.set_difficulty(&charts[index], difficulty),
                    "recorded difficulty must be available"
                );
            }
            "j" => engine.reset_score(),
            other => panic!("unknown guitar replay event {other:?}"),
        }
    }
    if frame_open {
        engine.update(frame_time);
        checks += 1;
        if !same_state(&engine, expected) {
            mismatches += 1;
            if mismatches <= 5 {
                log_mismatch(usize::MAX, frame_time, &engine, expected);
            }
        }
    }
    (checks, mismatches)
}

fn same_state<L: Listener>(engine: &GuitarEngine<L>, expected: (f64, f64, i32, i32)) -> bool {
    let close = |actual: f64, target: f64, tolerance: f64| {
        (actual - target).abs() <= tolerance * target.abs().max(1.0)
    };
    close(engine.score(), expected.0, 1e-5)
        && close(engine.starmeter(), expected.1, 1e-12)
        && engine.streak() == expected.2
        && engine.longest_streak() == expected.3
}

fn log_mismatch<L: Listener>(
    index: usize,
    time: f64,
    engine: &GuitarEngine<L>,
    expected: (f64, f64, i32, i32),
) {
    eprintln!(
        "entry {index} @ {time:.3}: got score {:.6}, stars {:.6}, streak {}/{}, expected {:?}",
        engine.score(),
        engine.starmeter(),
        engine.streak(),
        engine.longest_streak(),
        expected
    );
}

#[test]
fn recorded_guitar_and_drum_replays_match_scoring_state() {
    const FIXTURES: &[(&str, &str)] = &[
        (
            "A-bass-medium-sloppy",
            include_str!("../../testing/replays/A-bass-medium-sloppy.json"),
        ),
        (
            "A-drums-expert-good",
            include_str!("../../testing/replays/A-drums-expert-good.json"),
        ),
        (
            "A-drums-hard-sloppy",
            include_str!("../../testing/replays/A-drums-hard-sloppy.json"),
        ),
        (
            "A-guitar-expert-good",
            include_str!("../../testing/replays/A-guitar-expert-good.json"),
        ),
        (
            "B-drums-easy-sloppy",
            include_str!("../../testing/replays/B-drums-easy-sloppy.json"),
        ),
        (
            "B-drums-expert-good-lefty",
            include_str!("../../testing/replays/B-drums-expert-good-lefty.json"),
        ),
        (
            "B-guitar-hard-sloppy",
            include_str!("../../testing/replays/B-guitar-hard-sloppy.json"),
        ),
        (
            "B-guitar-kids-sloppy",
            include_str!("../../testing/replays/B-guitar-kids-sloppy.json"),
        ),
    ];
    let mut total_checks = 0;
    let mut total_mismatches = 0;
    for (name, fixture) in FIXTURES {
        let report: Value = serde_json::from_str(fixture).unwrap();
        let (checks, mismatches) = replay(&report);
        eprintln!("{name}: {checks} state comparisons, {mismatches} mismatches");
        total_checks += checks;
        total_mismatches += mismatches;
    }
    assert_eq!(
        total_mismatches, 0,
        "{total_mismatches} mismatches across {total_checks} comparisons"
    );
}

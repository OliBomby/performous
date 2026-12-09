use performous::gameplay::dance::{DanceEngine, Listener, Note, NoteType};
use serde_json::Value;

struct NullListener;
impl Listener for NullListener {}

fn replay_dance(report: &Value) -> (usize, usize) {
    let player = &report["players"][0];
    assert_eq!(player["instrument"], "dance");
    let stops = report["song"]["stops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| (pair[0].as_f64().unwrap(), pair[1].as_f64().unwrap()))
        .collect();
    let mut engine = DanceEngine::new(NullListener, stops);
    engine.settings.miss_penalty = player["settings"]["game/instrument_miss_penalty"]
        .as_bool()
        .unwrap();

    let mut frame_time = 0.0;
    let mut frame_open = false;
    let mut expected = (0.0, 0, 0);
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
                        eprintln!(
                            "entry {index}, frame @ {frame_time}: got ({}, {}, {}), want {expected:?}",
                            engine.score(),
                            engine.streak(),
                            engine.longest_streak()
                        );
                    }
                }
                frame_time = engine.begin_frame(entry[1].as_f64().unwrap());
                frame_open = true;
            }
            "i" => engine.input(
                frame_time,
                entry[1].as_u64().unwrap() as usize,
                entry[2].as_f64().unwrap() != 0.0,
            ),
            "s" => {
                if frame_open {
                    engine.update(frame_time);
                    frame_open = false;
                }
                expected = (
                    entry[1].as_f64().unwrap(),
                    entry[2].as_i64().unwrap() as i32,
                    entry[3].as_i64().unwrap() as i32,
                );
                checks += 1;
                if !same_state(&engine, expected) {
                    mismatches += 1;
                    eprintln!(
                        "entry {index}, state @ {frame_time}: got ({}, {}, {}), want {expected:?}",
                        engine.score(),
                        engine.streak(),
                        engine.longest_streak()
                    );
                }
            }
            "c" => {
                let chart = &player["charts"][entry[1].as_u64().unwrap() as usize];
                let notes = chart["notes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|note| Note {
                        begin: note[0].as_f64().unwrap(),
                        end: note[1].as_f64().unwrap(),
                        panel: note[2].as_u64().unwrap() as usize,
                        kind: if note[3].as_str().unwrap().starts_with('M') {
                            NoteType::Mine
                        } else {
                            NoteType::Normal
                        },
                    })
                    .collect();
                engine.set_notes(notes);
            }
            "j" => engine.reset_score(),
            other => panic!("unknown dance replay event {other:?}"),
        }
    }
    if frame_open {
        engine.update(frame_time);
        checks += 1;
        if !same_state(&engine, expected) {
            mismatches += 1;
            eprintln!(
                "final frame @ {frame_time}: got ({}, {}, {}), want {expected:?}",
                engine.score(),
                engine.streak(),
                engine.longest_streak()
            );
        }
    }
    (checks, mismatches)
}

fn same_state<L: Listener>(engine: &DanceEngine<L>, expected: (f64, i32, i32)) -> bool {
    (engine.score() - expected.0).abs() <= 1e-12 * expected.0.abs().max(1.0)
        && engine.streak() == expected.1
        && engine.longest_streak() == expected.2
}

#[test]
fn recorded_dance_replays_match_scoring_state() {
    const FIXTURES: &[(&str, &str)] = &[
        (
            "C-dance-double-medium-good",
            include_str!("../../testing/replays/C-dance-double-medium-good.json"),
        ),
        (
            "C-dance-single-challenge-sloppy",
            include_str!("../../testing/replays/C-dance-single-challenge-sloppy.json"),
        ),
        (
            "C-dance-single-hard-good",
            include_str!("../../testing/replays/C-dance-single-hard-good.json"),
        ),
        (
            "D-dance-single-beginner-sloppy",
            include_str!("../../testing/replays/D-dance-single-beginner-sloppy.json"),
        ),
        (
            "D-dance-single-hard-fast",
            include_str!("../../testing/replays/D-dance-single-hard-fast.json"),
        ),
        (
            "D-dance-solo-medium-sloppy",
            include_str!("../../testing/replays/D-dance-solo-medium-sloppy.json"),
        ),
    ];
    let mut total_checks = 0;
    let mut total_mismatches = 0;
    for (name, fixture) in FIXTURES {
        let report: Value = serde_json::from_str(fixture).unwrap();
        let (checks, mismatches) = replay_dance(&report);
        eprintln!("{name}: {checks} state comparisons, {mismatches} mismatches");
        total_checks += checks;
        total_mismatches += mismatches;
    }
    assert_eq!(
        total_mismatches, 0,
        "{total_mismatches} mismatches across {total_checks} comparisons"
    );
}

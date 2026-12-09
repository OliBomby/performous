use performous::gameplay::dance::{Note as DanceNote, NoteType};
use performous::gameplay::guitar::{Duration, InstrumentTrack};
use performous::gameplay::recording::{
    GameRecorder, ReportBase, dance_chart_json, fnv1a64_fingerprint, instrument_chart_json,
    notes_file_format, player_json, report_json, save_game_report, stops_json,
};
use serde_json::json;

#[test]
fn records_replay_entries_and_deduplicates_chart_selections() {
    let mut recorder = GameRecorder::new();
    recorder.state(0.0, 0, 0, 0.0);
    recorder.frame(1.25);
    recorder.pressed(2, true);
    recorder.input(11, 1.0, 0.4);
    recorder.state(50.0, 1, 1, 50.0);
    recorder.state(50.0, 1, 1, 50.0);
    assert_eq!(recorder.chart("guitar", 4), 0);
    assert_eq!(recorder.chart("guitar", 4), 0);
    recorder.rejoin();

    let entries = recorder.entries_json();
    assert_eq!(entries[0][0], "f");
    assert_eq!(entries[0][1], 1.25);
    assert_eq!(entries[1], json!(["p", 2, true]));
    assert_eq!(entries[2], json!(["i", 11, 1.0, 0.4]));
    assert_eq!(entries[3], json!(["s", 50.0, 1, 1, 50.0]));
    assert_eq!(entries[4], json!(["c", 0]));
    assert_eq!(entries[5], json!(["c", 0]));
    assert_eq!(entries[6], json!(["j"]));
    assert_eq!(recorder.charts().len(), 1);
}

#[test]
fn serializes_chart_metadata_and_report_schema() {
    let mut track = InstrumentTrack::default();
    track.notes.insert(
        96,
        vec![Duration {
            begin: 1.0,
            end: 1.25,
        }],
    );
    track.notes.insert(
        124,
        vec![Duration {
            begin: 3.0,
            end: 4.0,
        }],
    );
    assert_eq!(
        instrument_chart_json(&track, 96),
        json!({
            "96": [[1.0, 1.25]],
            "124": [[3.0, 4.0]],
        })
    );

    let notes = [DanceNote::new(1.0, 1.0, 2, NoteType::Lift)];
    assert_eq!(dance_chart_json(&notes), json!([[1.0, 1.0, 2, "L"]]));
    assert_eq!(stops_json(&[(2.0, 0.5)]), json!([[2.0, 0.5]]));

    let base = ReportBase {
        version: "test-version".into(),
        operating_system: "linux".into(),
        notes_fingerprint: "fnv1a64:cbf29ce484222325".into(),
        notes_format: ".sm".into(),
    };
    let mut recorder = GameRecorder::new();
    recorder.frame(0.0);
    let player = player_json(
        "guitar",
        "keyboard",
        json!({"proMode": false}),
        json!([]),
        &recorder,
    );
    assert_eq!(
        report_json(&base, json!({"hasBRE": false}), vec![player]),
        json!({
            "format": "performous-game-report",
            "formatVersion": 1,
            "performous": "test-version",
            "environment": {"os": "linux"},
            "song": {"fingerprint": "fnv1a64:cbf29ce484222325", "format": ".sm", "hasBRE": false},
            "players": [{"instrument": "guitar", "device": "keyboard", "proMode": false, "charts": [], "events": [["f", 0.0, recorder_wall_time(&recorder)]]}],
        })
    );
}

fn recorder_wall_time(recorder: &GameRecorder) -> f64 {
    recorder.entries_json()[0][2].as_f64().unwrap()
}

#[test]
fn fingerprint_matches_fnv1a64_and_report_save_uses_unique_names() {
    assert_eq!(fnv1a64_fingerprint(b""), "fnv1a64:cbf29ce484222325");
    assert_eq!(notes_file_format("song.sm"), ".sm");

    let directory =
        std::env::temp_dir().join(format!("performous-recording-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let report = json!({"format": "performous-game-report"});
    let first = save_game_report(&report, &directory).unwrap();
    let second = save_game_report(&report, &directory).unwrap();
    assert_eq!(first.file_name().unwrap(), "performous-report-1.json");
    assert_eq!(second.file_name().unwrap(), "performous-report-2.json");
    let _ = std::fs::remove_dir_all(directory);
}

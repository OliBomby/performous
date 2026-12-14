use performous_core::{
    guitar::ffi::Settings,
    input::ffi::SourceType,
    recording::{
        ffi::{Arrow, Chart, Instrument, Options, Stop},
        recorder,
    },
};
use serde_json::{Value, json};
use std::fs;

#[test]
fn dance_report_keeps_raw_clock_stops_and_switches_without_disclosing_paths() {
    let dir = std::env::temp_dir().join(format!("performous-record-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let notes = dir.join("private song.sm");
    fs::write(&notes, b"a").unwrap();
    let root = dir.as_os_str().as_encoded_bytes();
    let file = notes.as_os_str().as_encoded_bytes();
    let mut rec = recorder();
    rec.chart("dance-single", 4);
    rec.frame(-0.2);
    rec.frame(1.0);
    rec.input(1, 1.0, 0.0);
    rec.state(40.0, 1, 1, 0.);
    rec.state(40.0, 1, 1, 0.);
    rec.rejoin();
    rec.chart("dance-single", 4);
    rec.state(0.0, 0, 0, 0.);
    let options = || Options {
        instrument: Instrument::Dance,
        source: SourceType::KEYBOARD,
        delay: 0.03,
        settings: Settings {
            miss_penalty: true,
            ..Default::default()
        },
        lefty: true,
        pro: true,
        bre: true,
    };
    let stops = [Stop {
        time: 1.0,
        duration: 0.5,
    }];
    assert!(
        rec.save(root, file, "test", options(), &[], &stops)
            .is_err()
    );
    let charts = [Chart {
        steps: vec![
            Arrow {
                begin: 0.5,
                end: 0.5,
                panel: 1,
                kind: b'M',
            },
            Arrow {
                begin: 1.0,
                end: 2.0,
                panel: 2,
                kind: b'4',
            },
        ],
        ..Default::default()
    }];
    let name = rec
        .save(root, file, "test", options(), &charts, &stops)
        .unwrap();
    let report = dir.join("reports").join("performous-report-1.json");
    assert_eq!(name, report.as_os_str().as_encoded_bytes());
    let data = fs::read_to_string(report).unwrap();
    assert!(!data.contains("private song"));
    let value: Value = serde_json::from_str(&data).unwrap();
    assert_eq!(
        value["song"],
        json!({"fingerprint":"fnv1a64:af63dc4c8601ec8c","format":".sm","stops":[[1.0,0.5]]})
    );
    let player = &value["players"][0];
    assert_eq!(
        player["settings"],
        json!({"audio/controller_delay":0.03,"game/instrument_miss_penalty":true})
    );
    assert!(player.get("lefty").is_none() && player.get("proMode").is_none());
    assert_eq!(player["device"], "keyboard");
    assert_eq!(
        player["charts"],
        json!([{"difficulty":"Challenge","level":4,"track":"dance-single","notes":[[0.5,0.5,1,"M"],[1.0,2.0,2,"4"]]}])
    );
    let events = player["events"].as_array().unwrap();
    assert_eq!(events[0], json!(["c", 0]));
    assert_eq!(events[1][1], -0.2);
    assert_eq!(events[2][1], 1.0);
    assert!(events[2][2].as_f64().unwrap() >= events[1][2].as_f64().unwrap());
    assert_eq!(
        &events[3..],
        json!([
            ["i", 1, 1.0, 0.0],
            ["s", 40.0, 1, 1, 0.0],
            ["j"],
            ["c", 0],
            ["s", 0.0, 0, 0, 0.0]
        ])
        .as_array()
        .unwrap()
    );
    fs::remove_dir_all(dir).unwrap();
}

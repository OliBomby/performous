use performous_core::settings::{ffi::*, *};

#[test]
fn shipped_schema_imports_limits_units_and_menu_order() {
    let mut loader = settings();
    let warnings = loader
        .apply(include_str!("../data/config/schema.xml"), Layer::Schema)
        .unwrap();
    assert!(warnings.is_empty());
    let data = loader.finish();
    assert_eq!(data.items.len(), 69);
    assert_eq!(data.menus[0].name, "game");
    let field = |name: &str| data.items.iter().find(|e| e.name == name).unwrap();
    assert_eq!(
        field("audio/video_delay").factory.numeric,
        f64::from(0.06f32)
    );
    assert_eq!(field("game/datetime_format").current.strings.len(), 4);
    assert_eq!(language_id("Dutch"), 12);
    assert_eq!(language_id("Auto"), 1337);
}

const SCHEMA: &str = r#"<performous>
    <menu><entry name="game"><short>Game</short></entry></menu>
    <entry name="game/level" type="uint" value="0">
        <limits><enum>None</enum><enum>Some</enum><enum>All</enum></limits>
    </entry>
    <entry name="game/delay" type="float" value="0,05">
        <limits min="-1" max="1" step="0.01"/><ui unit=" ms" multiplier="1000"/>
    </entry>
    <entry name="game/on" type="bool" value="false" hidden="true"/>
    <entry name="game/list" type="option_list"><stringvalue>A</stringvalue></entry>
</performous>"#;

#[test]
fn system_and_user_overrides_keep_their_own_reset_values() {
    let mut loader = settings();
    loader.apply(SCHEMA, Layer::Schema).unwrap();
    loader
        .apply(
            r#"<performous>
        <entry name="game/level" type="int" value="1"/>
        <entry name="game/delay" type="float" value="0.75"><limits max="0.8"/></entry>
    </performous>"#,
            Layer::System,
        )
        .unwrap();
    let warnings = loader
        .apply(
            r#"<performous>
        <entry name="game/level" type="uint" value="2"/>
        <entry name="game/delay" type="float" value="NaN"/>
        <entry name="game/missing"/>
        <entry name="game/list" type="option_list"/>
    </performous>"#,
            Layer::User,
        )
        .unwrap();
    assert_eq!(warnings.len(), 3);
    let data = loader.finish();
    assert_eq!(
        data.menus[0].items,
        ["game/level", "game/delay", "game/list"]
    );
    let delay = &data.items[0];
    assert_eq!(
        (delay.maximum, delay.multiplier, delay.current.numeric),
        (f64::from(0.8f32), 1000.0, 0.75)
    );
    assert_eq!(delay.unit, " ms");
    let level = &data.items[1];
    assert_eq!(
        (
            level.factory.numeric,
            level.system.numeric,
            level.current.numeric
        ),
        (0.0, 1.0, 2.0)
    );
    assert_eq!(level.maximum, 2.0);
    assert_eq!(level.labels, ["None", "Some", "All"]);
    assert_eq!(data.items[2].current.strings, ["A"]);
}

#[test]
fn invalid_schema_and_bad_overrides_report_the_source_entry() {
    let mut loader = settings();
    loader.apply(SCHEMA, Layer::Schema).unwrap();
    assert!(
        loader
            .apply(SCHEMA, Layer::Schema)
            .unwrap_err()
            .contains("twice")
    );
    let bad = loader
        .apply(
            "<performous>\n<entry name='game/on' type='string'/></performous>",
            Layer::User,
        )
        .unwrap_err();
    assert!(bad.starts_with("2: Error while reading entry: Entry type mismatch: game/on"));
    assert!(
        settings()
            .apply(
                "<performous><entry name='n' type='int' value='3'/></performous>",
                Layer::Schema
            )
            .unwrap_err()
            .contains("limits missing")
    );
}

#[test]
fn changes_snap_to_step_clamp_and_wrap_without_overflow() {
    assert_eq!(step_integer(-4, 1, 3, -10, 10), 0);
    assert_eq!(step_integer(i32::MAX, 1, 1, 0, i32::MAX), i32::MAX);
    assert_eq!(step_integer(4, 1, 0, 0, 10), 4);
    assert_eq!(step_float(0.06, 1, 0.01, -1.0, 1.0), 0.07);
    assert_eq!(step_option(0, -1, 3), 2);
    assert_eq!(step_option(0, 1, 0), 0);
    assert_eq!(format_number(f64::from(0.06f32), 1000.0, 0.01), "60");
    // The f32 step stays just below 10 after three multiplications.
    assert_eq!(format_number(0.125, 1.0, 0.01), "0.125");
}

#[test]
fn saved_settings_promote_the_selected_option_and_escape_values() {
    let path = std::env::temp_dir().join(format!("performous-settings-{}.xml", std::process::id()));
    let file = path.to_str().unwrap().as_bytes();
    let entries = [
        Output {
            name: "game/list".into(),
            kind: "option_list".into(),
            selection: 1,
            value: Value {
                strings: vec!["A".into(), "B & C".into(), "B & C".into()],
                ..Value::default()
            },
        },
        Output {
            name: "game/delay".into(),
            kind: "float".into(),
            value: Value {
                numeric: 0.1,
                ..Value::default()
            },
            ..Output::default()
        },
    ];
    save(file, &entries).unwrap();
    let xml = std::fs::read_to_string(&path).unwrap();
    assert!(xml.contains("<stringvalue>B &amp; C</stringvalue>\n    <stringvalue>A</stringvalue>"));
    assert_eq!(xml.matches("<stringvalue>").count(), 2);
    assert!(xml.contains("value=\"0.100000\""));
    save(file, &[]).unwrap();
    assert!(!path.exists());
}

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

#[test]
fn live_scalar_storage_preserves_both_defaults_and_native_widths() {
    let mut loader = settings();
    loader
        .apply(include_str!("../data/config/schema.xml"), Layer::Schema)
        .unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for mut entry in loader.finish().items {
        let kind = entry.kind.as_str();
        if !matches!(kind, "int" | "uint" | "bool" | "float") {
            continue;
        }
        seen.insert(kind.to_owned());
        let mut live = control(&mut entry);
        assert!(live.is_default(true));
        assert_eq!(live.current.number(&entry.kind), entry.current.numeric);
        let bounds = Bounds {
            minimum: entry.minimum,
            maximum: entry.maximum,
            step: entry.step,
        };
        live.advance(&entry.kind, 1, bounds);
        live.system = live.current;
        live.advance(&entry.kind, -1, bounds);
        live.reset(false);
        assert!(live.is_default(false));
        live.reset(true);
        assert_eq!(live.current.number(&entry.kind), entry.factory.numeric);
    }
    assert_eq!(
        seen,
        ["bool", "int", "uint", "float"].map(String::from).into()
    );
    assert_eq!(scalar("int", -119.0).integer, -119);
    assert_eq!(scalar("float", 0.1).decimal, 0.1_f32);
}

#[test]
fn live_option_lists_wrap_independently_of_clamped_enumerations() {
    let mut live = Control::default();
    let bounds = Bounds {
        minimum: 0.,
        maximum: 1.,
        step: 1.,
    };
    assert_eq!(live.add_label("C"), 0);
    assert_eq!(live.add_label("B"), 1);
    assert_eq!(live.add_label("C"), 1);
    assert!(!live.select_label("A"));
    assert!(live.select_label("B"));
    live.advance("uint", 1, bounds);
    assert_eq!(live.current.count, 1);
    live.text.resize(3, Field::default());
    live.advance("option_list", -1, bounds);
    assert_eq!(live.selection, 2);
    live.advance("option_list", 1, bounds);
    assert_eq!(live.selection, 0);
    live.text.truncate(2);
    live.select_option(8);
    assert_eq!(live.selection, 1);
    live.text.clear();
    live.select_option(8);
    assert_eq!(live.selection, 8);
}

#[test]
fn live_text_overrides_keep_the_native_bytes_until_xml_output() {
    let value = |s: &str| Value {
        strings: vec![s.into()],
        ..Default::default()
    };
    let mut entry = Entry {
        kind: "string_list".into(),
        current: value("user"),
        system: value("shared"),
        factory: value("base"),
        ..Default::default()
    };
    let mut live = control(&mut entry);
    assert!(!live.is_default(false));
    live.reset(false);
    assert_eq!(live.text[0].bytes, b"shared");
    live.append(b"/music/\xff");
    assert!(!live.is_default(false));
    assert!(live.stored_value("paths/songs", "string_list").is_err());
    live.make_system();
    live.reset(true);
    assert_eq!(live.text[0].bytes, b"base");
    assert!(live.is_default(true));
    live.reset(false);
    assert_eq!(live.text[1].bytes, b"/music/\xff");
    assert!(live.is_default(false));
}

#[test]
fn live_schema_values_retain_text_selection_and_numeric_types_on_save() {
    let mut loader = settings();
    loader
        .apply(include_str!("../data/config/schema.xml"), Layer::Schema)
        .unwrap();
    for mut entry in loader.finish().items {
        let expected = entry.current.clone();
        let mut live = control(&mut entry);
        if entry.kind == "option_list" && live.text.len() > 1 {
            live.select_option(1);
        }
        let stored = live.stored_value(&entry.name, &entry.kind).unwrap();
        assert_eq!(stored.name, entry.name);
        assert_eq!(stored.kind, entry.kind);
        assert_eq!(stored.value, expected);
        assert_eq!(stored.selection, usize::from(live.selection));
    }
}

#[test]
fn live_settings_preserve_names_ranges_and_the_two_default_layers() {
    let mut entry = Entry {
        name: "test/offset".into(),
        kind: "float".into(),
        unit: " ms".into(),
        multiplier: 1000.,
        minimum: -0.5,
        maximum: 0.5,
        step: 0.005,
        ..Default::default()
    };
    entry.factory.numeric = 0.025;
    entry.system.numeric = 0.05;
    entry.current.numeric = 0.05;
    let mut option = item(entry);
    assert_eq!(option.unit, " ms");
    assert_eq!(option.name, "test/offset");
    assert!(option.at_default(false).unwrap());
    assert!(!option.at_default(true).unwrap());
    option.change(1);
    assert_eq!(option.display().unwrap().bytes, b"55");
    assert_eq!(option.display().unwrap().mode, DisplayMode::Number);
    option.restore(true);
    assert_eq!(option.display().unwrap().bytes, b"25");
    option.restore(false);
    assert_eq!(option.display().unwrap().bytes, b"50");
}

#[test]
fn menu_display_uses_enum_labels_and_retains_native_path_bytes() {
    let mut number = blank_item("uint");
    number.add_enum("Low");
    number.add_enum("High");
    number.add_enum("Low");
    number.change(1);
    assert_eq!(number.bounds.maximum, 1.);
    assert_eq!(number.display().unwrap().bytes, b"High");
    assert_eq!(number.display().unwrap().mode, DisplayMode::Literal);
    number.value.current.count = 145;
    assert_eq!(number.display().unwrap().bytes, b"145");
    let mut list = blank_item("string_list");
    assert_eq!(list.display().unwrap().mode, DisplayMode::Count);
    list.value.append(b"a\xff");
    assert_eq!(list.display().unwrap().bytes, b"{a\xff}");
    list.value.append(b"b");
    assert_eq!(list.display().unwrap().mode, DisplayMode::Count);
    let mut options = blank_item("option_list");
    assert!(!options.at_default(false).unwrap());
    assert!(!options.adjustable());
    options.value.append(b"first");
    assert!(!options.adjustable());
    options.value.append(b"second");
    assert!(options.adjustable());
    options.change(1);
    assert_eq!(options.display().unwrap().bytes, b"second");
    let mut flag = blank_item("bool");
    assert!(flag.adjustable());
    assert!(flag.should_save("audio/backend", false).unwrap());
    assert!(flag.should_save("graphic/stereo3d", true).unwrap());
    assert!(!flag.should_save("other", false).unwrap());
    assert_eq!(flag.display().unwrap().mode, DisplayMode::Disabled);
    flag.change(-1);
    assert_eq!(flag.display().unwrap().mode, DisplayMode::Enabled);
}

#[test]
fn save_collects_changes_in_order_and_converts_backend_labels_to_driver_ids() {
    let mut plan = pending_save(false);
    let mut muted = blank_item("bool");
    assert_eq!(
        plan.add("game/mute", &mut muted, "Auto").unwrap(),
        Effect::None
    );
    let mut stereo = blank_item("bool");
    stereo.name = "graphic/stereo3d".into();
    assert!(stereo.remembers());
    assert_eq!(stereo.menu_change(0, "Disabled"), Effect::Shaders);
    assert!(!stereo.value.current.flag);
    assert_eq!(stereo.previous, "Disabled");
    assert_eq!(
        plan.add("graphic/stereo3d", &mut stereo, "Auto").unwrap(),
        Effect::None
    );

    let mut backend = blank_item("uint");
    backend.name = "audio/backend".into();
    for label in ["Auto", "ALSA", "Windows WASAPI"] {
        backend.add_enum(label);
    }
    assert!(backend.remembers());
    assert_eq!(backend.menu_change(1, "Auto"), Effect::None);
    assert_eq!(
        plan.add("audio/backend", &mut backend, "Auto").unwrap(),
        Effect::Restart
    );
    assert_eq!(backend.value.current.count, 1);
    assert_eq!(plan.entries().len(), 2);
    assert_eq!(plan.entries()[0].name, "graphic/stereo3d");
    assert_eq!(plan.entries()[1].value.numeric, 8.0);
    backend.previous = "ALSA".into();
    assert_eq!(
        plan.add("audio/backend", &mut backend, "Auto").unwrap(),
        Effect::None
    );
    backend.previous.clear();
    assert!(plan.add("audio/backend", &mut backend, "Auto").is_err());
    assert_eq!(plan.entries().len(), 3);
}

#[test]
fn save_compares_language_to_active_locale_and_uses_factory_for_system_writes() {
    let mut lang = blank_item("uint");
    lang.name = "game/language".into();
    lang.add_enum("Auto");
    lang.add_enum("Dutch");
    lang.previous = "Auto".into();
    assert!(!lang.remembers());
    assert_eq!(lang.menu_change(1, ""), Effect::Language);
    assert_eq!(lang.previous, "Auto");
    lang.value.make_system();
    let mut user = pending_save(false);
    assert_eq!(
        user.add("game/language", &mut lang, "English").unwrap(),
        Effect::None
    );
    assert!(user.entries().is_empty());
    let mut system = pending_save(true);
    assert_eq!(
        system.add("game/language", &mut lang, "English").unwrap(),
        Effect::Language
    );
    assert_eq!(
        system.entries()[0].value.numeric,
        f64::from(language_id("Dutch"))
    );
    assert_eq!(
        system.add("game/language", &mut lang, "Dutch").unwrap(),
        Effect::None
    );
    lang.value.current.count = 1337;
    assert_eq!(lang.display().unwrap().bytes, b"Auto");
}

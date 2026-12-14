fn main() {
    generate_buttons();
    let bridges = [
        "src/dance.rs",
        "src/database.rs",
        "src/game.rs",
        "src/cli.rs",
        "src/display.rs",
        "src/shader.rs",
        "src/animation.rs",
        "src/assets.rs",
        "src/graph.rs",
        "src/guitar.rs",
        "src/input.rs",
        "src/instrument.rs",
        "src/image.rs",
        "src/midi.rs",
        "src/playback.rs",
        "src/playlist.rs",
        "src/profiles.rs",
        "src/recording.rs",
        "src/scores.rs",
        "src/settings.rs",
        "src/web.rs",
        #[cfg(feature = "webserver")]
        "src/http.rs",
        "src/sing.rs",
        "src/textures.rs",
        "src/vocals.rs",
        "src/audio.rs",
        "src/devices.rs",
        "src/browser.rs",
        "src/library.rs",
        "src/menu.rs",
        "src/catalog.rs",
        "src/charts.rs",
    ];
    // Only the CMake desktop targets link a native FFmpeg factory.
    println!("cargo:rerun-if-env-changed=PERFORMOUS_DESKTOP");
    let mut build = cxx_build::bridges(bridges);
    if std::env::var_os("PERFORMOUS_DESKTOP").is_none() {
        build.define("PERFORMOUS_CORE_ONLY", None);
    }
    build
        .include("game")
        .std("c++17")
        .compile("performous-bridge");
    println!("cargo:rerun-if-changed=game/chrono.hh");
    println!("cargo:rerun-if-changed=game/codec.hh");
    println!("cargo:rerun-if-changed=game/song_fwd.hh");
    for path in bridges {
        println!("cargo:rerun-if-changed={path}");
    }
}

// Both sides of the bridge use the same instrument planes and navigation bindings.
fn generate_buttons() {
    use std::{env, fmt::Write, fs, path::PathBuf};
    println!("cargo:rerun-if-changed=game/controllers-buttons.ii");
    let mut constants = String::new();
    let mut table = String::new();
    for line in include_str!("game/controllers-buttons.ii").lines() {
        let Some(row) = line.strip_prefix("DEFINE_BUTTON(") else {
            continue;
        };
        let fields: Vec<_> = row
            .split_once(')')
            .unwrap()
            .0
            .split(',')
            .map(str::trim)
            .collect();
        let [device, name, id, nav] = fields.as_slice() else {
            panic!("Invalid button row {line}")
        };
        writeln!(constants, "pub const {device}_{name}: u32 = {id};").unwrap();
        writeln!(
            table,
            "(DevType::{device}, \"{name}\", {device}_{name}, NavButton::{nav}),"
        )
        .unwrap();
    }
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("buttons.rs");
    fs::write(
        path,
        format!("{constants}static BUTTONS: &[(DevType, &str, u32, NavButton)] = &[{table}];"),
    )
    .unwrap();
}

fn main() {
    generate_buttons();
    println!("cargo:rerun-if-changed=src/bridges.txt");
    let bridges = include_str!("src/bridges.txt").lines();
    #[cfg(feature = "webserver")]
    let bridges = bridges.chain(["src/http.rs"]);
    // CMake links the desktop codecs and image decoder.
    println!("cargo:rerun-if-env-changed=PERFORMOUS_DESKTOP");
    let mut build = cxx_build::bridges(bridges.clone());
    println!("cargo:rustc-check-cfg=cfg(performous_desktop)");
    if std::env::var_os("PERFORMOUS_DESKTOP").is_none() {
        build.define("PERFORMOUS_CORE_ONLY", None);
    } else {
        println!("cargo:rustc-cfg=performous_desktop");
    }
    build
        .include("game")
        .file("game/logplatform.cc")
        .file("game/controllerfilter.cc")
        .std("c++17")
        .compile("performous-bridge");
    println!("cargo:rerun-if-changed=game/chrono.hh");
    println!("cargo:rerun-if-changed=game/controllerhost.hh");
    println!("cargo:rerun-if-changed=game/controllerfilter.cc");
    println!("cargo:rerun-if-changed=game/application.hh");
    println!("cargo:rerun-if-changed=game/streamhost.hh");
    println!("cargo:rerun-if-changed=game/mixorder.hh");
    println!("cargo:rerun-if-changed=game/surfacehost.hh");
    println!("cargo:rerun-if-changed=game/shaderhost.hh");
    println!("cargo:rerun-if-changed=game/texthost.hh");
    println!("cargo:rerun-if-changed=game/encodinghost.hh");
    println!("cargo:rerun-if-changed=game/codec.hh");
    println!("cargo:rerun-if-changed=game/tempo.hh");
    println!("cargo:rerun-if-changed=game/capture.hh");
    println!("cargo:rerun-if-changed=game/texturedecode.hh");
    println!("cargo:rerun-if-changed=game/framehost.hh");
    println!("cargo:rerun-if-changed=game/dialog.hh");
    println!("cargo:rerun-if-changed=game/logplatform.hh");
    println!("cargo:rerun-if-changed=game/logplatform.cc");
    println!("cargo:rerun-if-changed=game/songloader.hh");
    println!("cargo:rerun-if-changed=game/scorehost.hh");
    println!("cargo:rerun-if-changed=game/stagehost.hh");
    println!("cargo:rerun-if-changed=game/playlisthost.hh");
    println!("cargo:rerun-if-changed=game/introhost.hh");
    println!("cargo:rerun-if-changed=game/settingshost.hh");
    println!("cargo:rerun-if-changed=game/instruments.hh");
    println!("cargo:rerun-if-changed=game/xmlcodec.hh");
    println!("cargo:rerun-if-changed=game/songview.hh");
    println!("cargo:rerun-if-changed=game/webhost.hh");
    println!("cargo:rerun-if-changed=game/screen.hh");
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
    let mut bindings = String::new();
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
        writeln!(table, "(DevType::{device}, \"{name}\", {device}_{name}),").unwrap();
        let kind = if *device == "GENERIC" {
            "_".to_owned()
        } else {
            format!("DevType::{device}")
        };
        writeln!(
            bindings,
            r#"({kind}, {device}_{name}) => (NavButton::{nav}, "{device} {name} (NavButton::{nav})"),"#
        )
        .unwrap();
    }
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("buttons.rs");
    fs::write(
        path,
        format!(
            "{constants}static BUTTONS: &[(DevType, &str, u32)] = &[{table}];
            fn binding(device: DevType, id: u32) -> (NavButton, &'static str) {{
                match (device, id) {{ {bindings} _ => (NavButton::NONE, \"\") }}
            }}"
        ),
    )
    .unwrap();
}

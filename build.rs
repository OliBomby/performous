fn main() {
    let bridges = [
        "src/dance.rs",
        "src/animation.rs",
        "src/graph.rs",
        "src/guitar.rs",
        "src/midi.rs",
        "src/playback.rs",
        "src/playlist.rs",
        "src/profiles.rs",
        "src/scores.rs",
        "src/vocals.rs",
        "src/audio.rs",
        "src/browser.rs",
        "src/library.rs",
        "src/menu.rs",
        "src/catalog.rs",
        "src/charts.rs",
    ];
    cxx_build::bridges(bridges)
        .include("game")
        .std("c++17")
        .compile("performous-bridge");
    println!("cargo:rerun-if-changed=game/chrono.hh");
    println!("cargo:rerun-if-changed=game/song_fwd.hh");
    for path in bridges {
        println!("cargo:rerun-if-changed={path}");
    }
}

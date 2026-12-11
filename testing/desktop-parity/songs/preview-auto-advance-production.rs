// Component recorder using the production Rust decision function.
#[path = "../../../rust/src/browser.rs"]
mod browser;

#[derive(Clone, Copy)]
struct Input {
    name: &'static str,
    idle: f64,
    paused: bool,
    jukebox: bool,
    playing: bool,
    ended: bool,
    current: &'static str,
    selected: &'static str,
}

fn observe(x: Input) {
    let mut advances = 0;
    let mut plays = 0;
    let mut active = x.current.to_string();
    let mut looped = false;
    if x.idle >= 0.3 {
        if browser::should_advance_song(x.idle, x.paused, x.jukebox, !x.playing || x.ended) {
            advances += 1;
        }
        let selected = if advances > 0 {
            format!("{}+next", x.selected)
        } else {
            x.selected.to_string()
        };
        if active != selected || advances > 0 {
            plays += 1;
            active = selected;
            looped = false;
        }
    }
    println!(
        "{} advances={} plays={} active={} loop={}",
        x.name, advances, plays, active, looped
    );
}

fn main() {
    let cases = [
        Input {
            name: "idle_299ms",
            idle: 0.299,
            paused: false,
            jukebox: false,
            playing: true,
            ended: false,
            current: "A",
            selected: "B",
        },
        Input {
            name: "idle_300ms",
            idle: 0.300,
            paused: false,
            jukebox: false,
            playing: true,
            ended: false,
            current: "A",
            selected: "B",
        },
        Input {
            name: "idle_1s_exact",
            idle: 1.,
            paused: false,
            jukebox: false,
            playing: true,
            ended: false,
            current: "A",
            selected: "A",
        },
        Input {
            name: "idle_1001ms_playing",
            idle: 1.001,
            paused: false,
            jukebox: false,
            playing: true,
            ended: false,
            current: "A",
            selected: "A",
        },
        Input {
            name: "idle_1001ms_launching",
            idle: 1.001,
            paused: false,
            jukebox: false,
            playing: false,
            ended: false,
            current: "A",
            selected: "A",
        },
        Input {
            name: "idle_1001ms_ended",
            idle: 1.001,
            paused: false,
            jukebox: false,
            playing: true,
            ended: true,
            current: "A",
            selected: "A",
        },
        Input {
            name: "idle_35s_exact",
            idle: 35.,
            paused: false,
            jukebox: false,
            playing: true,
            ended: false,
            current: "A",
            selected: "A",
        },
        Input {
            name: "idle_35001ms_regular",
            idle: 35.001,
            paused: false,
            jukebox: false,
            playing: true,
            ended: false,
            current: "A",
            selected: "A",
        },
        Input {
            name: "idle_35001ms_jukebox",
            idle: 35.001,
            paused: false,
            jukebox: true,
            playing: true,
            ended: false,
            current: "A",
            selected: "A",
        },
        Input {
            name: "paused_35001ms_ended",
            idle: 35.001,
            paused: true,
            jukebox: false,
            playing: true,
            ended: true,
            current: "A",
            selected: "A",
        },
        Input {
            name: "wrap_ended",
            idle: 1.001,
            paused: false,
            jukebox: false,
            playing: true,
            ended: true,
            current: "last",
            selected: "last",
        },
    ];
    for x in cases {
        observe(x);
    }
}

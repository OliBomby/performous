// Deterministic recorder mirroring the current App::update Songs branch.
#[derive(Clone, Copy)]
struct Input { name: &'static str, idle: f64, paused: bool, jukebox: bool, ended: bool, current: &'static str, selected: &'static str, previewed: bool }

fn observe(x: Input) {
    let mut advances = 0;
    let mut plays = 0;
    let mut active = x.current.to_string();
    let mut looped = false;
    let mut background_reload = false;
    let mut advanced = false;
    // Rust app.rs starts a preview at >= 300ms when selection differs.
    if x.idle >= 0.3 && !x.previewed {
        plays += 1;
        looped = true;
    }
    // It uses >=35s for regular mode; EOF only forces same-media background.
    if !x.jukebox && !x.paused && x.idle >= 35.0 {
        advances += 1;
        advanced = true;
    }
    let selected_after = if advanced { format!("{}+next", x.selected) } else { x.selected.to_string() };
    if x.ended && !x.paused && x.idle > 1.0 && active == selected_after {
        background_reload = true;
    } else if active != selected_after && x.idle >= 0.3 {
        active = selected_after;
        background_reload = true;
    }
    println!("{} advances={} plays={} active={} loop={} bg_reload={}", x.name, advances, plays, active, looped, background_reload);
}

fn main() {
    let cases = [
        Input{name:"idle_299ms",idle:0.299,paused:false,jukebox:false,ended:false,current:"A",selected:"B",previewed:false},
        Input{name:"idle_300ms",idle:0.300,paused:false,jukebox:false,ended:false,current:"A",selected:"B",previewed:false},
        Input{name:"idle_1s_exact",idle:1.,paused:false,jukebox:false,ended:false,current:"A",selected:"A",previewed:true},
        Input{name:"idle_1001ms_playing",idle:1.001,paused:false,jukebox:false,ended:false,current:"A",selected:"A",previewed:true},
        Input{name:"idle_1001ms_launching",idle:1.001,paused:false,jukebox:false,ended:false,current:"A",selected:"A",previewed:true},
        Input{name:"idle_1001ms_ended",idle:1.001,paused:false,jukebox:false,ended:true,current:"A",selected:"A",previewed:true},
        Input{name:"idle_35s_exact",idle:35.,paused:false,jukebox:false,ended:false,current:"A",selected:"A",previewed:true},
        Input{name:"idle_35001ms_regular",idle:35.001,paused:false,jukebox:false,ended:false,current:"A",selected:"A",previewed:true},
        Input{name:"idle_35001ms_jukebox",idle:35.001,paused:false,jukebox:true,ended:false,current:"A",selected:"A",previewed:true},
        Input{name:"paused_35001ms_ended",idle:35.001,paused:true,jukebox:false,ended:true,current:"A",selected:"A",previewed:true},
        Input{name:"wrap_ended",idle:1.001,paused:false,jukebox:false,ended:true,current:"last",selected:"last",previewed:true},
    ];
    for x in cases { observe(x); }
}

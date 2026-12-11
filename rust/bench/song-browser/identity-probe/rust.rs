use std::collections::BTreeMap;

#[derive(Clone)]
struct Song {
    music: BTreeMap<String, String>,
    preview_start: f64,
}
fn song(entries: &[(&str, &str)], start: f64) -> Song {
    Song {
        music: entries
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
        preview_start: start,
    }
}
fn stems(s: &Song, jukebox: bool) -> Vec<(String, String)> {
    if !jukebox && let Some(path) = s.music.get("Preview") {
        return vec![("Preview".into(), path.clone())];
    }
    s.music
        .iter()
        .filter(|(k, _)| !k.eq_ignore_ascii_case("Preview"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

// Typed recorder for App::update's full MusicFiles gate and Transport request.
struct RustRecorder {
    previewed: Option<BTreeMap<String, String>>,
    calls: Vec<(Vec<(String, String)>, f64, bool)>,
}
impl RustRecorder {
    fn update(&mut self, s: Option<&Song>, jukebox: bool, ended_force: bool) {
        if ended_force {
            self.previewed = None;
        }
        if self.previewed.as_ref() != s.map(|song| &song.music) {
            if let Some(song) = s {
                self.calls.push((
                    stems(song, jukebox),
                    if jukebox || song.music.contains_key("Preview") {
                        0.0
                    } else {
                        song.preview_start
                    },
                    !jukebox,
                ));
            }
            self.previewed = s.map(|song| song.music.clone());
        }
    }
}
fn main() {
    let a = song(&[("Guitar", "g.ogg"), ("Vocals", "v.ogg")], 12.0);
    let alias = a.clone();
    let relabeled = song(&[("Lead", "g.ogg"), ("Vocals", "v.ogg")], 12.0);
    let ordinary = song(&[("Guitar", "full.ogg"), ("Preview", "short.ogg")], 27.0);
    let another = song(&[("Guitar", "next.ogg")], 8.0);
    let mut r = RustRecorder {
        previewed: None,
        calls: Vec::new(),
    };
    r.update(Some(&a), false, false);
    let n = r.calls.len();
    r.update(Some(&alias), false, false);
    println!(
        "same_map_different_song update={} calls_delta={}",
        r.calls.len() > n,
        r.calls.len() - n
    );
    println!(
        "same_paths_different_stem_label background_switch={}",
        a.music != relabeled.music
    );
    r.update(Some(&relabeled), false, false);
    r.update(Some(&another), false, false);
    let (tracks, start, stream) = r.calls.last().unwrap();
    println!("new_music_normal start={start} stream_pcm={stream} tracks={tracks:?}");
    r.update(Some(&ordinary), true, false);
    let (tracks, start, stream) = r.calls.last().unwrap();
    println!("jukebox_override start={start} stream_pcm={stream} tracks={tracks:?}");
    let mut ended = RustRecorder {
        previewed: None,
        calls: Vec::new(),
    };
    ended.update(Some(&a), false, false);
    ended.update(Some(&a), false, true);
    println!("ended_identical_music calls={}", ended.calls.len());
    println!("alias_same_paths={}", alias.music == a.music);
}

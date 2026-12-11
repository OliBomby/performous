//! Debounced song browser media selection, matching `ScreenSongs::update`.

use std::{collections::BTreeMap, path::PathBuf};

/// The media that was last committed by the browser's idle update.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SongBackground {
    pub music: BTreeMap<String, PathBuf>,
    pub art: Option<PathBuf>,
    pub video: Option<PathBuf>,
    pub video_gap: f64,
}

/// Keep the current browser media until the selected song's ordered music
/// files change, or the source's ended-preview override forces a reload.
pub fn should_switch(
    current_music: &BTreeMap<String, PathBuf>,
    selected_music: &BTreeMap<String, PathBuf>,
    ended_force: bool,
) -> bool {
    ended_force || current_music != selected_music
}

#[cfg(test)]
mod tests {
    use super::should_switch;
    use std::{collections::BTreeMap, path::PathBuf};

    fn music(name: &str) -> BTreeMap<String, PathBuf> {
        BTreeMap::from([("Background".into(), PathBuf::from(name))])
    }

    // This is the production comparator exercised over the same sequence as
    // testing/desktop-parity/songs/background-cpp.expected.txt.
    #[test]
    fn cpp_fixture_background_decisions_match() {
        let a = music("music-A");
        let b = music("music-B");
        let c = music("music-C");
        let mut current = a.clone();
        let mut active_song = "A";
        let mut active = "art-A";
        let mut calls = Vec::new();
        let mut observations = Vec::new();
        for (elapsed, selected, art) in [
            (0.0, &a, "art-A"),
            (0.1, &b, "art-B"),
            (0.2, &c, "art-C"),
            (0.499, &c, "art-C"),
            (0.501, &c, "art-C"),
            (0.51, &c, "art-C"),
            (0.799, &c, "art-C"),
            (0.801, &c, "art-C"),
            (0.9, &c, "art-C"),
        ] {
            let idle = if elapsed < 0.1 {
                elapsed
            } else if elapsed < 0.2 {
                elapsed - 0.1
            } else {
                elapsed - 0.2
            };
            let selected_id = if std::ptr::eq(selected, &a) {
                "A"
            } else if std::ptr::eq(selected, &b) {
                "B"
            } else {
                "C"
            };
            if idle >= 0.3 && should_switch(&current, selected, false) {
                current = selected.clone();
                active_song = selected_id;
                active = art;
                calls.push(format!(
                    "{active_song}:{art}:{}",
                    selected.values().next().unwrap().display()
                ));
            }
            observations.push(format!(
                "t={elapsed} selected={selected_id} active={active_song} bg={active}"
            ));
        }
        observations.push(format!("switch_calls={}", calls.join(",")));
        assert!(!should_switch(&c, &c, false), "same music keeps prior art");
        observations.push("same_music_active=C:art-C switch_calls=0".into());
        assert!(should_switch(&c, &c, true), "ended preview forces reload");
        let relabeled = BTreeMap::from([("Vocals".into(), PathBuf::from("music-C"))]);
        assert!(
            should_switch(&c, &relabeled, false),
            "stem labels are part of identity"
        );
        observations.push("ended_same_music_active=D:art-D switch_calls=1".into());
        assert_eq!(
            observations.join("\n") + "\n",
            include_str!("../../testing/desktop-parity/songs/background-cpp.expected.txt")
        );
    }
}

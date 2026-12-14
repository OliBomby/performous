//! One navigation press can both claim an instrument and operate the
//! singing screen. Resolve the command first, then drain the joining keys
//! before handing the queue to the new instrument.
use super::{Stage, ffi::*};
use crate::input::ffi::{Action, Claim};

/// Keep the in-song display modes independent of the menu's clamping.
/// A shortcut wraps even when a loaded value is outside its normal range.
pub fn shortcut_edit(key: Shortcut) -> Edit {
    use crate::settings::ffi::Change;

    let (name, change, last) = match key {
        Shortcut::Suppress => ("audio/suppress_center_channel", Change::Toggle, 0),
        Shortcut::Vocals => ("audio/mute_vocals_track", Change::Toggle, 0),
        Shortcut::Karaoke => ("game/karaoke_mode", Change::Cycle, 2),
        Shortcut::Text => ("game/Textstyle", Change::Cycle, 1),
        Shortcut::Pitch => ("game/pitch", Change::Toggle, 0),
        Shortcut::Webcam => ("graphic/webcam", Change::Toggle, 0),
        Shortcut::VideoEarlier => ("audio/video_delay", Change::Decrease, 0),
        Shortcut::VideoLater => ("audio/video_delay", Change::Increase, 0),
        Shortcut::RoundTripDown => ("audio/round-trip", Change::Decrease, 0),
        Shortcut::RoundTripUp => ("audio/round-trip", Change::Increase, 0),
        Shortcut::ControllerEarlier => ("audio/controller_delay", Change::Decrease, 0),
        Shortcut::ControllerLater => ("audio/controller_delay", Change::Increase, 0),
        _ => ("", Change::Unchanged, 0),
    };
    Edit {
        name: name.into(),
        change,
        last,
    }
}

impl Stage {
    pub fn control(
        &mut self,
        chart: &Chart,
        playback: Playback,
        event: &Action,
        timeout: u32,
    ) -> Control {
        self.interact();
        self.arm_results(timeout);
        let tracks = Tracks {
            dance: !chart.dance.tracks.is_empty(),
            guitars: chart.band.has_guitars(),
            drums: chart.band.has("Drums"),
        };
        let participant = tracks.participates(event.device);
        let command = self.navigation(playback, event.button, participant);
        let try_join = participant
            && event.repeat == 0
            && !playback.results
            && !matches!(command, Command::Last | Command::Songs | Command::Playlist);
        if command == Command::Open {
            self.set_menu(true);
        }
        Control { command, try_join }
    }
}

pub fn join_attempt(claim: &mut Claim) -> Join {
    let mut result = Join::Ignore;
    while let Some(event) = claim.events.next_event() {
        if event.value != 0. {
            result = super::join(claim.device, event.button, result);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        guitar::cached_band,
        input::{
            self,
            ffi::{InputEvent, NavMenu, Source, SourceType},
        },
        library::empty_chart,
    };

    fn guitar() -> Action {
        Action {
            source: Source {
                kind: SourceType::JOYSTICK,
                device: 42,
                channel: 0,
            },
            device: DevType::GUITAR,
            button: NavButton::START,
            menu: NavMenu::NONE,
            time: 37,
            repeat: 0,
        }
    }

    #[test]
    fn only_a_first_press_during_play_can_claim_a_matching_part() {
        let mut stage = Stage::default();
        let mut chart = empty_chart(0);
        let mut event = guitar();
        let mut state = Playback {
            time: 12.,
            playing: true,
            ..Default::default()
        };
        assert!(!stage.control(&chart, state, &event, 5).try_join);
        chart.band = cached_band(false, false, true);
        let start = stage.control(&chart, state, &event, 5);
        assert!(start.try_join);
        assert_eq!(start.command, Command::Start);
        event.repeat = 1;
        assert!(!stage.control(&chart, state, &event, 5).try_join);
        event.repeat = 0;
        state.results = true;
        let finish = stage.control(&chart, state, &event, 5);
        assert_eq!(finish.command, Command::Fade);
        assert!(!finish.try_join);
        event.button = NavButton::CANCEL;
        state.time = -0.75;
        state.results = false;
        let cancel = stage.control(&chart, state, &event, 5);
        assert_eq!(cancel.command, Command::Playlist);
        assert!(!cancel.try_join);
        state.menu = true;
        assert!(!stage.control(&chart, state, &event, 5).try_join);
        event.button = NavButton::START;
        assert!(stage.control(&chart, state, &event, 5).try_join);
    }

    #[test]
    fn the_join_batch_is_consumed_even_after_a_wrong_button() {
        let action = guitar();
        let mut claim = Claim {
            source: action.source,
            device: action.device,
            events: input::queue(),
        };
        let press = |button, value| InputEvent {
            source: action.source,
            device: action.device,
            button,
            value,
            hw: 0,
            nav: NavButton::NONE,
            time: 0,
        };
        claim.events.push(press(input::GUITAR_RED, 0.));
        claim.events.push(press(input::GUITAR_GREEN, 1.));
        claim.events.push(press(input::GUITAR_WHAMMY, -0.25));
        assert_eq!(join_attempt(&mut claim), Join::Accept);
        assert_eq!(join_attempt(&mut claim), Join::Ignore);
        claim.events.push(press(input::GUITAR_RED, 1.));
        claim.events.push(press(input::GUITAR_GREEN, 1.));
        assert_eq!(join_attempt(&mut claim), Join::Hint);
        assert_eq!(join_attempt(&mut claim), Join::Ignore);
    }

    #[test]
    fn performance_shortcuts_edit_the_same_live_controls_as_the_menus() {
        use crate::settings::ffi::{Bounds, Control as Setting};
        let limits = Bounds {
            minimum: -0.5,
            maximum: 0.5,
            step: 0.01,
        };
        let mut option = Setting::default();
        for (code, name) in [
            (6, "audio/suppress_center_channel"),
            (25, "audio/mute_vocals_track"),
            (26, "game/pitch"),
            (4, "graphic/webcam"),
        ] {
            let edit = shortcut_edit(crate::sing::shortcut(code, false, false));
            assert_eq!(edit.name, name);
            option.adjust(&edit, limits);
            assert!(option.current.flag);
            option.adjust(&edit, limits);
            assert!(!option.current.flag);
        }
        for (code, name, sequence) in [
            (14, "game/karaoke_mode", [1, 2, 0, 1]),
            (11, "game/Textstyle", [1, 0, 1, 0]),
        ] {
            let edit = shortcut_edit(crate::sing::shortcut(code, false, false));
            assert_eq!(edit.name, name);
            option.current.count = 0;
            for expected in sequence {
                option.adjust(&edit, limits);
                assert_eq!(option.current.count, expected);
            }
            option.current.count = u16::MAX;
            option.adjust(&edit, limits);
            assert_eq!(option.current.count, 0);
        }
        for (code, name) in [
            (54, "audio/video_delay"),
            (45, "audio/round-trip"),
            (47, "audio/controller_delay"),
        ] {
            let earlier = shortcut_edit(crate::sing::shortcut(code, false, false));
            let later = shortcut_edit(crate::sing::shortcut(code + 1, true, true));
            assert_eq!(earlier.name, name);
            assert_eq!(later.name, name);
            option.current.decimal = 0.0;
            option.adjust(&earlier, limits);
            assert_eq!(option.current.decimal, -0.01);
            option.adjust(&later, limits);
            assert_eq!(option.current.decimal, 0.0);
            option.current.decimal = 0.5;
            option.adjust(&later, limits);
            assert_eq!(option.current.decimal, 0.5);
        }
        for code in [0, 21, 22, 74, 79, 80] {
            let edit = shortcut_edit(crate::sing::shortcut(code, false, false));
            assert!(edit.name.is_empty());
            let before = option.current;
            option.adjust(&edit, limits);
            assert_eq!(option.current, before);
        }
    }
}

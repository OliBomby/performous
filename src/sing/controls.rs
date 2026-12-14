//! One navigation press can both claim an instrument and operate the
//! singing screen. Resolve the command first, then drain the joining keys
//! before handing the queue to the new instrument.
use super::{Stage, ffi::*};
use crate::input::ffi::{Action, Claim};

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
}

//! Navigation is sampled before device registration. A join can consume
//! the start button and change whether grading or skipping is available.
use super::ffi::{Action, Command, Join, Playback, Prompts, StageHost, Tracks};
use crate::input::ffi::{DevType, SourceType};
use std::pin::Pin;

pub fn stage_action(
    mut host: Pin<&mut StageHost>,
    state: Playback,
    event: &Action,
    timeout: u32,
) -> Result<(), cxx::Exception> {
    let tracks = Tracks::from(host.chart());
    let control = host
        .as_mut()
        .runtime()
        .control(tracks, state, event, timeout);
    if control.try_join {
        try_join(host.as_mut(), event)?;
    }
    let instruments = !host.as_mut().runtime().instruments.empty();
    let singers = !host.as_mut().runtime().singers.empty();
    let command = host
        .as_mut()
        .runtime()
        .after_join(&control, state, instruments, singers);
    match command {
        Command::Fade => host.output().fade_out(crate::playback::MIX_RATE.into(), 1.),
        Command::Advance => advance(host)?,
        Command::Songs => host.activate("Songs")?,
        Command::Playlist => host.activate("Playlist")?,
        Command::Open => host.output().pause(!host.output().paused()),
        Command::Select | Command::Decrease => {
            select_menu(host.as_mut(), command == Command::Decrease)?;
            if !host.as_mut().runtime().menu_open() && host.output().paused() {
                host.output().pause(false);
            }
        }
        Command::Grade => host.grade()?,
        Command::Skip => {
            let delta = host.state().singers.skip(&host.chart().vocals, state.time);
            if delta.is_finite() {
                host.output().seek_all(delta, true);
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn select_menu(mut host: Pin<&mut StageHost>, decrease: bool) -> Result<(), cxx::Exception> {
    let next = host.as_mut().runtime().activate_menu(decrease);
    if next.begin {
        host.as_mut().setup_vocals()?;
    }
    if next.broken {
        host.as_mut().mark_broken()?;
    }
    if !next.screen.is_empty() {
        host.activate(&next.screen)?;
    }
    Ok(())
}

pub fn advance(mut host: Pin<&mut StageHost>) -> Result<(), cxx::Exception> {
    // The original queues a playlist fallback first. In regular mode
    // Players supersedes that pending request even without a high score.
    if !host.as_mut().post_scores()? {
        host.as_mut().activate("Playlist")?;
    }
    if host.karaoke()? {
        host.activate("Playlist")
    } else {
        host.as_mut().player_song()?;
        host.activate("Players")
    }
}

fn try_join(mut host: Pin<&mut StageHost>, event: &Action) -> Result<(), cxx::Exception> {
    let Ok(mut claim) = host.as_mut().router().claim(event.source) else {
        return Ok(());
    };
    match super::join_attempt(&mut claim) {
        Join::Hint => {
            let keys = event.source.kind == SourceType::KEYBOARD;
            let message = host
                .as_mut()
                .runtime()
                .prompts
                .join_hint(claim.device, keys)
                .to_owned();
            host.join_hint(&message)
        }
        Join::Accept if claim.device == DevType::DANCEPAD => host.add_dancer(claim),
        Join::Accept => host.add_instrument(claim),
        _ => Ok(()),
    }
}

impl Prompts {
    fn join_hint(&self, device: DevType, keys: bool) -> &str {
        let hints = match device {
            DevType::DANCEPAD => &self.dance_join,
            DevType::GUITAR => &self.guitar_join,
            _ => &self.drum_join,
        };
        &hints[usize::from(!keys)]
    }
}

#[test]
fn join_hints_distinguish_keyboard_and_instrument_buttons() {
    use crate::input::ffi::DevType;
    let labels = super::ffi::Prompts {
        dance_join: ["UP".into(), "step".into()],
        guitar_join: ["1".into(), "green".into()],
        drum_join: ["space".into(), "kick".into()],
        ..Default::default()
    };
    for (device, keyboard, instrument) in [
        (DevType::DANCEPAD, "UP", "step"),
        (DevType::GUITAR, "1", "green"),
        (DevType::DRUMS, "space", "kick"),
    ] {
        assert_eq!(labels.join_hint(device, true), keyboard);
        assert_eq!(labels.join_hint(device, false), instrument);
    }
}

//! Navigation is sampled before device registration. A join can consume
//! the start button and change whether grading or skipping is available.
use super::ffi::{Action, Command, Playback, StageHost, Tracks};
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
        host.as_mut().try_join(event)?;
    }
    let instruments = !host.instruments().empty();
    let singers = !host.singers().empty();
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
            let delta = host.singers().skip(state.time);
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

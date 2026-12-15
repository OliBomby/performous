//! Score entry uses the same cached portrait for its front and reflection.
use super::{
    Action, NavButton, Profiles, ScoreEntry,
    ffi::{Board, EntryHost, Resources},
};
use std::pin::Pin;

#[derive(Copy, Clone, Default, Debug)]
pub struct Avatar {
    pub index: isize,
    pub x: f32,
    pub bottom: f32,
    pub top: f32,
    pub size: f32,
}

#[derive(Default, Debug)]
pub struct Avatars {
    pub count: usize,
    pub items: [Avatar; 7],
}

#[derive(Default)]
pub(super) struct EntryView {
    pub song: String,
    pub order: String,
    pub avatars: Avatars,
}

impl ScoreEntry {
    pub fn dispatch(
        &mut self,
        mut host: Pin<&mut EntryHost>,
        resources: &Resources,
        button: NavButton,
        score: bool,
    ) -> Result<(), cxx::Exception> {
        match self.control(button, host.as_mut().players()?, resources, score) {
            Action::Songs => host.activate("Songs")?,
            Action::Pause => host.pause()?,
            Action::Create | Action::Save if !host.as_mut().submit(self)? => {
                host.activate("Playlist")?;
            }
            _ => (),
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        mut host: Pin<&mut EntryHost>,
        players: &Profiles,
        board: &Board,
        resources: &Resources,
    ) -> Result<(), cxx::Exception> {
        host.as_mut().background()?;
        let view = self.view(players, board.rows().first(), |score| {
            resources.points(score)
        })?;
        for avatar in &view.avatars.items[..view.avatars.count] {
            let mut image = host.as_mut().portrait(players.picture(avatar.index))?;
            avatar.place(&mut image);
            let mut reflected = image;
            let uv = avatar.reflect(&mut reflected);
            host.as_mut().draw_pair(&image, &reflected, uv, 0.4)?;
        }
        host.as_mut()
            .labels(view.song.as_bytes(), view.order.as_bytes())?;
        if self.expired() {
            host.activate("Playlist")
        } else {
            host.score()
        }
    }
}

//! Score entry uses the same cached portrait for its front and reflection.
use super::{
    Action, NavButton, ScoreEntry,
    ffi::{EntryFrame, EntryHost, Painter, Resources, Singers, VocalParts, Window},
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
}

use crate::{
    browser::CoverCache,
    graph::{
        self,
        ffi::{SongsTheme, Texture},
    },
    sing::{self, PlayerScore},
};
type DrawResult<T> = Result<T, Box<dyn std::error::Error>>;

pub struct PlayerArt {
    score: Box<PlayerScore>,
    portraits: CoverCache,
    empty: cxx::SharedPtr<Texture>,
    theme: SongsTheme,
}

pub fn player_art(
    painter: &Painter,
    parts: &mut VocalParts,
    mode: u32,
) -> DrawResult<Box<PlayerArt>> {
    let score = sing::player_score(painter, parts, mode)?;
    let theme = graph::songs_theme(painter)?;
    let empty = painter.image("no_player_image.svg")?;
    Ok(Box::new(PlayerArt {
        score,
        portraits: CoverCache::default(),
        empty,
        theme,
    }))
}

impl PlayerArt {
    /// Return true when the timeout takes the player back to the playlist.
    pub fn draw(
        &mut self,
        painter: &Painter,
        mut window: Pin<&mut Window>,
        entry: &mut ScoreEntry,
        singers: &mut Singers,
        frame: EntryFrame<'_>,
    ) -> DrawResult<bool> {
        let theme = &mut self.theme;
        painter.image_at(window.as_mut(), &theme.bg, &painter.area(&theme.bg))?;
        let view = entry.view(frame.players, frame.board.rows().first(), |score| {
            frame.resources.points(score)
        })?;
        for avatar in &view.avatars.items[..view.avatars.count] {
            let path = frame.players.picture(avatar.index);
            let image = if path.is_empty() {
                &self.empty
            } else {
                self.portraits.load(painter, path)?
            };
            if painter.empty_image(image) {
                continue;
            }
            let mut area = painter.area(image);
            avatar.place(&mut area);
            painter.image_at(window.as_mut(), image, &area)?;
            let uv = avatar.reflect(&mut area);
            // The front draw established the blend mode for this image.
            let quad = area.quad(painter.screen_height(), uv, false, &[]);
            painter.alpha(window.as_mut(), 0.4, |window| {
                painter.paint_quad(window, image, &quad)
            })?;
        }
        theme
            .song
            .draw_bytes(painter, window.as_mut(), view.song.as_bytes())?;
        theme
            .order
            .draw_bytes(painter, window.as_mut(), view.order.as_bytes())?;
        if entry.expired() {
            return Ok(true);
        }
        self.score.draw(painter, window, singers, frame.parts)?;
        Ok(false)
    }
}

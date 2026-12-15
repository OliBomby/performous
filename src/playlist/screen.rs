//! Between-song screen. Menu labels describe a single queue snapshot.
//! Deferred edits take effect after drawing the old menu and before covers.
use super::{
    List, covers,
    ffi::{Caption, Choice, NavButton, NavMenu, Schedule, ScreenHost, Update},
};
use std::pin::Pin;

fn labels(choice: Choice) -> (&'static str, &'static str) {
    match choice {
        Choice::Continue => ("Continue", "Continue playing"),
        Choice::Add => ("Add songs", "Open the song browser to add more songs"),
        Choice::Shuffle => ("Shuffle", "Randomize the order of the playlist"),
        Choice::Clear => ("Clear and exit", "Remove all the songs from the list"),
        Choice::Start => ("Continue", "Start the song already!"),
        Choice::PlayFirst => (
            "Play first",
            "Ignore the playlist's order and play this song first",
        ),
        Choice::Remove => ("Remove", "Remove this song from the list"),
        Choice::MoveUp => ("Move up", "Move this song up the list"),
        Choice::MoveDown => ("Move down", "Move this song down the list"),
        Choice::Back => ("Back", "Back to playlist viewer"),
        _ => ("", ""),
    }
}

fn play_next(mut host: Pin<&mut ScreenHost>) -> Result<bool, cxx::Exception> {
    if !host.has_stage()? {
        return Ok(false);
    }
    let mut next = host.queue().take(0);
    if next.is_null() {
        let count = host.as_mut().reset_filter()?;
        if count == 0 {
            host.activate("Songs")?;
            return Ok(false);
        }
        next = host.pick(host.random_index() as usize % count)?;
    }
    host.as_mut().set_song(next)?;
    host.activate("Sing")?;
    Ok(true)
}

impl List {
    pub fn start(&mut self, mut host: Pin<&mut ScreenHost>) -> Result<(), cxx::Exception> {
        host.as_mut().progress("Initializing webcam...", 0.1)?;
        crate::textures::camera_available(host.as_mut().camera());
        host.as_mut().toggle_pause()?;
        if self.enter(host.timeout()?, host.autoplay()?, host.queue().empty()) {
            // Activation is deferred until the next screen transition.
            host.as_mut().activate("Songs")?;
        }
        host.as_mut().progress("Loading song timestamps...", 0.2)?;
        self.refresh(&host)?;
        host.graphics()
    }

    pub fn leave(&mut self, mut host: Pin<&mut ScreenHost>) -> Result<(), cxx::Exception> {
        self.clear();
        host.as_mut().release_theme();
        host.as_mut().toggle_pause()?;
        host.release_sources();
        Ok(())
    }

    fn refresh(&mut self, host: &ScreenHost) -> Result<(), cxx::Exception> {
        let songs = host.queue().snapshot();
        let timeout = host.timeout()?;
        let mut schedule = Schedule::default();
        let mut titles = Vec::with_capacity(songs.items.len() + 1);
        for (i, entry) in songs.items.iter().enumerate() {
            let duration = host.duration(&entry.song)?;
            let info = &entry.song.info;
            let caption =
                schedule.caption(i as u32 + 1, &info.artist, &info.title, duration, timeout);
            titles.push(host.translate(&caption)?);
        }
        titles.push(host.translate("View more options")?);
        self.rebuild(titles);
        Ok(())
    }

    pub fn dispatch(
        &mut self,
        mut host: Pin<&mut ScreenHost>,
        button: NavButton,
        axis: NavMenu,
    ) -> Result<(), cxx::Exception> {
        let selection = host.queue().dispatch(self, button, axis);
        match selection.update {
            Update::Pause => host.toggle_pause()?,
            Update::Show => {
                self.captions.clear();
                for i in 0..self.choices().len() {
                    let (name, comment) = labels(self.choices()[i]);
                    self.captions.push(Caption {
                        name: host.translate(name)?,
                        comment: host.translate(comment)?,
                    });
                }
            }
            Update::PlayNext => {
                play_next(host)?;
            }
            Update::Play => {
                host.as_mut().set_song(selection.song)?;
                host.activate("Sing")?;
            }
            Update::Shuffle | Update::Rebuild => {
                if selection.update == Update::Shuffle {
                    host.queue().shuffle()?;
                }
                self.refresh(&host)?;
            }
            Update::Browse => host.activate("Songs")?,
            _ => {}
        }
        Ok(())
    }

    pub fn draw(&mut self, mut host: Pin<&mut ScreenHost>) -> Result<(), cxx::Exception> {
        host.as_mut().background()?;
        // A successful advance draws the last frame of the outgoing screen.
        if self.expired() && !play_next(host.as_mut())? {
            return Ok(());
        }
        host.as_mut().webcam()?;
        host.as_mut().menu(&super::ffi::MenuFrame {
            layout: self.layout(),
            titles: self.titles(),
            captions: if self.choices().is_empty() {
                &[]
            } else {
                &self.captions
            },
            selected: self.selected() as usize,
        })?;
        if host.queue().take_edit() {
            self.refresh(&host)?;
        }
        let songs = host.queue().snapshot();
        host.covers(&songs, &covers(songs.items.len()))?;
        Ok(())
    }
}

#[test]
fn the_two_continue_options_have_distinct_help_text() {
    assert_eq!(labels(Choice::Continue), ("Continue", "Continue playing"));
    assert_eq!(
        labels(Choice::Start),
        ("Continue", "Start the song already!")
    );
}

#[test]
fn cover_stack_only_draws_the_front_nine_in_back_to_front_order() {
    let positions = super::covers(12);
    let indices: Vec<_> = positions.layers().map(|(index, _)| index).collect();
    assert_eq!(indices, [8, 7, 6, 5, 4, 3, 2, 1, 0]);
    assert!(super::covers(0).layers().next().is_none());
}

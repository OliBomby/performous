//! Side effects of song selection. Finish the browser operation before
//! editing the queue. A queue edit may change its size between calls.
use super::{
    Browser, Screen,
    ffi::{Action, Controls, NavButton, NavMenu, Output, SongAccess},
};
use crate::library::ffi::{LoadStatus, Music};
use std::pin::Pin;

impl Browser {
    pub fn dispatch(
        &mut self,
        picker: &mut Screen,
        mut access: Pin<&mut SongAccess>,
        mut host: Pin<&mut Controls>,
        output: &Output,
        button: NavButton,
        axis: NavMenu,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let empty = host.queue_size()? == 0;
        let command = self.control(picker, access.as_mut(), button, axis, empty)?;
        match command.action {
            Action::Pause => output.pause(!output.paused()),
            Action::Seek => output.seek_all(f64::from(command.amount), true),
            Action::Sort => host.save_order()?,
            Action::ViewQueue => host.activate("Playlist")?,
            Action::Intro => host.activate("Intro")?,
            Action::PlayQueue | Action::Shuffle | Action::ClearQueue | Action::Back => {
                host.as_mut()
                    .selected_option(&picker.playlist_titles()[command.amount as usize])?;
                match command.action {
                    Action::PlayQueue => {
                        // This popup appends the selection directly. Only
                        // normal Play and Queue check for a parse error.
                        host.as_mut().append(self.selected())?;
                        host.start_queue()?;
                    }
                    Action::Shuffle => host.shuffle()?,
                    Action::ClearQueue => host.clear_queue()?,
                    _ => (),
                }
            }
            Action::Play | Action::Queue => {
                let selected = self.selected();
                let Some(song) = selected.as_ref() else {
                    return Ok(());
                };
                if access.metadata(song).status == LoadStatus::ParserError {
                    host.as_mut().load_error()?;
                } else {
                    host.as_mut().append(selected)?;
                }
                // The original checks the size even after showing an error:
                // a single previously queued song can still be started.
                if host.queue_size()? == 1 && command.action == Action::Play {
                    host.start_queue()?;
                }
            }
            _ => (),
        }
        Ok(())
    }

    pub fn update_player(
        &mut self,
        picker: &mut Screen,
        access: Pin<&mut SongAccess>,
        mut host: Pin<&mut Controls>,
        output: &Output,
    ) -> Result<(), Box<dyn std::error::Error>> {
        host.as_mut().logo(!picker.jukebox())?;
        if host.has_preview() {
            picker.collect_beats(host.as_mut().preview_chart()?);
        }
        let change = self.preview(picker, access, output)?;
        if !change.replace {
            return Ok(());
        }
        if change.notes {
            host.as_mut().load_notes(&change.song)?;
        }
        let silent = change.song.is_null();
        host.as_mut().replace_media(change.song)?;
        let suppress = host.suppress_center()?;
        if silent {
            output.play_files(&Music::default(), true, suppress, 1., 0.)?;
            return Ok(());
        }

        // Loading notes may discover different paths. Read them only after
        // the pinned chart has been updated and playback has started.
        let chart = host.as_mut().preview_chart()?;
        picker.play_preview(chart, output, suppress)?;
        let video = !chart.video.bytes.is_empty();
        let image = chart.preview_background();
        if !image.is_empty() {
            let path = image.to_vec();
            host.as_mut().background(&path)?;
        }
        if video && host.videos_enabled()? {
            host.start_video()?;
        }
        Ok(())
    }
}

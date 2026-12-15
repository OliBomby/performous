//! Folder menu navigation. Paths in the directory are suitable for file
//! access, while saved preferences use the platform's narrow spelling.
use super::ffi::{Action, Caption, FolderHost, FolderLabels, Location, NavButton, State, Style};
use crate::graph::{
    self,
    ffi::{AudioDevicesTheme, Painter, Window},
};
use crate::library::{Directory, directory, ffi::FolderAction};
use std::pin::Pin;

pub struct FolderPicker {
    theme: Option<AudioDevicesTheme>,
    nav: State,
    listing: Directory,
    labels: FolderLabels,
    captions: Vec<Caption>,
}

pub fn folder_picker() -> Box<FolderPicker> {
    Box::new(FolderPicker {
        theme: None,
        nav: super::state(),
        listing: Directory::default(),
        labels: FolderLabels::default(),
        captions: Vec::new(),
    })
}

impl FolderPicker {
    pub fn open(
        &mut self,
        painter: &Painter,
        host: Pin<&mut FolderHost>,
        home: Location,
        labels: FolderLabels,
    ) -> graph::AssetResult<()> {
        self.theme = Some(graph::audio_devices_theme(painter)?);
        self.labels = labels;
        self.populate(host, home)?;
        Ok(())
    }

    fn populate(
        &mut self,
        mut host: Pin<&mut FolderHost>,
        location: Location,
    ) -> Result<(), cxx::Exception> {
        self.nav.reset();
        self.captions.clear();
        let configured = host.as_mut().folders()?.contains(&location.native);
        self.listing = directory(&location.root, &location.parent, host.hidden()?, configured);
        if !self.listing.warning.is_empty() {
            host.warning(&location.root, &self.listing.warning, false)?;
        }
        self.captions.reserve(self.listing.rows.len());
        for row in &self.listing.rows {
            let caption = match row.action {
                FolderAction::Hide => self.labels.hide.clone(),
                FolderAction::Show => self.labels.show.clone(),
                FolderAction::Add => self.labels.add.clone(),
                FolderAction::Remove => self.labels.remove.clone(),
                FolderAction::Parent => self.labels.parent.clone(),
                FolderAction::Child => match host.display_name(&row.path) {
                    Ok(name) => Caption {
                        name,
                        comment: self.labels.child.clone(),
                    },
                    // Keep the preceding options selectable on a display
                    // conversion error, as in the original folder menu.
                    Err(error) => {
                        host.warning(&location.root, error.what(), true)?;
                        break;
                    }
                },
                _ => break,
            };
            self.captions.push(caption);
        }
        Ok(())
    }

    pub fn control(
        &mut self,
        mut host: Pin<&mut FolderHost>,
        button: NavButton,
    ) -> Result<(), cxx::Exception> {
        match self.nav.navigate(Style::Paths, button, self.captions.len()) {
            Action::Pause => host.pause()?,
            Action::ReturnHome => host.intro()?,
            Action::Decrease | Action::Activate if !self.captions.is_empty() => {
                let index = self.nav.selected as usize;
                host.selected(&self.captions[index].name)?;
                let target = host.location(&self.listing.rows[index].path)?;
                let before = host.hidden()?;
                let mut hidden = before;
                self.listing
                    .choose(index, &target.native, host.as_mut().folders()?, &mut hidden);
                if hidden != before {
                    host.as_mut().show_hidden(hidden)?;
                }
                self.populate(host, target)?;
            }
            _ => (),
        }
        Ok(())
    }

    pub fn close(&mut self) {
        self.theme = None;
    }

    pub fn paint(
        &mut self,
        painter: &Painter,
        mut window: Pin<&mut Window>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let theme = self.theme.as_mut().ok_or("Missing folder theme")?;
        painter.image_at(window.as_mut(), &theme.bg, &painter.area(&theme.bg))?;
        let mut highlight = painter.area(&theme.back_h);
        highlight.stretch(0., 0.065);
        let list = self
            .nav
            .layout(Style::Paths, self.captions.len(), false, 0., 0.);
        for row in &list.rows[..list.count] {
            let caption = &self.captions[row.index];
            if row.selected {
                highlight
                    .left_at(list.x - list.margin)
                    .center(list.highlight);
                painter.image_at(window.as_mut(), &theme.back_h, &highlight)?;
            }
            let alpha = if row.selected { 1. } else { 0.8 };
            painter.alpha(window.as_mut(), alpha, |window| {
                theme.device.dimensions.left_at(list.x).center(row.y);
                theme
                    .device
                    .draw_bytes(painter, window, caption.name.as_bytes())
            })?;
        }
        let current = self
            .captions
            .get(self.nav.selected as usize)
            .ok_or("Missing folder selection")?;
        let mut area = painter.area(&theme.comment_bg);
        area.center(0.).screen_bottom(-0.01);
        painter.image_at(window.as_mut(), &theme.comment_bg, &area)?;
        theme
            .comment
            .dimensions
            .left_at(-0.48)
            .screen_bottom(-0.028);
        theme
            .comment
            .draw_bytes(painter, window, current.comment.as_bytes())?;
        Ok(())
    }
}

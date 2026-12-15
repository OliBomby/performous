//! Folder menu navigation. Paths in the directory are suitable for file
//! access, while saved preferences use the platform's narrow spelling.
use super::ffi::{Action, Caption, FolderHost, FolderLabels, Location, NavButton, State, Style};
use crate::library::{Directory, directory, ffi::FolderAction};
use std::pin::Pin;

pub struct FolderPicker {
    nav: State,
    listing: Directory,
    labels: FolderLabels,
    captions: Vec<Caption>,
}

pub fn folder_picker() -> Box<FolderPicker> {
    Box::new(FolderPicker {
        nav: super::state(),
        listing: Directory::default(),
        labels: FolderLabels::default(),
        captions: Vec::new(),
    })
}

impl FolderPicker {
    pub fn open(
        &mut self,
        host: Pin<&mut FolderHost>,
        home: Location,
        labels: FolderLabels,
    ) -> Result<(), cxx::Exception> {
        self.labels = labels;
        self.populate(host, home)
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

    pub fn paint(&self, mut host: Pin<&mut FolderHost>) -> Result<(), Box<dyn std::error::Error>> {
        host.as_mut().background(0.065)?;
        let list = self
            .nav
            .layout(Style::Paths, self.captions.len(), false, 0., 0.);
        for row in &list.rows[..list.count] {
            let caption = &self.captions[row.index];
            if row.selected {
                host.as_mut()
                    .highlight(list.x - list.margin, list.highlight)?;
            }
            let alpha = if row.selected { 1. } else { 0.8 };
            host.as_mut().title(row, &caption.name, list.x, alpha)?;
        }
        let current = self
            .captions
            .get(self.nav.selected as usize)
            .ok_or("Missing folder selection")?;
        host.comment(&current.comment)?;
        Ok(())
    }
}

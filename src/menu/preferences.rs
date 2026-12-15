//! Apply settings on the input thread. A change to the stereo mode
//! rebuilds the shaders immediately, even before preferences are saved.
use super::{
    Intro,
    ffi::{IntroAction, ItemKind, NavButton, Preferences, ScreenInput, Shortcut, Style},
    settings_key,
};
use crate::{
    logging::{
        ffi::{Level, System},
        record,
    },
    settings::ffi::Effect,
};
use std::pin::Pin;

fn shortcut(
    mut host: Pin<&mut Preferences>,
    event: &ScreenInput<'_>,
    style: Style,
    depth: u32,
    binding: Option<&str>,
) -> Result<(), cxx::Exception> {
    if !event.pressed {
        return Ok(());
    }
    let edit = settings_key(style, depth, event);
    match edit.action {
        Shortcut::Reset if style == Style::Paths => {
            for binding in ["paths/songs", "paths/system"] {
                host.as_mut().item(binding)?.restore(edit.system);
            }
        }
        Shortcut::Reset => {
            if let Some(binding) = binding {
                host.as_mut().item(binding)?.restore(edit.system);
            }
        }
        Shortcut::Save => {
            host.as_mut().save_config(edit.system)?;
            host.flash(if edit.system {
                "Settings saved as system defaults."
            } else {
                "Settings saved."
            })?;
        }
        _ => (),
    }
    Ok(())
}

pub(super) fn paths_key(
    host: Pin<&mut Preferences>,
    event: &ScreenInput<'_>,
) -> Result<(), cxx::Exception> {
    shortcut(host, event, Style::Paths, 0, None)
}

fn change(
    mut host: Pin<&mut Preferences>,
    binding: &str,
    item: &cxx::SharedPtr<super::ffi::Item>,
    direction: i32,
) -> Result<(), Box<dyn std::error::Error>> {
    // Read through the bound handle only outside the mutable edit.
    let display = |host: &Preferences| -> Result<String, Box<dyn std::error::Error>> {
        Ok(String::from_utf8(item.label(host.labels())?)?)
    };
    let title = if item.short_desc.is_empty() {
        display(&host)?
    } else {
        item.short_desc.clone()
    };
    record(
        System::LOGGER,
        Level::Debug,
        format!("Trying to change value for menu option={title}").as_bytes(),
    );
    let previous = if item.remembers() {
        display(&host)?
    } else {
        String::new()
    };
    match host
        .as_mut()
        .item(binding)?
        .menu_change(direction, &previous)
    {
        Effect::Language => {
            let name = display(&host)?;
            crate::settings::set_language(host.catalog()?.pin_mut(), &name, true)?;
        }
        Effect::Shaders => {
            record(
                System::OPENGL,
                Level::Info,
                b"Stereo 3D configuration changed, will reset shaders.",
            );
            if let Err(error) = host.as_mut().reset_shaders() {
                record(
                    System::OPENGL,
                    Level::Error,
                    format!("Stereo 3D disabled because shader creation failed. Exception={error}")
                        .as_bytes(),
                );
                host.item(binding)?.value.current.flag = false;
                return Err(error.into());
            }
        }
        _ => (),
    }
    Ok(())
}

impl Intro {
    pub fn key(
        &self,
        host: Pin<&mut Preferences>,
        event: &ScreenInput<'_>,
    ) -> Result<(), cxx::Exception> {
        let binding = self
            .items()
            .get(self.selected())
            .filter(|item| item.kind == ItemKind::Setting)
            .and_then(|item| self.bindings.get(item.binding))
            .map(|(key, _)| key.as_str());
        shortcut(host, event, Style::Intro, self.level(), binding)
    }

    pub fn dispatch(
        &mut self,
        host: Pin<&mut Preferences>,
        button: NavButton,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let cmd = self.handle(button);
        match cmd.action {
            IntroAction::Pause => host.pause()?,
            IntroAction::Enter => record(
                System::LOGGER,
                Level::Debug,
                format!("Selected menu option={}", cmd.name).as_bytes(),
            ),
            IntroAction::Change => {
                if let Some((key, item)) = self.bindings.get(cmd.binding) {
                    change(host, key, item, cmd.direction)?;
                }
            }
            IntroAction::Activate | IntroAction::Quit => {
                record(
                    System::LOGGER,
                    Level::Debug,
                    format!("Entering screen={}...", cmd.name).as_bytes(),
                );
                if cmd.action == IntroAction::Quit {
                    host.finish()?;
                } else {
                    host.activate(&cmd.name)?;
                }
            }
            _ => (),
        }
        Ok(())
    }
}

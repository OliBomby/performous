//! Audio device configuration. A save restarts PortAudio before comparing
//! the requested routes with the streams that actually opened.
use super::{
    Assignment,
    ffi::{Action, Control, Field, NavButton, Notice, Panel, ScreenInput},
};
use crate::menu::{
    ffi::{Shortcut, Style},
    settings_key,
};
use std::pin::Pin;

fn set_lines(control: &mut Control, lines: Vec<String>) {
    control.text.clear();
    control.text.extend(lines.into_iter().map(|line| Field {
        bytes: line.into_bytes(),
    }));
}

impl Assignment {
    pub fn enter(&mut self, mut panel: Pin<&mut Panel>) -> Result<(), Box<dyn std::error::Error>> {
        if self.grid.rows.is_empty() {
            panel.as_mut().notice(Notice::NoDevices)?;
            panel.intro()?;
            return Ok(());
        }
        if !panel.defaults()? {
            let lines = panel
                .as_mut()
                .preferences()?
                .text
                .iter()
                .map(|field| std::str::from_utf8(&field.bytes).map(str::to_owned))
                .collect::<Result<Vec<_>, _>>()?;
            if self.incompatible(&lines) {
                panel.as_mut().notice(Notice::Manual)?;
            }
        }
        self.load(panel.routes()?);
        let mut areas = panel.areas()?;
        self.grid.size_icons(&mut areas.mic, &mut areas.output);
        panel.size_icons(&areas.mic, &areas.output)?;
        Ok(())
    }

    fn reopen(&mut self, mut panel: Pin<&mut Panel>) -> Result<bool, cxx::Exception> {
        panel.as_mut().write()?;
        panel.as_mut().restart()?;
        panel.as_mut().music()?;
        let ok = self.load(panel.routes()?);
        if !ok {
            panel.notice(Notice::Failed)?;
        }
        Ok(ok)
    }

    pub fn dispatch(
        &mut self,
        mut panel: Pin<&mut Panel>,
        button: NavButton,
    ) -> Result<(), cxx::Exception> {
        match self.navigate(button) {
            Action::Cancel => panel.intro()?,
            Action::Pause => panel.pause()?,
            Action::Save => {
                set_lines(panel.as_mut().preferences()?, self.config());
                if self.reopen(panel.as_mut())? {
                    panel.intro()?;
                }
            }
            _ => (),
        }
        Ok(())
    }

    pub fn key(
        &mut self,
        mut panel: Pin<&mut Panel>,
        event: &ScreenInput<'_>,
    ) -> Result<(), cxx::Exception> {
        if event.pressed && !self.grid.rows.is_empty() {
            let cmd = settings_key(Style::Audio, 0, event);
            if cmd.action == Shortcut::Reset {
                // Restart using the defaults without copying the UI over them.
                panel.as_mut().reset(cmd.system)?;
                self.reopen(panel)?;
            }
        }
        Ok(())
    }

    pub fn paint(&self, mut panel: Pin<&mut Panel>, height: f32) -> Result<(), cxx::Exception> {
        panel.as_mut().background()?;
        let grid = &self.grid;
        let mut areas = panel.areas()?;
        if !grid.size_rows(&areas.mic, &mut areas.background, &mut areas.selector) {
            return Ok(());
        }
        for row in &grid.rows {
            areas.background.center(row.y);
            panel.as_mut().row(row, grid.text_x, &areas.background)?;
        }
        for channel in &grid.channels {
            let icon = if channel.output {
                &mut areas.output
            } else {
                &mut areas.mic
            };
            let tint = crate::playback::mic_color(&channel.name);
            channel.place(icon, &mut areas.selector, height);
            panel.as_mut().icon(channel.output, tint, icon)?;
        }
        panel.as_mut().selector(&areas.selector)?;
        panel.help()
    }
}

#[test]
fn replacing_audio_routes_preserves_the_reset_targets() {
    let mut control = Control::default();
    control.append(b"old");
    control.factory_text = control.text.clone();
    control.system_text = control.text.clone();
    set_lines(&mut control, vec!["out=2".into(), "mic=Blue".into()]);
    assert_eq!(control.text.len(), 2);
    assert_eq!(control.text[1].bytes, b"mic=Blue");
    set_lines(&mut control, Vec::new());
    assert!(control.text.is_empty());
    assert_eq!(control.system_text[0].bytes, b"old");
    assert_eq!(control.factory_text, control.system_text);
}

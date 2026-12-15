//! Audio device configuration. A save restarts PortAudio before comparing
//! the requested routes with the streams that actually opened.
use super::{
    Assignment,
    ffi::{Action, Field, NavButton, Panel, ScreenInput},
};
use crate::menu::{
    ffi::{Shortcut, Style},
    settings_key,
};
use crate::settings::ffi::Control;
use std::pin::Pin;

const MANUAL_WARNING: &str = concat!(
    "It seems you have some manual configurations\n",
    "incompatible with this user interface.\n",
    "Saving these settings will override\n",
    "all existing audio device configuration.\n",
    "Your other options changes will be saved too.",
);

fn set_lines(control: &mut Control, lines: Vec<String>) {
    control.text.clear();
    control.text.extend(lines.into_iter().map(|line| Field {
        bytes: line.into_bytes(),
    }));
}

impl Assignment {
    pub fn enter(&mut self, mut panel: Pin<&mut Panel>) -> Result<(), Box<dyn std::error::Error>> {
        if self.grid.rows.is_empty() {
            panel.as_mut().notice("No audio devices found!")?;
            panel.activate("Intro")?;
            return Ok(());
        }
        let item = panel.as_mut().preferences()?;
        if !item.at_default(false)? {
            item.check_list()?;
            let lines = item
                .value
                .text
                .iter()
                .map(|field| std::str::from_utf8(&field.bytes).map(str::to_owned))
                .collect::<Result<Vec<_>, _>>()?;
            if self.incompatible(&lines) {
                panel.as_mut().notice(MANUAL_WARNING)?;
            }
        }
        self.load(panel.routes()?);
        Ok(())
    }

    fn reopen(&mut self, mut panel: Pin<&mut Panel>) -> Result<bool, cxx::Exception> {
        panel.as_mut().save_config(false)?;
        panel.as_mut().restart()?;
        panel.as_mut().music()?;
        let ok = self.load(panel.routes()?);
        if !ok {
            panel.notice("Some devices failed to open!")?;
        }
        Ok(ok)
    }

    pub fn dispatch(
        &mut self,
        mut panel: Pin<&mut Panel>,
        button: NavButton,
    ) -> Result<(), Box<dyn std::error::Error>> {
        match self.navigate(button) {
            Action::Cancel => panel.activate("Intro")?,
            Action::Pause => panel.pause()?,
            Action::Save => {
                let item = panel.as_mut().preferences()?;
                item.check_list()?;
                set_lines(&mut item.value, self.config());
                if self.reopen(panel.as_mut())? {
                    panel.activate("Intro")?;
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
                panel.as_mut().preferences()?.restore(cmd.system);
                self.reopen(panel)?;
            }
        }
        Ok(())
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

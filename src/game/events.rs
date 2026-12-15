//! All platform inputs for this frame must be routed before navigation.
//! A screen callback may change the next action or the active screen.
use super::{
    Desktop,
    ffi::{FrameHost, Key, PlatformInput, ScreenInput},
};
use crate::{
    graph::AssetResult,
    input::{
        ControllerState,
        ffi::{Action, KeyPress},
    },
    settings::Registry,
};
use std::pin::Pin;

impl PlatformInput {
    fn key_press(&self) -> Option<KeyPress> {
        let down = match self.kind {
            0x300 => true,
            0x301 => false,
            _ => return None,
        };
        Some(KeyPress {
            scancode: self.code,
            down,
            modifiers: self.modifiers,
            shortcut: self.shortcut,
            time: self.time,
        })
    }

    fn classify<'a>(&'a self, state: &Desktop) -> ScreenInput<'a> {
        let text = if self.kind == 0x303 {
            self.text.split(|&b| b == 0).next().unwrap_or_default()
        } else {
            &[]
        };
        state.screen_input(self.kind, self.code, self.modifiers, self.shortcut, text)
    }
}

impl Desktop {
    // Singing, score entry and song selection react to non-key activity
    // too. Keep forwarding every event on those screens and unknown ones.
    fn keys_only(&self) -> bool {
        matches!(
            self.active
                .get()
                .and_then(|i| self.screens.get(i))
                .map(|s| s.name.as_str()),
            Some("Intro" | "Paths" | "AudioDevices" | "Playlist" | "Practice")
        )
    }
}

pub(super) fn pump(mut host: Pin<&mut FrameHost>, time: i64) -> AssetResult<()> {
    route(&mut host, time)
}

trait EventHost {
    fn controllers(&mut self) -> &mut ControllerState;
    fn poll(&mut self, time: i64, keys_only: bool) -> AssetResult<PlatformInput>;
    fn desktop(&self) -> &Desktop;
    fn settings(&self) -> &Registry;
    fn show_setting(&mut self, key: &str) -> AssetResult<()>;
    fn forward(&mut self, event: &ScreenInput<'_>) -> AssetResult<()>;
    fn navigate(&mut self, action: &Action) -> AssetResult<()>;
    fn resize_window(&mut self) -> AssetResult<()>;
}

impl EventHost for Pin<&mut FrameHost> {
    fn controllers(&mut self) -> &mut ControllerState {
        self.as_mut().controller_state()
    }

    fn poll(&mut self, time: i64, keys_only: bool) -> AssetResult<PlatformInput> {
        Ok(self.as_mut().poll_input(time, keys_only)?)
    }

    fn desktop(&self) -> &Desktop {
        self.views()
    }

    fn settings(&self) -> &Registry {
        self.as_ref().get_ref().settings()
    }

    fn show_setting(&mut self, key: &str) -> AssetResult<()> {
        Ok(self.as_mut().flash_setting(key)?)
    }

    fn forward(&mut self, event: &ScreenInput<'_>) -> AssetResult<()> {
        self.views().input(event)
    }

    fn navigate(&mut self, action: &Action) -> AssetResult<()> {
        self.as_mut().close_dialog();
        self.views().navigate(action)
    }

    fn resize_window(&mut self) -> AssetResult<()> {
        Ok(self.as_mut().resize()?)
    }
}

fn route(host: &mut impl EventHost, time: i64) -> AssetResult<()> {
    // A single clock sample drives MIDI, repeat timers, joystick motion
    // and keyboard events, even when a screen callback takes a long time.
    host.controllers().poll(time)?;
    let keys_only = host.desktop().keys_only();
    loop {
        let raw = host.poll(time, keys_only)?;
        if !raw.present {
            break;
        }
        if let Some(key) = raw.key_press() {
            // Only read the preferences at the start of a chord. Releases
            // reach the keyboard even when a screen ignores key-up events.
            let modes = if host.controllers().router().needs_modes() {
                host.settings().keyboard_modes()?
            } else {
                Default::default()
            };
            host.controllers().router().dispatch_key(key, modes)?;
            if keys_only && !key.down {
                continue;
            }
        }
        let input = raw.classify(host.desktop());
        match input.action {
            Key::Fullscreen => {
                let binding = host.settings().setting("graphic/fullscreen");
                let mut item = binding.edit();
                let enabled = item.flag()?;
                item.set_flag(!enabled)?;
            }
            Key::Forward => host.forward(&input)?,
            _ => {}
        }
    }

    // Drop the queue borrow before calling a screen. A callback can
    // change the active screen and queue more actions in the same frame.
    while let Some(action) = host.controllers().router().pop_action() {
        if let Some((key, direction)) = host.desktop().volume(action.button) {
            host.settings().setting(key).edit().change(direction);
            host.show_setting(key)?;
        } else {
            host.navigate(&action)?;
        }
    }

    host.resize_window()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{desktop, ffi::Key};

    #[test]
    fn shortcuts_precede_screen_text_and_navigation_follows_all_input() {
        use crate::{
            input::{ffi::NavButton, idle_controllers},
            settings::{blank_item, registry},
        };
        struct Host {
            desktop: Box<Desktop>,
            settings: Box<Registry>,
            controls: Box<ControllerState>,
            events: std::vec::IntoIter<PlatformInput>,
            calls: Vec<&'static str>,
        }
        impl EventHost for Host {
            fn controllers(&mut self) -> &mut ControllerState {
                &mut self.controls
            }
            fn desktop(&self) -> &Desktop {
                &self.desktop
            }
            fn settings(&self) -> &Registry {
                &self.settings
            }
            fn poll(&mut self, time: i64, keys_only: bool) -> AssetResult<PlatformInput> {
                assert_eq!(time, 124);
                assert!(!keys_only);
                Ok(self.events.next().unwrap_or_default())
            }
            fn forward(&mut self, event: &ScreenInput<'_>) -> AssetResult<()> {
                if event.typed {
                    assert!(self.settings.setting("graphic/fullscreen").get().flag()?);
                    assert_eq!(event.text, b"ok");
                    self.calls.push("text");
                }
                Ok(())
            }
            fn show_setting(&mut self, key: &str) -> AssetResult<()> {
                assert_eq!(self.events.len(), 0);
                assert_eq!(key, "audio/preview_volume");
                assert_eq!(self.settings.setting(key).get().count()?, 65);
                self.calls.push("volume");
                Ok(())
            }
            fn navigate(&mut self, action: &Action) -> AssetResult<()> {
                assert_eq!(action.button, NavButton::START);
                assert_eq!(action.time, 123);
                self.calls.push("start");
                Ok(())
            }
            fn resize_window(&mut self) -> AssetResult<()> {
                self.calls.push("resize");
                Ok(())
            }
        }

        let mut desktop = desktop();
        desktop.register_screen("Songs".into(), None);
        desktop.activate("Songs").unwrap();
        desktop.update_screen().unwrap();
        let mut settings = registry();
        for name in [
            "graphic/fullscreen",
            "game/keyboard_guitar",
            "game/keyboard_keytar",
            "game/keyboard_drumkit",
            "game/keyboard_dancepad",
        ] {
            *settings.setup_item(name.into()) = blank_item("bool");
        }
        let volume = settings.setup_item("audio/preview_volume".into());
        *volume = blank_item("uint");
        volume.bounds.maximum = 100.0;
        volume.bounds.step = 5.0;
        volume.set_count(70).unwrap();
        let event = |kind, code, modifiers| PlatformInput {
            present: true,
            kind,
            code,
            modifiers,
            shortcut: 0x40,
            time: 123,
            ..Default::default()
        };
        let mut text = event(0x303, 0, 0);
        text.text[..2].copy_from_slice(b"ok");
        let events = vec![
            event(0x300, 68, 0),
            event(0x301, 68, 0),
            event(0x300, 70, 0),
            event(0x301, 70, 0),
            text,
            event(0x300, 81, 0x40),
            event(0x301, 81, 0),
            event(0x300, 40, 0),
        ]
        .into_iter();
        let mut host = Host {
            desktop,
            settings,
            controls: idle_controllers(),
            events,
            calls: vec![],
        };
        route(&mut host, 124).unwrap();
        assert_eq!(host.calls, ["text", "volume", "start", "resize"]);
        assert!(host.desktop.take_screenshot());
    }

    #[test]
    fn score_entry_and_singing_still_receive_pointer_and_release_events() {
        let mut state = desktop();
        assert!(!state.keys_only());
        for name in ["Intro", "Players", "Sing", "Songs", "Paths", "Other"] {
            state.register_screen(name.to_owned(), None);
            state.activate(name).unwrap();
            state.update_screen().unwrap();
            assert_eq!(state.keys_only(), matches!(name, "Intro" | "Paths"));
        }
    }

    #[test]
    fn typed_bytes_end_at_the_first_terminator_and_do_not_leak_into_the_next_key() {
        let state = desktop();
        let mut raw = PlatformInput {
            present: true,
            kind: 0x303,
            ..Default::default()
        };
        raw.text[..7].copy_from_slice(b"\xc3\xa9\0prev");
        let typed = raw.classify(&state);
        assert!(typed.typed);
        assert_eq!(typed.text, "é".as_bytes());
        raw.kind = 0x300;
        raw.code = 69;
        raw.modifiers = 0x400;
        raw.shortcut = 0xc00;
        let key = raw.classify(&state);
        assert_eq!(key.action, Key::Handled);
        assert!(key.text.is_empty());
        assert!(state.take_screenshot());
    }
}

#[test]
fn the_controller_sees_releases_and_the_platform_timestamp_before_screen_filtering() {
    let mut event = PlatformInput {
        present: true,
        kind: 0x300,
        code: 81,
        modifiers: 0x40,
        shortcut: 0x40,
        time: 23_000_001,
        ..Default::default()
    };
    let mut router = crate::input::router();
    for kind in [0x300, 0x300, 0x301] {
        event.kind = kind;
        let key = event.key_press().unwrap();
        assert_eq!(key.down, kind == 0x300);
        router.dispatch_key(key, Default::default()).unwrap();
    }
    let nav = router.pop_action().unwrap();
    assert_eq!(nav.button, crate::input::ffi::NavButton::VOLUME_DOWN);
    assert_eq!(nav.time, event.time);
    assert!(router.pop_action().is_none());
    event.kind = 0x303;
    assert!(event.key_press().is_none());
}

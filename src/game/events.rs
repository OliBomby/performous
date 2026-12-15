//! All platform inputs for this frame must be routed before navigation.
//! A screen callback may change the next action or the active screen.
use super::{
    Desktop,
    ffi::{FrameHost, Key, PlatformInput, ScreenInput},
};
use crate::input::ffi::KeyPress;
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

    fn classify<'a>(&'a self, state: &mut Desktop) -> ScreenInput<'a> {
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

pub(super) fn pump(
    mut host: Pin<&mut FrameHost>,
    time: i64,
) -> Result<(), Box<dyn std::error::Error>> {
    // A single clock sample drives MIDI, repeat timers, joystick motion
    // and keyboard events, even when a screen callback takes a long time.
    host.as_mut().controller_state().poll(time)?;
    let keys_only = host.as_mut().runtime().keys_only();
    loop {
        let raw = host.as_mut().poll_input(time, keys_only)?;
        if !raw.present {
            break;
        }
        if let Some(key) = raw.key_press() {
            // Only read the preferences at the start of a chord. Releases
            // reach the keyboard even when a screen ignores key-up events.
            let modes = if host.as_mut().controller_state().router().needs_modes() {
                host.settings().keyboard_modes()?
            } else {
                Default::default()
            };
            host.as_mut()
                .controller_state()
                .router()
                .dispatch_key(key, modes)?;
            if keys_only && !key.down {
                continue;
            }
        }
        let input = raw.classify(host.as_mut().runtime());
        match input.action {
            Key::Fullscreen => {
                let binding = host.settings().setting("graphic/fullscreen");
                let mut item = binding.edit();
                let enabled = item.flag()?;
                item.set_flag(!enabled)?;
            }
            Key::Forward => host.as_mut().forward(&input)?,
            _ => {}
        }
    }

    // Drop the queue borrow before calling a screen. A callback can
    // change the active screen and queue more actions in the same frame.
    while let Some(action) = host.as_mut().controller_state().router().pop_action() {
        if let Some((key, direction)) = host.as_mut().runtime().volume(action.button) {
            host.settings().setting(key).edit().change(direction);
            host.as_mut().flash_setting(key)?;
        } else {
            host.as_mut().navigate(&action)?;
        }
    }

    host.resize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{desktop, ffi::Key};

    #[test]
    fn score_entry_and_singing_still_receive_pointer_and_release_events() {
        let mut state = desktop();
        assert!(!state.keys_only());
        for name in ["Intro", "Players", "Sing", "Songs", "Paths", "Other"] {
            state.register_screen(name.to_owned(), None);
            state.activate(name).unwrap();
            let slot = state.next_screen();
            state.entered(slot);
            assert_eq!(state.keys_only(), matches!(name, "Intro" | "Paths"));
        }
    }

    #[test]
    fn typed_bytes_end_at_the_first_terminator_and_do_not_leak_into_the_next_key() {
        let mut state = desktop();
        let mut raw = PlatformInput {
            present: true,
            kind: 0x303,
            ..Default::default()
        };
        raw.text[..7].copy_from_slice(b"\xc3\xa9\0prev");
        let typed = raw.classify(&mut state);
        assert!(typed.typed);
        assert_eq!(typed.text, "é".as_bytes());
        raw.kind = 0x300;
        raw.code = 69;
        raw.modifiers = 0x400;
        raw.shortcut = 0xc00;
        let key = raw.classify(&mut state);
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

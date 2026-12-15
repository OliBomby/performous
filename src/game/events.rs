//! All platform inputs for this frame must be routed before navigation.
//! A screen callback may change the next action or the active screen.
use super::{
    Desktop,
    ffi::{FrameHost, Key, PlatformInput, ScreenInput},
};
use std::pin::Pin;

impl PlatformInput {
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
                .and_then(|i| self.screens.get(i))
                .map(|s| s.name.as_str()),
            Some("Intro" | "Paths" | "AudioDevices" | "Playlist" | "Practice")
        )
    }
}

pub(super) fn pump(mut host: Pin<&mut FrameHost>) -> Result<(), cxx::Exception> {
    let keys_only = host.as_mut().runtime().keys_only();
    loop {
        let raw = host.as_mut().poll_input(keys_only)?;
        if !raw.present {
            break;
        }
        let input = raw.classify(host.as_mut().runtime());
        match input.action {
            Key::Fullscreen => host.as_mut().fullscreen()?,
            Key::Forward => host.as_mut().forward(&input)?,
            _ => {}
        }
    }

    loop {
        let next = host.as_mut().next_action();
        if !next.present {
            break;
        }
        let volume = host.as_mut().runtime().volume(next.action.button);
        if volume.direction != 0 {
            host.as_mut().adjust_volume(volume)?;
        } else {
            host.as_mut().navigate(&next.action)?;
        }
    }

    host.resize()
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
            state.register_screen(name.to_owned(), cxx::UniquePtr::null());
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

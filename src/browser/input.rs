//! Controller priority and transitions for the song picker and jukebox.
use super::Screen;
use super::ffi::{Action, Command, Context, Shortcut};
use crate::input::ffi::{NavButton, NavMenu};

fn command(action: Action, amount: i32) -> Command {
    Command { action, amount }
}

// The order matches the translated titles in Labels::playlist.
const PLAYLIST: [Action; 5] = [
    Action::PlayQueue,
    Action::Shuffle,
    Action::ViewQueue,
    Action::ClearQueue,
    Action::Back,
];

impl Screen {
    pub fn handle(&mut self, button: NavButton, axis: NavMenu, context: Context) -> Command {
        self.timers.idle.value.set(0.0);
        let idle = command(Action::Idle, 0);
        if button == NavButton::PAUSE {
            return command(Action::Pause, 0);
        }
        if matches!(axis, NavMenu::A_PREV | NavMenu::A_NEXT) {
            let dir = if axis == NavMenu::A_PREV { -1 } else { 1 };
            if let Some(popup) = &mut self.popup {
                popup.step(dir, PLAYLIST.len());
                return idle;
            }
            return match self.menu {
                1 => command(Action::Advance, dir),
                2 => command(Action::Sort, dir),
                3 => command(Action::Filter, dir),
                4 => {
                    self.info = (self.info + dir).rem_euclid(5);
                    idle
                }
                _ => idle,
            };
        }
        // These shortcuts precede jukebox controls in the original handler.
        match button {
            NavButton::HOME => return command(Action::Select, 0),
            NavButton::END => return command(Action::Select, -1),
            NavButton::MOREUP => return command(Action::Advance, -10),
            NavButton::MOREDOWN => return command(Action::Advance, 10),
            _ => (),
        }
        if self.jukebox {
            return match (button, axis) {
                (NavButton::CANCEL, _) => {
                    self.jukebox = false;
                    idle
                }
                (NavButton::START, _) => command(Action::Play, 0),
                (_, NavMenu::B_NEXT) => command(Action::Seek, -5),
                (_, NavMenu::B_PREV) => command(Action::Seek, 5),
                _ => idle,
            };
        }
        if button == NavButton::CANCEL {
            if self.menu != 1 {
                self.menu = 1;
                return idle;
            }
            if !self.search.is_empty() {
                self.search.clear();
                return command(Action::ClearSearch, 0);
            }
            if context.filtered {
                return command(Action::Filter, 0);
            }
            return command(Action::Intro, 0);
        }
        if context.empty {
            return idle;
        }
        if button == NavButton::START {
            if let Some(popup) = self.popup.take() {
                let action = PLAYLIST[popup.selected as usize];
                // View activates another screen. Its return resets the picker.
                if action != Action::ViewQueue {
                    self.menu = 1;
                }
                return command(action, popup.selected as i32);
            }
            return match self.menu {
                0 if context.playlist_empty => {
                    self.menu = 1;
                    command(Action::Queue, 0)
                }
                0 => {
                    self.popup = Some(crate::menu::state());
                    idle
                }
                1 => command(Action::Play, 0),
                4 => {
                    self.menu = 1;
                    self.jukebox = true;
                    idle
                }
                _ => idle,
            };
        }
        if matches!(axis, NavMenu::B_PREV | NavMenu::B_NEXT) {
            let dir = if axis == NavMenu::B_PREV { -1 } else { 1 };
            if let Some(popup) = &mut self.popup {
                popup.step(dir, PLAYLIST.len());
                return idle;
            }
            self.menu = (self.menu as i32 - dir).clamp(0, 4) as u32;
        }
        idle
    }
}

impl Screen {
    pub fn shortcut(&mut self, scancode: u32, modifier: bool) -> Shortcut {
        match scancode {
            61 => {
                self.jukebox = !self.jukebox;
                Shortcut::Ignore
            }
            42 => {
                self.search.pop();
                Shortcut::Backspace
            }
            _ if self.jukebox => Shortcut::Ignore,
            21 if modifier => Shortcut::Reload,
            43 => Shortcut::Sort,
            62 => Shortcut::Vocals,
            63 => Shortcut::Band,
            64 => Shortcut::FullBand,
            65 => Shortcut::Dance,
            _ => Shortcut::Ignore,
        }
    }
}

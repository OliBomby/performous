//! Controller priority and transitions for the song picker and jukebox.
use super::ffi::{Action, Axis, Button, Command, Context, Screen};

pub fn screen() -> Screen {
    Screen {
        menu: 1,
        info: 0,
        jukebox: false,
    }
}

fn command(action: Action, amount: i32) -> Command {
    Command { action, amount }
}

impl Screen {
    pub fn handle(&mut self, button: Button, axis: Axis, context: Context) -> Command {
        let idle = command(Action::Idle, 0);
        if button == Button::Pause {
            return command(Action::Pause, 0);
        }
        if matches!(axis, Axis::PrevA | Axis::NextA) {
            let dir = if axis == Axis::PrevA { -1 } else { 1 };
            if context.menu_open {
                return command(Action::MenuMove, dir);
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
            Button::Home => return command(Action::Select, 0),
            Button::End => return command(Action::Select, -1),
            Button::PageUp => return command(Action::Advance, -10),
            Button::PageDown => return command(Action::Advance, 10),
            _ => (),
        }
        if self.jukebox {
            return match (button, axis) {
                (Button::Cancel, _) => {
                    self.jukebox = false;
                    idle
                }
                (Button::Start, _) => command(Action::Play, 0),
                (_, Axis::NextB) => command(Action::Seek, -5),
                (_, Axis::PrevB) => command(Action::Seek, 5),
                _ => idle,
            };
        }
        if button == Button::Cancel {
            if self.menu != 1 {
                self.menu = 1;
                return idle;
            }
            if context.searching {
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
        if button == Button::Start {
            if context.menu_open {
                return command(Action::MenuAction, 0);
            }
            return match self.menu {
                0 if context.playlist_empty => {
                    self.menu = 1;
                    command(Action::Queue, 0)
                }
                0 => command(Action::Playlist, 0),
                1 => command(Action::Play, 0),
                4 => {
                    self.menu = 1;
                    self.jukebox = true;
                    idle
                }
                _ => idle,
            };
        }
        if matches!(axis, Axis::PrevB | Axis::NextB) {
            let dir = if axis == Axis::PrevB { -1 } else { 1 };
            if context.menu_open {
                return command(Action::MenuMove, dir);
            }
            self.menu = (self.menu as i32 - dir).clamp(0, 4) as u32;
        }
        idle
    }
}

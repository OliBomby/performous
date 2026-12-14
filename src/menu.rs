//! Menu navigation and the scrolling lists in the intro, path picker and playlist.
//! A submenu is addressed by its path from the root, never by a pointer into
//! the host's resizable vector of translated options.
#[allow(unsafe_code)]
#[cxx::bridge(namespace = "menus")]
pub mod ffi {
    #[derive(Debug)]
    struct State {
        open: bool,
        parents: Vec<u32>,
        selected: u32,
    }
    #[derive(Copy, Clone, PartialEq, Eq)]
    enum Style {
        Intro,
        Playlist,
        Paths,
    }
    #[derive(Copy, Clone, Default, Debug)]
    struct Row {
        index: usize,
        selected: bool,
        y: f32,
    }
    #[derive(Default, Debug)]
    struct Layout {
        rows: [Row; 13],
        count: usize,
        x: f32,
        margin: f32,
        alpha: f32,
        highlight: f32,
        value_y: f32,
    }

    extern "Rust" {
        fn state() -> State;
        fn reset(self: &mut State);
        fn step(self: &mut State, direction: i32, count: usize);
        fn select(self: &mut State, index: u32, count: usize);
        fn last(self: &mut State, count: usize);
        fn enter(self: &mut State, children: usize);
        fn back(self: &mut State);
        fn layout(
            self: &State,
            style: Style,
            count: usize,
            show_value: bool,
            depth_animation: f64,
            selection_animation: f64,
        ) -> Layout;
    }
}

use ffi::{Layout, Row, State, Style};

pub fn state() -> State {
    State {
        open: true,
        parents: Vec::new(),
        selected: 0,
    }
}

impl State {
    pub fn reset(&mut self) {
        self.parents.clear();
        self.selected = 0;
    }

    pub fn step(&mut self, direction: i32, count: usize) {
        if direction < 0 {
            self.selected = self.selected.saturating_sub(1);
        } else if direction > 0 {
            self.select(self.selected.saturating_add(1), count);
        }
    }

    pub fn select(&mut self, index: u32, count: usize) {
        if (index as usize) < count {
            self.selected = index;
        }
    }

    pub fn last(&mut self, count: usize) {
        self.selected = count.saturating_sub(1).try_into().unwrap_or(u32::MAX);
    }

    pub fn enter(&mut self, children: usize) {
        if children > 0 {
            self.parents.push(self.selected);
            self.selected = 0;
        }
    }

    pub fn back(&mut self) {
        if let Some(parent) = self.parents.pop() {
            self.selected = parent;
        } else {
            self.open = false;
        }
    }

    pub fn layout(
        &self,
        style: Style,
        count: usize,
        show_value: bool,
        depth_animation: f64,
        selection_animation: f64,
    ) -> Layout {
        let (slots, x, margin, top, step, selected_step) = match style {
            Style::Playlist => (7, -0.35, 0.04, -0.15_f32, 0.05, 0.049),
            Style::Paths => (13, -0.45, 0.04, -0.15, 0.03, 0.03),
            _ => (5, -0.35, 0.03, -0.1, 0.065, 0.065),
        };
        let depth = self.parents.len();
        let selected = self.selected as usize;
        // Level two reserves an extra line for the current config value.
        // A list exactly as long as the viewport always starts at zero.
        let first = if count > slots {
            selected
                .saturating_sub(1)
                .min(count - slots + usize::from(depth == 2))
        } else {
            0
        };
        let cursor = (selection_animation - first as f64).max(0.0);
        let mut layout = Layout {
            x,
            margin,
            alpha: (1.0 - (depth_animation - depth as f64).abs().min(1.0)) as f32,
            highlight: (f64::from(top)
                + cursor
                    * if style == Style::Paths {
                        f64::from(0.08_f32)
                    } else {
                        0.065
                    }) as f32,
            value_y: (-0.1
                + (cursor + 1.0)
                    * if style == Style::Playlist {
                        0.08
                    } else {
                        0.065
                    }) as f32,
            ..Layout::default()
        };
        let mut slot = 0;
        for index in first..count {
            if slot >= slots {
                break;
            }
            let selected = index == selected;
            layout.rows[layout.count] = Row {
                index,
                selected,
                y: top + slot as f32 * if selected { selected_step } else { step },
            };
            layout.count += 1;
            slot += 1 + usize::from(selected && show_value && style != Style::Paths);
        }
        layout
    }
}

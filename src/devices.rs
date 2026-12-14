//! PortAudio device assignment, verification and layout. The order of the
//! microphone names is supplied by the platform's existing color registry.
use crate::input::ffi::NavButton;
use ffi::{Action, Channel, Device, Grid, Route};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "devices")]
pub mod ffi {
    extern "C++" {
        include!("performous-core/src/input.rs.h");
        #[namespace = "input"]
        type NavButton = crate::input::ffi::NavButton;
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Action {
        Idle,
        Save,
        Cancel,
        Pause,
    }
    #[derive(Default, Debug)]
    struct Device {
        id: i32,
        index: i32,
        name: String,
        flex: String,
        inputs: i32,
        outputs: i32,
    }
    #[derive(Debug)]
    struct Route {
        index: i32,
        name: String,
    }
    #[derive(Debug)]
    struct Channel {
        name: String,
        output: bool,
        selected: bool,
        x: f32,
        y: f32,
    }
    #[derive(Debug)]
    struct Row {
        label: String,
        y: f32,
        alpha: f32,
    }
    #[derive(Default, Debug)]
    struct Grid {
        width: f32,
        text_x: f32,
        rows: Vec<Row>,
        channels: Vec<Channel>,
    }

    extern "Rust" {
        type Assignment;
        fn assignment(devices: Vec<Device>, colors: Vec<String>) -> Box<Assignment>;
        fn incompatible(self: &Assignment, lines: &[String]) -> bool;
        fn load(self: &mut Assignment, open: &[Route]) -> bool;
        fn config(self: &Assignment) -> Vec<String>;
        fn navigate(self: &mut Assignment, button: NavButton) -> Action;
        fn grid(self: &Assignment) -> &Grid;
    }
}

pub struct Assignment {
    devices: Vec<Device>,
    positions: Vec<Option<usize>>,
    column: usize,
    grid: Grid,
}

const X: f32 = 0.45;
const Y: f32 = 0.18;

pub fn assignment(devices: Vec<Device>, colors: Vec<String>) -> Box<Assignment> {
    let count = colors.len() + 1;
    let height = 2.0 * Y / devices.len().max(1) as f32;
    let step = (X - 0.5 + X) / count as f32;
    let mut grid = Grid {
        width: (X / count as f32 / 1.2).min(height / 1.1),
        text_x: -step * 0.5,
        ..Grid::default()
    };
    for (i, device) in devices.iter().enumerate() {
        let mut label = format!("{} (", device.name);
        if device.inputs > 0 {
            label.push_str(&format!("{} in", device.inputs));
        }
        if device.outputs > 0 {
            if device.inputs > 0 {
                label.push_str(", ");
            }
            label.push_str(&format!("{} out", device.outputs));
        }
        label.push(')');
        grid.rows.push(ffi::Row {
            label,
            y: -Y + i as f32 * height,
            alpha: 1.0,
        });
    }
    for (i, name) in std::iter::once(String::from("OUT"))
        .chain(colors)
        .enumerate()
    {
        grid.channels.push(Channel {
            output: name == "OUT",
            name,
            selected: i == 0,
            x: -X + step * 0.5 + i as f32 * step,
            y: 0.0,
        });
    }
    let mut assignment = Box::new(Assignment {
        devices,
        positions: vec![None; count],
        column: 0,
        grid,
    });
    assignment.update_grid();
    assignment
}

impl Assignment {
    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn incompatible(&self, lines: &[String]) -> bool {
        self.grid.channels.iter().any(|channel| {
            let needle = if channel.output {
                "out="
            } else {
                &channel.name
            };
            lines
                .iter()
                .filter(|line| line.contains(needle))
                .nth(1)
                .is_some()
        })
    }

    /// Check the requested channels against the actual streams, then show
    /// what was opened. A fallback device can satisfy a channel request.
    pub fn load(&mut self, open: &[Route]) -> bool {
        let mut ok = true;
        for (channel, pos) in self.grid.channels.iter().zip(&mut self.positions) {
            let mut found = false;
            let mut actual = None;
            for route in open.iter().filter(|route| route.name == channel.name) {
                found = true;
                if let Some(i) = self.devices.iter().rposition(|d| d.index == route.index) {
                    actual = Some(i);
                }
            }
            ok &= found || pos.is_none();
            *pos = actual;
        }
        self.update_grid();
        ok
    }

    pub fn config(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for device in &self.devices {
            let mut mics = Vec::new();
            let mut output = false;
            for (ch, pos) in self.grid.channels.iter().zip(&self.positions) {
                if pos.is_some_and(|i| self.devices[i].id == device.id) {
                    if ch.output {
                        output = true;
                    } else {
                        mics.push(ch.name.as_str());
                    }
                }
            }
            // Keep separate half-duplex streams when sharing one device.
            if !mics.is_empty() {
                lines.push(format!("dev=\"{}\" mics={}", device.flex, mics.join(",")));
            }
            if output {
                lines.push(format!("dev=\"{}\" out=2", device.flex));
            }
        }
        lines
    }

    pub fn navigate(&mut self, button: NavButton) -> Action {
        use NavButton as B;
        let old = self.column;
        let rows = self.devices.len();
        match button {
            B::CANCEL => return Action::Cancel,
            B::PAUSE => return Action::Pause,
            _ if rows == 0 => return Action::Idle,
            B::START => return Action::Save,
            B::LEFT => self.column = old.saturating_sub(1),
            B::RIGHT => self.column = (old + 1).min(self.positions.len() - 1),
            B::UP | B::DOWN => {
                let row = self.positions[old].unwrap_or(rows);
                let next = if button == B::UP {
                    (row + rows) % (rows + 1)
                } else {
                    (row + 1) % (rows + 1)
                };
                self.positions[old] = (next < rows).then_some(next);
            }
            _ => {}
        }
        // The original checks the previous column against the number of
        // channels even when the device list is longer than that.
        if self.positions[old].is_some_and(|i| i > self.positions.len()) {
            self.positions[old] = None;
        }
        self.update_grid();
        Action::Idle
    }

    fn update_grid(&mut self) {
        let output = self.grid.channels[self.column].output;
        for (row, device) in self.grid.rows.iter_mut().zip(&self.devices) {
            let enabled = if output {
                device.outputs
            } else {
                device.inputs
            };
            row.alpha = if enabled == 0 { 0.5 } else { 1.0 };
        }
        let step = 2.0 * Y / self.devices.len().max(1) as f32;
        for (i, channel) in self.grid.channels.iter_mut().enumerate() {
            channel.selected = i == self.column;
            channel.y = -Y + self.positions[i].unwrap_or(self.devices.len()) as f32 * step;
        }
    }
}

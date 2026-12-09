//! Audio input and playback routing used by the desktop device setup screen.

use performous::audio::AudioDeviceInfo;

/// Microphone route names, in player-color order.
pub const MICROPHONE_COLORS: [&str; 11] = [
    "blue", "red", "green", "yellow", "fuchsia", "orange", "purple", "aqua", "white", "gray",
    "black",
];

/// Column index for stereo playback routing.
pub const OUTPUT_COLUMN: usize = MICROPHONE_COLORS.len();

/// A microphone-color or playback route shown by the device setup view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AudioRouteColumn {
    pub name: &'static str,
    pub device: Option<usize>,
}

/// A configured microphone color mapped to a device input channel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AudioInputAssignment {
    pub color: &'static str,
    pub column: usize,
    pub device: usize,
    pub channel: usize,
}

/// Available audio devices and the selected routes for each microphone color and playback.
#[derive(Clone, Debug)]
pub struct AudioDeviceModel {
    devices: Vec<AudioDeviceInfo>,
    columns: Vec<AudioRouteColumn>,
    selected_column: usize,
}

impl Default for AudioDeviceModel {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl AudioDeviceModel {
    /// Create an unassigned routing model from a device list.
    pub fn new(devices: Vec<AudioDeviceInfo>) -> Self {
        Self {
            devices,
            columns: MICROPHONE_COLORS
                .into_iter()
                .chain(std::iter::once("OUT"))
                .map(|name| AudioRouteColumn { name, device: None })
                .collect(),
            selected_column: 0,
        }
    }

    /// Restore routes from the existing `audio/devices` settings format.
    pub fn from_config(devices: Vec<AudioDeviceInfo>, config: &[String]) -> Self {
        let mut model = Self::new(devices);
        for entry in config {
            let values = parse_device_entry(entry);
            let device = values
                .device
                .as_deref()
                .and_then(|name| find_device(&model.devices, name))
                .or_else(|| {
                    if values.device.is_none() {
                        if values.output_channels > 0 {
                            model
                                .devices
                                .iter()
                                .position(|device| device.output_channels >= 2)
                        } else if !values.microphones.is_empty() {
                            model
                                .devices
                                .iter()
                                .position(|device| device.input_channels > 0)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                });
            let Some(device) = device else { continue };

            for name in values.microphones {
                let column = if name == "*" {
                    model
                        .columns
                        .iter()
                        .take(OUTPUT_COLUMN)
                        .position(|column| column.device.is_none())
                } else {
                    MICROPHONE_COLORS.iter().position(|color| *color == name)
                };
                if let Some(column) = column
                    && model.supports_route(column, device)
                {
                    model.set_route(column, Some(device));
                }
            }
            if values.output_channels >= 2 && model.supports_route(OUTPUT_COLUMN, device) {
                model.set_route(OUTPUT_COLUMN, Some(device));
            }
        }
        model
    }

    pub fn devices(&self) -> &[AudioDeviceInfo] {
        &self.devices
    }

    pub fn columns(&self) -> &[AudioRouteColumn] {
        &self.columns
    }

    pub fn selected_column(&self) -> usize {
        self.selected_column
    }

    /// Move the active role column left or right, clamped to the available roles.
    pub fn move_column(&mut self, delta: isize) {
        let maximum = self.columns.len().saturating_sub(1);
        self.selected_column = self
            .selected_column
            .saturating_add_signed(delta)
            .min(maximum);
    }

    /// Assign the selected role to the next compatible row or to unassigned.
    pub fn move_route(&mut self, delta: isize) {
        if self.devices.is_empty() || delta == 0 {
            return;
        }
        let compatible: Vec<_> = (0..self.devices.len())
            .filter(|device| self.supports_selected_column(*device))
            .collect();
        let Some(current) = self.columns[self.selected_column].device else {
            let device = if delta < 0 {
                compatible.last()
            } else {
                compatible.first()
            };
            self.set_route(self.selected_column, device.copied());
            return;
        };
        let Some(position) = compatible.iter().position(|device| *device == current) else {
            self.set_route(self.selected_column, None);
            return;
        };
        if delta < 0 {
            if position == 0 {
                self.set_route(self.selected_column, None);
            } else {
                self.set_route(self.selected_column, Some(compatible[position - 1]));
            }
        } else if position + 1 == compatible.len() {
            self.set_route(self.selected_column, None);
        } else {
            self.set_route(self.selected_column, Some(compatible[position + 1]));
        }
    }

    /// List configured microphone channels in color order, grouped by device row.
    pub fn microphone_assignments(&self) -> Vec<AudioInputAssignment> {
        let mut channel_counts = vec![0; self.devices.len()];
        let mut assignments = Vec::new();
        for (column, route) in self.columns.iter().take(OUTPUT_COLUMN).enumerate() {
            let Some(device) = route.device else { continue };
            let channel = channel_counts[device];
            channel_counts[device] += 1;
            assignments.push(AudioInputAssignment {
                color: MICROPHONE_COLORS[column],
                column,
                device,
                channel,
            });
        }
        assignments
    }

    /// Serialize valid routes in the legacy `dev="..." mics=...` format.
    pub fn serialize(&self) -> Vec<String> {
        let assignments = self.microphone_assignments();
        let mut output = Vec::new();
        for (device_index, device) in self.devices.iter().enumerate() {
            let microphones: Vec<_> = assignments
                .iter()
                .filter(|assignment| assignment.device == device_index)
                .map(|assignment| assignment.color)
                .collect();
            if !microphones.is_empty() {
                output.push(format!(
                    "dev=\"{}\" mics={}",
                    device.name,
                    microphones.join(",")
                ));
            }
            if self.columns[OUTPUT_COLUMN].device == Some(device_index) {
                output.push(format!("dev=\"{}\" out=2", device.name));
            }
        }
        output
    }

    fn supports_selected_column(&self, device: usize) -> bool {
        self.supports_route(self.selected_column, device)
    }

    fn supports_route(&self, column: usize, device: usize) -> bool {
        let Some(info) = self.devices.get(device) else {
            return false;
        };
        if column == OUTPUT_COLUMN {
            return info.output_channels >= 2;
        }
        let assigned_on_device = self
            .columns
            .iter()
            .take(OUTPUT_COLUMN)
            .enumerate()
            .filter(|(index, route)| *index != column && route.device == Some(device))
            .count();
        info.input_channels > assigned_on_device
    }

    fn set_route(&mut self, column: usize, device: Option<usize>) {
        if let Some(route) = self.columns.get_mut(column) {
            route.device = device;
        }
    }
}

#[derive(Default)]
struct ParsedDeviceEntry {
    device: Option<String>,
    microphones: Vec<String>,
    output_channels: usize,
}

fn parse_device_entry(entry: &str) -> ParsedDeviceEntry {
    let mut parsed = ParsedDeviceEntry::default();
    let mut rest = entry.trim();
    while let Some((key, value)) = rest.split_once('=') {
        let (value, remaining) = if let Some(quoted) = value.trim_start().strip_prefix('"') {
            let Some((value, tail)) = quoted.split_once('"') else {
                break;
            };
            (value, tail)
        } else {
            let value = value.trim_start();
            let split = value.find(char::is_whitespace).unwrap_or(value.len());
            (&value[..split], &value[split..])
        };
        match key.trim() {
            "dev" => parsed.device = Some(value.to_owned()),
            "mics" => {
                parsed.microphones = value
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            "out" => parsed.output_channels = value.parse().unwrap_or_default(),
            _ => {}
        }
        rest = remaining.trim_start();
    }
    parsed
}

fn find_device(devices: &[AudioDeviceInfo], requested: &str) -> Option<usize> {
    if let Ok(index) = requested.parse::<usize>() {
        return devices.get(index).map(|_| index);
    }
    let requested = requested.to_lowercase();
    devices
        .iter()
        .position(|device| device.name.to_lowercase() == requested)
        .or_else(|| {
            devices
                .iter()
                .position(|device| device.name.to_lowercase().contains(&requested))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, input_channels: usize, output_channels: usize) -> AudioDeviceInfo {
        AudioDeviceInfo {
            name: name.into(),
            input_channels,
            output_channels,
        }
    }

    #[test]
    fn row_navigation_skips_devices_without_matching_channel_capability() {
        let devices = vec![device("Output only", 0, 2), device("Mic", 2, 0)];
        let mut model = AudioDeviceModel::new(devices);
        model.move_route(1);
        assert_eq!(model.columns()[0].device, Some(1));
        model.move_column(OUTPUT_COLUMN as isize);
        model.move_route(1);
        assert_eq!(model.columns()[OUTPUT_COLUMN].device, Some(0));
        model.move_route(1);
        assert_eq!(model.columns()[OUTPUT_COLUMN].device, None);
        model.move_route(-1);
        assert_eq!(model.columns()[OUTPUT_COLUMN].device, Some(0));
    }

    #[test]
    fn route_navigation_returns_to_unassigned_and_preserves_input_capacity() {
        let mut model = AudioDeviceModel::new(vec![device("Two inputs", 2, 0)]);
        model.move_route(1);
        model.move_column(1);
        model.move_route(1);
        assert_eq!(model.columns()[0].device, Some(0));
        assert_eq!(model.columns()[1].device, Some(0));
        model.move_column(1);
        model.move_route(1);
        assert_eq!(model.columns()[2].device, None);
        model.move_column(-2);
        model.move_route(-1);
        assert_eq!(model.columns()[0].device, None);
    }

    #[test]
    fn settings_routes_round_trip_with_grouped_microphone_channels() {
        let devices = vec![device("USB Mic", 2, 2), device("Second Mic", 1, 0)];
        let saved = vec![
            "dev=\"USB Mic\" mics=blue,red".to_owned(),
            "dev=\"USB Mic\" out=2".to_owned(),
            "dev=\"Second Mic\" mics=green".to_owned(),
        ];
        let model = AudioDeviceModel::from_config(devices, &saved);
        assert_eq!(model.columns()[0].device, Some(0));
        assert_eq!(model.columns()[1].device, Some(0));
        assert_eq!(model.columns()[2].device, Some(1));
        assert_eq!(model.columns()[OUTPUT_COLUMN].device, Some(0));
        assert_eq!(
            model.microphone_assignments(),
            vec![
                AudioInputAssignment {
                    color: "blue",
                    column: 0,
                    device: 0,
                    channel: 0
                },
                AudioInputAssignment {
                    color: "red",
                    column: 1,
                    device: 0,
                    channel: 1
                },
                AudioInputAssignment {
                    color: "green",
                    column: 2,
                    device: 1,
                    channel: 0
                },
            ]
        );
        assert_eq!(model.serialize(), saved);
    }
}

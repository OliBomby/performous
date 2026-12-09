//! Controller profile parsing and translation of raw device events.
//!
//! Profiles retain the XML mapping semantics used by `data/config/controllers.xml`:
//! the first matching profile (in name order) owns a device, axis directions are
//! emitted as clamped half-axis values, hats are expanded into four buttons, and
//! repeated values are suppressed per source and mapped action.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use regex::Regex;
use roxmltree::Document;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SourceType {
    Joystick,
    Midi,
    Keyboard,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SourceId {
    pub kind: SourceType,
    pub device: u32,
    /// MIDI channels are one-based; keyboard/controller sources usually use 0.
    pub channel: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceType {
    Generic,
    Vocals,
    Guitar,
    Drums,
    Keytar,
    Piano,
    Dancepad,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Action {
    #[default]
    Unassigned,
    Start,
    Cancel,
    Pause,
    Up,
    Down,
    Left,
    Right,
    MoreUp,
    MoreDown,
    VolumeUp,
    VolumeDown,
    Home,
    End,
    GuitarGreen,
    GuitarRed,
    GuitarYellow,
    GuitarBlue,
    GuitarOrange,
    GuitarPickDown,
    GuitarPickUp,
    GuitarGodMode,
    GuitarWhammy,
    DrumKick,
    DrumRed,
    DrumYellow,
    DrumBlue,
    DrumGreen,
    DrumYellowTom,
    DrumBlueTom,
    DrumGreenTom,
    DrumYellowCymbal,
    DrumBlueCymbal,
    DrumGreenCymbal,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeytarGodMode,
    KeytarWhammy,
    DanceLeft,
    DanceDown,
    DanceUp,
    DanceRight,
    DanceDownLeft,
    DanceDownRight,
    DanceUpLeft,
    DanceUpRight,
}

impl Action {
    fn parse(name: &str, profile_type: DeviceType) -> Option<Self> {
        let name = name.trim().replace('-', "_").to_ascii_uppercase();
        let action = match name.as_str() {
            "" => return Some(Self::Unassigned),
            "START" => Self::Start,
            "CANCEL" => Self::Cancel,
            "PAUSE" => Self::Pause,
            "LEFT" if profile_type == DeviceType::Dancepad => Self::DanceLeft,
            "DOWN" if profile_type == DeviceType::Dancepad => Self::DanceDown,
            "UP" if profile_type == DeviceType::Dancepad => Self::DanceUp,
            "RIGHT" if profile_type == DeviceType::Dancepad => Self::DanceRight,
            "UP" => Self::Up,
            "DOWN" => Self::Down,
            "LEFT" => Self::Left,
            "RIGHT" => Self::Right,
            "MOREUP" => Self::MoreUp,
            "MOREDOWN" => Self::MoreDown,
            "VOLUME_UP" => Self::VolumeUp,
            "VOLUME_DOWN" => Self::VolumeDown,
            "HOME" => Self::Home,
            "END" => Self::End,
            "GREEN" if profile_type == DeviceType::Guitar => Self::GuitarGreen,
            "RED" if profile_type == DeviceType::Guitar => Self::GuitarRed,
            "YELLOW" if profile_type == DeviceType::Guitar => Self::GuitarYellow,
            "BLUE" if profile_type == DeviceType::Guitar => Self::GuitarBlue,
            "ORANGE" if profile_type == DeviceType::Guitar => Self::GuitarOrange,
            "PICK_DOWN" => Self::GuitarPickDown,
            "PICK_UP" => Self::GuitarPickUp,
            "GODMODE" if profile_type == DeviceType::Guitar => Self::GuitarGodMode,
            "WHAMMY" if profile_type == DeviceType::Guitar => Self::GuitarWhammy,
            "KICK" => Self::DrumKick,
            "RED" if profile_type == DeviceType::Drums => Self::DrumRed,
            "YELLOW" if profile_type == DeviceType::Drums => Self::DrumYellow,
            "BLUE" if profile_type == DeviceType::Drums => Self::DrumBlue,
            "GREEN" if profile_type == DeviceType::Drums => Self::DrumGreen,
            "YELLOW_TOM" => Self::DrumYellowTom,
            "BLUE_TOM" => Self::DrumBlueTom,
            "GREEN_TOM" => Self::DrumGreenTom,
            "YELLOW_CYMBAL" => Self::DrumYellowCymbal,
            "BLUE_CYMBAL" => Self::DrumBlueCymbal,
            "GREEN_CYMBAL" => Self::DrumGreenCymbal,
            "C" => Self::KeyC,
            "D" => Self::KeyD,
            "E" => Self::KeyE,
            "F" => Self::KeyF,
            "G" => Self::KeyG,
            "GODMODE" if profile_type == DeviceType::Keytar => Self::KeytarGodMode,
            "WHAMMY" if profile_type == DeviceType::Keytar => Self::KeytarWhammy,
            "DOWN_LEFT" => Self::DanceDownLeft,
            "DOWN_RIGHT" => Self::DanceDownRight,
            "UP_LEFT" => Self::DanceUpLeft,
            "UP_RIGHT" => Self::DanceUpRight,
            _ => return None,
        };
        Some(action)
    }

    fn navigation(self, device_type: DeviceType) -> Option<Nav> {
        match self {
            Self::Start | Self::DrumKick => Some(Nav::Start),
            Self::Cancel => Some(Nav::Cancel),
            Self::Pause => Some(Nav::Pause),
            Self::Up | Self::DanceUp | Self::DrumYellow | Self::DrumYellowTom => Some(Nav::Up),
            Self::Down | Self::DanceDown | Self::DrumBlue | Self::DrumBlueTom => Some(Nav::Down),
            Self::Left | Self::DanceLeft | Self::DrumRed => Some(Nav::Left),
            Self::Right | Self::DanceRight | Self::DrumGreen | Self::DrumGreenTom => {
                Some(Nav::Right)
            }
            Self::MoreUp | Self::DanceDownRight => Some(Nav::MoreUp),
            Self::MoreDown | Self::DanceUpLeft => Some(Nav::MoreDown),
            Self::VolumeUp => Some(Nav::VolumeUp),
            Self::VolumeDown => Some(Nav::VolumeDown),
            Self::Home => Some(Nav::Home),
            Self::End => Some(Nav::End),
            Self::GuitarPickDown if device_type == DeviceType::Guitar => Some(Nav::Down),
            Self::GuitarPickUp if device_type == DeviceType::Guitar => Some(Nav::Up),
            Self::DanceUpRight | Self::DanceDownLeft => Some(Nav::Some),
            Self::GuitarGreen
            | Self::GuitarRed
            | Self::GuitarYellow
            | Self::GuitarBlue
            | Self::GuitarOrange
            | Self::GuitarGodMode
            | Self::GuitarWhammy
            | Self::DrumYellowCymbal
            | Self::DrumBlueCymbal
            | Self::DrumGreenCymbal
            | Self::KeyC
            | Self::KeyD
            | Self::KeyE
            | Self::KeyF
            | Self::KeyG
            | Self::KeytarGodMode
            | Self::KeytarWhammy => Some(Nav::Some),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Nav {
    Some,
    Start,
    Cancel,
    Pause,
    Up,
    Down,
    Left,
    Right,
    MoreUp,
    MoreDown,
    VolumeUp,
    VolumeDown,
    Home,
    End,
}

impl Nav {
    fn repeats(self) -> bool {
        matches!(
            self,
            Self::Up
                | Self::Down
                | Self::Left
                | Self::Right
                | Self::MoreUp
                | Self::MoreDown
                | Self::VolumeUp
                | Self::VolumeDown
                | Self::Home
                | Self::End
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum HardwareControl {
    Button(u32),
    Axis(u32),
    Hat(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct HardwareEvent {
    pub source: SourceId,
    pub device_name: String,
    pub control: HardwareControl,
    pub value: f64,
    /// Monotonic time in seconds.
    pub time: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MappedEvent {
    pub source: SourceId,
    pub device_type: DeviceType,
    pub action: Action,
    pub value: f64,
    pub time: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavigationEvent {
    pub source: SourceId,
    pub device_type: DeviceType,
    pub button: Nav,
    pub menu: Option<MenuDirection>,
    pub time: f64,
    pub repeat: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuDirection {
    APrevious,
    ANext,
    BPrevious,
    BNext,
}

#[derive(Clone, Debug)]
struct Mapping {
    map: Action,
    negative: Action,
    positive: Action,
    up: Action,
    down: Action,
    left: Action,
    right: Action,
}

#[derive(Clone, Debug)]
struct Profile {
    name: String,
    source: SourceType,
    device_type: DeviceType,
    description: String,
    device_regex: Option<Regex>,
    device_min: u32,
    device_max: u32,
    channel_min: u32,
    channel_max: u32,
    latency: f64,
    mappings: HashMap<HardwareControl, Mapping>,
}

impl Profile {
    fn matches(&self, event: &HardwareEvent) -> bool {
        event.source.kind == self.source
            && (self.device_min..=self.device_max).contains(&event.source.device)
            && (self.channel_min..=self.channel_max).contains(&event.source.channel)
            && self
                .device_regex
                .as_ref()
                .is_none_or(|regex| regex.is_match(&event.device_name))
    }
}

/// Stateful controller profile resolver and raw-event mapper.
#[derive(Default)]
pub struct ControllerMapper {
    profiles: BTreeMap<String, Profile>,
    assignments: HashMap<SourceId, Option<String>>,
    last_values: HashMap<(SourceId, Action), f64>,
    nav_events: VecDeque<NavigationEvent>,
    repeats: HashMap<Nav, RepeatState>,
}

#[derive(Clone, Debug)]
struct RepeatState {
    event: NavigationEvent,
    repeat: u32,
    next_at: f64,
}

impl ControllerMapper {
    /// Parse controller definitions from a `controllers.xml` document.
    pub fn from_xml(xml: &str) -> Result<Self, String> {
        let document = Document::parse(xml).map_err(|error| error.to_string())?;
        let mut mapper = Self::default();
        let root = document.root_element();
        for (section, source) in [
            ("joystick", SourceType::Joystick),
            ("midi", SourceType::Midi),
        ] {
            let Some(section_node) = root.children().find(|node| node.has_tag_name(section)) else {
                continue;
            };
            for node in section_node
                .children()
                .filter(|node| node.has_tag_name("controller"))
            {
                let Some(profile) = parse_profile(node, source)? else {
                    continue;
                };
                mapper.profiles.insert(profile.name.clone(), profile);
            }
        }
        Ok(mapper)
    }

    /// Load system and user definitions; a user profile with the same name overrides the system one.
    pub fn load_profiles(system: &Path, user: Option<&Path>) -> Result<Self, String> {
        let mut mapper =
            Self::from_xml(&std::fs::read_to_string(system).map_err(|error| error.to_string())?)?;
        if let Some(user) = user.filter(|path| path.is_file()) {
            let overrides =
                Self::from_xml(&std::fs::read_to_string(user).map_err(|error| error.to_string())?)?;
            mapper.profiles.extend(overrides.profiles);
        }
        Ok(mapper)
    }

    pub fn profile_count(&self) -> usize {
        self.profiles.len()
    }

    /// True after this physical input has been assigned to a controller profile.
    pub fn has_profile(&self, source: SourceId) -> bool {
        self.assignments.get(&source).is_some_and(Option::is_some)
    }

    /// Check whether an attached joystick name matches any configured joystick profile.
    pub fn has_joystick_profile(&self, device_name: &str) -> bool {
        self.profiles.values().any(|profile| {
            profile.source == SourceType::Joystick
                && profile
                    .device_regex
                    .as_ref()
                    .is_none_or(|regex| regex.is_match(device_name))
        })
    }

    /// True if the source is assigned to a joystick profile (even if an individual control is unmapped).
    pub fn has_joystick_source(&self, source: SourceId) -> bool {
        self.assignments
            .get(&source)
            .and_then(Option::as_ref)
            .and_then(|name| self.profiles.get(name))
            .is_some_and(|profile| profile.source == SourceType::Joystick)
    }

    pub fn profile_names(&self) -> impl Iterator<Item = &str> {
        self.profiles.keys().map(String::as_str)
    }

    pub fn profile_description(&self, name: &str) -> Option<&str> {
        self.profiles
            .get(name)
            .map(|profile| profile.description.as_str())
    }

    /// Assign a source to the first matching profile, then translate one event.
    pub fn process(&mut self, event: HardwareEvent) -> Vec<MappedEvent> {
        let candidate = self
            .profiles
            .iter()
            .find(|(_, profile)| profile.matches(&event))
            .map(|(name, _)| name.clone());
        let profile_name = self
            .assignments
            .entry(event.source)
            .or_insert(candidate)
            .clone();
        let Some(profile_name) = profile_name else {
            return Vec::new();
        };
        let Some((device_type, latency, mapping)) =
            self.profiles.get(&profile_name).and_then(|profile| {
                profile
                    .mappings
                    .get(&event.control)
                    .map(|mapping| (profile.device_type, profile.latency, mapping.clone()))
            })
        else {
            return Vec::new();
        };
        let event_time = event.time - latency;
        let mut mapped = Vec::new();
        self.push_action(
            &mut mapped,
            &event,
            device_type,
            mapping.map,
            event.value,
            event_time,
        );
        self.push_action(
            &mut mapped,
            &event,
            device_type,
            mapping.positive,
            event.value.clamp(0.0, 1.0),
            event_time,
        );
        self.push_action(
            &mut mapped,
            &event,
            device_type,
            mapping.negative,
            (-event.value).clamp(0.0, 1.0),
            event_time,
        );
        if let HardwareControl::Hat(_) = event.control {
            let bits = event.value as u32;
            self.push_action(
                &mut mapped,
                &event,
                device_type,
                mapping.up,
                f64::from(bits & 1 != 0),
                event_time,
            );
            self.push_action(
                &mut mapped,
                &event,
                device_type,
                mapping.down,
                f64::from(bits & 4 != 0),
                event_time,
            );
            self.push_action(
                &mut mapped,
                &event,
                device_type,
                mapping.left,
                f64::from(bits & 8 != 0),
                event_time,
            );
            self.push_action(
                &mut mapped,
                &event,
                device_type,
                mapping.right,
                f64::from(bits & 2 != 0),
                event_time,
            );
        }
        mapped
    }

    fn push_action(
        &mut self,
        output: &mut Vec<MappedEvent>,
        event: &HardwareEvent,
        device_type: DeviceType,
        action: Action,
        value: f64,
        time: f64,
    ) {
        if action == Action::Unassigned {
            return;
        }
        let key = (event.source, action);
        if self.last_values.get(&key) == Some(&value) {
            return;
        }
        self.last_values.insert(key, value);
        let mapped = MappedEvent {
            source: event.source,
            device_type,
            action,
            value,
            time,
        };
        if let Some(nav) = action.navigation(device_type) {
            let menu = match nav {
                Nav::Up | Nav::Down if device_type == DeviceType::Guitar => {
                    Some(if nav == Nav::Up {
                        MenuDirection::APrevious
                    } else {
                        MenuDirection::ANext
                    })
                }
                Nav::Left | Nav::Right if device_type == DeviceType::Guitar => {
                    Some(if nav == Nav::Left {
                        MenuDirection::BPrevious
                    } else {
                        MenuDirection::BNext
                    })
                }
                Nav::Up | Nav::Down => Some(if nav == Nav::Up {
                    MenuDirection::BPrevious
                } else {
                    MenuDirection::BNext
                }),
                Nav::Left | Nav::Right => Some(if nav == Nav::Left {
                    MenuDirection::APrevious
                } else {
                    MenuDirection::ANext
                }),
                _ => None,
            };
            let nav_event = NavigationEvent {
                source: event.source,
                device_type,
                button: nav,
                menu,
                time,
                repeat: 0,
            };
            if value != 0.0 {
                self.nav_events.push_back(nav_event.clone());
                if nav.repeats() {
                    self.repeats.insert(
                        nav,
                        RepeatState {
                            event: nav_event,
                            repeat: 0,
                            next_at: time + 2.0 / 10.0,
                        },
                    );
                }
            } else if nav.repeats() {
                self.repeats.remove(&nav);
            }
        }
        output.push(mapped);
    }

    /// Drain queued menu events and emit at most one repeat per held direction.
    pub fn drain_navigation(&mut self, now: f64) -> Vec<NavigationEvent> {
        for state in self.repeats.values_mut() {
            if now < state.next_at {
                continue;
            }
            state.repeat += 1;
            state.event.repeat = state.repeat;
            state.event.time = now;
            self.nav_events.push_back(state.event.clone());
            state.next_at += 2.0 / (10.0 + f64::from(state.repeat));
        }
        self.nav_events.drain(..).collect()
    }
}

/// Backwards-friendly desktop name for the stateful controller mapper.
pub type ControllerInputs = ControllerMapper;

fn parse_profile(
    node: roxmltree::Node<'_, '_>,
    source: SourceType,
) -> Result<Option<Profile>, String> {
    let name = required_attribute(node, "name")?.to_owned();
    let device_type = match required_attribute(node, "type")? {
        "guitar" => DeviceType::Guitar,
        "drumkit" => DeviceType::Drums,
        "keytar" => DeviceType::Keytar,
        "piano" => DeviceType::Piano,
        "dancepad" => DeviceType::Dancepad,
        _ => return Ok(None),
    };
    let description = node
        .children()
        .find(|child| child.has_tag_name("description"))
        .and_then(|child| child.text())
        .unwrap_or_default()
        .trim()
        .to_owned();
    let device = node.children().find(|child| child.has_tag_name("device"));
    let device_regex = device
        .and_then(|device| device.attribute("regex"))
        .map(Regex::new)
        .transpose()
        .map_err(|error| format!("controller {name}: invalid device regex: {error}"))?;
    let (device_min, device_max) = parse_bounds(device, 0, u32::MAX)?;
    let (channel_min, channel_max) = parse_bounds(
        node.children().find(|child| child.has_tag_name("channel")),
        0,
        u32::MAX,
    )?;
    let latency = device
        .and_then(|device| device.attribute("latency"))
        .map(str::parse::<f64>)
        .transpose()
        .map_err(|error| format!("controller {name}: invalid latency: {error}"))?
        .unwrap_or_default();
    let mut mappings = HashMap::new();
    if let Some(mapping_node) = node.children().find(|child| child.has_tag_name("mapping")) {
        for item in mapping_node.children().filter(roxmltree::Node::is_element) {
            let hardware = item
                .attribute("hw")
                .ok_or_else(|| format!("controller {name}: mapping has no hw attribute"))?
                .parse::<u32>()
                .map_err(|error| format!("controller {name}: invalid hw value: {error}"))?;
            let control = match item.tag_name().name() {
                "button" => HardwareControl::Button(hardware),
                "axis" => HardwareControl::Axis(hardware),
                "hat" => HardwareControl::Hat(hardware),
                _ => continue,
            };
            let parse_action = |attribute: &str| {
                item.attribute(attribute)
                    .and_then(|value| Action::parse(value, device_type))
                    .unwrap_or(Action::Unassigned)
            };
            // C++ assigns every ButtonMap field on each XML element, so a later
            // duplicate hardware number replaces the earlier mapping completely.
            mappings.insert(
                control,
                Mapping {
                    map: parse_action("map"),
                    negative: parse_action("negative"),
                    positive: parse_action("positive"),
                    up: parse_action("up"),
                    down: parse_action("down"),
                    left: parse_action("left"),
                    right: parse_action("right"),
                },
            );
        }
    }
    Ok(Some(Profile {
        name,
        source,
        device_type,
        description,
        device_regex,
        device_min,
        device_max,
        channel_min,
        channel_max,
        latency,
        mappings,
    }))
}

fn required_attribute<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> Result<&'a str, String> {
    node.attribute(name)
        .ok_or_else(|| format!("controller is missing required {name} attribute"))
}

fn parse_bounds(
    node: Option<roxmltree::Node<'_, '_>>,
    default_min: u32,
    default_max: u32,
) -> Result<(u32, u32), String> {
    let Some(node) = node else {
        return Ok((default_min, default_max));
    };
    let parse = |name: &str, default| -> Result<u32, String> {
        node.attribute(name)
            .map(str::parse)
            .transpose()
            .map_err(|error| format!("invalid {name} bound: {error}"))
            .map(|value| value.unwrap_or(default))
    };
    let min = parse("min", default_min)?;
    let max = parse("max", default_max)?;
    if min > max {
        return Err("minimum bound exceeds maximum bound".into());
    }
    Ok((min, max))
}

/// Adapts gilrs-core physical events to the hardware ordinals consumed by XML profiles.
///
/// Button and axis numbers are positions in gilrs-core's per-device raw code lists.
/// This best matches physical order, though a backend may order them differently from
/// SDL on some platforms; those layouts should retain the generic gamepad fallback.
#[derive(Default)]
pub struct RawJoystick {
    mapper: ControllerMapper,
    dpad: HashMap<SourceId, (f64, f64)>,
}

impl RawJoystick {
    pub fn new(mapper: ControllerMapper) -> Self {
        Self {
            mapper,
            dpad: HashMap::new(),
        }
    }

    pub fn mapper(&self) -> &ControllerMapper {
        &self.mapper
    }
    pub fn mapper_mut(&mut self) -> &mut ControllerMapper {
        &mut self.mapper
    }

    /// Convert one gilrs-core event. `now` is monotonic seconds in the app clock.
    pub fn process(
        &mut self,
        gilrs: &gilrs_core::Gilrs,
        event: gilrs_core::Event,
        now: f64,
    ) -> Vec<MappedEvent> {
        use gilrs_core::{EventType as RawEventType, native_ev_codes};
        let Some(gamepad) = gilrs.gamepad(event.id) else {
            return Vec::new();
        };
        let source = SourceId {
            kind: SourceType::Joystick,
            device: event.id as u32,
            channel: 0,
        };
        let device_name = gamepad.name().to_owned();
        match event.event {
            RawEventType::ButtonPressed(code) | RawEventType::ButtonReleased(code) => {
                let Some(index) = gamepad
                    .buttons()
                    .iter()
                    .position(|candidate| *candidate == code)
                else {
                    return Vec::new();
                };
                let value = if matches!(event.event, RawEventType::ButtonPressed(_)) {
                    1.0
                } else {
                    0.0
                };
                let dpad_bit = if code == native_ev_codes::BTN_DPAD_UP {
                    Some(1)
                } else if code == native_ev_codes::BTN_DPAD_RIGHT {
                    Some(2)
                } else if code == native_ev_codes::BTN_DPAD_DOWN {
                    Some(4)
                } else if code == native_ev_codes::BTN_DPAD_LEFT {
                    Some(8)
                } else {
                    None
                };
                if let Some(bit) = dpad_bit {
                    let state = self.dpad.entry(source).or_default();
                    let component = match bit {
                        1 | 4 => &mut state.1,
                        _ => &mut state.0,
                    };
                    let sign = if matches!(bit, 1 | 8) { -1.0 } else { 1.0 };
                    if value > 0.0 {
                        *component = sign;
                    } else if *component == sign {
                        *component = 0.0;
                    }
                    let hat = u32::from(state.1 < 0.0)
                        | (u32::from(state.0 > 0.0) << 1)
                        | (u32::from(state.1 > 0.0) << 2)
                        | (u32::from(state.0 < 0.0) << 3);
                    return self.mapper.process(HardwareEvent {
                        source,
                        device_name,
                        control: HardwareControl::Hat(0),
                        value: f64::from(hat),
                        time: now,
                    });
                }
                self.mapper.process(HardwareEvent {
                    source,
                    device_name,
                    control: HardwareControl::Button(index as u32),
                    value,
                    time: now,
                })
            }
            RawEventType::AxisValueChanged(raw_value, code) => {
                let Some(index) = gamepad
                    .axes()
                    .iter()
                    .position(|candidate| *candidate == code)
                else {
                    return Vec::new();
                };
                let Some(info) = gamepad.axis_info(code) else {
                    return Vec::new();
                };
                let value = if info.max == info.min {
                    0.0
                } else {
                    (2.0 * (f64::from(raw_value) - f64::from(info.min))
                        / (f64::from(info.max) - f64::from(info.min))
                        - 1.0)
                        .clamp(-1.0, 1.0)
                };
                let value = if value.abs() <= 0.001 { 0.0 } else { value };
                if code == native_ev_codes::AXIS_DPADX || code == native_ev_codes::AXIS_DPADY {
                    let state = self.dpad.entry(source).or_default();
                    if code == native_ev_codes::AXIS_DPADX {
                        state.0 = value;
                    } else {
                        state.1 = value;
                    }
                    let hat = u32::from(state.1 < -0.5)
                        | (u32::from(state.0 > 0.5) << 1)
                        | (u32::from(state.1 > 0.5) << 2)
                        | (u32::from(state.0 < -0.5) << 3);
                    return self.mapper.process(HardwareEvent {
                        source,
                        device_name,
                        control: HardwareControl::Hat(0),
                        value: f64::from(hat),
                        time: now,
                    });
                }
                self.mapper.process(HardwareEvent {
                    source,
                    device_name,
                    control: HardwareControl::Axis(index as u32),
                    value,
                    time: now,
                })
            }
            _ => Vec::new(),
        }
    }
}

/// A live MIDI note receiver. The callback only forwards bytes; parsing and mapping happen on the polling thread.
pub struct MidiReceiver {
    events: Receiver<HardwareEvent>,
    _connections: Vec<midir::MidiInputConnection<()>>,
}

impl MidiReceiver {
    pub fn open() -> Result<Self, String> {
        let (sender, events) = mpsc::channel();
        let probe = midir::MidiInput::new("Performous").map_err(|error| error.to_string())?;
        let ports = probe
            .ports()
            .into_iter()
            .enumerate()
            .map(|(index, port)| {
                let name = probe
                    .port_name(&port)
                    .unwrap_or_else(|_| format!("MIDI device {index}"));
                (index as u32, port.id(), name)
            })
            .collect::<Vec<_>>();
        drop(probe);
        let mut connections = Vec::new();
        for (device, port_id, name) in ports {
            let input = match midir::MidiInput::new("Performous") {
                Ok(input) => input,
                Err(_) => continue,
            };
            let Some(port_index) = input.find_port_by_id(&port_id) else {
                continue;
            };
            let tx = sender.clone();
            let connection = match input.connect(
                &port_index,
                "performous-midi-input",
                move |_timestamp, bytes, _| {
                    let Some((&status, remaining)) = bytes.split_first() else {
                        return;
                    };
                    let command = status & 0xF0;
                    if !matches!(command, 0x80 | 0x90) || remaining.len() < 2 {
                        return;
                    }
                    let channel = u32::from(status & 0x0F) + 1;
                    let velocity = if command == 0x80 { 0 } else { remaining[1] };
                    let _ = tx.send(HardwareEvent {
                        source: SourceId {
                            kind: SourceType::Midi,
                            device: device as u32,
                            channel,
                        },
                        device_name: name.clone(),
                        control: HardwareControl::Button(u32::from(remaining[0])),
                        value: f64::from(velocity) / 127.0,
                        time: 0.0,
                    });
                },
                (),
            ) {
                Ok(connection) => connection,
                Err(_) => continue,
            };
            connections.push(connection);
        }
        Ok(Self {
            events,
            _connections: connections,
        })
    }

    /// Return all MIDI note events received since the prior poll.
    pub fn poll(&self, now: f64) -> Vec<HardwareEvent> {
        let mut events = Vec::new();
        while let Ok(mut event) = self.events.try_recv() {
            event.time = now;
            events.push(event);
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapper() -> ControllerMapper {
        ControllerMapper::from_xml(r#"<controllers><joystick><controller type="guitar" name="test"><description>Guitar</description><device regex="Test Pad" latency="0.02"/><mapping><button hw="2" map="green"/><axis hw="1" negative="left" positive="right"/><axis hw="1" positive="godmode"/><hat hw="0" up="pick_up" down="pick_down" left="left" right="right"/></mapping></controller></joystick></controllers>"#).expect("valid controller XML")
    }

    fn event(control: HardwareControl, value: f64) -> HardwareEvent {
        HardwareEvent {
            source: SourceId {
                kind: SourceType::Joystick,
                device: 0,
                channel: 0,
            },
            device_name: "Test Pad".into(),
            control,
            value,
            time: 1.0,
        }
    }

    #[test]
    fn parses_profiles_and_applies_latency_and_deduplication() {
        let mut mapper = mapper();
        assert_eq!(mapper.profile_count(), 1);
        let mapped = mapper.process(event(HardwareControl::Button(2), 1.0));
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].action, Action::GuitarGreen);
        assert!((mapped[0].time - 0.98).abs() < 1e-10);
        assert!(
            mapper
                .process(event(HardwareControl::Button(2), 1.0))
                .is_empty()
        );
        assert_eq!(
            mapper.process(event(HardwareControl::Button(2), 0.0))[0].value,
            0.0
        );
    }

    #[test]
    fn bundled_controller_profiles_parse() {
        let mapper = ControllerMapper::from_xml(include_str!("../../data/config/controllers.xml"))
            .expect("bundled controller definitions parse");
        assert!(mapper.profile_count() >= 20);
        assert!(mapper.profile_names().any(|name| name == "MIDI_DRUMS"));
    }

    #[test]
    fn axes_and_hats_emit_mapped_directions() {
        let mut mapper = mapper();
        assert_eq!(
            mapper.profiles.values().next().unwrap().mappings[&HardwareControl::Axis(1)].positive,
            Action::GuitarGodMode
        );
        let axis = mapper.process(event(HardwareControl::Axis(1), -0.75));
        assert_eq!(axis.len(), 1);
        assert!(
            axis.iter()
                .any(|event| event.action == Action::GuitarGodMode && event.value == 0.0)
        );
        let hat = mapper.process(event(HardwareControl::Hat(0), 9.0));
        assert!(
            hat.iter()
                .any(|event| event.action == Action::GuitarPickUp && event.value == 1.0)
        );
        assert!(
            hat.iter()
                .any(|event| event.action == Action::Left && event.value == 1.0)
        );
    }
}

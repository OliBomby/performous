//! Controller translation, gameplay input and menu navigation.
//! Hardware timestamps are integer steady-clock nanoseconds.
mod keyboard;
pub use keyboard::{Keyboard, keyboard};
mod profiles;
pub use profiles::parse_profiles;

use std::collections::{BTreeMap, HashMap, VecDeque};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "input")]
pub mod ffi {
    #[repr(i32)]
    #[derive(Debug, PartialEq, Eq, Hash)]
    enum SourceType {
        NONE,
        JOYSTICK,
        MIDI,
        KEYBOARD,
        N,
    }
    #[repr(u32)]
    #[derive(Debug, PartialEq, Eq)]
    enum DevType {
        GENERIC,
        VOCALS,
        GUITAR,
        DRUMS,
        KEYTAR,
        PIANO,
        DANCEPAD,
        N,
    }
    #[repr(i32)]
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum NavButton {
        NONE,
        SOME,
        START,
        CANCEL,
        PAUSE,
        REPEAT = 0x80,
        UP,
        DOWN,
        LEFT,
        RIGHT,
        MOREUP,
        MOREDOWN,
        VOLUME_UP,
        VOLUME_DOWN,
        HOME,
        END,
    }
    #[repr(i32)]
    #[derive(Debug, PartialEq, Eq)]
    enum NavMenu {
        NONE,
        A_PREV,
        A_NEXT,
        B_PREV,
        B_NEXT,
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
    struct Source {
        kind: SourceType,
        device: u32,
        channel: u32,
    }
    #[derive(Debug, Copy, Clone)]
    struct Modes {
        enabled: bool,
        guitar: bool,
        keytar: bool,
        drumkit: bool,
        dancepad: bool,
    }
    #[derive(Debug)]
    struct Key {
        device: DevType,
        button: u32,
        message: String,
    }
    #[derive(Debug, Default)]
    struct MidiNote {
        channel: u32,
        note: u32,
        velocity: u32,
        value: f64,
    }

    #[derive(Debug)]
    struct Mapping {
        hw: u32,
        buttons: [u32; 7],
    }
    #[derive(Debug)]
    struct Profile {
        name: String,
        description: String,
        source: SourceType,
        device: DevType,
        has_regex: bool,
        pattern: String,
        device_min: u32,
        device_max: u32,
        channel_min: u32,
        channel_max: u32,
        latency: f64,
        mappings: Vec<Mapping>,
    }
    #[derive(Default)]
    struct Profiles {
        definitions: Vec<Profile>,
        warnings: Vec<String>,
    }
    #[derive(Debug, Copy, Clone)]
    struct InputEvent {
        source: Source,
        device: DevType,
        hw: u32,
        button: u32,
        nav: NavButton,
        value: f64,
        time: i64,
    }
    #[derive(Debug, Copy, Clone)]
    struct Action {
        source: Source,
        device: DevType,
        button: NavButton,
        menu: NavMenu,
        time: i64,
        repeat: u32,
    }
    struct Batch {
        events: [InputEvent; 7],
        count: usize,
        mapped: bool,
    }
    extern "Rust" {
        type Keyboard;
        fn keyboard() -> Box<Keyboard>;
        fn idle(self: &Keyboard) -> bool;
        fn key(
            self: &mut Keyboard,
            scancode: u32,
            down: bool,
            modifiers: u16,
            shortcut: u16,
            modes: Modes,
        ) -> Key;
        fn joystick_axis(raw: i16) -> f64;
        fn midi_note(message: u32) -> MidiNote;
        fn parse_profiles(text: &str) -> Result<Profiles>;
        fn matches(self: &Profile, source: Source) -> bool;

        type Router;
        fn router() -> Box<Router>;
        fn route(self: &mut Router, event: InputEvent, profile: &Profile) -> Batch;
        fn direct(self: &mut Router, event: &mut InputEvent) -> bool;
        fn process(self: &mut Router, now: i64);
        fn next_action(self: &mut Router, action: &mut Action) -> bool;

        type EventQueue;
        fn queue() -> Box<EventQueue>;
        fn push(self: &mut EventQueue, event: InputEvent);
        fn pop(self: &mut EventQueue, event: &mut InputEvent) -> bool;
    }
}

use ffi::*;
include!(concat!(env!("OUT_DIR"), "/buttons.rs"));

pub const AXIS: u32 = 0x1000_0000;
pub const HAT: u32 = 0x1100_0000;

pub fn joystick_axis(raw: i16) -> f64 {
    let v = (f64::from(raw) + 0.5) / 32767.5;
    if v.abs() <= 0.001 { 0.0 } else { v }
}

/// MIDI Note Off has the same effect as a Note On with zero velocity.
/// Channel zero indicates that this message is unrelated to note input.
pub fn midi_note(message: u32) -> MidiNote {
    let velocity = match message & 0xf0 {
        0x80 => 0,
        0x90 => (message >> 16) & 0xff,
        _ => return MidiNote::default(),
    };
    MidiNote {
        channel: (message & 15) + 1,
        note: (message >> 8) & 0xff,
        velocity,
        value: f64::from(velocity) / 127.0,
    }
}

fn menu(device: DevType, nav: NavButton) -> NavMenu {
    use NavButton as N;
    match (device == DevType::GUITAR, nav) {
        (true, N::UP) | (false, N::LEFT) => NavMenu::A_PREV,
        (true, N::DOWN) | (false, N::RIGHT) => NavMenu::A_NEXT,
        (false, N::UP) | (true, N::LEFT) => NavMenu::B_PREV,
        (false, N::DOWN) | (true, N::RIGHT) => NavMenu::B_NEXT,
        _ => NavMenu::NONE,
    }
}

#[derive(Default)]
pub struct Router {
    values: HashMap<(Source, u32), f64>,
    actions: VecDeque<Action>,
    // All devices share one repeat timer per navigation direction.
    held: BTreeMap<NavButton, Action>,
    previous: i64,
}

pub fn router() -> Box<Router> {
    Box::default()
}

impl Router {
    pub fn route(&mut self, mut event: InputEvent, profile: &Profile) -> Batch {
        event.device = profile.device;
        event.time = event.time.saturating_sub((profile.latency * 1e9) as i64);
        let mut batch = Batch {
            events: [event; 7],
            count: 0,
            mapped: false,
        };
        let Ok(index) = profile.mappings.binary_search_by_key(&event.hw, |m| m.hw) else {
            return batch;
        };
        batch.mapped = true;
        let v = event.value;
        let mut values = [
            v,
            v.clamp(0.0, 1.0),
            (-v).clamp(0.0, 1.0),
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        let count = if (HAT..=HAT + 0xffff).contains(&event.hw) {
            for (slot, mask) in values[3..].iter_mut().zip([1, 4, 8, 2]) {
                *slot = f64::from((v as u32 & mask) != 0);
            }
            7
        } else {
            3
        };
        for (&button, value) in profile.mappings[index].buttons[..count].iter().zip(values) {
            event.button = button;
            event.value = value;
            if self.direct(&mut event) {
                batch.events[batch.count] = event;
                batch.count += 1;
            }
        }
        batch
    }

    pub fn direct(&mut self, event: &mut InputEvent) -> bool {
        if event.button == GENERIC_UNASSIGNED {
            return false;
        }
        let value = self
            .values
            .entry((event.source, event.button))
            .or_insert(f64::NAN);
        if *value == event.value {
            return false;
        }
        *value = event.value;
        event.nav = BUTTONS
            .iter()
            .find(|&&(device, _, id, _)| {
                id == event.button && (device == event.device || device == DevType::GENERIC)
            })
            .map_or(NavButton::NONE, |row| row.3);
        if event.nav == NavButton::NONE {
            return true;
        }
        if event.value != 0.0 {
            let action = Action {
                source: event.source,
                device: event.device,
                button: event.nav,
                menu: menu(event.device, event.nav),
                time: event.time,
                repeat: 0,
            };
            self.actions.push_back(action);
            if event.nav >= NavButton::REPEAT {
                self.held.entry(event.nav).or_insert(action);
            }
        } else {
            self.held.remove(&event.nav);
        }
        true
    }

    pub fn process(&mut self, now: i64) {
        let spike = now.saturating_sub(self.previous) > 50_000_000;
        self.previous = now;
        for action in self.held.values_mut() {
            if spike {
                action.time = now;
                continue;
            }
            let delay = 2.0 / (10.0 + f64::from(action.repeat));
            let elapsed = now.saturating_sub(action.time) as f64 / 1e9;
            if elapsed >= delay {
                // At most one repeat per direction per frame. Keep the fractional
                // frame remainder by advancing from the scheduled time.
                action.repeat = action.repeat.saturating_add(1);
                action.time = action.time.saturating_add((delay * 1e9) as i64);
                self.actions.push_back(*action);
            }
        }
    }

    pub fn next_action(&mut self, action: &mut Action) -> bool {
        let Some(next) = self.actions.pop_front() else {
            return false;
        };
        *action = next;
        true
    }
}

#[derive(Default)]
pub struct EventQueue(VecDeque<InputEvent>);

pub fn queue() -> Box<EventQueue> {
    Box::default()
}

impl EventQueue {
    pub fn push(&mut self, event: InputEvent) {
        self.0.push_back(event);
    }
    pub fn pop(&mut self, event: &mut InputEvent) -> bool {
        let Some(next) = self.0.pop_front() else {
            return false;
        };
        *event = next;
        true
    }
}

//! SDL joystick instances and PortMidi devices both feed the same router.
//! Preserve the instance ID across hotplug and keep the original event time.
use super::{AXIS, GENERIC_UNASSIGNED, HAT, button_debug, ffi::*, joystick_axis};
use std::fmt::Write;

impl Source {
    fn raw(self, hw: u32, value: f64, time: i64) -> InputEvent {
        InputEvent {
            source: self,
            device: DevType::GENERIC,
            hw,
            value,
            time,
            button: GENERIC_UNASSIGNED,
            nav: NavButton::NONE,
        }
    }

    pub fn describe(&self) -> Result<String, &'static str> {
        let Self {
            kind,
            device,
            channel,
        } = *self;
        match kind {
            SourceType::NONE => Ok("(None)".into()),
            SourceType::KEYBOARD => Ok(format!("(Keyboard {device}, instrument {channel})")),
            SourceType::JOYSTICK => Ok(format!("(Joystick {device})")),
            SourceType::MIDI => Ok(format!("(MIDI device {device}, channel {channel})")),
            _ => Err("Unknown SOURCETYPE in controllers.cc SourceId operator<<"),
        }
    }
}

fn joystick(instance: i32) -> Source {
    Source {
        kind: SourceType::JOYSTICK,
        device: instance as u32,
        channel: 0,
    }
}

pub fn joystick_button(instance: i32, index: u8, down: bool, time: i64) -> InputEvent {
    joystick(instance).raw(u32::from(index), f64::from(down), time)
}

pub fn joystick_motion(instance: i32, index: u8, raw: i16, time: i64) -> InputEvent {
    joystick(instance).raw(AXIS + u32::from(index), joystick_axis(raw), time)
}

pub fn joystick_hat(instance: i32, index: u8, value: u8, time: i64) -> InputEvent {
    joystick(instance).raw(HAT + u32::from(index), f64::from(value), time)
}

impl JoyEvent {
    pub fn translate(&self, event: &mut InputEvent) -> bool {
        let time = event.time;
        *event = match self.kind {
            JoyKind::Press | JoyKind::Release => {
                joystick_button(self.instance, self.index, self.kind == JoyKind::Press, time)
            }
            JoyKind::Axis => joystick_motion(self.instance, self.index, self.value, time),
            JoyKind::Hat => joystick_hat(self.instance, self.index, self.value as u8, time),
            _ => return false,
        };
        true
    }
}

impl MidiNote {
    pub fn event(&self, device: u32, time: i64) -> InputEvent {
        Source {
            kind: SourceType::MIDI,
            device,
            channel: self.channel,
        }
        .raw(self.note, self.value, time)
    }
}

impl InputEvent {
    pub fn describe(&self) -> Result<String, &'static str> {
        let mut text = self.source.describe()?;
        let Self {
            button,
            device,
            hw,
            value,
            ..
        } = *self;
        if button != GENERIC_UNASSIGNED {
            let label = button_debug(device, button);
            if label.is_empty() {
                return Err("Invalid Button value in controllers.cc buttonDebug");
            }
            // Mapped events historically print the hardware ID as the value.
            write!(text, " {label} value={hw}").unwrap();
        } else if (AXIS..=AXIS + 0xffff).contains(&hw) {
            write!(text, " axis hw={} value={value}", hw - AXIS).unwrap();
        } else if (HAT..=HAT + 0xffff).contains(&hw) {
            write!(text, " hat hw={} ", hw - HAT).unwrap();
            let mask = value as u32;
            if mask & 15 == 0 {
                text.push_str("centered");
            }
            for (bit, direction) in [(1, "up"), (4, "down"), (8, "left"), (2, "right")] {
                if mask & bit != 0 {
                    text.push_str(direction);
                }
            }
        } else {
            write!(text, " button hw={hw} {value}").unwrap();
        }
        Ok(text)
    }
}

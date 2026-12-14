//! Live controls keep each scalar in its native width. The UI can borrow
//! the active slot directly, while mixer and loader threads read snapshots.
use super::{ffi::*, publish, step_float, step_integer, step_option};

pub fn scalar(kind: &str, value: f64) -> Scalar {
    let mut slot = Scalar::default();
    match kind {
        "bool" => slot.flag = value != 0.0,
        "int" => slot.integer = value as i32,
        "uint" => slot.count = value as u16,
        "float" => slot.decimal = value as f32,
        _ => {}
    }
    slot
}

impl Scalar {
    pub fn number(&self, kind: &str) -> f64 {
        match kind {
            "bool" => f64::from(self.flag),
            "int" => f64::from(self.integer),
            "uint" => f64::from(self.count),
            "float" => f64::from(self.decimal),
            _ => 0.0,
        }
    }
}

pub fn control(entry: &mut Entry) -> Control {
    Control {
        current: scalar(&entry.kind, entry.current.numeric),
        system: scalar(&entry.kind, entry.system.numeric),
        factory: scalar(&entry.kind, entry.factory.numeric),
        labels: std::mem::take(&mut entry.labels),
        selection: 0,
    }
}

impl Control {
    pub fn notify(&self, name: &str, kind: &str) {
        if !name.is_empty() && matches!(kind, "uint" | "float" | "bool") {
            publish(name, self.current.number(kind));
        }
    }

    pub fn advance(&mut self, kind: &str, direction: i32, bounds: Bounds, options: usize) {
        let Bounds {
            minimum,
            maximum,
            step,
        } = bounds;
        let v = &mut self.current;
        match kind {
            "bool" => v.flag = !v.flag,
            "int" => {
                v.integer = step_integer(
                    v.integer,
                    direction,
                    step as i32,
                    minimum as i32,
                    maximum as i32,
                )
            }
            "uint" => {
                v.count = step_integer(
                    i32::from(v.count),
                    direction,
                    step as i32,
                    minimum as i32,
                    maximum as i32,
                ) as u16
            }
            "float" => {
                v.decimal = step_float(
                    v.decimal,
                    direction,
                    step as f32,
                    minimum as f32,
                    maximum as f32,
                )
            }
            "option_list" => self.selection = step_option(self.selection, direction, options),
            _ => {}
        }
    }

    fn baseline(&self, factory: bool) -> Scalar {
        if factory { self.factory } else { self.system }
    }

    pub fn is_default(&self, factory: bool) -> bool {
        self.current == self.baseline(factory)
    }

    pub fn reset(&mut self, factory: bool) {
        self.current = self.baseline(factory);
    }

    pub fn add_label(&mut self, label: &str) -> u16 {
        if !self.labels.iter().any(|name| name == label) {
            self.labels.push(label.to_owned());
        }
        (self.labels.len() - 1) as u16
    }

    pub fn select_label(&mut self, label: &str) -> bool {
        let Some(index) = self.labels.iter().position(|name| name == label) else {
            return false;
        };
        self.current.count = index as u16;
        true
    }

    pub fn select_option(&mut self, index: u16, count: usize) {
        // The native unsigned upper bound is 65535 on an empty list.
        self.selection = index.min(count.wrapping_sub(1) as u16);
    }
}

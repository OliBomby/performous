//! Preview metadata and section navigation shared by the picker and stage.
use super::ffi::{Seek, Timeline};

pub fn timeline() -> Timeline {
    Timeline {
        sections: Vec::new(),
        preview: f64::NAN,
        duration: 0.0,
    }
}

impl Timeline {
    pub fn needs_duration(&self) -> bool {
        self.duration < 1.0
    }

    pub fn needs_preview_duration(&self, band: bool) -> bool {
        self.preview.is_nan() && !band && self.needs_duration()
    }

    pub fn preview_start(&mut self, band: bool, duration: f64) -> f64 {
        // Cache even a fallback after a failed duration probe. An explicit
        // zero is a request to start at the beginning.
        if self.preview.is_nan() {
            self.preview = if band || duration < 50.0 { 5.0 } else { 30.0 };
        }
        self.preview
    }

    fn previous(&self, position: f64) -> Option<usize> {
        // Multiple XML melodies can append overlapping ranges in file order.
        self.sections.iter().rposition(|s| s.begin < position - 1.0)
    }

    pub fn seek(&self, position: f64, forward: bool) -> Seek {
        let section = if forward {
            self.sections.iter().position(|s| s.begin > position)
        } else {
            self.previous(position)
        };
        match section {
            Some(i) => Seek {
                absolute: true,
                seconds: self.sections[i].begin,
                section: i,
            },
            None => Seek {
                absolute: false,
                seconds: if forward { 5.0 } else { -5.0 },
                section: 0,
            },
        }
    }

    pub fn clock_text(&self, seconds: u32) -> String {
        let mut text = format!("{:02}:{:02}", seconds / 60, seconds % 60);
        // The timer applies an additional one-second delay to the seek rule.
        if let Some(i) = self.previous(f64::from(seconds) - 1.0) {
            text.push_str(" - ");
            text.push_str(&self.sections[i].name);
        }
        text
    }
}

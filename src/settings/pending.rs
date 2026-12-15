//! Settings are visited in key order. Apply each side effect before reading
//! the next item, since reopening audio can change the live device settings.
use super::{ffi::*, language_setting, save};
use crate::devices::backend;

pub struct PendingSave {
    system: bool,
    values: Vec<Output>,
}

pub fn pending_save(system: bool) -> Box<PendingSave> {
    Box::new(PendingSave {
        system,
        values: Vec::new(),
    })
}

impl PendingSave {
    pub fn add(&mut self, name: &str, item: &mut Item, language: &str) -> Result<Effect, String> {
        if !item.should_save(name, self.system)? {
            return Ok(Effect::None);
        }

        let mut entry = item
            .value
            .stored_value(name, &item.kind)
            .map_err(|e| e.to_string())?;
        let mut effect = Effect::None;
        match name {
            "audio/backend" => {
                // The menu holds a label index. The file holds a PortAudio host API ID.
                let old = backend(&item.previous)?;
                let new = backend(item.enum_name())?;
                let changed = !item.previous.is_empty() && item.previous != item.enum_name();
                entry.value.numeric = f64::from(if changed { new } else { old });
                if changed {
                    effect = Effect::Restart;
                }
            }
            "game/language" => {
                let setting =
                    language_setting(language, item.enum_name(), !item.previous.is_empty());
                entry.value.numeric = f64::from(setting.id);
                if setting.apply {
                    effect = Effect::Language;
                }
            }
            _ => {}
        }
        if effect != Effect::None {
            let label = item.enum_name().to_owned();
            if !item.value.select_label(&label) {
                return Err(format!(
                    "Enum value {label} not found in {}",
                    item.short_desc
                ));
            }
        }
        self.values.push(entry);
        Ok(effect)
    }

    pub fn entries(&self) -> &[Output] {
        &self.values
    }

    pub fn write(&self, path: &[u8]) -> std::io::Result<bool> {
        save(path, self.entries())?;
        Ok(!self.values.is_empty())
    }
}

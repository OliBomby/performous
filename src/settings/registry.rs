//! Live schema controls. The desktop edits values in place. The scanner
//! also looks up the sorting rules while a menu may be resolving bindings.
use super::{ffi::*, item, load_settings, pending_save};
use crate::logging::{
    ffi::{Level, System},
    record,
};
use cxx::SharedPtr;
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};
use std::pin::Pin;
use std::sync::RwLock;

#[derive(Default)]
pub struct Registry {
    items: RwLock<BTreeMap<String, SharedPtr<Item>>>,
    menus: Vec<Menu>,
}

pub fn registry() -> Box<Registry> {
    Box::default()
}

impl Registry {
    pub fn load(&mut self, decoder: &Decoder) -> Result<(), String> {
        self.install(load_settings(decoder)?);
        Ok(())
    }

    // Install before binding any screen. The registry then retains each
    // handle until teardown, including default entries for unknown keys.
    fn install(&mut self, data: DocumentData) {
        self.menus = data.menus;
        let items = self.items.get_mut().unwrap_or_else(|e| e.into_inner());
        for entry in data.items {
            items.insert(entry.name.clone(), SharedPtr::new(item(entry)));
        }
    }

    pub fn menus(&self) -> &[Menu] {
        &self.menus
    }

    pub fn setting(&self, name: &str) -> SharedPtr<Item> {
        if let Some(value) = self
            .items
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
        {
            return value.clone();
        }
        let mut items = self.items.write().unwrap_or_else(|e| e.into_inner());
        items
            .entry(name.to_owned())
            .or_insert_with(|| SharedPtr::new(Item::default()))
            .clone()
    }

    // Resume after the last key just as a map iterator would. Releasing
    // the lock before each effect allows a restart to bind more settings.
    fn names(&self) -> impl Iterator<Item = String> + '_ {
        let mut previous: Option<String> = None;
        std::iter::from_fn(move || {
            let items = self.items.read().unwrap_or_else(|e| e.into_inner());
            let start = previous.as_deref().map_or(Unbounded, Excluded);
            let (key, _) = items.range::<str, _>((start, Unbounded)).next()?;
            previous = Some(key.clone());
            previous.clone()
        })
    }

    pub fn store(
        &self,
        system: bool,
        mut host: Pin<&mut SaveHost>,
        decoder: &Decoder,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut pending = pending_save(system);
        for name in self.names() {
            let language = if name == "game/language" {
                host.language()?
            } else {
                String::new()
            };
            let current = host.as_mut().setting(&name)?;
            match pending.add(&name, current, &language)? {
                Effect::Restart => {
                    record(
                        System::AUDIO,
                        Level::Info,
                        b"Audio backend changed; will now restart audio subsystem.",
                    );
                    host.as_mut().restart_audio()?;
                }
                Effect::Language => {
                    let chosen = current.enum_name().to_owned();
                    host.as_mut().change_language(&chosen)?;
                }
                _ => {}
            }
        }
        if pending.commit(decoder)? {
            for name in self.names() {
                host.as_mut().setting(&name)?.value.make_system();
            }
            pending.remove_override()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_visits_new_later_bindings_after_restart() {
        let config = Registry::default();
        config.setting("audio/backend");
        config.setting("game/language");
        let mut order = config.names();
        assert_eq!(order.next().as_deref(), Some("audio/backend"));
        config.setting("audio/devices");
        config.setting("audio/a");
        assert_eq!(
            order.collect::<Vec<_>>(),
            ["audio/devices", "game/language"]
        );
    }

    #[test]
    fn scanner_and_screen_resolve_the_same_live_item() {
        let mut config = Registry::default();
        config.install(DocumentData {
            items: vec![Entry {
                name: "game/sorting_ignore".into(),
                kind: "string_list".into(),
                ..Default::default()
            }],
            menus: vec![Menu {
                name: "game".into(),
                ..Default::default()
            }],
        });
        let rules = config.setting("game/sorting_ignore");
        std::thread::scope(|scope| {
            let scanner = scope.spawn(|| config.setting("game/sorting_ignore"));
            for i in 0..50 {
                config.setting(&format!("screen/{i}"));
            }
            assert_eq!(scanner.join().unwrap().as_ptr(), rules.as_ptr());
        });
        assert_eq!(config.menus()[0].name, "game");
        assert_eq!(rules.kind, "string_list");
        assert_eq!(
            config.setting("missing").as_ptr(),
            config.setting("missing").as_ptr()
        );
    }
}

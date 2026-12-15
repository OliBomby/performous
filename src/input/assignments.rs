//! Profile precedence and per-source assignment. Device names come from
//! SDL or PortMidi and are byte strings, including on Windows.
use super::dispatch::report;
use super::ffi::{NativePattern, Profiles, compile_pattern};
use super::{Assignment, Batch, Definition, InputEvent, Profile, Router, Source, SourceState};
use crate::logging::ffi::Level;
use regex::bytes::{Regex, RegexBuilder};
use std::collections::BTreeMap;

struct Controller {
    profile: Profile,
    filter: Filter,
}

#[derive(Default)]
pub struct Bindings {
    // Match in the original std::map order, independent of file order.
    names: BTreeMap<String, usize>,
    controllers: Vec<Controller>,
    assigned: BTreeMap<u32, Option<usize>>,
}

pub fn bindings() -> Box<Bindings> {
    Box::default()
}

pub(super) enum Filter {
    Absent,
    Bytes(Regex),
    Custom(cxx::UniquePtr<NativePattern>),
}

impl Filter {
    fn new(profile: &Profile) -> Result<Self, String> {
        if !profile.has_regex {
            return Ok(Self::Absent);
        }
        Self::expression(&profile.pattern)
    }

    pub(super) fn expression(pattern: &str) -> Result<Self, String> {
        if let Some(regex) = compile(pattern) {
            return Ok(Self::Bytes(regex));
        }
        compile_pattern(pattern)
            .map(Self::Custom)
            .map_err(|e| e.to_string())
    }

    pub(super) fn matches(&self, name: &[u8]) -> Result<bool, String> {
        match self {
            Self::Absent => Ok(false),
            Self::Bytes(regex) => Ok(regex.is_match(name)),
            Self::Custom(pattern) => pattern.matches(name).map_err(|e| e.to_string()),
        }
    }
}

// Translate just the common byte-oriented subset of ECMAScript. Custom
// expressions outside it still go through the desktop's regex engine.
// A default-constructed std::regex also differs from an empty expression.
fn compile(expression: &str) -> Option<Regex> {
    let mut pattern = String::new();
    let mut input = expression.chars();
    while let Some(c) = input.next() {
        match c {
            '|' | ' ' | '-' | '_' | ',' | ':' => pattern.push(c),
            c if c.is_ascii_alphanumeric() => pattern.push(c),
            '.' => {
                pattern.push_str(r"[^\r\n]");
                if input.as_str().starts_with('*') {
                    input.next();
                    pattern.push('*');
                }
            }
            '\\' => match input.next()? {
                c @ ('(' | ')' | '.') => {
                    pattern.push('\\');
                    pattern.push(c);
                }
                _ => return None,
            },
            '[' => {
                pattern.push('[');
                loop {
                    match input.next()? {
                        ']' => break,
                        c if c.is_ascii_alphanumeric() => pattern.push(c),
                        _ => return None,
                    }
                }
                pattern.push(']');
            }
            _ => return None,
        }
    }
    RegexBuilder::new(&pattern).unicode(false).build().ok()
}

impl Bindings {
    pub fn install(&mut self, profiles: Profiles) -> Result<(), String> {
        for warning in profiles.warnings {
            report(Level::Warning, warning);
        }
        for profile in profiles.definitions {
            let definition = self.define(profile)?;
            let profile = &self.controllers[definition.index].profile;
            let action = if definition.replaced {
                "Overriding"
            } else {
                "Controller"
            };
            report(
                Level::Info,
                format!(
                    "{action} definition: {}: {}.",
                    profile.name, profile.description
                ),
            );
        }
        Ok(())
    }

    pub fn define(&mut self, profile: Profile) -> Result<Definition, String> {
        let filter = Filter::new(&profile)?;
        let native = matches!(filter, Filter::Custom(_));
        let slot = self.controllers.len();
        let index = *self.names.entry(profile.name.clone()).or_insert(slot);
        let controller = Controller { profile, filter };
        if index == slot {
            self.controllers.push(controller);
        } else {
            self.controllers[index] = controller;
        }
        self.assigned.clear();
        Ok(Definition {
            index,
            native,
            replaced: index != slot,
        })
    }

    pub fn assign(&mut self, source: Source, name: &[u8]) -> Result<Assignment, String> {
        let index = match self.assigned.entry(source.key()) {
            std::collections::btree_map::Entry::Occupied(entry) => *entry.get(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                let mut found = None;
                for &index in self.names.values() {
                    let controller = &self.controllers[index];
                    if controller.profile.matches(source) && controller.filter.matches(name)? {
                        found = Some(index);
                        break;
                    }
                }
                *entry.insert(found)
            }
        };
        Ok(Assignment {
            found: index.is_some(),
            name: index
                .map(|i| self.controllers[i].profile.name.clone())
                .unwrap_or_default(),
        })
    }
}

impl Router {
    pub fn route_device(&mut self, event: InputEvent, bindings: &Bindings) -> Batch {
        match bindings.assigned.get(&event.source.key()) {
            Some(Some(index)) => self.route(event, &bindings.controllers[*index].profile),
            Some(None) => Batch::empty(event, SourceState::Missing),
            None => Batch::empty(event, SourceState::Unknown),
        }
    }
}

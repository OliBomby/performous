//! Profile precedence and per-source assignment. Device names come from
//! SDL or PortMidi and are byte strings, including on Windows.
use super::{Assignment, Batch, Definition, InputEvent, Profile, Router, Source, SourceState};
use regex::bytes::{Regex, RegexBuilder};
use std::collections::BTreeMap;

struct Controller {
    profile: Profile,
    filter: Option<Regex>,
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

// Translate just the common byte-oriented subset of ECMAScript. Custom
// expressions outside it still go through the desktop's regex engine.
// A default-constructed std::regex also differs from an empty expression.
fn compile(profile: &Profile) -> Option<Regex> {
    if !profile.has_regex {
        return None;
    }
    let mut pattern = String::new();
    let mut input = profile.pattern.chars();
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
    pub fn define(&mut self, profile: Profile) -> Definition {
        let filter = compile(&profile);
        let native = filter.is_none();
        let slot = self.controllers.len();
        let index = *self.names.entry(profile.name.clone()).or_insert(slot);
        let controller = Controller { profile, filter };
        if index == slot {
            self.controllers.push(controller);
        } else {
            self.controllers[index] = controller;
        }
        self.assigned.clear();
        Definition {
            index,
            native,
            replaced: index != slot,
        }
    }

    pub fn assign(&mut self, source: Source, name: &[u8], native: &[usize]) -> Assignment {
        let index = *self.assigned.entry(source.key()).or_insert_with(|| {
            self.names.values().copied().find(|&index| {
                let controller = &self.controllers[index];
                controller.profile.matches(source)
                    && match &controller.filter {
                        Some(filter) => filter.is_match(name),
                        None => native.contains(&index),
                    }
            })
        });
        Assignment {
            found: index.is_some(),
            name: index
                .map(|i| self.controllers[i].profile.name.clone())
                .unwrap_or_default(),
        }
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

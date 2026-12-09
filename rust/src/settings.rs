use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

pub struct Directories {
    pub home: PathBuf,
    pub share: PathBuf,
    pub user: PathBuf,
    system: PathBuf,
    data: PathBuf,
}

impl Directories {
    pub fn discover() -> Result<Self, String> {
        let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(PathBuf::from)
            .unwrap_or_default();
        let executable = env::current_exe().map_err(|error| error.to_string())?;
        let root = env::var_os("PERFORMOUS_ROOT").map(PathBuf::from);
        let working = env::current_dir().map_err(|error| error.to_string())?;
        let source = Path::new(env!("CARGO_MANIFEST_DIR"));
        let share = root
            .iter()
            .map(PathBuf::as_path)
            .chain(executable.ancestors().skip(1))
            .chain(working.ancestors())
            .chain(source.parent())
            .flat_map(|base| {
                [
                    base.join("share/performous"),
                    base.join("Contents/Resources"),
                    base.join("data"),
                    base.to_owned(),
                ]
            })
            .find(|candidate| candidate.join("config/schema.xml").is_file())
            .ok_or(
                "Unable to find Performous data files. Set PERFORMOUS_ROOT to their location.",
            )?;
        let (user, system, data) = if cfg!(windows) {
            let config = env_path("APPDATA", home.join("AppData/Roaming")).join("performous");
            (config.clone(), executable.with_file_name("config"), config)
        } else if cfg!(target_os = "macos") {
            (
                home.join("Library/Preferences/Performous"),
                PathBuf::from("/Library/Preferences/Performous"),
                share.clone(),
            )
        } else {
            (
                env_path("XDG_CONFIG_HOME", home.join(".config")).join("performous"),
                PathBuf::from("/etc/xdg/performous"),
                env_path("XDG_DATA_HOME", home.join(".local")).join("performous"),
            )
        };
        Ok(Self {
            home,
            share,
            user,
            system,
            data,
        })
    }

    pub fn data_paths(&self, settings: &Settings) -> Vec<PathBuf> {
        let mut paths = vec![self.data.clone(), self.share.clone()];
        if !cfg!(windows) {
            let xdg = env::var_os("XDG_DATA_DIRS").unwrap_or("/usr/local/share:/usr/share".into());
            paths.extend(env::split_paths(&xdg).map(|path| path.join("performous")));
        }
        let defaults = paths.clone();
        paths.extend(self.expand(settings.list("paths/system"), &defaults));
        let mut seen = BTreeSet::new();
        paths.retain(|path| seen.insert(path.clone()));
        paths
    }

    pub fn song_cache(&self) -> PathBuf {
        let root = if cfg!(target_os = "macos") {
            self.home.join("Library/Caches/Performous")
        } else if cfg!(windows) {
            self.data.join("cache")
        } else {
            env_path("XDG_DATA_HOME", self.home.join(".cache")).join("performous")
        };
        root.join("songs.json")
    }

    pub fn song_paths(&self, settings: &Settings) -> Vec<PathBuf> {
        let paths = self.data_paths(settings);
        self.expand(
            settings
                .list("paths/songs")
                .iter()
                .chain(settings.list("paths/system-songs")),
            &paths,
        )
    }

    fn expand<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a String>,
        data: &[PathBuf],
    ) -> Vec<PathBuf> {
        paths
            .into_iter()
            .filter(|value| !value.is_empty())
            .flat_map(|value| {
                let expanded = ["USERPROFILE", "HOMEDRIVE", "HOMEPATH"].into_iter().fold(
                    value.to_owned(),
                    |expanded, name| {
                        if let Ok(value) = env::var(name) {
                            expanded.replace(&format!("%{name}%"), &value)
                        } else {
                            expanded
                        }
                    },
                );
                let path = Path::new(&expanded);
                if let Ok(rest) = path.strip_prefix("DATADIR") {
                    data.iter().map(|directory| directory.join(rest)).collect()
                } else if let Ok(rest) = path.strip_prefix("~") {
                    vec![self.home.join(rest)]
                } else {
                    vec![path.to_owned()]
                }
            })
            .collect()
    }
}

fn env_path(name: &str, default: PathBuf) -> PathBuf {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map_or(default, PathBuf::from)
}

#[derive(Clone, Debug)]
pub struct MenuEntry {
    pub name: String,
    pub label: String,
    pub help: String,
}

impl MenuEntry {
    fn parse(node: Node<'_, '_>) -> Option<Self> {
        Some(Self {
            name: node.attribute("name")?.into(),
            label: child_text(node, "short").into(),
            help: child_text(node, "long").into(),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Bool(bool),
    Number(f64),
    Text(Vec<String>),
}

#[derive(Clone, Debug)]
struct Entry {
    menu: MenuEntry,
    value: Value,
    defaults: Value,
    factory: Value,
    kind: String,
    hidden: bool,
    min: f64,
    max: f64,
    step: f64,
    unit: String,
    multiplier: f64,
    labels: Vec<String>,
}

impl Entry {
    fn parse(node: Node<'_, '_>) -> Option<Self> {
        let menu = MenuEntry::parse(node)?;
        let kind = node.attribute("type")?;
        let value = read_value(node, kind)?;
        let limits = child(node, "limits");
        let labels: Vec<_> = limits
            .iter()
            .flat_map(|limits| limits.children())
            .filter(|node| node.has_tag_name("enum"))
            .filter_map(|node| node.text().map(str::to_owned))
            .collect();
        let limit = |name, default| {
            limits
                .and_then(|node| finite(node.attribute(name)?))
                .unwrap_or(default)
        };
        let ui = child(node, "ui");
        Some(Self {
            menu,
            defaults: value.clone(),
            factory: value.clone(),
            value: value.clone(),
            kind: kind.into(),
            hidden: node.attribute("hidden") == Some("true"),
            min: limit("min", 0.0),
            max: limit(
                "max",
                match &value {
                    Value::Number(number) => (labels.len().saturating_sub(1) as f64).max(*number),
                    _ => 0.0,
                },
            ),
            step: limit("step", 1.0),
            unit: ui
                .and_then(|node| node.attribute("unit"))
                .unwrap_or("")
                .into(),
            multiplier: ui
                .and_then(|node| finite(node.attribute("multiplier")?))
                .unwrap_or(1.0),
            labels,
        })
    }

    fn set(&mut self, value: Value) {
        self.value = match value {
            Value::Number(number) => {
                Value::Number(number.clamp(self.min.min(self.max), self.max.max(self.min)))
            }
            value => value,
        };
    }

    fn display(&self) -> String {
        match &self.value {
            Value::Bool(value) => (if *value { "Enabled" } else { "Disabled" }).into(),
            Value::Text(values) => values.join(", "),
            Value::Number(number) => {
                if self.labels.is_empty() {
                    let scaled = number * self.multiplier;
                    let rounded = format!("{scaled:.6}");
                    let digits = rounded.trim_end_matches('0').trim_end_matches('.');
                    format!("{digits}{}", self.unit)
                } else {
                    self.labels
                        .get(*number as usize)
                        .cloned()
                        .unwrap_or_default()
                }
            }
        }
    }
}

pub struct Settings {
    pub menu: Vec<MenuEntry>,
    entries: Vec<Entry>,
    indices: BTreeMap<String, usize>,
    changed: bool,
}

impl Settings {
    pub fn load(directories: &Directories) -> Result<Self, String> {
        let schema_path = directories.share.join("config/schema.xml");
        let schema = fs::read_to_string(&schema_path)
            .map_err(|error| format!("{}: {error}", schema_path.display()))?;
        let document = Document::parse(&schema).map_err(|error| error.to_string())?;
        let root = document.root_element();
        let menu = child(root, "menu")
            .iter()
            .flat_map(|menu| menu.children())
            .filter_map(MenuEntry::parse)
            .collect();
        let entries: Vec<_> = root
            .children()
            .filter(|node| node.has_tag_name("entry"))
            .filter_map(Entry::parse)
            .collect();
        let indices = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.menu.name.clone(), index))
            .collect();
        let mut result = Self {
            menu,
            entries,
            indices,
            changed: false,
        };
        result.read_overrides(&directories.system.join("config.xml"), true);
        result.read_overrides(&directories.user.join("config.xml"), false);
        Ok(result)
    }

    fn read_overrides(&mut self, path: &Path, system: bool) {
        let Ok(raw) = fs::read_to_string(path) else {
            return;
        };
        let Ok(document) = Document::parse(&raw) else {
            eprintln!("Invalid settings file {}", path.display());
            return;
        };
        for node in document
            .root_element()
            .children()
            .filter(|n| n.has_tag_name("entry"))
        {
            let Some(entry) = node.attribute("name").and_then(|name| self.entry_mut(name)) else {
                continue;
            };
            if let Some(value) = read_value(node, &entry.kind) {
                if entry.menu.name == "songs/sort-order" {
                    entry.value = value;
                } else {
                    entry.set(value);
                }
                if system {
                    entry.defaults = entry.value.clone();
                }
            }
        }
    }

    pub fn save(&mut self, directories: &Directories, system: bool) -> io::Result<()> {
        if !self.changed && !system {
            return Ok(());
        }
        let folder = if system {
            &directories.system
        } else {
            &directories.user
        };
        fs::create_dir_all(folder)?;
        let path = folder.join("config.xml");
        let temporary = folder.join(format!("config.{}.tmp", std::process::id()));
        let mut xml = fs::File::create(&temporary)?;
        writeln!(xml, "<?xml version=\"1.0\"?>\n<performous>")?;
        for entry in &self.entries {
            if &entry.value
                == if system {
                    &entry.factory
                } else {
                    &entry.defaults
                }
            {
                continue;
            }
            let name = quick_xml::escape::escape(&entry.menu.name);
            let kind = &entry.kind;
            match &entry.value {
                Value::Text(values) => {
                    writeln!(xml, "  <entry name=\"{name}\" type=\"{kind}\">")?;
                    for value in values {
                        writeln!(
                            xml,
                            "    <stringvalue>{}</stringvalue>",
                            quick_xml::escape::escape(value)
                        )?;
                    }
                    writeln!(xml, "  </entry>")?;
                }
                Value::Number(number) => {
                    writeln!(
                        xml,
                        "  <entry name=\"{name}\" type=\"{kind}\" value=\"{number}\"/>"
                    )?;
                }
                Value::Bool(value) => {
                    writeln!(
                        xml,
                        "  <entry name=\"{name}\" type=\"{kind}\" value=\"{value}\"/>"
                    )?;
                }
            }
        }
        writeln!(xml, "</performous>")?;
        xml.sync_all()?;
        drop(xml);
        fs::rename(temporary, path)?;
        if system {
            for entry in &mut self.entries {
                entry.defaults = entry.value.clone();
            }
        }
        self.changed = false;
        Ok(())
    }

    pub fn group(&self, name: &str) -> Vec<MenuEntry> {
        self.entries
            .iter()
            .filter(|entry| {
                let key = entry.menu.name.as_str();
                !entry.hidden
                    && !key.starts_with("game/webserver")
                    && key.split_once('/').is_some_and(|(group, _)| group == name)
                    && !matches!(entry.value, Value::Text(_))
            })
            .map(|entry| entry.menu.clone())
            .collect()
    }

    fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.get(*self.indices.get(name)?)
    }

    fn entry_mut(&mut self, name: &str) -> Option<&mut Entry> {
        self.entries.get_mut(*self.indices.get(name)?)
    }

    pub fn number(&self, name: &str) -> f64 {
        match self.entry(name).map(|entry| &entry.value) {
            Some(Value::Number(value)) => *value,
            _ => 0.0,
        }
    }

    pub fn set_number(&mut self, name: &str, value: f64) {
        if let Some(entry) = self.entry_mut(name)
            && matches!(entry.value, Value::Number(_))
            && value.is_finite()
        {
            entry.set(Value::Number(value));
            self.changed = true;
        }
    }

    pub fn enabled(&self, name: &str) -> bool {
        matches!(
            self.entry(name).map(|entry| &entry.value),
            Some(Value::Bool(true))
        )
    }

    pub fn list(&self, name: &str) -> &[String] {
        match self.entry(name).map(|entry| &entry.value) {
            Some(Value::Text(values)) => values,
            _ => &[],
        }
    }

    /// Read the first value of a scalar string setting, or an empty string.
    pub fn string(&self, name: &str) -> &str {
        self.list(name)
            .first()
            .map(String::as_str)
            .unwrap_or_default()
    }

    pub fn set_list(&mut self, name: &str, values: Vec<String>) {
        if let Some(entry) = self.entry_mut(name) {
            entry.value = Value::Text(values);
            self.changed = true;
        }
    }

    pub fn display(&self, name: &str) -> String {
        self.entry(name).map(Entry::display).unwrap_or_default()
    }

    pub fn change(&mut self, name: &str, direction: i32) {
        let Some(entry) = self.entry_mut(name) else {
            return;
        };
        entry.value = match &entry.value {
            Value::Bool(value) => Value::Bool(!value),
            Value::Number(number) => {
                let next = if entry.labels.is_empty() {
                    let target = number + entry.step * f64::from(direction);
                    let low = entry.min.min(entry.max);
                    let high = entry.max.max(entry.min);
                    ((target * 1_000_000.0).round() / 1_000_000.0).clamp(low, high)
                } else {
                    (*number as i64 + i64::from(direction)).clamp(0, entry.labels.len() as i64 - 1)
                        as f64
                };
                Value::Number(next)
            }
            Value::Text(_) => return,
        };
        self.changed = true;
    }

    pub fn reset(&mut self, name: &str, factory: bool) {
        if let Some(entry) = self.entry_mut(name) {
            entry.value = if factory {
                &entry.factory
            } else {
                &entry.defaults
            }
            .clone();
            self.changed = true;
        }
    }

    pub fn set_labels(&mut self, name: &str, values: Vec<String>) {
        if let Some(entry) = self.entry_mut(name) {
            entry.max = values.len().saturating_sub(1) as f64;
            if let Value::Number(index) = &mut entry.value
                && *index > entry.max
            {
                *index = values
                    .iter()
                    .position(|label| label == "default")
                    .unwrap_or(0) as f64;
            }
            entry.labels = values;
        }
    }
}

fn child<'a, 'input>(node: Node<'a, 'input>, tag: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|child| child.has_tag_name(tag))
}

fn child_text<'a>(node: Node<'a, '_>, tag: &str) -> &'a str {
    child(node, tag)
        .and_then(|node| node.text())
        .unwrap_or_default()
}

fn finite(raw: &str) -> Option<f64> {
    let value = raw.parse::<f64>().ok()?;
    value.is_finite().then_some(value)
}

fn read_value(node: Node<'_, '_>, kind: &str) -> Option<Value> {
    match kind {
        "bool" => Some(Value::Bool(node.attribute("value")?.parse().ok()?)),
        "int" | "uint" | "float" => Some(Value::Number(finite(node.attribute("value")?)?)),
        "string" | "string_list" | "option_list" => Some(Value::Text(
            node.children()
                .filter(|child| child.has_tag_name("stringvalue"))
                .map(|child| child.text().unwrap_or_default().into())
                .collect(),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Directories, Settings};
    use std::{fs, path::PathBuf, time::SystemTime};

    fn test_directories() -> (PathBuf, Directories) {
        let id = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("performous-settings-{id}"));
        let share = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .join("data");
        let directories = Directories {
            home: root.clone(),
            share,
            user: root.join("user"),
            system: root.join("system"),
            data: root.join("data"),
        };
        (root, directories)
    }

    #[test]
    fn highscore_and_midi_settings_read_schema_defaults_and_user_overrides() {
        let (root, directories) = test_directories();
        let settings = Settings::load(&directories).expect("load schema defaults");
        assert_eq!(settings.number("game/highscore_minimum"), 2000.0);
        assert_eq!(settings.number("game/highscore_timeout"), 5.0);
        assert_eq!(settings.string("game/midi_input"), "");

        fs::create_dir_all(&directories.user).expect("create user settings directory");
        fs::write(
            directories.user.join("config.xml"),
            "<performous><entry name=\"game/highscore_minimum\" type=\"uint\" value=\"4000\"/><entry name=\"game/highscore_timeout\" type=\"uint\" value=\"15\"/><entry name=\"game/midi_input\" type=\"string\"><stringvalue>Launchkey.*</stringvalue></entry></performous>",
        )
        .expect("write user overrides");
        let settings = Settings::load(&directories).expect("load user overrides");
        assert_eq!(settings.number("game/highscore_minimum"), 4000.0);
        assert_eq!(settings.number("game/highscore_timeout"), 15.0);
        assert_eq!(settings.string("game/midi_input"), "Launchkey.*");

        let _ = fs::remove_dir_all(root);
    }
}

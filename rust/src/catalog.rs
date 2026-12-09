use std::collections::BTreeMap;

pub const LANGUAGES: [&str; 18] = [
    "Auto",
    "Asturian",
    "Danish",
    "German",
    "English",
    "Spanish",
    "Persian",
    "Finnish",
    "French",
    "Hungarian",
    "Italian",
    "Japanese",
    "Dutch",
    "Polish",
    "Portuguese",
    "Slovak",
    "Swedish",
    "Chinese",
];

const CATALOGS: [(&str, &str); 17] = [
    ("ast", include_str!("../../lang/ast.po")),
    ("da", include_str!("../../lang/da.po")),
    ("de", include_str!("../../lang/de.po")),
    ("en", ""),
    ("es", include_str!("../../lang/es.po")),
    ("fa", include_str!("../../lang/fa.po")),
    ("fi", include_str!("../../lang/fi.po")),
    ("fr", include_str!("../../lang/fr.po")),
    ("hu", include_str!("../../lang/hu.po")),
    ("it", include_str!("../../lang/it.po")),
    ("ja", include_str!("../../lang/ja.po")),
    ("nl", include_str!("../../lang/nl.po")),
    ("pl", include_str!("../../lang/pl.po")),
    ("pt", include_str!("../../lang/pt_BR.po")),
    ("sk", include_str!("../../lang/sk.po")),
    ("sv", include_str!("../../lang/sv.po")),
    ("zh", include_str!("../../lang/zh.po")),
];

#[derive(Default)]
pub struct Catalog {
    messages: BTreeMap<String, String>,
}

impl Catalog {
    pub fn from_setting(language: usize) -> Self {
        let catalog = language
            .checked_sub(1)
            .and_then(|index| CATALOGS.get(index))
            .or_else(|| {
                ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"]
                    .into_iter()
                    .find_map(|name| {
                        let language = std::env::var(name).ok()?;
                        let code = language.split(['.', '_', '-', ':', '@']).next()?;
                        CATALOGS.iter().find(|(lang, _)| *lang == code)
                    })
            });
        Self {
            messages: catalog.map_or_else(BTreeMap::new, |(_, po)| parse(po)),
        }
    }

    pub fn get<'a>(&'a self, message: &'a str) -> &'a str {
        self.messages.get(message).map_or(message, String::as_str)
    }
}

fn parse(po: &str) -> BTreeMap<String, String> {
    let mut messages = BTreeMap::new();
    let mut source = String::new();
    let mut translation = String::new();
    let mut field = None;
    let mut fuzzy = false;
    for line in po.lines().chain(std::iter::once("")) {
        let line = line.trim();
        if line.is_empty() || line.starts_with("msgid ") {
            if !source.is_empty() && !translation.is_empty() && !fuzzy {
                messages.insert(
                    std::mem::take(&mut source),
                    std::mem::take(&mut translation),
                );
            }
            if !source.is_empty() {
                fuzzy = false;
            }
            source.clear();
            translation.clear();
            field = None;
            if line.is_empty() {
                fuzzy = false;
            }
        }
        if let Some(flags) = line.strip_prefix("#,") {
            fuzzy = flags.split(',').any(|flag| flag.trim() == "fuzzy");
        } else if let Some(message) = line.strip_prefix("msgid ") {
            field = Some(false);
            source = quoted(message);
        } else if let Some(message) = line
            .strip_prefix("msgstr ")
            .or_else(|| line.strip_prefix("msgstr[0] "))
        {
            field = Some(true);
            translation = quoted(message);
        } else if line.starts_with('"') {
            match field {
                Some(true) => translation.push_str(&quoted(line)),
                Some(false) => source.push_str(&quoted(line)),
                None => {}
            }
        } else {
            field = None;
        }
    }
    messages
}

fn quoted(value: &str) -> String {
    serde_json::from_str(value).unwrap_or_default()
}

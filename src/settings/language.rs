//! Stable settings IDs follow the original locale-key order. Auto has its
//! own sentinel in config.xml, independent of the selected system locale.
use super::ffi::{Language, LanguageSetting};

const AUTO: u16 = 1337;
const LANGUAGES: [(&str, &str); 18] = [
    ("None", "Auto"),
    ("ast_ES.UTF-8", "Asturian"),
    ("da_DK.UTF-8", "Danish"),
    ("de_DE.UTF-8", "German"),
    ("en_US.UTF-8", "English"),
    ("es_ES.UTF-8", "Spanish"),
    ("fa_IR.UTF-8", "Persian"),
    ("fi_FI.UTF-8", "Finnish"),
    ("fr_FR.UTF-8", "French"),
    ("hu_HU.UTF-8", "Hungarian"),
    ("it_IT.UTF-8", "Italian"),
    ("ja_JP.UTF-8", "Japanese"),
    ("nl_NL.UTF-8", "Dutch"),
    ("pl_PL.UTF-8", "Polish"),
    ("pt_PT.UTF-8", "Portuguese"),
    ("sk_SK.UTF-8", "Slovak"),
    ("sv_SE.UTF-8", "Swedish"),
    ("zh_CN.UTF-8", "Chinese"),
];

pub fn languages() -> Vec<Language> {
    LANGUAGES
        .iter()
        .map(|&(key, name)| Language {
            key: key.into(),
            name: name.into(),
        })
        .collect()
}

pub fn language_id(name: &str) -> u16 {
    LANGUAGES
        .iter()
        .position(|&(_, label)| label == name)
        .filter(|&id| id != 0)
        .map_or(AUTO, |id| id as u16)
}

pub fn language_value(name: &str) -> &str {
    if language_id(name) == AUTO {
        "Auto"
    } else {
        name
    }
}

pub fn language_key(name: &str, system: &str) -> String {
    if name == "Auto" {
        return system.into();
    }
    LANGUAGES
        .iter()
        .find(|&&(_, label)| label == name)
        .map_or("", |&(key, _)| key)
        .into()
}

pub fn select_language(value: &str, from_settings: bool, system: &str) -> Language {
    if from_settings {
        return Language {
            key: language_key(value, system),
            name: value.into(),
        };
    }
    let name = if value == "None" {
        system
    } else {
        LANGUAGES
            .iter()
            .find(|&&(key, _)| key == value)
            .map_or("English", |&(_, name)| name)
    };
    Language {
        key: value.into(),
        name: name.into(),
    }
}

pub fn language_setting(current: &str, selected: &str, initialized: bool) -> LanguageSetting {
    let current = language_id(current);
    let next = language_id(selected);
    let apply = initialized && (selected == "Auto" || current != next);
    LanguageSetting {
        id: if apply { next } else { current },
        apply,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_ids_and_locale_keys_round_trip() {
        let options = languages();
        assert_eq!(options.len(), 18);
        for (i, item) in options.iter().enumerate().skip(1) {
            assert_eq!(language_id(&item.name), i as u16);
            assert_eq!(&select_language(&item.key, false, ""), item);
            assert_eq!(&select_language(&item.name, true, ""), item);
        }
        assert_eq!(language_id("Dutch"), 12);
        assert_eq!(language_value("unknown"), "Auto");
        assert_eq!(language_key("unknown", "ja_JP.UTF-8"), "");
    }

    #[test]
    fn auto_resolves_to_the_system_key_but_keeps_its_saved_sentinel() {
        let system = "nl_NL.UTF-8";
        let initial = select_language(&language_key("Auto", system), false, system);
        assert_eq!(initial.name, "Dutch");
        let automatic = select_language("Auto", true, system);
        assert_eq!(automatic.key, system);
        assert_eq!(automatic.name, "Auto");
        assert_eq!(select_language("None", false, system).name, system);
        assert_eq!(select_language("xx_XX", false, system).name, "English");
        assert_eq!(
            language_setting("Dutch", "Auto", false),
            LanguageSetting {
                id: 12,
                apply: false
            }
        );
        assert_eq!(
            language_setting("Auto", "Auto", true),
            LanguageSetting {
                id: 1337,
                apply: true
            }
        );
        assert_eq!(
            language_setting("English", "Dutch", true),
            LanguageSetting {
                id: 12,
                apply: true
            }
        );
    }
}

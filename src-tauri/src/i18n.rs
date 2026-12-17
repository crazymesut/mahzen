//! Translations. The frontend and the core share the JSON files in `src/locales/`;
//! the core needs them for error messages, notifications and the tray menu.
//!
//! Files are flat `key → text` maps. `{name}` marks a placeholder. Keys ending in
//! `.one` / `.other` hold count-dependent wording; the frontend picks between them.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::Serialize;

const EN: &str = include_str!("../../src/locales/en.json");
const TR: &str = include_str!("../../src/locales/tr.json");

/// The language setting value that means "follow the operating system".
pub const SYSTEM: &str = "system";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    En,
    Tr,
}

impl Locale {
    pub const ALL: [Locale; 2] = [Locale::En, Locale::Tr];

    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Tr => "tr",
        }
    }

    /// Matches a BCP 47 tag such as `tr-TR` or `en_US.UTF-8` by its language part.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let language = tag
            .split(['-', '_', '.'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|locale| locale.code() == language)
    }

    /// Turns the language setting into a locale: an explicit code, or the operating
    /// system language for [`SYSTEM`]. Unsupported languages fall back to English.
    pub fn resolve(preference: &str) -> Self {
        let tag = if preference == SYSTEM {
            sys_locale::get_locale().unwrap_or_default()
        } else {
            preference.to_string()
        };
        Self::from_tag(&tag).unwrap_or(Locale::En)
    }

    fn source(self) -> &'static str {
        match self {
            Locale::En => EN,
            Locale::Tr => TR,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);
static TABLES: [OnceLock<HashMap<String, String>>; 2] = [OnceLock::new(), OnceLock::new()];

pub fn set_locale(locale: Locale) {
    CURRENT.store(locale as u8, Ordering::Relaxed);
}

pub fn locale() -> Locale {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Locale::Tr,
        _ => Locale::En,
    }
}

fn table(locale: Locale) -> &'static HashMap<String, String> {
    TABLES[locale.index()].get_or_init(|| parse(locale.source()))
}

fn parse(source: &str) -> HashMap<String, String> {
    serde_json::from_str(source).unwrap_or_else(|error| {
        eprintln!("Locale file is not valid JSON: {error}");
        HashMap::new()
    })
}

fn lookup(locale: Locale, key: &str) -> Option<&'static str> {
    table(locale)
        .get(key)
        .or_else(|| table(Locale::En).get(key))
        .map(String::as_str)
}

fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut text = template.to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// Translates `key` into the current language and fills its placeholders.
/// An unknown key is returned as is, so a missing translation stays visible.
pub fn t(key: &str, args: &[(&str, &str)]) -> String {
    t_in(locale(), key, args)
}

pub fn t_in(locale: Locale, key: &str, args: &[(&str, &str)]) -> String {
    match lookup(locale, key) {
        Some(template) => fill(template, args),
        None => key.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn placeholders(text: &str) -> BTreeSet<String> {
        text.split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(name, _)| name.to_string()))
            .collect()
    }

    #[test]
    fn every_locale_has_the_same_keys_and_placeholders() {
        let english = parse(EN);
        assert!(!english.is_empty());
        for locale in Locale::ALL {
            let other = parse(locale.source());
            let missing: Vec<_> = english.keys().filter(|k| !other.contains_key(*k)).collect();
            let extra: Vec<_> = other.keys().filter(|k| !english.contains_key(*k)).collect();
            assert!(missing.is_empty(), "{}: missing {missing:?}", locale.code());
            assert!(extra.is_empty(), "{}: unknown {extra:?}", locale.code());
            for (key, text) in &english {
                assert_eq!(
                    placeholders(text),
                    placeholders(&other[key]),
                    "{}: placeholders differ in {key}",
                    locale.code()
                );
            }
        }
    }

    #[test]
    fn tags_match_by_language() {
        assert_eq!(Locale::from_tag("tr-TR"), Some(Locale::Tr));
        assert_eq!(Locale::from_tag("en_US.UTF-8"), Some(Locale::En));
        assert_eq!(Locale::from_tag("de-DE"), None);
        assert_eq!(Locale::resolve("de"), Locale::En);
        assert_eq!(Locale::resolve("tr"), Locale::Tr);
    }

    #[test]
    fn placeholders_are_filled() {
        assert_eq!(fill("{a} / {b}", &[("a", "1"), ("b", "2")]), "1 / 2");
    }

    #[test]
    fn unknown_keys_stay_visible() {
        assert_eq!(t_in(Locale::Tr, "no.such.key", &[]), "no.such.key");
    }
}

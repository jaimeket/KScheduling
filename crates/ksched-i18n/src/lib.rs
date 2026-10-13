//! Translations (plan §3.6). All user-facing text lives in `locales/*.toml`.
//!
//! `locales/en.toml` is embedded and is the guaranteed fallback. Other locales are loaded at
//! runtime from files. A missing key in the active locale falls back to English and is logged
//! once; a missing English key shows the key itself (and `xtask i18n-check` fails the build).

use std::collections::{BTreeMap, HashSet};
use std::fmt::Display;
use std::sync::{LazyLock, Mutex, RwLock};

/// The embedded English source of truth.
pub const EN_TOML: &str = include_str!("../../../locales/en.toml");

/// A flat `table.key -> text` map.
pub type Strings = BTreeMap<String, String>;

/// Parses a locale file into dotted keys (`board.boneyard`).
pub fn parse(source: &str) -> Result<Strings, toml::de::Error> {
    let value: toml::Table = source.parse()?;
    let mut out = Strings::new();
    flatten("", &value, &mut out);
    Ok(out)
}

fn flatten(prefix: &str, table: &toml::Table, out: &mut Strings) {
    for (k, v) in table {
        let key = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v {
            toml::Value::Table(t) => flatten(&key, t, out),
            toml::Value::String(s) => {
                out.insert(key, s.clone());
            }
            other => {
                out.insert(key, other.to_string());
            }
        }
    }
}

/// Names of the `{placeholders}` in a string, sorted and de-duplicated.
pub fn placeholders(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else { break };
        found.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    found.sort();
    found.dedup();
    found
}

struct Catalog {
    english: Strings,
    active: Strings,
    code: String,
    show_keys: bool,
}

static CATALOG: LazyLock<RwLock<Catalog>> = LazyLock::new(|| {
    let english = parse(EN_TOML).expect("locales/en.toml is valid TOML");
    RwLock::new(Catalog {
        active: Strings::new(),
        english,
        code: "en".into(),
        show_keys: false,
    })
});
static WARNED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

fn warn_once(key: &str, what: &str) {
    if WARNED
        .lock()
        .is_ok_and(|mut w| w.insert(format!("{what}:{key}")))
    {
        tracing::warn!("i18n: {what} `{key}`");
    }
}

/// Makes `source` the active locale (English text still backs every missing key).
pub fn set_locale(code: &str, source: &str) -> Result<(), toml::de::Error> {
    let strings = parse(source)?;
    if let Ok(mut c) = CATALOG.write() {
        c.active = strings;
        c.code = code.to_string();
    }
    Ok(())
}

/// Back to plain English.
pub fn reset_locale() {
    if let Ok(mut c) = CATALOG.write() {
        c.active.clear();
        c.code = "en".into();
    }
}

/// Debug mode: every lookup returns its key.
pub fn set_show_keys(on: bool) {
    if let Ok(mut c) = CATALOG.write() {
        c.show_keys = on;
    }
}

/// The active language code.
pub fn locale_code() -> String {
    CATALOG.read().map(|c| c.code.clone()).unwrap_or_default()
}

fn lookup(key: &str) -> String {
    let Ok(c) = CATALOG.read() else {
        return key.to_string();
    };
    if c.show_keys {
        return key.to_string();
    }
    if let Some(s) = c.active.get(key) {
        return s.clone();
    }
    if c.code != "en" && c.english.contains_key(key) {
        warn_once(key, "untranslated key");
    }
    match c.english.get(key) {
        Some(s) => s.clone(),
        None => {
            warn_once(key, "missing key");
            key.to_string()
        }
    }
}

fn has(key: &str) -> bool {
    CATALOG
        .read()
        .is_ok_and(|c| c.active.contains_key(key) || c.english.contains_key(key))
}

/// Looks up a plain string.
pub fn tr(key: &str) -> String {
    lookup(key)
}

/// Looks up a string and fills `{name}` placeholders. If `count` is among the arguments and
/// `key_one` / `key_other` exist, the plural form is chosen.
pub fn tr_args(key: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut key = key.to_string();
    if let Some((_, n)) = args.iter().find(|(name, _)| *name == "count") {
        let suffix = if n.to_string() == "1" { "one" } else { "other" };
        let plural = format!("{key}_{suffix}");
        if has(&plural) {
            key = plural;
        }
    }
    let mut text = lookup(&key);
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), &value.to_string());
    }
    text
}

/// `t!("tabs.board")` or `t!("files.import_done", count = 3)`.
#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::tr($key)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::tr_args($key, &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_valid_and_has_the_tabs() {
        let en = parse(EN_TOML).unwrap();
        assert_eq!(en["tabs.board"], "Board");
        assert_eq!(en["app.name"], "KScheduling");
    }

    #[test]
    fn placeholders_are_listed() {
        assert_eq!(placeholders("{b} of {a} and {a}"), ["a", "b"]);
        assert!(placeholders("none").is_empty());
    }

    #[test]
    fn lookup_falls_back_and_fills_placeholders() {
        assert_eq!(t!("tabs.dood"), "Day-Out-of-Days");
        assert_eq!(tr("no.such.key"), "no.such.key");
    }
}

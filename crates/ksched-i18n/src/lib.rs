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

/// A language the app can show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocaleInfo {
    pub code: String,
    pub name: String,
    /// `None` for the embedded English.
    pub path: Option<std::path::PathBuf>,
}

/// English plus every `*.toml` in `dirs` that declares `[meta] language_code` and
/// `language_name`. The first directory that has a code wins. Broken files are skipped.
pub fn discover(dirs: &[std::path::PathBuf]) -> Vec<LocaleInfo> {
    let mut found = vec![LocaleInfo {
        code: "en".into(),
        name: "English".into(),
        path: None,
    }];
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        files.sort();
        for path in files {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(strings) = parse(&text) else { continue };
            let (Some(code), Some(name)) = (
                strings.get("meta.language_code"),
                strings.get("meta.language_name"),
            ) else {
                continue;
            };
            if !found.iter().any(|l| &l.code == code) {
                found.push(LocaleInfo {
                    code: code.clone(),
                    name: name.clone(),
                    path: Some(path),
                });
            }
        }
    }
    found
}

/// Makes `locale` the active language (reading its file again, so edits show up).
pub fn use_locale(locale: &LocaleInfo) -> Result<(), String> {
    match &locale.path {
        None => {
            reset_locale();
            Ok(())
        }
        Some(path) => {
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            set_locale(&locale.code, &text).map_err(|e| format!("{}: {e}", path.display()))
        }
    }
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

    /// The active language is process-wide: tests that read or change it take turns.
    static LOCALE: Mutex<()> = Mutex::new(());

    #[test]
    fn english_is_valid_and_has_the_tabs() {
        let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
        let en = parse(EN_TOML).unwrap();
        assert_eq!(en["tabs.board"], "Board");
        assert_eq!(en["app.name"], "KScheduling");
    }

    #[test]
    fn placeholders_are_listed() {
        let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(placeholders("{b} of {a} and {a}"), ["a", "b"]);
        assert!(placeholders("none").is_empty());
    }

    #[test]
    fn languages_are_found_in_folders_and_loaded_with_english_behind_them() {
        let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("ksched-i18n-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("es.toml"), "[meta]\nlanguage_code = \"es\"\nlanguage_name = \"Español\"\n[tabs]\nboard = \"Tablero\"\n").unwrap();
        std::fs::write(dir.join("broken.toml"), "this is not [toml").unwrap();
        std::fs::write(dir.join("nameless.toml"), "[tabs]\nboard = \"X\"\n").unwrap();
        let found = discover(std::slice::from_ref(&dir));
        let codes: Vec<&str> = found.iter().map(|l| l.code.as_str()).collect();
        assert_eq!(codes, ["en", "es"]);
        use_locale(&found[1]).unwrap();
        assert_eq!(tr("tabs.board"), "Tablero");
        assert_eq!(
            tr("tabs.dood"),
            "Day-Out-of-Days",
            "untranslated keys fall back to English"
        );
        std::fs::write(dir.join("es.toml"), "[meta]\nlanguage_code = \"es\"\nlanguage_name = \"Español\"\n[tabs]\nboard = \"Pizarra\"\n").unwrap();
        use_locale(&found[1]).unwrap();
        assert_eq!(tr("tabs.board"), "Pizarra", "reloading shows edits");
        use_locale(&found[0]).unwrap();
        assert_eq!(tr("tabs.board"), "Board");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_shipped_spanish_translation_loads_and_keeps_its_placeholders() {
        let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../locales"));
        let found = discover(&[dir]);
        let es = found
            .iter()
            .find(|l| l.code == "es")
            .expect("locales/es.toml is found");
        assert_eq!(es.name, "Español");
        use_locale(es).unwrap();
        assert_eq!(tr("tabs.board"), "Tablero");
        assert_eq!(t!("board.end_of_day", number = 3), "Fin del día #3");
        assert_eq!(t!("files.import_done", count = 1), "Se importó 1 escena.");
        assert_eq!(
            t!("files.import_done", count = 4),
            "Se importaron 4 escenas."
        );
        assert_eq!(tr("months.m3"), "Marzo");
        // Keys the translation does not have are English.
        assert_eq!(tr("board_screen.rename"), "Rename");
        use_locale(&found[0]).unwrap();
        assert_eq!(tr("tabs.board"), "Board");
    }

    #[test]
    fn lookup_falls_back_and_fills_placeholders() {
        let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(t!("tabs.dood"), "Day-Out-of-Days");
        assert_eq!(tr("no.such.key"), "no.such.key");
    }
}

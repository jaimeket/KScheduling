//! Application preferences: kept in the user's config folder, never in a schedule file.

use std::path::{Path, PathBuf};

use ksched_core::{DateFormat, WeekStart};
use serde::{Deserialize, Serialize};

use crate::IoError;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    /// A language code (`en`, `es`...).
    #[serde(default = "english")]
    pub language: String,
    #[serde(default)]
    pub week_start: WeekStart,
    #[serde(default)]
    pub date_format: DateFormat,
    /// Show translation keys instead of text (for translators).
    #[serde(default)]
    pub show_keys: bool,
}

fn english() -> String {
    "en".into()
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            language: english(),
            week_start: WeekStart::default(),
            date_format: DateFormat::default(),
            show_keys: false,
        }
    }
}

/// `<config dir>/KScheduling`.
pub fn app_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("KScheduling"))
}

pub fn preferences_path() -> Option<PathBuf> {
    app_dir().map(|d| d.join("preferences.json"))
}

/// Where translation files are looked for: the user's folder first, then next to the program, then
/// `locales` in the working directory (a source checkout).
pub fn locale_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = app_dir() {
        dirs.push(d.join("locales"));
    }
    for base in resource_dirs() {
        dirs.push(base.join("locales"));
    }
    dirs.push(PathBuf::from("locales"));
    dirs
}

/// Folders that hold the files shipped with the app: next to the program, and for a macOS
/// bundle (`KScheduling.app/Contents/MacOS/<program>`) the bundle's `Resources` folder.
pub fn resource_dirs() -> Vec<PathBuf> {
    let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    else {
        return Vec::new();
    };
    vec![exe_dir.join("../Resources"), exe_dir]
}

/// The sample schedule that ships with the app, if it can be found.
pub fn sample_schedule_path() -> Option<PathBuf> {
    resource_dirs()
        .into_iter()
        .map(|d| d.join("samples").join("night-train.ksched"))
        .chain(std::iter::once(PathBuf::from("samples/night-train.ksched")))
        .find(|p| p.is_file())
}

impl Preferences {
    /// Reads preferences; anything missing or unreadable gives the defaults.
    pub fn load(path: &Path) -> Preferences {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), IoError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        crate::write_atomic(path, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_folders_include_the_bundle_resources() {
        let dirs = locale_dirs();
        assert!(
            dirs.iter().any(|d| d.ends_with("Resources/locales")),
            "{dirs:?}"
        );
        assert!(dirs.last().is_some_and(|d| d == Path::new("locales")));
    }

    #[test]
    fn preferences_round_trip_and_fall_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep").join("preferences.json");
        assert_eq!(
            Preferences::load(&path),
            Preferences::default(),
            "no file yet"
        );
        let prefs = Preferences {
            language: "es".into(),
            week_start: WeekStart::Monday,
            date_format: DateFormat::Iso,
            show_keys: true,
        };
        prefs.save(&path).unwrap();
        assert_eq!(Preferences::load(&path), prefs);
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(
            Preferences::load(&path),
            Preferences::default(),
            "a damaged file is ignored"
        );
        // Unknown or missing fields are fine: older files keep working.
        std::fs::write(&path, r#"{"week_start":"Saturday","future_option":1}"#).unwrap();
        let loaded = Preferences::load(&path);
        assert_eq!(
            (loaded.week_start, loaded.language.as_str()),
            (WeekStart::Saturday, "en")
        );
    }
}

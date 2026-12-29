//! Application preferences: kept in the user's config folder, never in a schedule file.

use std::path::{Path, PathBuf};

use ksched_core::{DateFormat, WeekStart};
use serde::{Deserialize, Serialize};

use crate::IoError;

/// Preferences > Appearance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    Dark,
    LightGrey,
}

/// Interface sizes offered, in percent.
pub const SCALES: [u16; 7] = [90, 100, 110, 120, 130, 140, 150];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(default)]
    pub theme: ThemeChoice,
    /// Interface size in percent.
    #[serde(default = "full_size")]
    pub scale: u16,
    /// Tighter rows and buttons.
    #[serde(default)]
    pub compact: bool,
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
    /// Also write changes to the schedule's own file, not only to the recovery copy.
    #[serde(default)]
    pub autosave_to_file: bool,
}

fn full_size() -> u16 {
    100
}

fn english() -> String {
    "en".into()
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            theme: ThemeChoice::default(),
            scale: full_size(),
            compact: false,
            language: english(),
            week_start: WeekStart::default(),
            date_format: DateFormat::default(),
            show_keys: false,
            autosave_to_file: false,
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

/// A guide that comes with the app, as a page for the browser. In a source checkout,
/// `cargo xtask guides` makes them.
pub fn guide_path(name: &str) -> Option<PathBuf> {
    resource_dirs()
        .into_iter()
        .map(|d| d.join("guides"))
        .chain(std::iter::once(PathBuf::from("target/guides")))
        .map(|d| d.join(format!("{name}.html")))
        .find(|p| p.is_file())
        .and_then(|p| std::path::absolute(p).ok())
}

/// The address of a file, for a browser.
pub fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut url = String::from("file://");
    if !text.starts_with('/') {
        url.push('/');
    }
    for b in text.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => {
                url.push(char::from(b));
            }
            _ => url.push_str(&format!("%{b:02X}")),
        }
    }
    url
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

/// How many schedules the "Open Recent" menu remembers.
pub const RECENT_MAX: usize = 10;

pub fn recent_path() -> Option<PathBuf> {
    app_dir().map(|d| d.join("recent.json"))
}

/// Recently opened or saved schedules, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFiles(pub Vec<PathBuf>);

impl RecentFiles {
    /// Reads the list; anything missing or unreadable gives an empty one.
    pub fn load(path: &Path) -> RecentFiles {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), IoError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }

    /// Puts `file` at the top.
    pub fn add(&mut self, file: &Path) {
        let file = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
        self.0.retain(|f| *f != file);
        self.0.insert(0, file);
        self.0.truncate(RECENT_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_files_are_unique_newest_first_and_limited() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("recent.json");
        let mut r = RecentFiles::load(&store);
        for n in 0..12 {
            r.add(&dir.path().join(format!("{n}.ksched")));
        }
        r.add(&dir.path().join("5.ksched"));
        assert_eq!(r.0.len(), RECENT_MAX);
        assert_eq!(r.0[0], dir.path().join("5.ksched"));
        assert_eq!(r.0.iter().filter(|f| f.ends_with("5.ksched")).count(), 1);
        r.save(&store).unwrap();
        assert_eq!(RecentFiles::load(&store), r);
    }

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
            theme: ThemeChoice::LightGrey,
            scale: 120,
            compact: true,
            autosave_to_file: true,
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

    #[test]
    fn a_path_with_spaces_and_accents_becomes_an_address() {
        let url = file_url(Path::new("/Applications/My Apps/guía.html"));
        assert_eq!(url, "file:///Applications/My%20Apps/gu%C3%ADa.html");
        assert_eq!(file_url(Path::new("C:\\a.html")), "file:///C:/a.html");
    }
}

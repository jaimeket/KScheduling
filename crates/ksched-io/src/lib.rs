//! The `.ksched` file (plan §3.3): a ZIP holding `meta.json` and `schedule.json`.
//!
//! Output is deterministic (pretty JSON, stable key order, fixed ZIP timestamps), so saving an
//! unchanged document twice gives identical bytes and files diff cleanly. Saves are atomic:
//! write a temporary file next to the target, then rename it into place.
//!
//! Templates (`.kstemplate`) use the same container with scenes and elements cleared.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use ksched_core::Schedule;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The newest format this build reads and the one it writes.
pub mod fdx;
pub mod images;
pub mod portable;
pub mod prefs;
pub mod script;

pub const FORMAT_VERSION: u32 = 1;

pub const SCHEDULE_EXT: &str = "ksched";
pub const TEMPLATE_EXT: &str = "kstemplate";

/// The ZIP entry of a picture.
fn image_entry(image: &ksched_core::Image) -> String {
    format!("images/{}.{}", image.hash, image.ext)
}

const META: &str = "meta.json";
const SCHEDULE: &str = "schedule.json";

#[derive(Debug, Error)]
pub enum IoError {
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("not a valid KScheduling file: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("corrupt file contents: {0}")]
    Json(#[from] serde_json::Error),
    #[error("picture: {0}")]
    Image(String),
    #[error(
        "this file was made by a newer KScheduling (format {found}, this app reads up to {FORMAT_VERSION})"
    )]
    TooNew { found: u32 },
}

#[derive(Debug, Serialize, Deserialize)]
struct Meta {
    format_version: u32,
    app_version: String,
}

/// Serialises a schedule to `.ksched` bytes.
pub fn to_bytes(schedule: &Schedule) -> Result<Vec<u8>, IoError> {
    let meta = Meta {
        format_version: FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
    };
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(META, options)?;
    zip.write_all(&to_pretty_json(&meta)?)?;
    zip.start_file(SCHEDULE, options)?;
    zip.write_all(&to_pretty_json(schedule)?)?;
    // Pictures go in as they are (they are compressed already), named by content.
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for image in schedule.images() {
        zip.start_file(image_entry(image), stored)?;
        zip.write_all(&image.data)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn to_pretty_json<T: Serialize>(value: &T) -> Result<Vec<u8>, IoError> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Reads a schedule from `.ksched` bytes, migrating older format versions.
pub fn from_bytes(bytes: &[u8]) -> Result<Schedule, IoError> {
    let mut zip = ZipArchive::new(std::io::Cursor::new(bytes))?;
    let meta: Meta = serde_json::from_slice(&read_entry(&mut zip, META)?)?;
    if meta.format_version > FORMAT_VERSION {
        return Err(IoError::TooNew {
            found: meta.format_version,
        });
    }
    // Migrations from older versions go here, keyed on `meta.format_version`.
    let mut schedule: Schedule = serde_json::from_slice(&read_entry(&mut zip, SCHEDULE)?)?;
    let hashes: Vec<ksched_core::Image> = schedule.images().cloned().collect();
    for image in hashes {
        // A picture whose bytes are missing or damaged stays listed, with no data: the schedule
        // still opens and the screens show a placeholder.
        if let Ok(data) = read_entry(&mut zip, &image_entry(&image))
            && blake3::hash(&data).to_hex().as_str() == image.hash
        {
            schedule.restore_image_data(&image.hash, data);
        }
    }
    Ok(schedule)
}

fn read_entry<R: Read + std::io::Seek>(
    zip: &mut ZipArchive<R>,
    name: &str,
) -> Result<Vec<u8>, IoError> {
    let mut out = Vec::new();
    zip.by_name(name)?.read_to_end(&mut out)?;
    Ok(out)
}

/// Writes `bytes` to `path` atomically.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), IoError> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(result?)
}

pub fn save(path: &Path, schedule: &Schedule) -> Result<(), IoError> {
    write_atomic(path, &to_bytes(schedule)?)
}

pub fn load(path: &Path) -> Result<Schedule, IoError> {
    from_bytes(&fs::read(path)?)
}

/// Saves `schedule` as a template: categories kept, scenes and elements cleared.
pub fn save_template(path: &Path, schedule: &Schedule) -> Result<(), IoError> {
    save(path, &schedule.clone().into_template())
}

/// A new schedule named `name` from a template file.
pub fn new_from_template(path: &Path, name: &str) -> Result<Schedule, IoError> {
    let mut schedule = load(path)?.into_template();
    schedule.set_name(name);
    Ok(schedule)
}

/// Copies `file` into `backup_dir` as `<stem>-<stamp>.ksched` and keeps only the newest `keep`
/// backups of that file. `stamp` is a sortable number such as Unix seconds; the caller supplies
/// it so tests are deterministic. Returns the new backup's path.
pub fn backup(file: &Path, backup_dir: &Path, stamp: u64, keep: usize) -> Result<PathBuf, IoError> {
    fs::create_dir_all(backup_dir)?;
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("schedule");
    let target = backup_dir.join(format!("{stem}-{stamp:020}.{SCHEDULE_EXT}"));
    fs::copy(file, &target)?;
    let prefix = format!("{stem}-");
    let mut mine: Vec<PathBuf> = fs::read_dir(backup_dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".ksched"))
        })
        .collect();
    mine.sort();
    while mine.len() > keep {
        fs::remove_file(mine.remove(0))?;
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use ksched_core::command::Command;
    use ksched_core::{Element, History, PageCount, Sheet};

    fn sample() -> Schedule {
        let mut h = History::new(Schedule::with_builtin_categories("Sample"));
        let cat = h.schedule().categories().next().unwrap().id;
        let el = h.schedule_mut_for_ids().new_element_id();
        let sh = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertElement(Element {
            id: el,
            category: cat,
            name: "ANA".into(),
            ..Default::default()
        }))
        .unwrap();
        h.execute(Command::InsertSheet(Sheet {
            id: sh,
            scene_number: "1".into(),
            set: "KITCHEN".into(),
            pages: PageCount::new(1, 2),
            elements: vec![el],
            ..Default::default()
        }))
        .unwrap();
        h.schedule().clone()
    }

    #[test]
    fn round_trip_is_byte_identical() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.ksched"), dir.path().join("b.ksched"));
        let schedule = sample();
        save(&a, &schedule).unwrap();
        let loaded = load(&a).unwrap();
        assert_eq!(loaded, schedule);
        save(&b, &loaded).unwrap();
        assert_eq!(fs::read(&a).unwrap(), fs::read(&b).unwrap());
        assert!(!dir.path().join("a.ksched.tmp").exists());
    }

    #[test]
    fn pictures_travel_inside_the_file_and_survive_a_round_trip() {
        use ksched_core::ops::{ImageOwner, add_image};
        let mut h = History::new(Schedule::with_builtin_categories("P"));
        let cast = h.schedule().categories().next().unwrap().id;
        let e = ksched_core::ops::new_element(h.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
        let ana = e.id;
        h.execute(Command::InsertElement(e)).unwrap();
        let png = images::from_bytes("ana.png", images::test_png(5, 5, [1, 2, 3])).unwrap();
        let jpg = images::from_bytes("ana.jpg", images::test_jpeg(5, 5, [3, 2, 1])).unwrap();
        for img in [png.clone(), jpg.clone()] {
            h.execute(add_image(h.schedule(), ImageOwner::Element(ana), img).unwrap())
                .unwrap();
        }
        let bytes = to_bytes(h.schedule()).unwrap();
        // The JSON holds only names and hashes: the bytes are separate entries.
        let zip = ZipArchive::new(Cursor::new(&bytes[..])).unwrap();
        let names: Vec<String> = zip.file_names().flatten().map(|n| n.to_string()).collect();
        assert!(
            names.contains(&format!("images/{}.png", png.hash))
                && names.contains(&format!("images/{}.jpg", jpg.hash)),
            "{names:?}"
        );
        let back = from_bytes(&bytes).unwrap();
        assert_eq!(&back, h.schedule());
        assert_eq!(*back.image(&png.hash).unwrap().data, *png.data);
        assert_eq!(
            to_bytes(&back).unwrap(),
            bytes,
            "saving again gives identical bytes"
        );
        back.check_invariants().unwrap();
    }

    #[test]
    fn a_missing_or_damaged_picture_leaves_the_schedule_openable() {
        let mut s = Schedule::with_builtin_categories("P");
        let img = images::from_bytes("x.png", images::test_png(3, 3, [5, 5, 5])).unwrap();
        s.insert_image_for_test(img.clone());
        let mut bytes = to_bytes(&s).unwrap();
        // Rebuild the file with the picture's bytes corrupted.
        let mut zip = ZipArchive::new(Cursor::new(&bytes[..])).unwrap();
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        let opts = SimpleFileOptions::default();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).unwrap();
            let name = f.name().unwrap().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name.starts_with("images/") {
                data[0] ^= 0xFF;
            }
            out.start_file(name, opts).unwrap();
            out.write_all(&data).unwrap();
        }
        bytes = out.finish().unwrap().into_inner();
        let back = from_bytes(&bytes).unwrap();
        assert!(
            back.image(&img.hash).unwrap().data.is_empty(),
            "damaged bytes are not trusted"
        );
    }

    #[test]
    fn newer_formats_and_garbage_are_rejected() {
        assert!(matches!(from_bytes(b"not a zip"), Err(IoError::Zip(_))));
        let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = SimpleFileOptions::default();
        zip.start_file(META, o).unwrap();
        zip.write_all(br#"{"format_version": 99, "app_version": "9"}"#)
            .unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert!(matches!(
            from_bytes(&bytes),
            Err(IoError::TooNew { found: 99 })
        ));
    }

    #[test]
    fn templates_keep_categories_and_drop_content() {
        let dir = tempfile::tempdir().unwrap();
        let (src, tpl) = (dir.path().join("s.ksched"), dir.path().join("t.kstemplate"));
        save(&src, &sample()).unwrap();
        save_template(&tpl, &sample()).unwrap();
        let fresh = new_from_template(&tpl, "Next Film").unwrap();
        assert_eq!(fresh.name(), "Next Film");
        assert_eq!(fresh.categories().count(), 24);
        assert_eq!(fresh.sheets().count() + fresh.elements().count(), 0);
    }

    #[test]
    fn backups_keep_only_the_newest() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("film.ksched");
        save(&file, &sample()).unwrap();
        let backups = dir.path().join("backups");
        for stamp in 1..=5 {
            backup(&file, &backups, stamp, 3).unwrap();
        }
        let mut names: Vec<_> = fs::read_dir(&backups)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), 3);
        assert!(names[0].contains("003") && names[2].contains("005"));
        // Every backup is a loadable schedule.
        assert!(load(&backups.join(&names[0])).is_ok());
    }
}

//! Never lose work (plan §3.3): a recovery copy of unsaved changes, and dated backups.
//!
//! - [`AutoSaver`] writes the open document to the recovery folder shortly after it changes, on a
//!   background thread. It never touches the user's own file. Each running app holds a lock file,
//!   so a recovery copy whose lock is free belongs to an app that crashed or was killed:
//!   [`orphans`] finds those.
//! - [`backup`] keeps dated copies of saved files, thinned as they age.

use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use jiff::Timestamp;
use ksched_core::{History, Schedule};
use serde::{Deserialize, Serialize};

use crate::{IoError, SCHEDULE_EXT, load, to_bytes, write_atomic};

/// `<user data dir>/KScheduling`.
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("KScheduling"))
}

pub fn recovery_dir() -> Option<PathBuf> {
    data_dir().map(|d| d.join("Recovery"))
}

pub fn backup_dir() -> Option<PathBuf> {
    data_dir().map(|d| d.join("Backups"))
}

/// When a recovery copy is written.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Wait until the user has paused this long...
    pub idle: Duration,
    /// ...but never leave a change unwritten for longer than this.
    pub max: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            idle: Duration::from_secs(1),
            max: Duration::from_secs(5),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RecoveryInfo {
    /// The user's file the document came from, if it had one.
    original: Option<PathBuf>,
}

/// What a [`AutoSaver::tick`] found.
#[derive(Debug, Default)]
pub struct Tick {
    /// Call `tick` again after this long, even if the user does nothing.
    pub again_in: Option<Duration>,
    /// The last write failed (it is tried again).
    pub error: Option<IoError>,
}

/// Keeps the recovery copy of one open document up to date.
pub struct AutoSaver {
    file: PathBuf,
    timing: Timing,
    worker: Option<JoinHandle<Result<(), IoError>>>,
    seen: Option<u64>,
    written: Option<u64>,
    changed_at: Option<Instant>,
    /// When the oldest change that is not written yet was made.
    unwritten_since: Option<Instant>,
    /// Held for as long as the app runs; the system frees it however the app ends.
    _lock: File,
}

fn info_path(file: &Path) -> PathBuf {
    file.with_extension("json")
}

fn lock_path(file: &Path) -> PathBuf {
    file.with_extension("lock")
}

fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn write_copy(file: &Path, schedule: &Schedule, original: Option<PathBuf>) -> Result<(), IoError> {
    let info = serde_json::to_vec(&RecoveryInfo { original })?;
    write_atomic(&info_path(file), &info)?;
    write_atomic(file, &to_bytes(schedule)?)
}

/// Removes what an app that crashed with nothing unsaved leaves behind: a lock file without a
/// copy, or a half-written copy. Only day-old ones, so an app that is just starting is left alone.
fn sweep(dir: &Path, now: SystemTime) {
    for path in fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
    {
        let old = fs::metadata(&path)
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|d| d.as_secs() > 24 * 3600));
        if !old {
            continue;
        }
        let unused = match path.extension().and_then(|e| e.to_str()) {
            Some("tmp") => true,
            Some("lock") => {
                !path.with_extension(SCHEDULE_EXT).exists()
                    && File::open(&path).is_ok_and(|f| f.try_lock().is_ok())
            }
            _ => false,
        };
        if unused {
            // Harmless if it stays; the next start tries again.
            let _ = fs::remove_file(&path);
        }
    }
}

impl AutoSaver {
    pub fn start(dir: &Path, timing: Timing) -> Result<Self, IoError> {
        fs::create_dir_all(dir)?;
        sweep(dir, SystemTime::now());
        let mut n = Timestamp::now().as_nanosecond();
        // A name nobody uses: creating the lock file is what claims it.
        let (file, lock) = loop {
            let file = dir.join(format!("{}-{n}.{SCHEDULE_EXT}", std::process::id()));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(lock_path(&file))
            {
                Ok(lock) => break (file, lock),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(e.into()),
            }
        };
        lock.try_lock().map_err(std::io::Error::from)?;
        Ok(AutoSaver {
            file,
            timing,
            worker: None,
            seen: None,
            written: None,
            changed_at: None,
            unwritten_since: None,
            _lock: lock,
        })
    }

    /// Call often (every frame). Writes a copy when it is due, and removes it when the document
    /// has no unsaved changes.
    pub fn tick(&mut self, now: Instant, history: &History, original: Option<&Path>) -> Tick {
        let mut out = Tick::default();
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            out.error = self.finish_worker().err();
            if out.error.is_some() {
                // Try again after the longest wait, not on every frame.
                self.written = None;
                self.changed_at = Some(now);
                self.unwritten_since = Some(now);
            }
        }
        if !history.is_dirty() {
            if self.seen.is_some() {
                out.error = out.error.or(self.clear().err());
            }
            return out;
        }
        let revision = history.revision();
        if self.seen != Some(revision) {
            self.seen = Some(revision);
            self.changed_at = Some(now);
            self.unwritten_since.get_or_insert(now);
        }
        if self.worker.is_some() {
            out.again_in = Some(Duration::from_millis(100));
            return out;
        }
        if self.written == Some(revision) {
            return out;
        }
        let since = |t: Option<Instant>| t.map_or(Duration::ZERO, |t| now.duration_since(t));
        let idle_left = self.timing.idle.saturating_sub(since(self.changed_at));
        let max_left = self.timing.max.saturating_sub(since(self.unwritten_since));
        let left = idle_left.min(max_left);
        if left.is_zero() {
            // Cloning is cheap (pictures are shared), so the slow part is off the UI thread.
            let schedule = history.schedule().clone();
            let (file, original) = (self.file.clone(), original.map(Path::to_path_buf));
            self.worker = Some(std::thread::spawn(move || {
                write_copy(&file, &schedule, original)
            }));
            self.written = Some(revision);
            self.unwritten_since = None;
            out.again_in = Some(Duration::from_millis(100));
        } else {
            out.again_in = Some(left);
        }
        out
    }

    /// Writes a copy now and waits for it.
    pub fn write_now(&mut self, history: &History, original: Option<&Path>) -> Result<(), IoError> {
        // An older write that failed does not matter any more.
        let _ = self.finish_worker();
        write_copy(
            &self.file,
            history.schedule(),
            original.map(Path::to_path_buf),
        )?;
        self.seen = Some(history.revision());
        self.written = self.seen;
        self.unwritten_since = None;
        Ok(())
    }

    fn finish_worker(&mut self) -> Result<(), IoError> {
        match self.worker.take().map(JoinHandle::join) {
            None => Ok(()),
            Some(Ok(result)) => result,
            Some(Err(_)) => Err(std::io::Error::other("the autosave thread stopped").into()),
        }
    }

    /// Forgets the document: it was saved, or the user chose not to keep the changes.
    pub fn clear(&mut self) -> Result<(), IoError> {
        // Wait first, or a write still running would bring the copy back.
        let _ = self.finish_worker();
        self.seen = None;
        self.written = None;
        self.changed_at = None;
        self.unwritten_since = None;
        remove_if_present(&self.file)?;
        remove_if_present(&info_path(&self.file))?;
        Ok(())
    }

    /// The app is closing normally: nothing is left behind.
    pub fn finish(mut self) -> Result<(), IoError> {
        self.clear()?;
        let lock = lock_path(&self.file);
        drop(self);
        remove_if_present(&lock)?;
        Ok(())
    }
}

/// Unsaved work left by an app that did not close normally.
#[derive(Debug)]
pub struct Orphan {
    pub file: PathBuf,
    pub original: Option<PathBuf>,
    pub modified: Timestamp,
    /// Held so a second running app does not offer the same work.
    lock: File,
}

impl Orphan {
    pub fn load(&self) -> Result<Schedule, IoError> {
        load(&self.file)
    }

    /// Deletes the copy.
    pub fn discard(self) -> Result<(), IoError> {
        remove_if_present(&self.file)?;
        remove_if_present(&info_path(&self.file))?;
        let lock = lock_path(&self.file);
        drop(self.lock);
        remove_if_present(&lock)?;
        Ok(())
    }
}

fn modified(path: &Path) -> Timestamp {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t: SystemTime| Timestamp::try_from(t).ok())
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

/// Recovery copies nobody is using, newest first.
pub fn orphans(dir: &Path) -> Vec<Orphan> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Orphan> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == SCHEDULE_EXT))
        .filter_map(|file| {
            let lock = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(lock_path(&file))
                .ok()?;
            // Still locked: that app is running.
            lock.try_lock().ok()?;
            let info: RecoveryInfo = fs::read(info_path(&file))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            Some(Orphan {
                modified: modified(&file),
                original: info.original,
                file,
                lock,
            })
        })
        .collect();
    out.sort_by_key(|o| std::cmp::Reverse(o.modified));
    out
}

const STAMP: &str = "%Y%m%dT%H%M%SZ";
const ORIGIN: &str = "origin.json";

/// A dated copy of a saved schedule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub file: PathBuf,
    /// Where the schedule was saved.
    pub original: PathBuf,
    pub time: Timestamp,
}

/// The folder for one schedule. The hash keeps two files of the same name in different folders
/// apart.
fn folder_for(dir: &Path, original: &Path) -> PathBuf {
    let full = std::path::absolute(original).unwrap_or_else(|_| original.to_path_buf());
    let hash = blake3::hash(full.as_os_str().as_encoded_bytes()).to_hex();
    let stem = original
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    dir.join(format!("{stem}-{}", &hash.as_str()[..12]))
}

fn time_of(file: &Path) -> Option<Timestamp> {
    if file.extension()? != SCHEDULE_EXT {
        return None;
    }
    // `20261229T094105Z`, perhaps with `-2` for a second copy in the same second.
    let stem = file.file_stem()?.to_str()?;
    let stamp = stem.split('-').next()?;
    let civil = jiff::civil::DateTime::strptime(STAMP, stamp).ok()?;
    Some(civil.to_zoned(jiff::tz::TimeZone::UTC).ok()?.timestamp())
}

fn copies_in(folder: &Path) -> Vec<(Timestamp, PathBuf)> {
    let mut out: Vec<(Timestamp, PathBuf)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((time_of(&e.path())?, e.path())))
        .collect();
    out.sort();
    out
}

/// Copies the saved schedule `original` into its folder under `dir`, unless the newest copy is
/// already identical, and thins the older ones. Returns the new copy, if one was made.
pub fn backup(original: &Path, dir: &Path, now: Timestamp) -> Result<Option<PathBuf>, IoError> {
    let bytes = fs::read(original)?;
    let folder = folder_for(dir, original);
    fs::create_dir_all(&folder)?;
    if let Some((_, newest)) = copies_in(&folder).last()
        && fs::read(newest).is_ok_and(|b| b == bytes)
    {
        return Ok(None);
    }
    let origin = std::path::absolute(original)?;
    write_atomic(
        &folder.join(ORIGIN),
        &serde_json::to_vec(&RecoveryInfo {
            original: Some(origin),
        })?,
    )?;
    let stamp = now.strftime(STAMP).to_string();
    let mut file = folder.join(format!("{stamp}.{SCHEDULE_EXT}"));
    let mut n = 2;
    while file.exists() {
        file = folder.join(format!("{stamp}-{n}.{SCHEDULE_EXT}"));
        n += 1;
    }
    write_atomic(&file, &bytes)?;
    let copies = copies_in(&folder);
    let times: Vec<Timestamp> = copies.iter().map(|(t, _)| *t).collect();
    for i in thin(&times, now) {
        remove_if_present(&copies[i].1)?;
    }
    Ok(Some(file))
}

/// The newest copies are always kept.
const ALWAYS_KEEP: usize = 10;

/// Which of `times` (oldest first) to delete: beyond the newest ten, one copy an hour is kept for
/// a day, one a day for 30 days, and one a week after that.
fn thin(times: &[Timestamp], now: Timestamp) -> Vec<usize> {
    let mut kept = std::collections::HashSet::new();
    let mut remove = Vec::new();
    for (i, t) in times.iter().enumerate().rev().skip(ALWAYS_KEEP) {
        const HOUR: i64 = 3600;
        let age = now.as_second() - t.as_second();
        let size = match age {
            a if a < 24 * HOUR => HOUR,
            a if a < 30 * 24 * HOUR => 24 * HOUR,
            _ => 7 * 24 * HOUR,
        };
        if !kept.insert((size, t.as_second().div_euclid(size))) {
            remove.push(i);
        }
    }
    remove
}

/// Every backup, newest first.
pub fn backups(dir: &Path) -> Vec<Backup> {
    let mut out = Vec::new();
    for folder in fs::read_dir(dir).into_iter().flatten().flatten() {
        let folder = folder.path();
        let original = fs::read(folder.join(ORIGIN))
            .ok()
            .and_then(|b| serde_json::from_slice::<RecoveryInfo>(&b).ok())
            .and_then(|i| i.original);
        let Some(original) = original else { continue };
        out.extend(copies_in(&folder).into_iter().map(|(time, file)| Backup {
            file,
            original: original.clone(),
            time,
        }));
    }
    out.sort_by_key(|b| std::cmp::Reverse(b.time));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save;
    use ksched_core::command::Command;
    use ksched_core::ops;

    fn edit(h: &mut History, name: &str) {
        let cast = h.schedule().categories().next().unwrap().id;
        let e = ops::new_element(h.schedule_mut_for_ids(), cast, name, None).unwrap();
        h.execute(Command::InsertElement(e)).unwrap();
    }

    fn history() -> History {
        History::new(Schedule::with_builtin_categories("T"))
    }

    fn settle(a: &mut AutoSaver) {
        a.finish_worker().unwrap();
    }

    #[test]
    fn a_copy_is_written_after_a_pause_and_removed_once_saved() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = AutoSaver::start(dir.path(), Timing::default()).unwrap();
        let mut h = history();
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        assert!(a.tick(t0, &h, None).again_in.is_none(), "nothing to save");
        edit(&mut h, "ANA");
        assert!(a.tick(at(0), &h, None).again_in.is_some());
        a.tick(at(900), &h, None);
        assert!(a.worker.is_none(), "still within the pause");
        a.tick(at(1000), &h, None);
        settle(&mut a);
        assert_eq!(&load(&a.file).unwrap(), h.schedule());
        assert!(
            a.tick(at(1100), &h, None).again_in.is_none(),
            "nothing new to write"
        );
        h.mark_saved();
        a.tick(at(1200), &h, None);
        assert!(!a.file.exists());
        a.finish().unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn constant_editing_still_gets_written_within_the_longest_wait() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = AutoSaver::start(dir.path(), Timing::default()).unwrap();
        let mut h = history();
        let t0 = Instant::now();
        for i in 0..=10 {
            edit(&mut h, &format!("E{i}"));
            a.tick(t0 + Duration::from_millis(i * 500), &h, None);
        }
        settle(&mut a);
        assert_eq!(load(&a.file).unwrap().elements().count(), 11);
    }

    #[test]
    fn a_failed_write_is_reported_and_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("r");
        let mut a = AutoSaver::start(&sub, Timing::default()).unwrap();
        let mut h = history();
        edit(&mut h, "ANA");
        // The folder vanishes under us.
        fs::remove_dir_all(&sub).unwrap();
        let t0 = Instant::now();
        a.tick(t0, &h, None);
        a.tick(t0 + Duration::from_secs(1), &h, None);
        while !a.worker.as_ref().unwrap().is_finished() {
            std::thread::yield_now();
        }
        let t = a.tick(t0 + Duration::from_secs(2), &h, None);
        assert!(t.error.is_some() && t.again_in.is_some());
        fs::create_dir_all(&sub).unwrap();
        a.tick(t0 + Duration::from_secs(8), &h, None);
        settle(&mut a);
        assert!(a.file.exists());
    }

    #[test]
    fn only_copies_of_apps_that_stopped_are_offered() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = AutoSaver::start(dir.path(), Timing::default()).unwrap();
        let mut h = history();
        edit(&mut h, "ANA");
        let original = dir.path().join("film.ksched");
        a.write_now(&h, Some(&original)).unwrap();
        assert!(orphans(dir.path()).is_empty(), "that app is still running");
        drop(a);
        let mut found = orphans(dir.path());
        assert_eq!(found.len(), 1);
        assert!(orphans(dir.path()).is_empty(), "offered once at a time");
        let o = found.remove(0);
        assert_eq!(o.original.as_deref(), Some(original.as_path()));
        assert_eq!(&o.load().unwrap(), h.schedule());
        o.discard().unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn day_old_leftovers_are_swept_but_never_a_copy_or_a_running_app() {
        let dir = tempfile::tempdir().unwrap();
        let mut left = AutoSaver::start(dir.path(), Timing::default()).unwrap();
        let mut h = history();
        edit(&mut h, "ANA");
        left.write_now(&h, None).unwrap();
        let copy = left.file.clone();
        drop(left);
        let running = AutoSaver::start(dir.path(), Timing::default()).unwrap();
        for name in ["1-1.lock", "1-1.ksched.tmp"] {
            fs::write(dir.path().join(name), b"").unwrap();
        }
        sweep(dir.path(), SystemTime::now());
        assert!(dir.path().join("1-1.lock").exists(), "too recent");
        sweep(
            dir.path(),
            SystemTime::now() + Duration::from_secs(25 * 3600),
        );
        assert!(!dir.path().join("1-1.lock").exists());
        assert!(!dir.path().join("1-1.ksched.tmp").exists());
        assert!(copy.exists() && lock_path(&running.file).exists());
    }

    fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    #[test]
    fn backups_skip_identical_files_and_keep_same_named_files_apart() {
        let dir = tempfile::tempdir().unwrap();
        let b = dir.path().join("b");
        let (x, y) = (dir.path().join("x"), dir.path().join("y"));
        fs::create_dir_all(&x).unwrap();
        fs::create_dir_all(&y).unwrap();
        let (one, two) = (x.join("film.ksched"), y.join("film.ksched"));
        save(&one, &Schedule::new("one")).unwrap();
        save(&two, &Schedule::new("two")).unwrap();
        let now = at("2026-12-29T09:41:05Z");
        assert!(backup(&one, &b, now).unwrap().is_some());
        assert!(backup(&one, &b, now).unwrap().is_none(), "nothing changed");
        assert!(backup(&two, &b, now).unwrap().is_some());
        save(&one, &Schedule::new("one, changed")).unwrap();
        assert!(backup(&one, &b, now).unwrap().is_some(), "same second");
        let all = backups(&b);
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|x| x.time == now));
        assert_eq!(all.iter().filter(|x| x.original == two).count(), 1);
        assert_eq!(load(&backups(&b)[0].file).unwrap().categories().count(), 0);
    }

    #[test]
    fn old_backups_thin_out_but_recent_ones_and_history_stay() {
        let now = at("2026-12-29T12:00:00Z");
        let ago = |minutes: i64| Timestamp::from_second(now.as_second() - minutes * 60).unwrap();
        // A copy every ten minutes for 60 days, oldest first.
        let mut times: Vec<Timestamp> = (0..60 * 24 * 6).map(|i| ago(i * 10)).collect();
        times.reverse();
        let gone: std::collections::HashSet<usize> = thin(&times, now).into_iter().collect();
        let kept: Vec<Timestamp> = (0..times.len())
            .filter(|i| !gone.contains(i))
            .map(|i| times[i])
            .collect();
        assert!((55..=75).contains(&kept.len()), "{}", kept.len());
        assert_eq!(&kept[kept.len() - 10..], &times[times.len() - 10..]);
        assert!(kept[0] < ago(50 * 24 * 60), "the oldest weeks are covered");
        // Thinning again changes nothing.
        assert!(thin(&kept, now).is_empty());
    }
}

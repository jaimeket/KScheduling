//! Autosave, recovered work, backups, templates and recent files (plan §3.3).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{RichText, vec2};
use jiff::Timestamp;
use ksched_core::{History, Schedule};
use ksched_engine::dood;
use ksched_i18n::t;
use ksched_io::prefs::{RecentFiles, recent_path};
use ksched_io::safety::{self, AutoSaver, Backup, Orphan, Timing};
use ksched_io::{SCHEDULE_EXT, TEMPLATE_EXT};

use super::{Action, Shell, file_name};

/// With "also save to the schedule's file" on, the file is written after a pause this long.
const FILE_PAUSE: Duration = Duration::from_secs(5);
/// ...and backed up at most this often while that goes on.
const FILE_BACKUP_EVERY: Duration = Duration::from_secs(600);

/// Everything the app keeps on disk besides the user's own files. The default keeps nothing:
/// tests get that unless they ask for a folder.
#[derive(Default)]
pub(super) struct Safety {
    saver: Option<AutoSaver>,
    backups: Option<PathBuf>,
    recent_path: Option<PathBuf>,
    pub(super) recent: RecentFiles,
    orphans: Vec<Orphan>,
    /// The copy whose Delete button was pressed once.
    confirm_delete: Option<PathBuf>,
    list: Option<BackupList>,
    /// The revision waiting to go to the user's own file, and since when.
    file_waiting: Option<(u64, Instant)>,
    file_backed_up: Option<Instant>,
}

struct BackupList {
    all: Vec<Backup>,
    only_this: bool,
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

impl Shell {
    /// Keeps recovery copies, backups and the recent list in the user's data folder.
    pub(super) fn start_safety(&mut self) {
        self.start_safety_in(
            safety::recovery_dir(),
            safety::backup_dir(),
            recent_path(),
            Timing::default(),
        );
    }

    fn start_safety_in(
        &mut self,
        recovery: Option<PathBuf>,
        backups: Option<PathBuf>,
        recent: Option<PathBuf>,
        timing: Timing,
    ) {
        self.safety = Safety {
            recent: recent.as_deref().map(RecentFiles::load).unwrap_or_default(),
            recent_path: recent,
            backups,
            ..Safety::default()
        };
        if let Some(dir) = recovery {
            self.safety.orphans = safety::orphans(&dir);
            match AutoSaver::start(&dir, timing) {
                Ok(saver) => self.safety.saver = Some(saver),
                Err(e) => self.status = t!("recovery.autosave_failed", message = e),
            }
        }
    }

    #[doc(hidden)]
    pub fn start_safety_for_test(&mut self, dir: &Path) {
        self.start_safety_in(
            Some(dir.join("Recovery")),
            Some(dir.join("Backups")),
            Some(dir.join("recent.json")),
            Timing {
                idle: Duration::ZERO,
                max: Duration::ZERO,
            },
        );
    }

    #[doc(hidden)]
    pub fn recent_for_test(&self) -> &[PathBuf] {
        &self.safety.recent.0
    }

    #[doc(hidden)]
    pub fn save_to_for_test(&mut self, path: &Path) {
        self.save_to(path.to_path_buf());
    }

    #[doc(hidden)]
    pub fn open_backups_for_test(&mut self) {
        self.request(Action::ShowBackups);
    }

    /// Writes the recovery copy when it is due. Called on every frame, and when the window is
    /// hidden.
    pub(super) fn autosave(&mut self, ctx: &egui::Context) {
        if self.close_now {
            return;
        }
        let now = Instant::now();
        if let Some(saver) = &mut self.safety.saver {
            let tick = saver.tick(now, &self.history, self.path.as_deref());
            if let Some(e) = tick.error {
                self.status = t!("recovery.autosave_failed", message = e);
            }
            if let Some(wait) = tick.again_in {
                ctx.request_repaint_after(wait);
            }
        }
        self.autosave_to_file(ctx, now);
    }

    /// The optional second step: the user's own file.
    fn autosave_to_file(&mut self, ctx: &egui::Context, now: Instant) {
        let Some(path) = self.path.clone() else {
            return;
        };
        // While a question is open the user is deciding what happens to these changes.
        if !self.prefs.autosave_to_file || !self.history.is_dirty() || self.pending.is_some() {
            self.safety.file_waiting = None;
            return;
        }
        let revision = self.history.revision();
        let since = match self.safety.file_waiting {
            Some((r, since)) if r == revision => since,
            _ => {
                self.safety.file_waiting = Some((revision, now));
                now
            }
        };
        let left = FILE_PAUSE.saturating_sub(now.duration_since(since));
        if !left.is_zero() {
            ctx.request_repaint_after(left);
            return;
        }
        // If it fails, wait the whole pause again.
        self.safety.file_waiting = Some((revision, now));
        ctx.request_repaint_after(FILE_PAUSE);
        if self
            .safety
            .file_backed_up
            .is_none_or(|t| now.duration_since(t) >= FILE_BACKUP_EVERY)
        {
            self.back_up(&path);
            self.safety.file_backed_up = Some(now);
        }
        let saved = ksched_io::save(&path, self.history.schedule());
        if self.report(saved).is_some() {
            self.history.mark_saved();
        }
    }

    /// Copies the file at `path` to the backups. A failure is shown, but never stops a save.
    fn back_up(&mut self, path: &Path) -> bool {
        let Some(dir) = self.safety.backups.clone() else {
            return true;
        };
        if !path.is_file() {
            return true;
        }
        match safety::backup(path, &dir, Timestamp::now()) {
            Ok(_) => true,
            Err(e) => {
                self.status = t!("recovery.backup_failed", message = e);
                false
            }
        }
    }

    pub(super) fn save_to(&mut self, path: PathBuf) {
        // What is there now first: it may have come from somewhere else.
        self.back_up(&path);
        let saved = ksched_io::save(&path, self.history.schedule());
        if self.report(saved).is_some() {
            self.history.mark_saved();
            if self.back_up(&path) {
                self.status = t!("file_actions.saved", name = file_name(&path));
            }
            self.remember(&path);
            self.path = Some(path);
        }
    }

    /// The app is closing. Only a normal end removes the recovery copy: if the system closes the
    /// app with unsaved changes, they are offered at the next start.
    pub(super) fn end_safety(&mut self) {
        let Some(mut saver) = self.safety.saver.take() else {
            return;
        };
        if self.close_now || !self.history.is_dirty() {
            let _ = saver.finish();
        } else {
            let _ = saver.write_now(&self.history, self.path.as_deref());
        }
    }

    /// Puts another schedule in the window. Everything that belonged to the old one goes,
    /// including its recovery copy: whoever calls this has asked about unsaved changes.
    pub(super) fn replace_document(&mut self, schedule: Schedule, path: Option<PathBuf>) {
        if let Some(saver) = &mut self.safety.saver
            && let Err(e) = saver.clear()
        {
            self.status = t!("recovery.autosave_failed", message = e);
        }
        self.safety.file_waiting = None;
        self.safety.file_backed_up = None;
        self.history = History::new(schedule);
        self.path = path;
        self.selection = None;
        self.flag_counts = None;
        self.breakdown = Default::default();
        self.board = super::main_board();
        self.red_flags = Default::default();
        self.home = false;
        self.calendar = Default::default();
        self.dood = Default::default();
        self.reports = Default::default();
        self.elements = Default::default();
        self.board2 = Default::default();
        self.breakdown2 = Default::default();
        self.calendar2 = Default::default();
        self.find = Default::default();
        self.images_pane = Default::default();
        self.importing = Default::default();
        self.apply_week_start();
    }

    /// Opens a schedule, or starts a new one if `path` is a template.
    pub(super) fn open_path(&mut self, path: &Path) {
        if has_extension(path, TEMPLATE_EXT) {
            self.new_from_template(path);
        } else if let Some(schedule) = self.report(ksched_io::load(path)) {
            // An actor could be dropped several times before; now it is once.
            let changed = ksched_io::is_older(path) && dood::had_more_drops(&schedule);
            self.replace_document(schedule, Some(path.to_path_buf()));
            self.status = if changed {
                t!("recovery.drop_rule_changed", name = file_name(path))
            } else {
                t!("file_actions.opened", name = file_name(path))
            };
            self.remember(path);
        }
    }

    fn new_from_template(&mut self, path: &Path) {
        let name = t!("file_actions.new_name");
        if let Some(schedule) = self.report(ksched_io::new_from_template(path, &name)) {
            self.replace_document(schedule, None);
            self.status = t!("recovery.from_template", name = file_name(path));
        }
    }

    pub(super) fn pick_template(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter(t!("recovery.template_filter"), &[TEMPLATE_EXT])
            .pick_file();
        if let Some(path) = picked {
            self.new_from_template(&path);
        }
    }

    pub(super) fn save_as_template(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter(t!("recovery.template_filter"), &[TEMPLATE_EXT])
            .save_file();
        if let Some(path) = picked {
            let saved = ksched_io::save_template(&path, self.history.schedule());
            if self.report(saved).is_some() {
                self.status = t!("file_actions.saved", name = file_name(&path));
            }
        }
    }

    fn change_recent(&mut self, change: impl FnOnce(&mut RecentFiles)) {
        let Some(store) = self.safety.recent_path.clone() else {
            return;
        };
        // Read again: another window may have added to it.
        let mut recent = RecentFiles::load(&store);
        change(&mut recent);
        let saved = recent.save(&store);
        self.safety.recent = recent;
        if let Err(e) = saved {
            self.status = t!("file_actions.error", message = e);
        }
    }

    fn remember(&mut self, path: &Path) {
        self.change_recent(|r| r.add(path));
    }

    pub(super) fn clear_recent(&mut self) {
        self.change_recent(|r| r.0.clear());
    }

    pub(super) fn open_recent(&mut self, path: &Path) {
        if path.is_file() {
            self.open_path(path);
        } else {
            self.change_recent(|r| r.0.retain(|p| p != path));
            self.status = t!("recovery.recent_missing", name = file_name(path));
        }
    }

    pub(super) fn show_backups(&mut self) {
        let all = self
            .safety
            .backups
            .as_deref()
            .map(safety::backups)
            .unwrap_or_default();
        let only_this = self
            .path
            .as_ref()
            .is_some_and(|p| all.iter().any(|b| b.original == *p));
        self.safety.list = Some(BackupList { all, only_this });
    }

    /// Opens a backup as a new, unsaved schedule: the file it came from is not touched.
    pub(super) fn open_backup(&mut self, file: &Path) {
        if let Some(schedule) = self.report(ksched_io::load(file)) {
            self.replace_document(schedule, None);
            self.history.mark_unsaved();
            self.safety.list = None;
            self.status = t!("recovery.backup_opened");
        }
    }

    /// Brings back unsaved work from an app that did not close normally.
    pub(super) fn restore(&mut self, file: &Path) {
        let Some(i) = self.safety.orphans.iter().position(|o| o.file == file) else {
            return;
        };
        let loaded = self.safety.orphans[i].load();
        let Some(schedule) = self.report(loaded) else {
            return;
        };
        // Its own file, if the folder is still there; else Save asks where.
        let path = self.safety.orphans[i]
            .original
            .clone()
            .filter(|p| p.parent().is_some_and(Path::is_dir));
        self.replace_document(schedule, path);
        self.history.mark_unsaved();
        self.status = t!("recovery.restored");
        // The old copy goes only once this app has its own.
        let written = match &mut self.safety.saver {
            Some(saver) => saver.write_now(&self.history, self.path.as_deref()),
            None => return,
        };
        if self.report(written).is_some() {
            let orphan = self.safety.orphans.remove(i);
            self.report(orphan.discard());
        }
    }

    fn when(&self, time: Timestamp) -> String {
        let z = time.to_zoned(jiff::tz::TimeZone::system());
        format!(
            "{} {:02}:{:02}",
            self.prefs.date_format.format(z.date()),
            z.hour(),
            z.minute()
        )
    }

    /// The list of recovered work, shown at start until each copy is dealt with or put off.
    pub(super) fn recovery_dialog(&mut self, ctx: &egui::Context) {
        if self.safety.orphans.is_empty() || self.pending.is_some() {
            return;
        }
        let mut restore = None;
        let mut delete = None;
        let mut later = false;
        egui::Window::new(t!("recovery.title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(t!("recovery.intro"));
                ui.add_space(8.0);
                egui::Grid::new("recovery-grid")
                    .num_columns(4)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        for o in &self.safety.orphans {
                            let name = o
                                .original
                                .as_deref()
                                .map(file_name)
                                .unwrap_or_else(|| t!("files.temporary_schedule"));
                            let label = ui.label(name);
                            if let Some(p) = &o.original {
                                label.on_hover_text(p.display().to_string());
                            }
                            ui.label(
                                RichText::new(self.when(o.modified)).color(self.tokens.text_dim),
                            );
                            if ui.button(t!("recovery.restore")).clicked() {
                                restore = Some(o.file.clone());
                            }
                            let sure = self.safety.confirm_delete.as_ref() == Some(&o.file);
                            let text = if sure {
                                RichText::new(t!("recovery.delete_sure")).color(self.tokens.warning)
                            } else {
                                RichText::new(t!("recovery.delete"))
                            };
                            if ui.button(text).clicked() {
                                delete = Some((o.file.clone(), sure));
                            }
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);
                if ui
                    .button(t!("recovery.later"))
                    .on_hover_text(t!("recovery.later_tooltip"))
                    .clicked()
                {
                    later = true;
                }
            });
        if let Some(file) = restore {
            self.request(Action::Restore(file));
        } else if let Some((file, sure)) = delete {
            if !sure {
                self.safety.confirm_delete = Some(file);
            } else if let Some(i) = self.safety.orphans.iter().position(|o| o.file == file) {
                let orphan = self.safety.orphans.remove(i);
                self.report(orphan.discard());
            }
        } else if later {
            self.safety.orphans.clear();
        }
    }

    pub(super) fn backups_dialog(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(list) = &self.safety.list else {
            return;
        };
        let mut open = true;
        let mut only_this = list.only_this;
        let mut picked = None;
        let current = self.path.as_deref();
        egui::Window::new(t!("recovery.backups_title"))
            .open(&mut open)
            .collapsible(false)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(t!("recovery.backups_intro"));
                if let Some(path) = current {
                    ui.checkbox(
                        &mut only_this,
                        t!("recovery.only_this", name = file_name(path)),
                    );
                }
                ui.add_space(8.0);
                let shown: Vec<&Backup> = list
                    .all
                    .iter()
                    .filter(|b| !list.only_this || Some(b.original.as_path()) == current)
                    .collect();
                if shown.is_empty() {
                    ui.label(t!("recovery.no_backups"));
                }
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        egui::Grid::new("backups-grid")
                            .num_columns(4)
                            .striped(true)
                            .spacing([16.0, 6.0])
                            .show(ui, |ui| {
                                for b in shown {
                                    ui.label(self.when(b.time));
                                    ui.label(file_name(&b.original));
                                    let folder = b.original.parent().unwrap_or(Path::new(""));
                                    ui.label(
                                        RichText::new(folder.display().to_string())
                                            .color(self.tokens.text_dim),
                                    );
                                    if ui.button(t!("recovery.open_copy")).clicked() {
                                        picked = Some(b.file.clone());
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });
        if !open {
            self.safety.list = None;
        } else if let Some(list) = &mut self.safety.list {
            list.only_this = only_this;
        }
        if let Some(file) = picked {
            self.request(Action::OpenBackup(file));
        }
    }

    pub(super) fn open_dialog() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter(
                t!("file_actions.schedule_filter"),
                &[SCHEDULE_EXT, TEMPLATE_EXT],
            )
            .pick_file()
    }
}

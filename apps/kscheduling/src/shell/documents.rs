//! The schedules that are open: one shows in the window, the others wait behind it with their
//! undo history, selection and screens as they were left.

use std::path::{Path, PathBuf};
use std::time::Instant;

use egui::{RichText, vec2};
use ksched_core::{BoardId, History, Schedule, SubBoardId, WeekStart};
use ksched_i18n::t;
use ksched_io::safety::AutoSaver;
use ksched_screen_board::BoardScreen;
use ksched_screen_breakdown::Breakdown;
use ksched_screen_calendar::CalendarScreen;
use ksched_screen_dood::DoodScreen;
use ksched_screen_elements::Elements;
use ksched_screen_find::FindScreen;
use ksched_screen_flags::RedFlagsScreen;
use ksched_screen_images::ImagesUi;
use ksched_screen_reports::ReportsScreen;
use ksched_ui::Tab;

use super::imports::Importing;
use super::{Action, FlagCounts, Shell, Split, file_name, main_board};

/// Everything that belongs to one open schedule.
pub(super) struct Document {
    /// Counts up, so it is also the order the schedules were opened in.
    pub(super) id: u64,
    pub(super) history: History,
    pub(super) path: Option<PathBuf>,
    /// The Board and Sub-Board every screen shows: choosing one anywhere changes it everywhere.
    pub(super) selection: Option<(BoardId, SubBoardId)>,
    pub(super) active: Tab,
    pub(super) split: Split,
    /// Conflicts and red flag hits, for the revision and Sub-Board they were counted for.
    pub(super) flag_counts: Option<FlagCounts>,
    pub(super) breakdown: Breakdown,
    pub(super) board: BoardScreen,
    pub(super) calendar: CalendarScreen,
    pub(super) dood: DoodScreen,
    pub(super) elements: Elements,
    pub(super) red_flags: RedFlagsScreen,
    pub(super) reports: ReportsScreen,
    // The second pane of the split screen.
    pub(super) board2: BoardScreen,
    pub(super) breakdown2: Breakdown,
    pub(super) calendar2: CalendarScreen,
    pub(super) find: FindScreen,
    pub(super) images_pane: ImagesUi,
    pub(super) importing: Importing,
    /// Its recovery copy.
    pub(super) saver: Option<AutoSaver>,
    /// The revision waiting to go to the user's own file, and since when.
    pub(super) file_waiting: Option<(u64, Instant)>,
    pub(super) file_backed_up: Option<Instant>,
    /// "Don't Save" was the answer, while the app is quitting.
    pub(super) discarded: bool,
}

impl Document {
    pub(super) fn new(id: u64, schedule: Schedule, path: Option<PathBuf>) -> Self {
        Document {
            id,
            history: History::new(schedule),
            path,
            selection: None,
            active: Tab::default(),
            split: Split::Off,
            flag_counts: None,
            breakdown: Default::default(),
            board: main_board(),
            calendar: Default::default(),
            dood: Default::default(),
            elements: Default::default(),
            red_flags: Default::default(),
            reports: Default::default(),
            board2: Default::default(),
            breakdown2: Default::default(),
            calendar2: Default::default(),
            find: Default::default(),
            images_pane: Default::default(),
            importing: Default::default(),
            saver: None,
            file_waiting: None,
            file_backed_up: None,
            discarded: false,
        }
    }

    pub(super) fn set_week_start(&mut self, start: WeekStart) {
        let day = start.weekday();
        self.calendar.set_week_start(day);
        self.calendar2.set_week_start(day);
        self.dood.set_week_start(day);
        self.red_flags.set_week_start(day);
        self.reports.set_week_start(start);
    }

    /// The file's name, or the schedule's while it has no file.
    pub(super) fn name(&self) -> String {
        let stem = self.path.as_deref().and_then(Path::file_stem);
        stem.map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.history.schedule().name().to_string())
    }

    /// An empty schedule that nothing was done with: the next one opened takes its place.
    fn is_blank(&self) -> bool {
        self.path.is_none()
            && !self.history.is_dirty()
            && !self.history.can_undo()
            && !self.history.can_redo()
            && self.history.schedule().sheets().next().is_none()
    }

    fn needs_asking(&self) -> bool {
        self.history.is_dirty() && !self.discarded
    }

    fn is_file(&self, path: &Path) -> bool {
        self.path.as_deref().is_some_and(|p| same_file(p, path))
    }
}

/// Also through a link, or written in another way.
fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

impl Shell {
    fn next_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    /// Opens a schedule beside the ones that are open, and shows it.
    pub(super) fn add_document(&mut self, schedule: Schedule, path: Option<PathBuf>) {
        let id = self.next_id();
        let mut new = Document::new(id, schedule, path);
        new.set_week_start(self.prefs.week_start);
        // On the screen the user is on.
        (new.active, new.split) = (self.doc.active, self.doc.split);
        if self.doc.is_blank() {
            new.saver = self.doc.saver.take();
            self.doc = new;
        } else {
            new.saver = self.new_saver();
            self.others.push(std::mem::replace(&mut self.doc, new));
        }
        self.home = false;
    }

    /// Shows an open schedule.
    pub(super) fn switch_to(&mut self, id: u64) {
        if let Some(at) = self.others.iter().position(|d| d.id == id) {
            std::mem::swap(&mut self.doc, &mut self.others[at]);
            self.flyout_open = false;
        }
        self.home = false;
    }

    /// Ctrl+Tab: the schedule opened after this one, and from the last the first.
    pub(super) fn next_document(&mut self) {
        let ids = self.others.iter().map(|d| d.id);
        let after = ids.clone().filter(|id| *id > self.doc.id).min();
        if let Some(id) = after.or(ids.min()) {
            self.switch_to(id);
        }
    }

    /// The open schedule that has this file.
    pub(super) fn document_with(&self, path: &Path) -> Option<u64> {
        let mut all = std::iter::once(&self.doc).chain(&self.others);
        all.find(|d| d.is_file(path)).map(|d| d.id)
    }

    /// Whether another open schedule has this file: two would overwrite each other.
    pub(super) fn is_open_elsewhere(&self, path: &Path) -> bool {
        self.others.iter().any(|d| d.is_file(path))
    }

    /// Closes the schedule that shows. Whoever calls this has asked about unsaved changes.
    pub(super) fn close_document(&mut self) {
        let mut ids = self.others.iter().map(|d| d.id).collect::<Vec<_>>();
        ids.sort_unstable();
        let before = ids.iter().rev().find(|id| **id < self.doc.id);
        let old = match before.or(ids.first()).copied() {
            Some(id) => {
                let closing = self.doc.id;
                self.switch_to(id);
                let at = self.others.iter().position(|d| d.id == closing);
                at.map(|at| self.others.remove(at))
            }
            None => {
                let id = self.next_id();
                let mut blank = Document::new(id, new_schedule(t!("file_actions.new_name")), None);
                blank.set_week_start(self.prefs.week_start);
                blank.saver = self.new_saver();
                self.home = true;
                Some(std::mem::replace(&mut self.doc, blank))
            }
        };
        if let Some(saver) = old.and_then(|d| d.saver)
            && let Err(e) = saver.finish()
        {
            self.status = t!("recovery.autosave_failed", message = e);
        }
    }

    /// A name for a new schedule that no open one has.
    pub(super) fn free_name(&self) -> String {
        let base = t!("file_actions.new_name");
        let taken = |name: &String| {
            let mut all = std::iter::once(&self.doc).chain(&self.others);
            all.any(|d| !d.is_blank() && d.name() == *name)
        };
        let mut name = base.clone();
        let mut n = 2;
        while taken(&name) {
            name = format!("{base} {n}");
            n += 1;
        }
        name
    }

    /// Quits, once every schedule with unsaved changes has its answer.
    pub(super) fn quit(&mut self) {
        if !self.doc.needs_asking() {
            let waiting = self.others.iter().filter(|d| d.needs_asking());
            match waiting.map(|d| d.id).min() {
                // The question is about the schedule that shows.
                Some(id) => self.switch_to(id),
                None => {
                    self.close_now = true;
                    return;
                }
            }
        }
        self.pending = Some(Action::Quit);
    }

    pub(super) fn anything_open(&self) -> bool {
        !self.others.is_empty() || !self.doc.is_blank()
    }

    pub(super) fn any_unsaved(&self) -> bool {
        self.doc.history.is_dirty() || self.others.iter().any(|d| d.history.is_dirty())
    }

    pub(super) fn each_document(&mut self) -> impl Iterator<Item = &mut Document> {
        std::iter::once(&mut self.doc).chain(&mut self.others)
    }

    /// The open schedules, for the switcher and the Home screen.
    pub(super) fn open_documents(&self, ui: &mut egui::Ui) -> Option<Action> {
        let mut all: Vec<&Document> = std::iter::once(&self.doc).chain(&self.others).collect();
        all.sort_by_key(|d| d.id);
        let mut picked = None;
        for d in all {
            let edited = if d.history.is_dirty() { "  ●" } else { "" };
            let row = ui.selectable_label(d.id == self.doc.id, format!("{}{edited}", d.name()));
            let row = match &d.path {
                Some(path) => row.on_hover_text(path.display().to_string()),
                None => row.on_hover_text(t!("files.temporary_schedule")),
            };
            if row.clicked() {
                picked = Some(Action::Show(d.id));
                ui.close();
            }
        }
        picked
    }

    /// Asks about unsaved changes, for the schedule that shows.
    pub(super) fn prompt(&mut self, ctx: &egui::Context) {
        let Some(waiting) = self.pending.clone() else {
            return;
        };
        let mut answer = None;
        egui::Window::new(t!("unsaved.title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(RichText::new(t!(
                    "unsaved.question",
                    name = self.doc.name()
                )));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(t!("menu.save")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(t!("unsaved.dont_save")).clicked() {
                        answer = Some(false);
                    }
                    if ui.button(t!("common.cancel")).clicked() {
                        self.cancel_prompt();
                    }
                });
            });
        match answer {
            Some(true) => {
                self.perform(Action::Save);
                // A cancelled Save dialog leaves the document dirty: stay put.
                if !self.doc.history.is_dirty() {
                    self.pending = None;
                    self.perform(waiting);
                }
            }
            Some(false) => self.discard_and_continue(),
            None => {}
        }
    }

    /// Answers the prompt with "Don't Save": carries on with the waiting action.
    pub fn discard_and_continue(&mut self) {
        if let Some(action) = self.pending.take() {
            self.doc.discarded = true;
            self.perform(action);
        }
    }

    /// Answers the prompt with Cancel.
    pub fn cancel_prompt(&mut self) {
        self.pending = None;
        for d in self.each_document() {
            d.discarded = false;
        }
    }

    /// How many schedules are open, and the name of each in the order they were opened.
    pub fn open_names(&self) -> Vec<String> {
        let mut all: Vec<&Document> = std::iter::once(&self.doc).chain(&self.others).collect();
        all.sort_by_key(|d| d.id);
        all.into_iter().map(Document::name).collect()
    }

    pub(super) fn save_refused(&mut self, path: &Path) -> bool {
        let refused = self.is_open_elsewhere(path);
        if refused {
            self.status = t!("documents.open_elsewhere", name = file_name(path));
        }
        refused
    }
}

pub(super) fn new_schedule(name: String) -> Schedule {
    Schedule::with_builtin_categories(name)
}

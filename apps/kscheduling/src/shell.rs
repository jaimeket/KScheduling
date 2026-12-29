//! The window: header bar, menus, tab bar, the active screen, and About.

mod recovery;

use std::path::{Path, PathBuf};

use egui::{Key, Modifiers, RichText, vec2};
use ksched_core::{BoardId, History, Schedule, SheetId, SubBoardId};
use ksched_i18n::LocaleInfo;
use ksched_i18n::t;
use ksched_io::prefs::{Preferences, locale_dirs, preferences_path};
use ksched_io::{SCHEDULE_EXT, fdx};
use ksched_screen_board::{BoardEvent, BoardScreen};
use ksched_screen_breakdown::Breakdown;
use ksched_screen_calendar::CalendarScreen;
use ksched_screen_dood::DoodScreen;
use ksched_screen_elements::Elements;
use ksched_screen_find::{FindEvent, FindScreen};
use ksched_screen_flags::{FlyoutEvent, flyout};
use ksched_screen_images::ImagesUi;
use ksched_screen_reports::ReportsScreen;
use ksched_ui::{BrandTextures, Tab, Tokens, fonts, shell};

/// Things the menus and shortcuts can ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    New,
    NewFromTemplate,
    Open,
    OpenRecent(PathBuf),
    ClearRecent,
    SaveAsTemplate,
    ShowBackups,
    OpenBackup(PathBuf),
    /// Bring back unsaved work found at start.
    Restore(PathBuf),
    Save,
    SaveAs,
    ImportScript,
    Undo,
    Redo,
    Preferences,
    OpenSample,
    SwitchTab(Tab),
    Quit,
}

/// What the second pane of the split screen shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Split {
    #[default]
    Off,
    Board,
    Breakdown,
    Calendar,
    Images,
    FindReplace,
}

pub struct Shell {
    prefs: Preferences,
    prefs_path: Option<std::path::PathBuf>,
    prefs_open: bool,
    locales: Vec<LocaleInfo>,
    prefs_message: String,
    split: Split,
    board2: BoardScreen,
    breakdown2: Breakdown,
    calendar2: CalendarScreen,
    find: FindScreen,
    images_pane: ImagesUi,
    flyout_open: bool,
    flag_counts: Option<(u64, usize)>,
    tokens: Tokens,
    brand: BrandTextures,
    active: Tab,
    show_about: bool,
    history: History,
    path: Option<PathBuf>,
    status: String,
    breakdown: Breakdown,
    board: BoardScreen,
    calendar: CalendarScreen,
    dood: DoodScreen,
    reports: ReportsScreen,
    /// The Board and Sub-Board every screen shows: choosing one anywhere changes it everywhere.
    selection: Option<(BoardId, SubBoardId)>,
    elements: Elements,
    /// A New/Open/Quit waiting for the answer to the unsaved-changes prompt.
    pending: Option<Action>,
    close_now: bool,
    last_title: String,
    safety: recovery::Safety,
}

impl Shell {
    pub fn new(ctx: &egui::Context) -> Self {
        let tokens = Tokens::dark();
        tokens.apply(ctx);
        fonts::install(ctx);
        Shell {
            prefs: Preferences::default(),
            prefs_path: None,
            prefs_open: false,
            locales: Vec::new(),
            prefs_message: String::new(),
            split: Split::Off,
            board2: BoardScreen::default(),
            breakdown2: Breakdown::default(),
            calendar2: CalendarScreen::default(),
            find: FindScreen::default(),
            images_pane: ImagesUi::default(),
            flyout_open: false,
            flag_counts: None,
            brand: BrandTextures::load(ctx, tokens.accent),
            tokens,
            active: Tab::default(),
            show_about: false,
            history: History::new(Schedule::with_builtin_categories(t!(
                "file_actions.new_name"
            ))),
            path: None,
            status: String::new(),
            breakdown: Breakdown::default(),
            board: BoardScreen::default(),
            calendar: CalendarScreen::default(),
            dood: DoodScreen::default(),
            reports: ReportsScreen::default(),
            selection: None,
            elements: Elements::default(),
            pending: None,
            close_now: false,
            last_title: String::new(),
            safety: Default::default(),
        }
    }

    /// Like [`Shell::new`], with the user's saved preferences applied (and saved back on change).
    pub fn with_saved_preferences(ctx: &egui::Context) -> Self {
        let mut shell = Shell::new(ctx);
        shell.prefs_path = preferences_path();
        if let Some(path) = &shell.prefs_path {
            shell.prefs = Preferences::load(path);
        }
        shell.apply_preferences();
        shell.start_safety();
        shell
    }

    pub fn preferences(&self) -> &Preferences {
        &self.prefs
    }

    /// Changes the preferences, applies them everywhere and saves them.
    pub fn set_preferences(&mut self, prefs: Preferences) {
        self.prefs = prefs;
        self.apply_preferences();
        if let Some(path) = &self.prefs_path
            && let Err(e) = self.prefs.save(path)
        {
            self.prefs_message = t!("file_actions.error", message = e);
        }
    }

    /// Language, date format and week start take effect immediately.
    fn apply_preferences(&mut self) {
        self.locales = ksched_i18n::discover(&locale_dirs());
        match self.locales.iter().find(|l| l.code == self.prefs.language) {
            Some(locale) => {
                if let Err(message) = ksched_i18n::use_locale(locale) {
                    self.prefs_message = t!("prefs.locale_error", message = message);
                }
            }
            None => ksched_i18n::reset_locale(),
        }
        ksched_i18n::set_show_keys(self.prefs.show_keys);
        ksched_layout::set_date_format(self.prefs.date_format);
        self.apply_week_start();
    }

    fn apply_week_start(&mut self) {
        let day = self.prefs.week_start.weekday();
        self.calendar.set_week_start(day);
        self.calendar2.set_week_start(day);
        self.dood.set_week_start(day);
        self.reports.set_week_start(self.prefs.week_start);
    }

    fn preferences_dialog(&mut self, ctx: &egui::Context) {
        if !self.prefs_open {
            return;
        }
        let mut prefs = self.prefs.clone();
        let mut open = true;
        let mut reload = false;
        egui::Window::new(t!("prefs.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Grid::new("prefs-grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(t!("prefs.language"));
                        ui.horizontal(|ui| {
                            let current = self
                                .locales
                                .iter()
                                .find(|l| l.code == prefs.language)
                                .map_or_else(|| prefs.language.clone(), |l| l.name.clone());
                            egui::ComboBox::from_id_salt("prefs-language")
                                .selected_text(current)
                                .show_ui(ui, |ui| {
                                    for l in &self.locales {
                                        ui.selectable_value(
                                            &mut prefs.language,
                                            l.code.clone(),
                                            &l.name,
                                        );
                                    }
                                });
                            if ui.button(t!("prefs.reload_translations")).clicked() {
                                reload = true;
                            }
                        });
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut prefs.show_keys, t!("prefs.show_keys"));
                        ui.end_row();
                        ui.label(t!("prefs.week_start"));
                        ui.horizontal(|ui| {
                            for (day, label) in [
                                (ksched_core::WeekStart::Sunday, t!("prefs.week_sunday")),
                                (ksched_core::WeekStart::Monday, t!("prefs.week_monday")),
                                (ksched_core::WeekStart::Saturday, t!("prefs.week_saturday")),
                            ] {
                                ui.selectable_value(&mut prefs.week_start, day, label);
                            }
                        });
                        ui.end_row();
                        ui.label(t!("prefs.date_format"));
                        let sample = jiff::civil::date(2026, 10, 16);
                        egui::ComboBox::from_id_salt("prefs-date-format")
                            .selected_text(prefs.date_format.format(sample))
                            .show_ui(ui, |ui| {
                                for f in ksched_core::DateFormat::ALL {
                                    ui.selectable_value(
                                        &mut prefs.date_format,
                                        f,
                                        f.format(sample),
                                    );
                                }
                            });
                        ui.end_row();
                        ui.label(t!("recovery.pref_label"));
                        ui.checkbox(&mut prefs.autosave_to_file, t!("recovery.pref_autosave"))
                            .on_hover_text(t!("recovery.pref_autosave_tooltip"));
                        ui.end_row();
                    });
                if let Some(dir) = locale_dirs().first() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t!("prefs.translations_folder", path = dir.display()))
                            .color(self.tokens.text_dim),
                    );
                }
                if !self.prefs_message.is_empty() {
                    ui.label(RichText::new(&self.prefs_message).color(self.tokens.warning));
                }
            });
        if prefs != self.prefs || reload {
            self.prefs_message.clear();
            self.set_preferences(prefs);
            if reload {
                self.prefs_message = t!("prefs.reloaded");
            }
        }
        self.prefs_open = open;
    }

    pub fn active_tab(&self) -> Tab {
        self.active
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    fn report<T, E: std::fmt::Display>(&mut self, result: Result<T, E>) -> Option<T> {
        match result {
            Ok(v) => Some(v),
            Err(e) => {
                self.status = t!("file_actions.error", message = e);
                None
            }
        }
    }

    /// Imports a script file's bytes (`fdx` or `sex`) as one undo step and says what happened.
    pub fn import_script_bytes(&mut self, extension: &str, bytes: &[u8]) {
        match ksched_io::script::import_script(extension, bytes, &mut self.history) {
            Ok(done) => {
                self.status = t!("files.import_done", count = done.summary.scenes);
                if done
                    .notes
                    .contains(&ksched_io::script::ScriptNote::TagsNotImported)
                {
                    self.status = t!(
                        "script_import.imported_with_note",
                        message = self.status.clone(),
                        note = t!("script_import.tags_not_imported")
                    );
                }
            }
            Err(ksched_io::script::ScriptError::Unrecognized(what)) => {
                self.status = t!("script_import.unrecognized", extension = what);
            }
            Err(e) => self.status = t!("file_actions.error", message = e),
        }
    }

    /// Imports Final Draft XML into the open schedule (one undo step).
    pub fn import_fdx_xml(&mut self, xml: &str) {
        let result = fdx::import(xml, &mut self.history);
        if let Some(summary) = self.report(result) {
            self.status = t!("files.import_done", count = summary.scenes);
        }
    }

    /// Opens a `.ksched` file (from the command line or a menu).
    pub fn open_file(&mut self, path: &Path) {
        self.open_path(path);
    }

    fn save_dialog() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter(t!("file_actions.schedule_filter"), &[SCHEDULE_EXT])
            .save_file()
    }

    /// Keeps the shared Board/Sub-Board valid (after New, Open, undo or deleting a Board).
    fn ensure_selection(&mut self) {
        let s = self.history.schedule();
        let valid = self
            .selection
            .is_some_and(|(b, sub)| s.board(b).and_then(|x| x.sub_board(sub)).is_some());
        if !valid {
            self.selection = s.boards().first().and_then(|b| {
                b.sub_boards
                    .iter()
                    .find(|x| !x.boneyard)
                    .or(b.sub_boards.first())
                    .map(|x| (b.id, x.id))
            });
        }
    }

    /// Shows a sheet on the Board (and in the Breakdown), whichever Sub-Board it is in.
    fn reveal_sheet(&mut self, id: SheetId) {
        self.board.set_current(self.selection);
        self.board.reveal(self.history.schedule(), id);
        self.selection = self.board.current().or(self.selection);
        self.breakdown.select(Some(id));
        self.active = Tab::Board;
    }

    /// The sheet the user is working on: the selected strip on the Board, else the Breakdown's.
    fn focused_sheet(&self) -> Option<SheetId> {
        if self.active == Tab::Board {
            let strip = self.board.selected().iter().rev().find_map(|i| {
                if let ksched_core::Item::Strip(id) = i {
                    Some(*id)
                } else {
                    None
                }
            });
            if strip.is_some() {
                return strip;
            }
        }
        self.breakdown.selected()
    }

    /// The second pane of the split screen.
    fn secondary(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        match self.split {
            Split::Off => {}
            Split::Board => match self.board2.ui(ui, t, &mut self.history) {
                Some(BoardEvent::OpenSheet(id)) => {
                    self.breakdown.select(Some(id));
                    self.active = Tab::Breakdown;
                }
                Some(BoardEvent::PrintReport(only)) => {
                    if let Some(current) = self.board2.current() {
                        self.reports.open_one_line(current, only);
                        self.active = Tab::Reports;
                    }
                }
                None => {}
            },
            Split::Breakdown => {
                let placement = self.selection;
                self.breakdown2.ui(ui, t, &mut self.history, placement);
            }
            Split::Calendar => {
                self.calendar2.set_current(self.selection);
                self.calendar2.ui(ui, t, &mut self.history);
                self.selection = self.calendar2.current().or(self.selection);
            }
            Split::Images => {
                let sheet = self.focused_sheet();
                self.images_pane.pane(ui, t, &mut self.history, sheet);
            }
            Split::FindReplace => {
                if let Some(FindEvent::Reveal(id)) = self.find.ui(ui, t, &mut self.history) {
                    self.reveal_sheet(id);
                }
            }
        }
    }

    /// Replaces the open schedule (tests and the command line use this).
    #[doc(hidden)]
    pub fn load_schedule_for_test(&mut self, schedule: Schedule) {
        self.replace_document(schedule, None);
    }

    pub fn split(&self) -> Split {
        self.split
    }

    pub fn flyout_open(&self) -> bool {
        self.flyout_open
    }

    #[doc(hidden)]
    pub fn set_split_for_test(&mut self, split: Split) {
        self.set_split(split);
    }

    fn set_split(&mut self, split: Split) {
        if split == Split::Board && self.split != Split::Board {
            self.board2 = BoardScreen::default();
            self.board2.set_current(self.selection);
        }
        self.split = split;
    }

    /// Conflicts plus red flag hits, for the flyout button (recomputed when the document changes).
    fn flag_count(&mut self) -> usize {
        let rev = self.history.revision();
        if let Some((r, n)) = self.flag_counts
            && r == rev
        {
            return n;
        }
        let n = self
            .selection
            .map(|(board, sub)| {
                let s = self.history.schedule();
                ksched_engine::conflicts::conflicts(s, board).len()
                    + ksched_engine::conflicts::red_flag_hits(s, board, sub).len()
            })
            .unwrap_or(0);
        self.flag_counts = Some((rev, n));
        n
    }

    pub fn selection(&self) -> Option<(BoardId, SubBoardId)> {
        self.selection
    }

    pub fn is_dirty(&self) -> bool {
        self.history.is_dirty()
    }

    /// Whether the unsaved-changes prompt is showing.
    pub fn prompting(&self) -> bool {
        self.pending.is_some()
    }

    /// Asks for a new schedule; shows the unsaved-changes prompt first if needed.
    pub fn request_new(&mut self) {
        self.request(Action::New);
    }

    /// Answers the prompt with "Don't Save": carries on with the waiting action.
    pub fn discard_and_continue(&mut self) {
        if let Some(action) = self.pending.take() {
            self.perform(action);
        }
    }

    /// Answers the prompt with Cancel.
    pub fn cancel_prompt(&mut self) {
        self.pending = None;
    }

    /// Runs `action`, but what would close the open schedule first asks about unsaved changes.
    fn request(&mut self, action: Action) {
        let destructive = matches!(
            action,
            Action::New
                | Action::NewFromTemplate
                | Action::Open
                | Action::OpenRecent(_)
                | Action::OpenSample
                | Action::OpenBackup(_)
                | Action::Restore(_)
                | Action::Quit
        );
        if destructive && self.history.is_dirty() {
            self.pending = Some(action);
        } else {
            self.perform(action);
        }
    }

    fn prompt(&mut self, ctx: &egui::Context) {
        let Some(waiting) = self.pending.clone() else {
            return;
        };
        let mut answer = None;
        egui::Window::new(t!("unsaved.title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(t!("files.unsaved_changes"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(t!("menu.save")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(t!("unsaved.dont_save")).clicked() {
                        answer = Some(false);
                    }
                    if ui.button(t!("common.cancel")).clicked() {
                        self.pending = None;
                    }
                });
            });
        match answer {
            Some(true) => {
                self.perform(Action::Save);
                // A cancelled Save dialog leaves the document dirty: stay put.
                if !self.history.is_dirty() {
                    self.pending = None;
                    self.perform(waiting);
                }
            }
            Some(false) => self.discard_and_continue(),
            None => {}
        }
    }

    fn perform(&mut self, action: Action) {
        match action {
            Action::Quit => self.close_now = true,
            Action::Preferences => self.prefs_open = true,
            Action::OpenSample => match ksched_io::prefs::sample_schedule_path() {
                Some(path) => {
                    if let Some(schedule) = self.report(ksched_io::load(&path)) {
                        // The sample is a starting point: saving asks where to put a copy.
                        self.replace_document(schedule, None);
                        self.status = t!("file_actions.opened", name = file_name(&path));
                    }
                }
                None => self.status = t!("sample.not_found"),
            },
            Action::SwitchTab(tab) => self.active = tab,
            Action::New => {
                let name = t!("file_actions.new_name");
                self.replace_document(Schedule::with_builtin_categories(name), None);
            }
            Action::NewFromTemplate => self.pick_template(),
            Action::SaveAsTemplate => self.save_as_template(),
            Action::Open => {
                if let Some(path) = Self::open_dialog() {
                    self.open_path(&path);
                }
            }
            Action::OpenRecent(path) => self.open_recent(&path),
            Action::ClearRecent => self.clear_recent(),
            Action::ShowBackups => self.show_backups(),
            Action::OpenBackup(file) => self.open_backup(&file),
            Action::Restore(file) => self.restore(&file),
            Action::Save => {
                if let Some(path) = self.path.clone().or_else(Self::save_dialog) {
                    self.save_to(path);
                }
            }
            Action::SaveAs => {
                if let Some(path) = Self::save_dialog() {
                    self.save_to(path);
                }
            }
            Action::ImportScript => {
                let picked = rfd::FileDialog::new()
                    .add_filter(t!("script_import.filter"), &ksched_io::script::EXTENSIONS)
                    .pick_file();
                if let Some(path) = picked {
                    let read = std::fs::read(&path);
                    if let Some(bytes) = self.report(read) {
                        let extension = path
                            .extension()
                            .map(|e| e.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        self.import_script_bytes(&extension, &bytes);
                    }
                }
            }
            Action::Undo => {
                self.history.undo();
            }
            Action::Redo => {
                self.history.redo();
            }
        }
    }

    fn shortcuts(&self, ctx: &egui::Context) -> Option<Action> {
        // Leave Cmd+Z and friends to the text field while one has focus.
        let typing = ctx.egui_wants_keyboard_input();
        ctx.input_mut(|i| {
            let cmd = Modifiers::COMMAND;
            let table = [
                (cmd, Key::N, Action::New),
                (cmd, Key::O, Action::Open),
                (cmd | Modifiers::SHIFT, Key::S, Action::SaveAs),
                (cmd, Key::S, Action::Save),
                (cmd | Modifiers::SHIFT, Key::Z, Action::Redo),
                (cmd, Key::Z, Action::Undo),
                (cmd, Key::Num1, Action::SwitchTab(Tab::Breakdown)),
                (cmd, Key::Num2, Action::SwitchTab(Tab::Board)),
                (cmd, Key::Num3, Action::SwitchTab(Tab::Calendar)),
                (cmd, Key::Num4, Action::SwitchTab(Tab::Dood)),
                (cmd, Key::Num5, Action::SwitchTab(Tab::Elements)),
                (cmd, Key::Num6, Action::SwitchTab(Tab::Reports)),
            ];
            table.into_iter().find_map(|(m, k, a)| {
                let text_owned = typing && matches!(a, Action::Undo | Action::Redo);
                (!text_owned && i.consume_key(m, k)).then_some(a)
            })
        })
    }

    fn menus(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut picked = None;
        let count = self.flag_count();
        let mut split = self.split;
        let mut toggle_flyout = false;
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t!("menu.file"), |ui| {
                let mut item = |ui: &mut egui::Ui, label: String, action: Action| {
                    if ui.button(label).clicked() {
                        picked = Some(action);
                        ui.close();
                    }
                };
                item(ui, t!("menu.new_schedule"), Action::New);
                item(ui, t!("menu.new_from_template"), Action::NewFromTemplate);
                item(ui, t!("menu.open"), Action::Open);
                ui.menu_button(t!("recovery.open_recent"), |ui| {
                    let recent = &self.safety.recent.0;
                    if recent.is_empty() {
                        ui.label(t!("recovery.no_recent"));
                        return;
                    }
                    for path in recent {
                        // The folder tells two files of the same name apart.
                        let folder = path.parent().and_then(Path::file_name);
                        let label = match folder {
                            Some(f) => format!("{}  ({})", file_name(path), f.to_string_lossy()),
                            None => file_name(path),
                        };
                        item(ui, label, Action::OpenRecent(path.clone()));
                    }
                    ui.separator();
                    item(ui, t!("recovery.clear_recent"), Action::ClearRecent);
                });
                item(ui, t!("sample.open"), Action::OpenSample);
                ui.separator();
                item(ui, t!("menu.save"), Action::Save);
                item(ui, t!("menu.save_as"), Action::SaveAs);
                item(ui, t!("menu.save_as_template"), Action::SaveAsTemplate);
                item(ui, t!("recovery.open_backup"), Action::ShowBackups);
                ui.separator();
                item(ui, t!("menu.import_script"), Action::ImportScript);
                item(ui, t!("menu.preferences"), Action::Preferences);
            });
            ui.menu_button(t!("menu.edit"), |ui| {
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new(t!("menu.undo")))
                    .clicked()
                {
                    picked = Some(Action::Undo);
                    ui.close();
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new(t!("menu.redo")))
                    .clicked()
                {
                    picked = Some(Action::Redo);
                    ui.close();
                }
            });
            ui.menu_button(t!("menu.view"), |ui| {
                for (label, mode) in [
                    (t!("menu.single_screen_mode"), Split::Off),
                    (t!("menu_split.split_board"), Split::Board),
                    (t!("menu_split.split_breakdown"), Split::Breakdown),
                    (t!("menu_split.split_calendar"), Split::Calendar),
                    (t!("menu_split.split_images"), Split::Images),
                    (t!("menu_split.find_replace"), Split::FindReplace),
                ] {
                    if ui.selectable_label(split == mode, label).clicked() {
                        split = mode;
                        ui.close();
                    }
                }
            });
            ui.add_space(16.0);
            ui.label(RichText::new(&self.status).color(self.tokens.text_dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let color = if count > 0 {
                    self.tokens.warning
                } else {
                    self.tokens.text_dim
                };
                let button = egui::Button::new(RichText::new(format!("⚠ {count}")).color(color));
                if ui
                    .add(button)
                    .on_hover_text(t!("menu_split.flyout_tooltip"))
                    .clicked()
                {
                    toggle_flyout = true;
                }
            });
        });
        if split != self.split {
            self.set_split(split);
        }
        if toggle_flyout {
            self.flyout_open = !self.flyout_open;
        }
        picked
    }

    fn window_title(&self) -> String {
        let name = self
            .path
            .as_deref()
            .map(file_name)
            .unwrap_or_else(|| t!("files.temporary_schedule"));
        let dirty = if self.history.is_dirty() { " •" } else { "" };
        format!("{name}{dirty} - {}", t!("app.name"))
    }

    fn about(&mut self, ctx: &egui::Context) {
        let t = self.tokens;
        let mut open = self.show_about;
        egui::Window::new(t!("about.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new(&self.brand.icon).fit_to_exact_size(vec2(96.0, 96.0)));
                    ui.label(
                        RichText::new(t!("app.name"))
                            .family(fonts::semibold())
                            .size(20.0)
                            .color(t.text_strong),
                    );
                    ui.label(t!("app.tagline"));
                    ui.label(t!("about.version", version = env!("CARGO_PKG_VERSION")));
                    ui.label(t!("about.license"));
                    ui.add_space(12.0);
                    // The Ketcom logo appears here only, never as the app icon.
                    ui.add(
                        egui::Image::new(&self.brand.ketcom).fit_to_exact_size(vec2(40.0, 40.0)),
                    );
                    ui.label(RichText::new(t!("app.about_credit")).color(t.text_dim));
                });
            });
        self.show_about = open;
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl eframe::App for Shell {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Also runs while the window is hidden, when `ui` does not.
        self.autosave(ctx);
    }

    fn on_exit(&mut self) {
        self.end_safety();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let t = self.tokens;
        self.ensure_selection();
        let mut action = self.shortcuts(ui.ctx());
        // Gaps between panels show the app background.
        ui.painter()
            .rect_filled(ui.ctx().content_rect(), 0.0, t.app_bg);

        egui::Panel::top("header")
            .exact_size(t.header_h)
            .frame(egui::Frame::NONE.fill(t.header_bg))
            .show_separator_line(false)
            .show(ui, |ui| {
                let a = shell::header_bar(ui, &t, &self.brand.mark);
                self.show_about |= a.about;
                if a.quit {
                    action = Some(Action::Quit);
                }
            });
        egui::Panel::top("menus")
            .frame(
                egui::Frame::NONE
                    .fill(t.header_bg)
                    .inner_margin(egui::Margin::symmetric(8, 2)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                action = self.menus(ui).or(action.take());
            });
        egui::Panel::top("tabs")
            .exact_size(t.tab_h)
            .frame(egui::Frame::NONE.fill(t.tab_bg))
            .show(ui, |ui| {
                if let Some(tab) = shell::tab_bar(ui, &t, self.active) {
                    self.active = tab;
                }
            });
        if self.split != Split::Off {
            egui::Panel::right(ui.id().with("split-pane"))
                .resizable(true)
                .default_size((ui.available_width() * 0.5).max(420.0))
                .frame(egui::Frame::NONE.fill(t.panel_bg))
                .show(ui, |ui| self.secondary(ui, &t));
        }
        // Sheets that Find & Replace matched are marked in red on the Board.
        let matched = if self.split == Split::FindReplace {
            self.find.highlighted().to_vec()
        } else {
            Vec::new()
        };
        self.board.set_highlight(&matched);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(t.panel_bg))
            .show(ui, |ui| match self.active {
                Tab::Breakdown => {
                    let placement = self.selection;
                    self.breakdown.ui(ui, &t, &mut self.history, placement);
                }
                Tab::Board => {
                    self.board.set_current(self.selection);
                    match self.board.ui(ui, &t, &mut self.history) {
                        Some(BoardEvent::OpenSheet(id)) => {
                            self.breakdown.select(Some(id));
                            self.active = Tab::Breakdown;
                        }
                        Some(BoardEvent::PrintReport(only)) => {
                            if let Some(current) = self.board.current() {
                                self.reports.open_one_line(current, only);
                                self.active = Tab::Reports;
                            }
                        }
                        None => {}
                    }
                    self.selection = self.board.current().or(self.selection);
                }
                Tab::Calendar => {
                    self.calendar.set_current(self.selection);
                    self.calendar.ui(ui, &t, &mut self.history);
                    self.selection = self.calendar.current().or(self.selection);
                }
                Tab::Reports => {
                    self.reports.set_current(self.selection);
                    self.reports.ui(ui, &t, &mut self.history);
                }
                Tab::Dood => {
                    self.dood.set_current(self.selection);
                    self.dood.ui(ui, &t, &mut self.history);
                }
                Tab::Elements => self.elements.ui(ui, &t, &mut self.history),
            });
        self.about(ui.ctx());
        self.preferences_dialog(ui.ctx());
        if self.flyout_open
            && let Some((board, sub)) = self.selection
        {
            let mut open = true;
            let event = flyout(ui.ctx(), &t, self.history.schedule(), board, sub, &mut open);
            self.flyout_open = open;
            if let Some(FlyoutEvent::Reveal { sub, sheet }) = event {
                self.selection = Some((board, sub));
                self.reveal_sheet(sheet);
            }
        }
        let close_requested = ui.input(|i| i.viewport().close_requested());
        if close_requested && !self.close_now && self.history.is_dirty() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Action::Quit);
        }
        if let Some(action) = action {
            self.request(action);
        }
        self.recovery_dialog(ui.ctx());
        self.backups_dialog(ui.ctx());
        self.prompt(ui.ctx());
        // Again after this frame's edits, so the wait for them starts now.
        self.autosave(ui.ctx());
        if self.close_now {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let title = self.window_title();
        if title != self.last_title {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }
}

impl Shell {
    #[doc(hidden)]
    pub fn history_mut_for_test(&mut self) -> &mut History {
        &mut self.history
    }
}

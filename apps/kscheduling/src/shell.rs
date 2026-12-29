//! The window: header bar, menus, tab bar, the active screen, and About.

mod documents;
mod home;
mod imports;
mod recovery;
mod shortcuts;
mod tour;

use std::path::{Path, PathBuf};

use documents::Document;

use egui::{RichText, vec2};
use ksched_core::{BoardId, History, Schedule, SheetId, SubBoardId};
use ksched_i18n::LocaleInfo;
use ksched_i18n::t;
use ksched_io::prefs::{Preferences, SCALES, ThemeChoice, locale_dirs, preferences_path};
use ksched_io::{SCHEDULE_EXT, fdx};
use ksched_screen_board::{BoardEvent, BoardScreen};
use ksched_screen_breakdown::BreakdownEvent;
use ksched_screen_find::FindEvent;
use ksched_screen_flags::{FlagsEvent, FlyoutEvent, flyout};
use ksched_ui::{
    BrandTextures, Density, Icon, Tab, Theme, Tokens, fonts, icons, shell, theme, widgets,
};

/// Things the menus and shortcuts can ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    New,
    /// Show an open schedule.
    Show(u64),
    NextDocument,
    Close,
    OpenFile(PathBuf),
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
    ImportRevision,
    ImportTable,
    /// A whole schedule of another program, which takes the place of the open one.
    ImportUniversal,
    ExportBreakdown,
    ExportDood,
    ExportSex,
    ExportUniversal,
    Undo,
    Redo,
    Preferences,
    OpenSample,
    SwitchTab(Tab),
    Home,
    Print,
    QuickAdd,
    Find,
    Tour,
    /// A guide that comes with the app, by the name of its file.
    Guide(&'static str),
    Shortcuts,
    About,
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

/// Document revision and Sub-Board they were counted for, then conflicts and red flag hits.
type FlagCounts = (u64, Option<(BoardId, SubBoardId)>, usize, usize);

pub struct Shell {
    prefs: Preferences,
    prefs_path: Option<std::path::PathBuf>,
    prefs_open: bool,
    locales: Vec<LocaleInfo>,
    prefs_message: String,
    flyout_open: bool,
    help_open: bool,
    home: bool,
    ctx: egui::Context,
    tokens: Tokens,
    brand: BrandTextures,
    show_about: bool,
    /// The step of the guided tour.
    tour: Option<usize>,
    /// The schedule in the window.
    doc: Document,
    /// The other open ones.
    others: Vec<Document>,
    last_id: u64,
    status: String,
    /// A Close or Quit waiting for the answer to the unsaved-changes prompt.
    pending: Option<Action>,
    /// An action that waits a frame, for the text being typed to reach the schedule.
    after_typing: Option<Action>,
    /// Files the system asked to open.
    arrived: std::collections::VecDeque<PathBuf>,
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
            flyout_open: false,
            help_open: false,
            home: false,
            ctx: ctx.clone(),
            // The bars are black in every theme.
            brand: BrandTextures::load(ctx, theme::BRAND_YELLOW),
            tokens,
            show_about: false,
            tour: None,
            doc: Document::new(
                0,
                documents::new_schedule(t!("file_actions.new_name")),
                None,
            ),
            others: Vec::new(),
            last_id: 0,
            status: String::new(),
            pending: None,
            after_typing: None,
            arrived: Default::default(),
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
        shell.home = true;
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
        let theme = match self.prefs.theme {
            ThemeChoice::Dark => Theme::Dark,
            ThemeChoice::LightGrey => Theme::LightGrey,
        };
        let density = if self.prefs.compact {
            Density::Compact
        } else {
            Density::Comfortable
        };
        self.tokens = Tokens::new(theme, density);
        self.tokens.apply(&self.ctx);
        self.ctx
            .set_zoom_factor(f32::from(self.prefs.scale.clamp(90, 150)) / 100.0);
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
        let start = self.prefs.week_start;
        for d in self.each_document() {
            d.set_week_start(start);
        }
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
                        ui.label(t!("prefs.theme"));
                        ui.horizontal(|ui| {
                            for (choice, label) in [
                                (ThemeChoice::Dark, t!("prefs.theme_dark")),
                                (ThemeChoice::LightGrey, t!("prefs.theme_light_grey")),
                            ] {
                                ui.selectable_value(&mut prefs.theme, choice, label);
                            }
                        });
                        ui.end_row();
                        ui.label(t!("prefs.scale"));
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("prefs-scale")
                                .selected_text(format!("{}%", prefs.scale))
                                .show_ui(ui, |ui| {
                                    for s in SCALES {
                                        ui.selectable_value(&mut prefs.scale, s, format!("{s}%"));
                                    }
                                });
                            ui.checkbox(&mut prefs.compact, t!("prefs.compact"));
                        });
                        ui.end_row();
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
                            .selected_text(ksched_layout::date_text(prefs.date_format, sample))
                            .show_ui(ui, |ui| {
                                for f in ksched_core::DateFormat::ALL {
                                    ui.selectable_value(
                                        &mut prefs.date_format,
                                        f,
                                        ksched_layout::date_text(f, sample),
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
        self.doc.active
    }

    pub fn history(&self) -> &History {
        &self.doc.history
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
        match ksched_io::script::import_script(extension, bytes, &mut self.doc.history) {
            Ok(done) => self.script_read(done),
            Err(ksched_io::script::ScriptError::Unrecognized(what)) => {
                self.status = t!("script_import.unrecognized", extension = what);
            }
            Err(e) => self.status = t!("file_actions.error", message = e),
        }
    }

    /// Imports Final Draft XML into the open schedule (one undo step).
    pub fn import_fdx_xml(&mut self, xml: &str) {
        let result = fdx::import(xml, &mut self.doc.history);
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
        let s = self.doc.history.schedule();
        let valid = self
            .doc
            .selection
            .is_some_and(|(b, sub)| s.board(b).and_then(|x| x.sub_board(sub)).is_some());
        if !valid {
            self.doc.selection = s.boards().first().and_then(|b| {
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
        self.doc.board.set_current(self.doc.selection);
        self.doc.board.reveal(self.doc.history.schedule(), id);
        self.doc.selection = self.doc.board.current().or(self.doc.selection);
        self.doc.breakdown.select(Some(id));
        self.doc.active = Tab::Board;
    }

    /// The sheet the user is working on: the selected strip on the Board, else the Breakdown's.
    fn focused_sheet(&self) -> Option<SheetId> {
        if self.doc.active == Tab::Board {
            let strip = self.doc.board.selected().iter().rev().find_map(|i| {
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
        self.doc.breakdown.selected()
    }

    /// The second pane of the split screen.
    fn secondary(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        match self.doc.split {
            Split::Off => {}
            Split::Board => match self.doc.board2.ui(ui, t, &mut self.doc.history) {
                Some(BoardEvent::FindReplace) => self.set_split(Split::FindReplace),
                Some(BoardEvent::OpenSheet(id)) => {
                    self.doc.breakdown.select(Some(id));
                    self.doc.active = Tab::Breakdown;
                }
                Some(BoardEvent::PrintReport(only)) => {
                    if let Some(current) = self.doc.board2.current() {
                        self.doc.reports.open_one_line(current, only);
                        self.doc.active = Tab::Reports;
                    }
                }
                None => {}
            },
            Split::Breakdown => {
                let placement = self.doc.selection;
                if let Some(BreakdownEvent::Reveal(id)) =
                    self.doc
                        .breakdown2
                        .ui(ui, t, &mut self.doc.history, placement)
                {
                    self.reveal_sheet(id);
                }
            }
            Split::Calendar => {
                self.doc.calendar2.set_current(self.doc.selection);
                self.doc.calendar2.ui(ui, t, &mut self.doc.history);
                self.doc.selection = self.doc.calendar2.current().or(self.doc.selection);
            }
            Split::Images => {
                let sheet = self.focused_sheet();
                self.doc
                    .images_pane
                    .pane(ui, t, &mut self.doc.history, sheet);
            }
            Split::FindReplace => {
                if let Some(FindEvent::Reveal(id)) = self.doc.find.ui(ui, t, &mut self.doc.history)
                {
                    self.reveal_sheet(id);
                }
            }
        }
    }

    /// Opens a schedule without a file (tests use this).
    #[doc(hidden)]
    pub fn load_schedule_for_test(&mut self, schedule: Schedule) {
        self.add_document(schedule, None);
    }

    pub fn split(&self) -> Split {
        self.doc.split
    }

    pub fn flyout_open(&self) -> bool {
        self.flyout_open
    }

    #[doc(hidden)]
    pub fn set_split_for_test(&mut self, split: Split) {
        self.set_split(split);
    }

    fn set_split(&mut self, split: Split) {
        if split == Split::Board && self.doc.split != Split::Board {
            self.doc.board2 = BoardScreen::default();
            self.doc.board2.set_current(self.doc.selection);
        }
        self.doc.split = split;
    }

    /// Conflicts on the Board and red flag hits on the Sub-Board (recomputed on change).
    fn flag_count(&mut self) -> (usize, usize) {
        let rev = self.doc.history.revision();
        if let Some((r, selection, conflicts, flags)) = self.doc.flag_counts
            && r == rev
            && selection == self.doc.selection
        {
            return (conflicts, flags);
        }
        let (conflicts, flags) = self
            .doc
            .selection
            .map(|(board, sub)| {
                let s = self.doc.history.schedule();
                (
                    ksched_engine::conflicts::conflicts(s, board).len(),
                    ksched_engine::conflicts::red_flag_hits(s, board, sub).len(),
                )
            })
            .unwrap_or_default();
        self.doc.flag_counts = Some((rev, self.doc.selection, conflicts, flags));
        (conflicts, flags)
    }

    pub fn selection(&self) -> Option<(BoardId, SubBoardId)> {
        self.doc.selection
    }

    pub fn is_dirty(&self) -> bool {
        self.doc.history.is_dirty()
    }

    /// Whether the unsaved-changes prompt is showing.
    pub fn prompting(&self) -> bool {
        self.pending.is_some()
    }

    /// Opens a new schedule beside the others.
    pub fn request_new(&mut self) {
        self.request(Action::New);
    }

    /// Asks to close the schedule; shows the unsaved-changes prompt first if needed.
    pub fn request_close(&mut self) {
        self.request(Action::Close);
    }

    pub fn request_quit(&mut self) {
        self.request(Action::Quit);
    }

    /// Whether the app is about to close.
    pub fn quitting(&self) -> bool {
        self.close_now
    }

    /// Runs `action`. What closes a schedule first asks about unsaved changes.
    fn request(&mut self, action: Action) {
        if action == Action::Close && self.doc.history.is_dirty() {
            self.pending = Some(action);
        } else {
            self.perform(action);
        }
    }

    /// Like [`Shell::request`], after the text being typed, if any, has gone into the schedule:
    /// a field gives it up when the cursor leaves it, which a shortcut does not do.
    fn ask(&mut self, action: Action) {
        let own = matches!(action, Action::Undo | Action::Redo | Action::Find);
        if !own && self.ctx.text_edit_focused() {
            self.after_typing = Some(action);
            self.ctx.request_repaint();
        } else {
            self.request(action);
        }
    }

    fn perform(&mut self, action: Action) {
        match action {
            Action::Quit => self.quit(),
            Action::Show(id) => self.switch_to(id),
            Action::NextDocument => self.next_document(),
            Action::Close => self.close_document(),
            Action::OpenFile(path) => self.open_path(&path),
            Action::Preferences => self.prefs_open = true,
            Action::OpenSample => match ksched_io::prefs::sample_schedule_path() {
                Some(path) => {
                    if let Some(schedule) = self.report(ksched_io::load(&path)) {
                        // The sample is a starting point: saving asks where to put a copy.
                        self.add_document(schedule, None);
                        self.status = t!("file_actions.opened", name = file_name(&path));
                    }
                }
                None => self.status = t!("sample.not_found"),
            },
            Action::SwitchTab(tab) => {
                self.doc.active = tab;
                self.home = false;
            }
            Action::Home => self.home = true,
            Action::Print => {
                self.home = false;
                if self.doc.active == Tab::Reports {
                    self.doc.reports.print(&self.doc.history);
                } else if let Some(current) = self.doc.selection {
                    self.doc.reports.open_one_line(current, None);
                    self.doc.active = Tab::Reports;
                }
            }
            Action::QuickAdd => {
                self.home = false;
                self.doc.active = Tab::Breakdown;
                self.doc.breakdown.focus_quick_add();
            }
            Action::Find => {
                self.home = false;
                if self.doc.active == Tab::Board && self.doc.split != Split::FindReplace {
                    self.doc.board.open_find();
                } else {
                    self.set_split(Split::FindReplace);
                }
            }
            Action::Tour => self.start_tour(),
            Action::Guide(name) => self.open_guide(name),
            Action::Shortcuts => self.help_open = true,
            Action::About => self.show_about = true,
            Action::New => {
                let name = self.free_name();
                self.add_document(documents::new_schedule(name), None);
            }
            Action::NewFromTemplate => self.show_templates(),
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
                if let Some(path) = self.doc.path.clone().or_else(Self::save_dialog) {
                    self.save_to(path);
                }
            }
            Action::SaveAs => {
                if let Some(path) = Self::save_dialog() {
                    self.save_to(path);
                }
            }
            Action::ImportScript => {
                let filter = t!("script_import.filter");
                let picked = self.pick_file(filter, &ksched_io::script::EXTENSIONS);
                if let Some((path, bytes)) = picked {
                    self.import_script_bytes(&imports::extension(&path), &bytes);
                }
            }
            Action::ImportRevision => {
                let filter = t!("script_import.filter");
                let picked = self.pick_file(filter, &ksched_io::script::EXTENSIONS);
                if let Some((path, bytes)) = picked {
                    let extension = imports::extension(&path);
                    self.open_revision(&file_name(&path), &extension, &bytes);
                }
            }
            Action::ImportTable => {
                if let Some((path, bytes)) = self.pick_file("CSV".into(), &["csv", "tsv", "txt"]) {
                    self.open_table(&file_name(&path), &bytes);
                }
            }
            Action::ImportUniversal => {
                let picked = self.pick_file(t!("exchange.filter"), &[ksched_io::uss::EXT]);
                if let Some((path, bytes)) = picked {
                    self.open_universal(&file_name(&path), &bytes);
                }
            }
            Action::ExportBreakdown | Action::ExportDood => self.export_table(&action),
            Action::ExportSex | Action::ExportUniversal => self.export_exchange(&action),
            Action::Undo => {
                self.doc.history.undo();
            }
            Action::Redo => {
                self.doc.history.redo();
            }
        }
    }

    /// Mark, menus, schedule switcher, and at the right the counts, undo and preferences.
    fn title_bar(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let t = self.tokens;
        let (conflicts, flags) = self.flag_count();
        let mut picked = None;
        shell::on_bar(ui, &t);
        ui.horizontal_centered(|ui| {
            ui.add_space(10.0);
            ui.add(egui::Image::new(&self.brand.mark).fit_to_exact_size(vec2(22.0, 20.0)));
            ui.label(
                RichText::new(t!("app.name"))
                    .family(fonts::semibold())
                    .size(15.0)
                    .color(t.bar_text),
            );
            ui.add_space(6.0);
            // A menu bar takes all the width it is offered: offer none, so it takes what its
            // titles need and leaves the rest of the bar.
            ui.scope(|ui| {
                ui.set_max_width(1.0);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                picked = self.menus(ui);
            });
            ui.add_space(6.0);
            let name = self.doc.name();
            // The switcher: what is open, and what was.
            let bar = Tokens {
                accent_ink: t.accent_fill,
                hover: t.bar_hover,
                ..t
            };
            widgets::link_menu(ui, &bar, true, &name, |ui| {
                if let Some(path) = &self.doc.path {
                    ui.label(RichText::new(path.display().to_string()).color(t.text_dim));
                    ui.separator();
                }
                if let Some(action) = self.open_documents(ui) {
                    picked = Some(action);
                }
                if ui.button(t!("menu.close_schedule")).clicked() {
                    picked = Some(Action::Close);
                }
                ui.separator();
                if ui.button(t!("home.home")).clicked() {
                    picked = Some(Action::Home);
                }
                for path in self
                    .safety
                    .recent
                    .0
                    .iter()
                    .filter(|p| self.document_with(p).is_none())
                {
                    if ui.button(file_name(path)).clicked() {
                        picked = Some(Action::OpenRecent(path.clone()));
                    }
                }
            });
            if self.doc.history.is_dirty() {
                ui.label(
                    RichText::new(format!("● {}", t!("home.edited")))
                        .size(11.5)
                        .color(t.bar_text_dim),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                let button = |ui: &mut egui::Ui, enabled, icon, name: String| {
                    widgets::icon_button_enabled(ui, enabled, icon, &name).clicked()
                };
                if button(ui, true, Icon::Settings, t!("menu.preferences")) {
                    picked = Some(Action::Preferences);
                }
                ui.separator();
                if button(ui, self.doc.history.can_redo(), Icon::Redo, t!("menu.redo")) {
                    picked = Some(Action::Redo);
                }
                if button(ui, self.doc.history.can_undo(), Icon::Undo, t!("menu.undo")) {
                    picked = Some(Action::Undo);
                }
                ui.separator();
                for (icon, count, name) in [
                    (
                        Icon::Conflict,
                        conflicts,
                        t!("home.conflicts", count = conflicts),
                    ),
                    (Icon::Flag, flags, t!("home.red_flags", count = flags)),
                ] {
                    if count_button(ui, &t, icon, count, &name).clicked() {
                        self.flyout_open = !self.flyout_open;
                    }
                }
            });
        });
        picked
    }

    fn menus(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut picked = None;
        let ctx = ui.ctx().clone();
        let (can_undo, can_redo) = (self.doc.history.can_undo(), self.doc.history.can_redo());
        let mut item = |ui: &mut egui::Ui, enabled: bool, label: String, action: Action| {
            let keys = Shell::keys_for(&ctx, &action);
            let name = label.clone();
            let resp = ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(keys));
            resp.widget_info(move || {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name.clone())
            });
            if resp.clicked() {
                picked = Some(action);
                ui.close();
            }
        };
        let mut split = self.doc.split;
        let any_scene = self.doc.history.schedule().sheets().next().is_some();
        egui::MenuBar::new().ui(ui, |ui| {
            shell::on_bar(ui, &self.tokens);
            ui.menu_button(t!("menu.file"), |ui| {
                item(ui, true, t!("menu.new_schedule"), Action::New);
                item(
                    ui,
                    true,
                    t!("menu.new_from_template"),
                    Action::NewFromTemplate,
                );
                item(ui, true, t!("menu.open"), Action::Open);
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
                        item(ui, true, label, Action::OpenRecent(path.clone()));
                    }
                    ui.separator();
                    item(ui, true, t!("recovery.clear_recent"), Action::ClearRecent);
                });
                item(ui, true, t!("sample.open"), Action::OpenSample);
                ui.separator();
                item(ui, true, t!("menu.close_schedule"), Action::Close);
                item(ui, true, t!("menu.save"), Action::Save);
                item(ui, true, t!("menu.save_as"), Action::SaveAs);
                item(
                    ui,
                    true,
                    t!("menu.save_as_template"),
                    Action::SaveAsTemplate,
                );
                item(ui, true, t!("recovery.open_backup"), Action::ShowBackups);
                ui.separator();
                item(ui, true, t!("menu.import_script"), Action::ImportScript);
                item(
                    ui,
                    any_scene,
                    t!("menu.import_revision"),
                    Action::ImportRevision,
                );
                item(ui, true, t!("menu.import_table"), Action::ImportTable);
                item(
                    ui,
                    true,
                    t!("menu.import_universal"),
                    Action::ImportUniversal,
                );
                ui.menu_button(t!("menu.export"), |ui| {
                    let name = t!("menu.export_breakdown");
                    item(ui, any_scene, name, Action::ExportBreakdown);
                    item(ui, any_scene, t!("menu.export_dood"), Action::ExportDood);
                    ui.separator();
                    item(ui, any_scene, t!("menu.export_sex"), Action::ExportSex);
                    let name = t!("menu.export_universal");
                    item(ui, any_scene, name, Action::ExportUniversal);
                });
                item(ui, true, t!("menu.print"), Action::Print);
                ui.separator();
                item(ui, true, t!("menu.preferences"), Action::Preferences);
                item(ui, true, t!("menu.quit"), Action::Quit);
            });
            ui.menu_button(t!("menu.edit"), |ui| {
                item(ui, can_undo, t!("menu.undo"), Action::Undo);
                item(ui, can_redo, t!("menu.redo"), Action::Redo);
                ui.separator();
                item(ui, true, t!("menu_split.find_replace"), Action::Find);
            });
            ui.menu_button(t!("menu.view"), |ui| {
                item(ui, true, t!("home.home"), Action::Home);
                for tab in Tab::ALL {
                    item(ui, true, tab.title(), Action::SwitchTab(tab));
                }
                ui.separator();
                split_choices(ui, &mut split);
            });
            ui.menu_button(t!("menu.help"), |ui| {
                item(ui, true, t!("tour.title"), Action::Tour);
                item(ui, true, t!("help.user_guide"), Action::Guide("user-guide"));
                item(
                    ui,
                    true,
                    t!("help.from_mms"),
                    Action::Guide("coming-from-movie-magic"),
                );
                ui.separator();
                item(ui, true, t!("shortcuts.title"), Action::Shortcuts);
                item(ui, true, t!("about.title"), Action::About);
            });
        });
        if split != self.doc.split {
            self.set_split(split);
        }
        picked
    }

    /// The strip above the second pane: what it shows, swap and close.
    fn split_header(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        let mut split = self.doc.split;
        ui.horizontal(|ui| {
            ui.set_height(26.0);
            widgets::link_menu(ui, t, true, &split_name(self.doc.split), |ui| {
                split_choices(ui, &mut split);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::icon_button(ui, Icon::Collapse, &t!("menu.single_screen_mode"))
                    .clicked()
                {
                    split = Split::Off;
                }
                let main = match self.doc.active {
                    Tab::Board => Some(Split::Board),
                    Tab::Breakdown => Some(Split::Breakdown),
                    Tab::Calendar => Some(Split::Calendar),
                    _ => None,
                };
                let side = match self.doc.split {
                    Split::Board => Some(Tab::Board),
                    Split::Breakdown => Some(Tab::Breakdown),
                    Split::Calendar => Some(Tab::Calendar),
                    _ => None,
                };
                let both = main.zip(side);
                if widgets::icon_button_enabled(ui, both.is_some(), Icon::Swap, &t!("home.swap"))
                    .clicked()
                    && let Some((main, side)) = both
                {
                    split = main;
                    self.doc.active = side;
                }
            });
        });
        if split != self.doc.split {
            self.set_split(split);
        }
    }

    fn window_title(&self) -> String {
        let name = self
            .doc
            .path
            .as_deref()
            .map(file_name)
            .unwrap_or_else(|| t!("files.temporary_schedule"));
        let dirty = if self.doc.history.is_dirty() {
            " •"
        } else {
            ""
        };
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

/// The main Board: the window draws its Board and Sub-Board bar.
fn main_board() -> BoardScreen {
    let mut b = BoardScreen::default();
    b.hide_selector();
    b
}

fn split_name(split: Split) -> String {
    match split {
        Split::Off => t!("menu.single_screen_mode"),
        Split::Board => t!("menu_split.split_board"),
        Split::Breakdown => t!("menu_split.split_breakdown"),
        Split::Calendar => t!("menu_split.split_calendar"),
        Split::Images => t!("menu_split.split_images"),
        Split::FindReplace => t!("menu_split.find_replace"),
    }
}

fn split_choices(ui: &mut egui::Ui, split: &mut Split) {
    for mode in [
        Split::Off,
        Split::Board,
        Split::Breakdown,
        Split::Calendar,
        Split::Images,
        Split::FindReplace,
    ] {
        if ui
            .selectable_label(*split == mode, split_name(mode))
            .clicked()
        {
            *split = mode;
            ui.close();
        }
    }
}

/// An icon with a number, for the title bar. It lights up when there is something to see.
fn count_button(
    ui: &mut egui::Ui,
    t: &Tokens,
    icon: Icon,
    count: usize,
    name: &str,
) -> egui::Response {
    let color = if count > 0 {
        t.accent_fill
    } else {
        t.bar_text_dim
    };
    let galley =
        ui.painter()
            .layout_no_wrap(count.to_string(), egui::FontId::proportional(13.0), color);
    let (rect, resp) =
        ui.allocate_exact_size(vec2(galley.size().x + 32.0, 24.0), egui::Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(rect, 4.0, t.bar_hover);
    }
    let at = egui::Rect::from_center_size(rect.left_center() + vec2(14.0, 0.0), vec2(16.0, 16.0));
    icons::paint(ui.painter(), at, icon, color);
    ui.painter().galley(
        rect.right_center() - vec2(galley.size().x + 5.0, galley.size().y / 2.0),
        galley,
        color,
    );
    let label = name.to_string();
    resp.widget_info(move || {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone())
    });
    resp.on_hover_text(name)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.after_typing.is_some() {
            // As the Tab key does: the field hands over its text in this frame, and the action
            // comes at its end.
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::Next));
        }
        // Each schedule keeps its own scroll positions.
        let id = ("schedule", self.doc.id);
        ui.push_id(id, |ui| self.contents(ui));
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Also runs while the window is hidden, when `ui` does not.
        self.autosave(ctx);
        // Files double-clicked in Finder. One at a time: text being typed goes in first.
        self.arrived.extend(ksched_macos::take());
        if self.pending.is_none()
            && self.after_typing.is_none()
            && let Some(path) = self.arrived.pop_front()
        {
            self.ask(Action::OpenFile(path));
            ctx.request_repaint();
        }
    }

    fn on_exit(&mut self) {
        self.end_safety();
    }
}

impl Shell {
    /// Everything in the window.
    fn contents(&mut self, ui: &mut egui::Ui) {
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
            .show(ui, |ui| action = self.title_bar(ui).or(action.take()));
        egui::Panel::top("tabs")
            .exact_size(t.tab_h)
            .frame(egui::Frame::NONE.fill(t.tab_bg))
            .show_separator_line(false)
            .show(ui, |ui| {
                let mut split = self.doc.split;
                let tab = shell::tab_bar(ui, &t, self.doc.active, |ui| {
                    widgets::icon_menu(ui, Icon::Menu, &t!("home.split_menu"), |ui| {
                        split_choices(ui, &mut split);
                    });
                });
                if let Some(tab) = tab {
                    self.doc.active = tab;
                    self.home = false;
                }
                if split != self.doc.split {
                    self.set_split(split);
                }
            });
        egui::Panel::bottom("status")
            .frame(
                egui::Frame::NONE
                    .fill(t.band_bg)
                    .inner_margin(egui::Margin::symmetric(12, 3)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let text = |s: String| RichText::new(s).size(12.0).color(t.text);
                    if !self.home {
                        ui.label(text(self.doc.board.summary(self.doc.history.schedule())));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(text(self.status.clone()));
                    });
                });
            });
        if self.home {
            action = self.home_screen(ui).or(action);
            self.windows(ui, action);
            return;
        }
        // The same Board, Sub-Board and layout bar on every screen.
        egui::Panel::top("board-bar")
            .frame(
                egui::Frame::NONE
                    .fill(t.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 3)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                self.doc.board.set_current(self.doc.selection);
                let layouts = self.doc.active == Tab::Board || self.doc.split == Split::Board;
                ui.horizontal(|ui| {
                    self.doc
                        .board
                        .selector(ui, &t, &mut self.doc.history, layouts);
                });
                self.doc.selection = self.doc.board.current().or(self.doc.selection);
            });
        if self.doc.active != Tab::Board {
            self.doc
                .board
                .show_dialogs(ui.ctx(), &t, &mut self.doc.history);
        }
        if self.doc.split != Split::Off {
            egui::Panel::right(ui.id().with("split-pane"))
                .resizable(true)
                .default_size((ui.available_width() * 0.5).max(420.0))
                .frame(egui::Frame::NONE.fill(t.panel_bg))
                .show(ui, |ui| {
                    self.split_header(ui, &t);
                    self.secondary(ui, &t);
                });
        }
        // Sheets that Find & Replace matched are marked in red on the Board.
        let matched = if self.doc.split == Split::FindReplace {
            self.doc.find.highlighted().to_vec()
        } else {
            Vec::new()
        };
        self.doc.board.set_highlight(&matched);
        if self.doc.active != Tab::Dood {
            self.doc.dood.leave();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(t.panel_bg))
            .show(ui, |ui| match self.doc.active {
                Tab::Breakdown => {
                    let placement = self.doc.selection;
                    if let Some(BreakdownEvent::Reveal(id)) =
                        self.doc
                            .breakdown
                            .ui(ui, &t, &mut self.doc.history, placement)
                    {
                        self.reveal_sheet(id);
                    }
                }
                Tab::Board => {
                    self.doc.board.set_current(self.doc.selection);
                    match self.doc.board.ui(ui, &t, &mut self.doc.history) {
                        Some(BoardEvent::FindReplace) => self.set_split(Split::FindReplace),
                        Some(BoardEvent::OpenSheet(id)) => {
                            self.doc.breakdown.select(Some(id));
                            self.doc.active = Tab::Breakdown;
                        }
                        Some(BoardEvent::PrintReport(only)) => {
                            if let Some(current) = self.doc.board.current() {
                                self.doc.reports.open_one_line(current, only);
                                self.doc.active = Tab::Reports;
                            }
                        }
                        None => {}
                    }
                    self.doc.selection = self.doc.board.current().or(self.doc.selection);
                }
                Tab::Calendar => {
                    self.doc.calendar.set_current(self.doc.selection);
                    self.doc.calendar.ui(ui, &t, &mut self.doc.history);
                    self.doc.selection = self.doc.calendar.current().or(self.doc.selection);
                }
                Tab::Reports => {
                    self.doc.reports.set_current(self.doc.selection);
                    self.doc.reports.ui(ui, &t, &mut self.doc.history);
                }
                Tab::Dood => {
                    self.doc.dood.set_current(self.doc.selection);
                    self.doc.dood.ui(ui, &t, &mut self.doc.history);
                }
                Tab::Elements => {
                    let current = self.doc.selection;
                    self.doc.elements.ui(ui, &t, &mut self.doc.history, current);
                }
                Tab::RedFlags => {
                    let event =
                        self.doc
                            .red_flags
                            .ui(ui, &t, &mut self.doc.history, self.doc.selection);
                    match event {
                        Some(FlagsEvent::Reveal { sub, sheet }) => {
                            self.doc.selection = self.doc.selection.map(|(board, _)| (board, sub));
                            self.reveal_sheet(sheet);
                        }
                        Some(FlagsEvent::Print(flags)) => {
                            if let Some(current) = self.doc.selection {
                                self.doc.reports.open_red_flags(current, flags);
                                self.doc.active = Tab::Reports;
                            }
                        }
                        None => {}
                    }
                }
            });
        self.windows(ui, action);
    }
}

impl Shell {
    /// Dialogs, and what was asked for this frame.
    fn windows(&mut self, ui: &mut egui::Ui, action: Option<Action>) {
        let t = self.tokens;
        self.shortcuts_window(ui.ctx());
        self.about(ui.ctx());
        self.tour_window(ui.ctx());
        self.preferences_dialog(ui.ctx());
        self.importing_dialog(ui.ctx());
        if self.flyout_open
            && let Some((board, sub)) = self.doc.selection
        {
            let mut open = true;
            let event = flyout(
                ui.ctx(),
                &t,
                self.doc.history.schedule(),
                board,
                sub,
                &mut open,
            );
            self.flyout_open = open;
            if let Some(FlyoutEvent::Reveal { sub, sheet }) = event {
                self.doc.selection = Some((board, sub));
                self.reveal_sheet(sheet);
            }
        }
        let close_requested = ui.input(|i| i.viewport().close_requested());
        if let Some(action) = self.after_typing.take() {
            if let Some(next) = ui.memory(|m| m.focused()) {
                ui.memory_mut(|m| m.surrender_focus(next));
            }
            self.request(action);
        }
        let typing = ui.ctx().text_edit_focused();
        if close_requested && !self.close_now && (typing || self.any_unsaved()) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.ask(Action::Quit);
        }
        if let Some(action) = action {
            self.ask(action);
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
    /// Writes the report that shows, without the dialog that asks where.
    #[doc(hidden)]
    pub fn export_report_for_test(&mut self, pdf: &Path) -> Result<(), String> {
        self.doc.reports.export_pdf_to(&self.doc.history, pdf)
    }

    #[doc(hidden)]
    pub fn history_mut_for_test(&mut self) -> &mut History {
        &mut self.doc.history
    }
}

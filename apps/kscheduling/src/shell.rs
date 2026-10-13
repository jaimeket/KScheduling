//! The window: header bar, menus, tab bar, the active screen, and About.

use std::path::{Path, PathBuf};

use egui::{Key, Modifiers, RichText, vec2};
use ksched_core::{BoardId, History, Schedule, SheetId, SubBoardId};
use ksched_i18n::t;
use ksched_io::{SCHEDULE_EXT, fdx};
use ksched_screen_board::{BoardEvent, BoardScreen};
use ksched_screen_breakdown::Breakdown;
use ksched_screen_calendar::CalendarScreen;
use ksched_screen_dood::DoodScreen;
use ksched_screen_elements::Elements;
use ksched_screen_find::{FindEvent, FindScreen};
use ksched_screen_flags::{FlyoutEvent, flyout};
use ksched_screen_reports::ReportsScreen;
use ksched_ui::{BrandTextures, Tab, Tokens, fonts, shell};

/// Things the menus and shortcuts can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    New,
    Open,
    Save,
    SaveAs,
    ImportScript,
    Undo,
    Redo,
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
    FindReplace,
}

pub struct Shell {
    split: Split,
    board2: BoardScreen,
    breakdown2: Breakdown,
    calendar2: CalendarScreen,
    find: FindScreen,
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
}

impl Shell {
    pub fn new(ctx: &egui::Context) -> Self {
        let tokens = Tokens::dark();
        tokens.apply(ctx);
        fonts::install(ctx);
        Shell {
            split: Split::Off,
            board2: BoardScreen::default(),
            breakdown2: Breakdown::default(),
            calendar2: CalendarScreen::default(),
            find: FindScreen::default(),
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
        }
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

    /// Imports Final Draft XML into the open schedule (one undo step).
    pub fn import_fdx_xml(&mut self, xml: &str) {
        let result = fdx::import(xml, &mut self.history);
        if let Some(summary) = self.report(result) {
            self.status = t!("files.import_done", count = summary.scenes);
        }
    }

    fn open_path(&mut self, path: &Path) {
        if let Some(schedule) = self.report(ksched_io::load(path)) {
            self.history = History::new(schedule);
            self.path = Some(path.to_path_buf());
            self.status = t!("file_actions.opened", name = file_name(path));
        }
    }

    fn save_to(&mut self, path: PathBuf) {
        let saved = ksched_io::save(&path, self.history.schedule());
        if self.report(saved).is_some() {
            self.history.mark_saved();
            self.status = t!("file_actions.saved", name = file_name(&path));
            self.path = Some(path);
        }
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
            Split::FindReplace => {
                if let Some(FindEvent::Reveal(id)) = self.find.ui(ui, t, &mut self.history) {
                    self.reveal_sheet(id);
                }
            }
        }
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

    /// Runs `action`, but New, Open and Quit first ask about unsaved changes.
    fn request(&mut self, action: Action) {
        let destructive = matches!(action, Action::New | Action::Open | Action::Quit);
        if destructive && self.history.is_dirty() {
            self.pending = Some(action);
        } else {
            self.perform(action);
        }
    }

    fn prompt(&mut self, ctx: &egui::Context) {
        let Some(waiting) = self.pending else { return };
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
            Action::New => {
                let name = t!("file_actions.new_name");
                self.history = History::new(Schedule::with_builtin_categories(name));
                self.path = None;
                self.breakdown = Breakdown::default();
                self.board = BoardScreen::default();
                self.calendar = CalendarScreen::default();
                self.dood = DoodScreen::default();
                self.reports = ReportsScreen::default();
                self.selection = None;
                self.board2 = BoardScreen::default();
                self.breakdown2 = Breakdown::default();
                self.calendar2 = CalendarScreen::default();
                self.find = FindScreen::default();
            }
            Action::Open => {
                let picked = rfd::FileDialog::new()
                    .add_filter(t!("file_actions.schedule_filter"), &[SCHEDULE_EXT])
                    .pick_file();
                if let Some(path) = picked {
                    self.open_path(&path);
                }
            }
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
                    .add_filter(t!("file_actions.import_script_filter"), &["fdx"])
                    .pick_file();
                if let Some(path) = picked {
                    let xml = std::fs::read_to_string(&path);
                    if let Some(xml) = self.report(xml) {
                        self.import_fdx_xml(&xml);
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
                for (label, action) in [
                    (t!("menu.new_schedule"), Action::New),
                    (t!("menu.open"), Action::Open),
                    (t!("menu.save"), Action::Save),
                    (t!("menu.save_as"), Action::SaveAs),
                    (t!("menu.import_script"), Action::ImportScript),
                ] {
                    if ui.button(label).clicked() {
                        picked = Some(action);
                        ui.close();
                    }
                }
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
                action = self.menus(ui).or(action);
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
        self.prompt(ui.ctx());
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

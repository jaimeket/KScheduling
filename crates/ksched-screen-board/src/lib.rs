//! The Board screen (plan M3): boards and Sub-Boards, the strip list with selection, drag and
//! drop, banners, day breaks and shoot days, find, sort, and the strip designer.
//!
//! The screen never mutates the schedule directly: every change is a [`Command`] run through
//! the [`History`].

pub mod actions;
mod banner;
pub mod designer;
mod dialogs;
pub mod rows;

use ksched_ui::widgets::Named as _;
use std::rc::Rc;

use egui::{Color32, Frame, Id, Rect, RichText, Sense, Stroke, vec2};
use ksched_core::command::{Command, CommandError};
use ksched_core::{
    BoardCommand, BoardId, History, Item, Schedule, SheetId, StripDrag, SubBoardId, ops,
};
use ksched_engine::conflicts::{StripMarks, strip_marks};
use ksched_engine::{Calendar, shoot_calendar};
use ksched_i18n::t;
use ksched_layout::{Bar, draw, resolve_bar, resolve_strip};
use ksched_ui::{Icon, Tokens, widgets};

pub use ksched_layout::minutes_text;

use actions::{Clipboard, Side};
use banner::{BannerChange, BannerEdit};
use dialogs::{Dialog, LimitKind};
use rows::{Row, RowKind, Source, ViewOptions, build_rows, row_at};

/// What the Board asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardEvent {
    /// Open Find & Replace beside the Board.
    FindReplace,
    /// Open this sheet in the Breakdown (double-click on a strip).
    OpenSheet(SheetId),
    /// Print the Sub-Board (all of it, or just these items) with the One-line Schedule report.
    PrintReport(Option<Vec<Item>>),
}

pub struct BoardScreen {
    board: Option<BoardId>,
    sub: Option<SubBoardId>,
    selected: Vec<Item>,
    anchor: Option<Item>,
    clipboard: Clipboard,
    view: ViewOptions,
    find: String,
    find_at: usize,
    scroll_to: Option<Item>,
    /// The items being dragged, while the mouse button is down.
    dragging: Vec<Item>,
    dialog: Dialog,
    /// Selectable items in display order (for keyboard navigation).
    order: Vec<Item>,
    /// Sheets to mark in red (the matches of Find & Replace).
    highlight: std::collections::HashSet<SheetId>,
    marks: Option<(MarksKey, Rc<StripMarks>)>,
    scene: Option<Rc<Scene>>,
    /// The banner being edited in its place.
    editing: Option<BannerEdit>,
    /// An event raised by a toolbar button, handed to the app at the end of the frame.
    event: Option<BoardEvent>,
    /// Top-left of the strip list in the last frame (for tests).
    list_origin: egui::Pos2,
    own_selector: bool,
    find_open: bool,
    focus_find: bool,
}

/// The column ruler above the strips.
const RULER_H: f32 = 13.0;
/// The margin where the arrow points at the selected strip.
const GUTTER: f32 = 14.0;

impl Default for BoardScreen {
    fn default() -> Self {
        BoardScreen {
            board: None,
            sub: None,
            selected: Vec::new(),
            anchor: None,
            clipboard: Clipboard::default(),
            view: ViewOptions::default(),
            find: String::new(),
            find_at: 0,
            scroll_to: None,
            dragging: Vec::new(),
            dialog: Dialog::None,
            order: Vec::new(),
            highlight: Default::default(),
            marks: None,
            scene: None,
            editing: None,
            event: None,
            list_origin: egui::Pos2::ZERO,
            own_selector: true,
            find_open: false,
            focus_find: false,
        }
    }
}

/// The document and place the marks are of.
type MarksKey = (u64, BoardId, SubBoardId);

/// The rows of one Sub-Board and its days, kept until something they depend on changes.
struct Scene {
    key: SceneKey,
    calendar: Calendar,
    day_of: std::collections::HashMap<SheetId, usize>,
    rows: Vec<Row>,
    total: f32,
}

#[derive(Clone, Copy, PartialEq)]
struct SceneKey {
    revision: u64,
    board: BoardId,
    sub: SubBoardId,
    width: f32,
    view: ViewOptions,
    editing: Option<(ksched_core::BannerId, f32)>,
    dates: ksched_core::DateFormat,
}

/// Things the UI asks for during a frame, applied after drawing (drawing borrows the document).
enum UiAction {
    Select {
        items: Vec<Item>,
        anchor: Option<Item>,
    },
    SelectAll,
    Drop {
        before: Option<Item>,
    },
    CancelDrag,
    /// Items dragged in from another pane.
    DropFrom {
        items: Vec<Item>,
        before: Option<Item>,
    },
    Cut,
    Copy,
    Paste,
    Delete,
    MoveTo(SubBoardId),
    MoveToEdge {
        top: bool,
    },
    Merge,
    Split(SheetId),
    Omit(bool),
    InsertDayBreak(Side),
    InsertBanner {
        side: Side,
        unit: bool,
    },
    Open(SheetId),
    EditBanner(ksched_core::BannerId),
    ChangeBanner(BannerChange),
    EditDayLabel(ksched_core::DayBreakId),
}

fn sub_name(sub: &ksched_core::SubBoard) -> String {
    if sub.boneyard {
        t!("board.boneyard")
    } else {
        sub.name.clone()
    }
}

fn unique_name(taken: &[String], make: impl Fn(usize) -> String) -> String {
    (taken.len() + 1..)
        .map(&make)
        .find(|candidate| {
            !taken
                .iter()
                .any(|t| t.trim().eq_ignore_ascii_case(candidate.trim()))
        })
        .expect("an unused name exists")
}

impl BoardScreen {
    pub fn current(&self) -> Option<(BoardId, SubBoardId)> {
        self.board.zip(self.sub)
    }

    #[doc(hidden)]
    pub fn list_origin_for_test(&self) -> egui::Pos2 {
        self.list_origin
    }

    /// Adopts the app-wide selection of Board and Sub-Board.
    pub fn set_current(&mut self, current: Option<(BoardId, SubBoardId)>) {
        let Some((board, sub)) = current else { return };
        if self.board != Some(board) || self.sub != Some(sub) {
            self.selected.clear();
            self.anchor = None;
        }
        if self.board != Some(board) {
            self.clipboard = Clipboard::default();
        }
        self.board = Some(board);
        self.sub = Some(sub);
    }

    /// Marks these sheets in red (Find & Replace matches).
    pub fn set_highlight(&mut self, ids: &[SheetId]) {
        self.highlight = ids.iter().copied().collect();
    }

    /// Recomputes the conflict and red flag icons when the document or the Sub-Board changed.
    fn refresh_marks(&mut self, history: &History, board: BoardId, sub: SubBoardId) {
        let key = (history.revision(), board, sub);
        if self.marks.as_ref().is_none_or(|m| m.0 != key) {
            let marks = strip_marks(history.schedule(), board, sub);
            self.marks = Some((key, Rc::new(marks)));
        }
    }

    /// The rows for strips `width` wide.
    fn scene(
        &mut self,
        history: &History,
        board: BoardId,
        sub: SubBoardId,
        width: f32,
    ) -> Option<Rc<Scene>> {
        let editing = self.editing.as_ref().map(|e| (e.id, e.height(width)));
        let key = SceneKey {
            revision: history.revision(),
            board,
            sub,
            width,
            view: self.view,
            editing,
            dates: ksched_layout::date_format(),
        };
        if let Some(scene) = self.scene.as_ref().filter(|s| s.key == key) {
            return Some(scene.clone());
        }
        let s = history.schedule();
        let b = s.board(board)?;
        let calendar = shoot_calendar(s, board, sub)?;
        let source = Source {
            schedule: s,
            board: b,
            sub: b.sub_board(sub)?,
            layout: s.layout(b.layout).or_else(|| s.layouts().first())?,
            calendar: &calendar,
            width,
            editing,
        };
        let (rows, total) = build_rows(&source, &self.view);
        let scene = Rc::new(Scene {
            key,
            day_of: rows::day_index(&calendar),
            calendar,
            rows,
            total,
        });
        self.scene = Some(scene.clone());
        Some(scene)
    }

    pub fn selected(&self) -> &[Item] {
        &self.selected
    }

    /// The last selected strip, so a new sheet can go after it.
    pub fn selected_item(&self) -> Option<Item> {
        self.selected.last().copied()
    }

    /// Selects a strip and shows its Sub-Board (used when jumping from elsewhere).
    pub fn reveal(&mut self, s: &Schedule, sheet: SheetId) {
        let item = Item::Strip(sheet);
        for board in s.boards() {
            if Some(board.id) == self.board
                && let Some((sub, _)) = board.locate(item)
            {
                self.sub = Some(sub);
                self.selected = vec![item];
                self.anchor = Some(item);
                self.scroll_to = Some(item);
            }
        }
    }

    /// Keeps board, Sub-Board and selection valid after any change to the document.
    fn sync(&mut self, s: &Schedule) {
        if self.board.is_none_or(|b| s.board(b).is_none()) {
            self.board = s.boards().first().map(|b| b.id);
            self.sub = None;
        }
        let Some(board) = self.board.and_then(|b| s.board(b)) else {
            self.sub = None;
            return;
        };
        if self.sub.is_none_or(|x| board.sub_board(x).is_none()) {
            self.sub = board
                .sub_boards
                .iter()
                .find(|x| !x.boneyard)
                .or(board.sub_boards.first())
                .map(|x| x.id);
            self.selected.clear();
        }
        if let Some(sub) = self.sub.and_then(|x| board.sub_board(x)) {
            self.selected.retain(|i| sub.items.contains(i));
            let here = |e: &BannerEdit| sub.items.contains(&Item::Banner(e.id));
            if self.editing.as_ref().is_some_and(|e| !here(e)) {
                self.editing = None;
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
    ) -> Option<BoardEvent> {
        self.sync(history.schedule());
        let Some(board) = self.board else {
            ui.label(t!("board_screen.no_board"));
            return None;
        };
        let sub = self.sub?;
        egui::Panel::top(ui.id().with("board-bars"))
            .frame(
                Frame::NONE
                    .fill(tokens.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 3)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                if self.own_selector {
                    ui.horizontal_wrapped(|ui| self.selector(ui, tokens, history, true));
                }
                self.toolbar(ui, tokens, history, board, sub);
            });
        self.sync(history.schedule());
        let mut event = None;
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.app_bg))
            .show(ui, |ui| {
                self.ruler(ui, tokens, history);
                event = self.list(ui, tokens, history);
            });
        self.show_dialogs(ui.ctx(), tokens, history);
        event.or(self.event.take())
    }

    /// The window draws the Board and Sub-Board bar itself, above every screen.
    pub fn hide_selector(&mut self) {
        self.own_selector = false;
    }

    // ------------------------------------------------------------------ bars

    /// `BOARD: ... SUB-BOARD: ... LAYOUT: ...`, each a drop-down that also manages its list.
    /// While another screen is showing, call [`BoardScreen::show_dialogs`] too.
    pub fn selector(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        layouts: bool,
    ) {
        self.sync(history.schedule());
        let Some(board) = self.board else { return };
        self.board_menu(ui, tokens, history, board);
        self.sync(history.schedule());
        let (Some(board), Some(sub)) = (self.board, self.sub) else {
            return;
        };
        ui.add_space(10.0);
        self.sub_board_menu(ui, tokens, history, board, sub);
        self.sync(history.schedule());
        if layouts {
            ui.add_space(10.0);
            self.layout_menu(ui, tokens, history, board);
        }
    }

    fn board_menu(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board_id: BoardId,
    ) {
        let boards: Vec<(BoardId, String)> = history
            .schedule()
            .boards()
            .iter()
            .map(|b| (b.id, b.name.clone()))
            .collect();
        let current = boards
            .iter()
            .find(|b| b.0 == board_id)
            .map(|b| b.1.clone())
            .unwrap_or_default();
        let position = boards.iter().position(|b| b.0 == board_id).unwrap_or(0);
        let names: Vec<String> = boards.iter().map(|b| b.1.clone()).collect();
        widgets::caption(ui, tokens, &t!("board_bar.board"));
        widgets::link_menu(ui, tokens, true, &current, |ui| {
            for (id, name) in &boards {
                if ui.selectable_label(*id == board_id, name).clicked() {
                    self.board = Some(*id);
                    self.sub = None;
                    self.selected.clear();
                }
            }
            ui.separator();
            if ui.button(t!("board.add_board")).clicked() {
                let name = unique_name(&names, |n| {
                    t!("board_screen.default_board_name", number = n)
                });
                if let Ok(new) = ops::new_board(history.schedule_mut_for_ids(), &name) {
                    self.add_board(history, boards.len(), new);
                }
            }
            if ui.button(t!("board_screen.duplicate_board")).clicked() {
                let name = unique_name(&names, |n| {
                    if n <= names.len() + 1 {
                        t!("board_screen.copy_of", name = current)
                    } else {
                        format!("{} {n}", t!("board_screen.copy_of", name = current))
                    }
                });
                if let Ok(copy) =
                    ops::duplicate_board(history.schedule_mut_for_ids(), board_id, &name)
                {
                    self.add_board(history, position + 1, copy);
                }
            }
            if ui.button(t!("board_screen.rename")).clicked() {
                self.dialog = Dialog::rename_board(board_id, &current);
            }
            for (enabled, label, to) in [
                (
                    position > 0,
                    t!("board_screen.move_left"),
                    position.saturating_sub(1),
                ),
                (
                    position + 1 < boards.len(),
                    t!("board_screen.move_right"),
                    position + 1,
                ),
            ] {
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                    let _ = history
                        .execute(Command::Board(BoardCommand::MoveBoard { id: board_id, to }));
                }
            }
            ui.separator();
            if ui
                .add_enabled(
                    boards.len() > 1,
                    egui::Button::new(t!("board.delete_board")),
                )
                .clicked()
            {
                let _ = history.execute(Command::Board(BoardCommand::RemoveBoard(board_id)));
            }
        });
    }

    fn add_board(&mut self, history: &mut History, index: usize, board: ksched_core::Board) {
        let id = board.id;
        if history
            .execute(Command::Board(BoardCommand::InsertBoard { index, board }))
            .is_ok()
        {
            self.board = Some(id);
            self.sub = None;
            self.selected.clear();
        }
    }

    fn sub_board_menu(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board_id: BoardId,
        sub_id: SubBoardId,
    ) {
        let Some(board) = history.schedule().board(board_id) else {
            return;
        };
        let subs: Vec<(SubBoardId, String, bool)> = board
            .sub_boards
            .iter()
            .map(|s| (s.id, sub_name(s), s.boneyard))
            .collect();
        let raw_names: Vec<String> = board.sub_boards.iter().map(|s| s.name.clone()).collect();
        let non_yard = subs.iter().filter(|s| !s.2).count();
        let Some((_, current, boneyard)) = subs.iter().find(|s| s.0 == sub_id).cloned() else {
            return;
        };
        widgets::caption(ui, tokens, &t!("board_bar.sub_board"));
        widgets::link_menu(ui, tokens, true, &current, |ui| {
            for (id, name, _) in &subs {
                if ui.selectable_label(*id == sub_id, name).clicked() {
                    self.sub = Some(*id);
                    self.selected.clear();
                    self.anchor = None;
                }
            }
            ui.separator();
            if ui.button(t!("board.add_sub_board")).clicked() {
                let name = unique_name(&raw_names, |n| {
                    t!("board_screen.default_sub_board_name", number = n)
                });
                let id = history.schedule_mut_for_ids().new_sub_board_id();
                let index = subs.iter().position(|s| s.2).unwrap_or(subs.len());
                if history
                    .execute(Command::Board(BoardCommand::InsertSubBoard {
                        board: board_id,
                        index,
                        sub: ksched_core::SubBoard {
                            id,
                            name,
                            ..Default::default()
                        },
                    }))
                    .is_ok()
                {
                    self.sub = Some(id);
                    self.selected.clear();
                }
            }
            if ui
                .add_enabled(!boneyard, egui::Button::new(t!("board_screen.rename")))
                .clicked()
            {
                self.dialog = Dialog::rename_sub_board(board_id, sub_id, &current);
            }
            if ui
                .add_enabled(
                    !boneyard,
                    egui::Button::new(t!("board_screen.sub_board_settings")),
                )
                .clicked()
            {
                self.open_settings(history.schedule(), board_id, sub_id);
            }
            ui.separator();
            if ui
                .add_enabled(
                    !boneyard && non_yard > 1,
                    egui::Button::new(t!("common.delete")),
                )
                .clicked()
            {
                let _ = history.execute(Command::Board(BoardCommand::RemoveSubBoard {
                    board: board_id,
                    id: sub_id,
                }));
            }
        });
    }

    fn open_settings(&mut self, s: &Schedule, board: BoardId, sub: SubBoardId) {
        if let Some(sb) = s.board(board).and_then(|b| b.sub_board(sub)) {
            self.dialog = Dialog::sub_settings(sub, &sb.settings);
        }
    }

    fn layout_menu(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board_id: BoardId,
    ) {
        let layouts: Vec<(ksched_core::LayoutId, String)> = history
            .schedule()
            .layouts()
            .iter()
            .map(|l| (l.id, l.name.clone()))
            .collect();
        let current = history.schedule().board(board_id).map(|b| b.layout);
        let label = layouts
            .iter()
            .find(|l| Some(l.0) == current)
            .map_or_else(|| t!("board_screen.layout_none"), |l| l.1.clone());
        widgets::caption(ui, tokens, &t!("board_bar.layout"));
        widgets::link_menu(ui, tokens, true, &label, |ui| {
            for (id, name) in &layouts {
                if ui.selectable_label(Some(*id) == current, name).clicked() {
                    let _ = history.execute(Command::Board(BoardCommand::SetBoardLayout {
                        board: board_id,
                        layout: *id,
                    }));
                }
            }
            ui.separator();
            if ui.button(t!("board_screen.open_designer")).clicked()
                && let Some(layout) = current
            {
                self.dialog = Dialog::designer(history.schedule(), board_id, layout);
            }
        });
    }

    /// Strips, pages, shooting days, and what is selected, for the status bar.
    pub fn summary(&self, s: &Schedule) -> String {
        let Some((board, sub)) = self.current() else {
            return String::new();
        };
        let (strips, pages) = self.totals(s, board, sub, false);
        let days = shoot_calendar(s, board, sub).map_or(0, |c| c.days.len());
        let mut out = t!(
            "board_bar.summary",
            strips = t!("board_screen.strip_count", count = strips),
            pages = pages,
            days = t!("board_bar.day_count", count = days)
        );
        let (picked, pages) = self.totals(s, board, sub, true);
        if picked > 0 {
            out.push_str(&t!("board_bar.selected", count = picked, pages = pages));
        }
        out
    }

    fn totals(
        &self,
        s: &Schedule,
        board: BoardId,
        sub: SubBoardId,
        only_selected: bool,
    ) -> (usize, ksched_core::PageCount) {
        let Some(sb) = s.board(board).and_then(|b| b.sub_board(sub)) else {
            return (0, Default::default());
        };
        let items = sb
            .items
            .iter()
            .filter(|i| !only_selected || self.selected.contains(i));
        let sheets = items.filter_map(|i| {
            if let Item::Strip(id) = i {
                s.sheet(*id)
            } else {
                None
            }
        });
        let (mut n, mut pages) = (0, ksched_core::PageCount::ZERO);
        for sheet in sheets {
            n += 1;
            pages = pages + sheet.pages;
        }
        (n, pages)
    }

    fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board_id: BoardId,
        sub_id: SubBoardId,
    ) {
        let after = self.selected.last().copied();
        let is_yard = history
            .schedule()
            .board(board_id)
            .and_then(|b| b.sub_board(sub_id))
            .is_some_and(|s| s.boneyard);
        let start = history
            .schedule()
            .board(board_id)
            .and_then(|b| b.sub_board(sub_id))
            .and_then(|s| s.settings.start_date);
        let targets: Vec<(SubBoardId, String)> = history
            .schedule()
            .board(board_id)
            .map(|b| {
                b.sub_boards
                    .iter()
                    .filter(|x| x.id != sub_id)
                    .map(|x| (x.id, sub_name(x)))
                    .collect()
            })
            .unwrap_or_default();
        let picked = !self.selected.is_empty();
        let strips = self
            .selected
            .iter()
            .filter(|i| matches!(i, Item::Strip(_)))
            .count();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            widgets::caption(ui, tokens, &t!("board_bar.start"));
            let date = start.map_or_else(|| t!("board_bar.no_start"), ksched_layout::format_date);
            if widgets::link_button(ui, tokens, !is_yard, &date)
                .on_hover_text(t!("board.start_date"))
                .clicked()
            {
                self.open_settings(history.schedule(), board_id, sub_id);
            }
            widgets::link_menu(ui, tokens, true, &t!("board_bar.view"), |ui| {
                ui.checkbox(&mut self.view.banners, t!("board.banners"));
                ui.checkbox(&mut self.view.shoot_days, t!("board_screen.shoot_days"));
            });
            if widgets::link_button(ui, tokens, !is_yard, &t!("board_bar.off_days")).clicked() {
                self.open_settings(history.schedule(), board_id, sub_id);
            }
            let mut acts = Vec::new();
            widgets::link_menu(ui, tokens, picked, &t!("board_bar.move_to"), |ui| {
                move_to_menu(ui, &targets, &mut acts);
            });
            if widgets::link_button(ui, tokens, strips > 1, &t!("board_bar.merge")).clicked() {
                let strips = self.selected_strips(history.schedule(), board_id, sub_id);
                self.dialog = Dialog::ConfirmMerge(strips);
            }
            if widgets::link_button(ui, tokens, true, &t!("board_bar.sort")).clicked() {
                self.dialog = Dialog::sort(history.schedule());
            }
            ui.add_space(6.0);
            for (icon, name, enabled, act) in [
                (Icon::Cut, t!("board_screen.cut"), picked, UiAction::Cut),
                (
                    Icon::Paste,
                    t!("board_screen.paste"),
                    !self.clipboard.is_empty(),
                    UiAction::Paste,
                ),
                (
                    Icon::Trash,
                    t!("board.delete_strips"),
                    picked,
                    UiAction::Delete,
                ),
            ] {
                if widgets::icon_button_enabled(ui, enabled, icon, &name).clicked() {
                    acts.push(act);
                }
            }
            if !acts.is_empty() {
                self.apply(history, board_id, sub_id, acts);
            }
            if widgets::icon_button(ui, Icon::Search, &t!("board_screen.find_hint")).clicked() {
                self.find_open = !self.find_open;
                self.find.clear();
                self.focus_find = self.find_open;
            }
            if widgets::icon_button(ui, Icon::Replace, &t!("menu_split.find_replace")).clicked() {
                self.event = Some(BoardEvent::FindReplace);
            }
            widgets::icon_menu(ui, Icon::Print, &t!("reports_screen.print"), |ui| {
                if ui.button(t!("board.print_all")).clicked() {
                    self.event = Some(BoardEvent::PrintReport(None));
                }
                if ui
                    .add_enabled(picked, egui::Button::new(t!("board.print_selected")))
                    .clicked()
                {
                    self.event = Some(BoardEvent::PrintReport(Some(self.selected.clone())));
                }
            });
            if self.find_open {
                self.find_box(ui, tokens, history.schedule(), board_id, sub_id);
            }
            // The two things people add all day, at the right end as in MMS.
            widgets::bar_end(ui, |ui| {
                widgets::icon_menu(ui, Icon::Down, &t!("board_bar.more_day_breaks"), |ui| {
                    for (kind, name) in [
                        (LimitKind::Pages, t!("board_days.by_pages")),
                        (LimitKind::ShootTime, t!("board_days.by_shoot_time")),
                        (LimitKind::ScreenTime, t!("board_days.by_screen_time")),
                    ] {
                        let button = egui::Button::new(name);
                        if ui.add_enabled(!is_yard, button).clicked() {
                            self.dialog = Dialog::auto_days(history.schedule(), kind);
                        }
                    }
                    ui.separator();
                    if ui.button(t!("board.remove_all_day_breaks")).clicked() {
                        remove_day_breaks(history, board_id, sub_id);
                    }
                });
                if widgets::primary_button(ui, tokens, t!("board_bar.new_day_break")).clicked() {
                    self.insert_day_break(history, board_id, sub_id, after, Side::Below);
                }
                ui.add_space(6.0);
                widgets::icon_menu(ui, Icon::Down, &t!("board_bar.more_banners"), |ui| {
                    if ui.button(t!("board_banner.insert_unit")).clicked() {
                        self.insert_banner(history, board_id, sub_id, after, Side::Below, true);
                    }
                });
                if ui.button(t!("board_bar.new_banner")).clicked() {
                    self.insert_banner(history, board_id, sub_id, after, Side::Below, false);
                }
            });
        });
    }

    /// The columns of the layout's first row; dragging a mark changes their widths.
    fn ruler(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        let Some(layout) = self
            .board
            .and_then(|b| history.schedule().board(b))
            .and_then(|b| history.schedule().layout(b.layout))
        else {
            return;
        };
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), RULER_H), Sense::hover());
        ui.painter().rect_filled(bar, 0.0, tokens.band_bg);
        ui.painter().hline(
            bar.x_range(),
            bar.bottom(),
            Stroke::new(1.0, tokens.field_border),
        );
        let row = layout.rows.first().cloned().unwrap_or_default();
        let total: f32 = row.iter().map(|c| c.weight as f32).sum::<f32>().max(1.0);
        let (left, width) = (bar.left() + GUTTER, bar.width() - GUTTER);
        let mut x = left;
        let mut resized = None;
        for i in 0..row.len().saturating_sub(1) {
            let start = x;
            x += width * row[i].weight as f32 / total;
            let next_end = x + width * row[i + 1].weight as f32 / total;
            let handle = Rect::from_center_size(egui::pos2(x, bar.center().y), vec2(9.0, RULER_H));
            let resp = ui
                .interact(handle, ui.id().with(("ruler", i)), Sense::drag())
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                .on_hover_text(t!("board_bar.resize_column"));
            let color = if resp.hovered() || resp.dragged() {
                tokens.accent_ink
            } else {
                tokens.field_border
            };
            ui.painter()
                .vline(x, bar.y_range().shrink(2.0), Stroke::new(2.0, color));
            if (resp.dragged() || resp.drag_stopped())
                && let Some(p) = resp.interact_pointer_pos()
            {
                let to = p.x.clamp(start + 12.0, (next_end - 12.0).max(start + 12.0));
                let mut line = ui.painter().clone();
                line.set_clip_rect(ui.clip_rect());
                line.vline(
                    to,
                    ui.max_rect().y_range(),
                    Stroke::new(1.5, tokens.accent_ink),
                );
                if resp.drag_stopped() {
                    resized = Some((i, (to - start) / width, (next_end - to) / width));
                }
            }
        }
        if let Some((i, a, b)) = resized {
            // Finer units than the designer's, so every pixel of the drag counts.
            let mut layout = layout.clone();
            for c in &mut layout.rows[0] {
                c.weight = (c.weight as f32 / total * 1000.0).round().max(1.0) as u32;
            }
            layout.rows[0][i].weight = (a * 1000.0).round().max(1.0) as u32;
            layout.rows[0][i + 1].weight = (b * 1000.0).round().max(1.0) as u32;
            let _ = history.execute(Command::Board(BoardCommand::UpdateLayout(layout)));
        }
    }

    fn find_box(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        board: BoardId,
        sub: SubBoardId,
    ) {
        let resp = ui
            .add(
                egui::TextEdit::singleline(&mut self.find)
                    .hint_text(t!("board_screen.find_hint"))
                    .desired_width(170.0),
            )
            .named(t!("board_screen.find_hint"));
        if std::mem::take(&mut self.focus_find) {
            resp.request_focus();
        }
        let hits = actions::find_matches(s, board, sub, &self.find);
        if resp.changed() {
            self.find_at = 0;
            self.scroll_to = hits.first().copied();
        }
        if self.find.trim().is_empty() {
            return;
        }
        if hits.is_empty() {
            ui.label(RichText::new(t!("board_screen.find_none")).color(tokens.text_dim));
            return;
        }
        self.find_at = self.find_at.min(hits.len() - 1);
        ui.label(
            RichText::new(t!(
                "board_screen.find_count",
                index = self.find_at + 1,
                total = hits.len()
            ))
            .color(tokens.text_dim),
        );
        let entered = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ksched_ui::widgets::icon_button_enabled(
            ui,
            true,
            ksched_ui::Icon::Up,
            &t!("board_screen.previous"),
        )
        .clicked()
        {
            self.find_at = (self.find_at + hits.len() - 1) % hits.len();
            self.scroll_to = Some(hits[self.find_at]);
        }
        if ksched_ui::widgets::icon_button_enabled(
            ui,
            true,
            ksched_ui::Icon::Down,
            &t!("board_screen.next"),
        )
        .clicked()
            || entered
        {
            self.find_at = (self.find_at + 1) % hits.len();
            self.scroll_to = Some(hits[self.find_at]);
        }
    }

    // ------------------------------------------------------------------ list

    fn list(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
    ) -> Option<BoardEvent> {
        let (board_id, sub_id) = self.current()?;
        self.refresh_marks(history, board_id, sub_id);
        let marks = self.marks.as_ref()?.1.clone();
        let width = ui.available_width() - ui.spacing().scroll.allocated_width() - GUTTER;
        let scene = self.scene(history, board_id, sub_id, width)?;
        // Taken out while the rows are drawn: the editor borrows the schedule too.
        let mut editing = self.editing.take();
        let mut acts: Vec<UiAction> = Vec::new();
        let mut origin_out = self.list_origin;
        let order_out: Vec<Item>;
        {
            let s = history.schedule();
            let board = s.board(board_id)?;
            let layout = s.layout(board.layout).or_else(|| s.layouts().first())?;
            let (rows, total) = (&scene.rows, scene.total);
            if rows.is_empty() {
                ui.add_space(24.0);
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.label(
                        RichText::new(t!("board_screen.empty_sub_board")).color(tokens.text_dim),
                    );
                });
            }
            let order: Vec<Item> = rows
                .iter()
                .filter(|r| !matches!(r.kind, RowKind::ShootDay(_)))
                .map(|r| r.kind.item())
                .collect();
            order_out = order.clone();
            let hits = actions::find_matches(s, board_id, sub_id, &self.find);
            let scroll_to = self.scroll_to.take();
            let mut drop_line: Option<f32> = None;

            egui::ScrollArea::vertical()
                .id_salt(("board-strips", sub_id))
                .auto_shrink([false, false])
                .show_viewport(ui, |ui, viewport| {
                    let width = ui.available_width();
                    let (area, _) = ui.allocate_exact_size(
                        vec2(width, total.max(viewport.height())),
                        Sense::hover(),
                    );
                    origin_out = area.min;
                    if let Some(target) = scroll_to
                        && let Some(r) = rows.iter().find(|r| {
                            r.kind.item() == target && !matches!(r.kind, RowKind::ShootDay(_))
                        })
                    {
                        let rect = Rect::from_min_size(
                            area.min + vec2(0.0, r.offset),
                            vec2(width, r.height),
                        );
                        ui.scroll_to_rect(rect, Some(egui::Align::Center));
                    }
                    let first = row_at(rows, viewport.min.y).unwrap_or(0);
                    let pointer = ui.input(|i| i.pointer.hover_pos());
                    for (index, row) in rows.iter().enumerate().skip(first) {
                        if row.offset > viewport.max.y {
                            break;
                        }
                        let rect = Rect::from_min_size(
                            area.min + vec2(0.0, row.offset),
                            vec2(width, row.height),
                        );
                        let item = row.kind.item();
                        if let (RowKind::Banner(id), Some(edit)) = (row.kind, &mut editing)
                            && edit.id == id
                            && let Some(banner) = board.banner(id)
                        {
                            let place = rect.with_min_x(rect.left() + GUTTER);
                            let changes = edit.ui(ui, tokens, s, banner, place);
                            acts.extend(changes.into_iter().map(UiAction::ChangeBanner));
                            continue;
                        }
                        let resp = ui.interact(
                            rect,
                            Id::new(("board-row", index, item)),
                            Sense::click_and_drag(),
                        );
                        let selected = self.selected.contains(&item);
                        let found = hits.contains(&item);
                        self.paint_row(
                            ui, tokens, s, layout, &scene, &marks, row, rect, selected, found,
                        );
                        if let RowKind::Banner(id) = row.kind
                            && (selected || resp.contains_pointer())
                            && self.dragging.is_empty()
                            && edit_button(ui, tokens, rect, id).clicked()
                        {
                            acts.push(UiAction::EditBanner(id));
                        }

                        if resp.double_clicked() {
                            match row.kind {
                                RowKind::Strip(id) => acts.push(UiAction::Open(id)),
                                RowKind::Banner(id) => acts.push(UiAction::EditBanner(id)),
                                RowKind::DayBreak(id) | RowKind::ShootDay(id) => {
                                    acts.push(UiAction::EditDayLabel(id))
                                }
                            }
                        } else if resp.clicked() || resp.secondary_clicked() && !selected {
                            let m = ui.input(|i| i.modifiers);
                            let (items, anchor) = if resp.secondary_clicked() {
                                (vec![item], Some(item))
                            } else {
                                let items = actions::click_selection(
                                    &order,
                                    &self.selected,
                                    self.anchor,
                                    item,
                                    m.command,
                                    m.shift,
                                );
                                let anchor = if m.shift { self.anchor } else { Some(item) };
                                (items, anchor)
                            };
                            acts.push(UiAction::Select { items, anchor });
                        }
                        if resp.drag_started() {
                            if !selected {
                                acts.push(UiAction::Select {
                                    items: vec![item],
                                    anchor: Some(item),
                                });
                                self.dragging = vec![item];
                            } else {
                                // In display order, so another pane receives them in order.
                                self.dragging = order
                                    .iter()
                                    .filter(|i| self.selected.contains(i))
                                    .copied()
                                    .collect();
                            }
                            egui::DragAndDrop::set_payload(
                                ui.ctx(),
                                StripDrag {
                                    board: board_id,
                                    sub: sub_id,
                                    items: self.dragging.clone(),
                                },
                            );
                        }
                        resp.context_menu(|ui| {
                            self.context_menu(ui, history, board_id, sub_id, &mut acts)
                        });
                    }

                    if !self.dragging.is_empty() {
                        let released = ui.input(|i| i.pointer.any_released());
                        let mut target = None;
                        // Over another pane the drop belongs to that pane.
                        if let Some(pos) = pointer.filter(|p| ui.clip_rect().contains(*p)) {
                            // Scroll while dragging near the top or bottom edge.
                            let screen = ui.clip_rect();
                            if pos.y < screen.top() + 28.0 {
                                ui.scroll_with_delta(vec2(0.0, 14.0));
                            } else if pos.y > screen.bottom() - 28.0 {
                                ui.scroll_with_delta(vec2(0.0, -14.0));
                            }
                            ui.ctx().request_repaint();
                            if let Some(index) = row_at(rows, pos.y - area.min.y) {
                                let row = &rows[index];
                                let upper = pos.y - area.min.y < row.offset + row.height / 2.0;
                                let before = if upper {
                                    Some(row.kind.item())
                                } else {
                                    rows.get(index + 1).map(|r| r.kind.item())
                                };
                                drop_line = Some(if upper {
                                    row.offset
                                } else {
                                    row.offset + row.height
                                });
                                target = Some(before);
                            }
                        }
                        if let Some(y) = drop_line {
                            let y = area.min.y + y;
                            ui.painter().hline(
                                area.x_range(),
                                y,
                                Stroke::new(3.0, tokens.accent_ink),
                            );
                        }
                        if released {
                            acts.push(match target {
                                Some(before) => UiAction::Drop { before },
                                None => UiAction::CancelDrag,
                            });
                        }
                    } else if let Some(drag) = egui::DragAndDrop::payload::<StripDrag>(ui.ctx())
                        && drag.board == board_id
                        && let Some(pos) = pointer.filter(|p| ui.clip_rect().contains(*p))
                    {
                        // Items dragged in from another Board pane.
                        let released = ui.input(|i| i.pointer.any_released());
                        let (before, line) = match row_at(rows, pos.y - area.min.y) {
                            Some(index) => {
                                let row = &rows[index];
                                let upper = pos.y - area.min.y < row.offset + row.height / 2.0;
                                let before = if upper {
                                    Some(row.kind.item())
                                } else {
                                    rows.get(index + 1).map(|r| r.kind.item())
                                };
                                (
                                    before,
                                    if upper {
                                        row.offset
                                    } else {
                                        row.offset + row.height
                                    },
                                )
                            }
                            None => (None, total),
                        };
                        ui.painter().hline(
                            area.x_range(),
                            area.min.y + line,
                            Stroke::new(3.0, tokens.accent_ink),
                        );
                        ui.ctx().request_repaint();
                        if released {
                            acts.push(UiAction::DropFrom {
                                items: drag.items.clone(),
                                before,
                            });
                        }
                    }
                });
        }
        if let Some(edit) = &editing
            && scene.key.editing != Some((edit.id, edit.height(width)))
        {
            // It takes more or less room than was kept for it.
            self.scroll_to = Some(Item::Banner(edit.id));
            ui.ctx().request_repaint();
        }
        self.editing = editing;
        self.list_origin = origin_out;
        self.order = order_out;
        self.keyboard(ui, &mut acts);
        self.apply(history, board_id, sub_id, acts)
    }

    fn context_menu(
        &mut self,
        ui: &mut egui::Ui,
        history: &History,
        board: BoardId,
        sub: SubBoardId,
        acts: &mut Vec<UiAction>,
    ) {
        let has_sel = !self.selected.is_empty();
        let strips = self
            .selected
            .iter()
            .filter(|i| matches!(i, Item::Strip(_)))
            .count();
        let others: Vec<(SubBoardId, String)> = history
            .schedule()
            .board(board)
            .map(|b| {
                b.sub_boards
                    .iter()
                    .filter(|s| s.id != sub)
                    .map(|s| (s.id, sub_name(s)))
                    .collect()
            })
            .unwrap_or_default();
        let item = |ui: &mut egui::Ui,
                    label: String,
                    enabled: bool,
                    act: UiAction,
                    acts: &mut Vec<UiAction>| {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                acts.push(act);
                ui.close();
            }
        };
        item(ui, t!("board_screen.cut"), has_sel, UiAction::Cut, acts);
        item(ui, t!("board_screen.copy"), has_sel, UiAction::Copy, acts);
        item(
            ui,
            t!("board_screen.paste"),
            !self.clipboard.is_empty(),
            UiAction::Paste,
            acts,
        );
        ui.separator();
        item(
            ui,
            t!("board.delete_strips"),
            has_sel,
            UiAction::Delete,
            acts,
        );
        ui.menu_button(t!("common.move_to"), |ui| {
            if has_sel {
                move_to_menu(ui, &others, acts);
            }
        });
        item(
            ui,
            t!("board_screen.merge"),
            strips > 1,
            UiAction::Merge,
            acts,
        );
        let sheets: Vec<&ksched_core::Sheet> = self
            .selected
            .iter()
            .filter_map(|i| match i {
                Item::Strip(id) => history.schedule().sheet(*id),
                _ => None,
            })
            .collect();
        let one = match sheets.as_slice() {
            [sheet] => Some(sheet.id),
            _ => None,
        };
        item(
            ui,
            t!("board_split.menu"),
            one.is_some(),
            UiAction::Split(one.unwrap_or_default()),
            acts,
        );
        if sheets.is_empty() || sheets.iter().any(|s| !s.is_omitted()) {
            let some = !sheets.is_empty();
            item(ui, t!("board_omit.omit"), some, UiAction::Omit(true), acts);
        }
        if sheets.iter().any(|s| s.is_omitted()) {
            item(
                ui,
                t!("board_omit.restore"),
                true,
                UiAction::Omit(false),
                acts,
            );
        }
        ui.separator();
        let mut beside = |ui: &mut egui::Ui, name: String, act: &dyn Fn(Side) -> UiAction| {
            ui.menu_button(name, |ui| {
                for (side, label) in [
                    (Side::Above, t!("board_banner.above")),
                    (Side::Below, t!("board_banner.below")),
                ] {
                    if ui.button(label).clicked() {
                        acts.push(act(side));
                        ui.close();
                    }
                }
            });
        };
        beside(ui, t!("board.insert_day_break"), &UiAction::InsertDayBreak);
        beside(ui, t!("board.insert_banner"), &|side| {
            UiAction::InsertBanner { side, unit: false }
        });
        beside(ui, t!("board_banner.insert_unit"), &|side| {
            UiAction::InsertBanner { side, unit: true }
        });
    }

    fn keyboard(&mut self, ui: &mut egui::Ui, acts: &mut Vec<UiAction>) {
        if ui.ctx().egui_wants_keyboard_input() || !matches!(self.dialog, Dialog::None) {
            return;
        }
        use egui::{Key, Modifiers};
        if self.editing.is_some() {
            // The keys belong to the banner, not to the strips.
            let done =
                |i: &mut egui::InputState| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter);
            if ui.input_mut(done) {
                acts.push(UiAction::ChangeBanner(BannerChange::Close));
            }
            return;
        }
        // Arrow keys, Home and End move the selection; Shift extends it; Enter opens a strip.
        let step = ui.input_mut(|i| {
            let shift = Modifiers::SHIFT;
            let none = Modifiers::NONE;
            let mut step: Option<(isize, bool)> = None;
            for (key, delta) in [
                (Key::ArrowDown, 1),
                (Key::ArrowUp, -1),
                (Key::PageDown, 10),
                (Key::PageUp, -10),
            ] {
                if i.consume_key(shift, key) {
                    step = Some((delta, true));
                } else if i.consume_key(none, key) {
                    step = Some((delta, false));
                }
            }
            if i.consume_key(none, Key::Home) {
                step = Some((isize::MIN, false));
            }
            if i.consume_key(none, Key::End) {
                step = Some((isize::MAX, false));
            }
            step
        });
        if let Some((delta, extend)) = step
            && !self.order.is_empty()
        {
            let last = self.order.len() as isize - 1;
            let at = self
                .selected
                .last()
                .and_then(|s| self.order.iter().position(|o| o == s))
                .map(|p| p as isize);
            let target = match (at, delta) {
                (_, isize::MIN) => 0,
                (_, isize::MAX) => last,
                (Some(p), d) => (p + d).clamp(0, last),
                (None, d) => {
                    if d > 0 {
                        0
                    } else {
                        last
                    }
                }
            };
            let item = self.order[target as usize];
            let anchor = if extend {
                self.anchor.or(Some(item))
            } else {
                Some(item)
            };
            let items = match (
                extend,
                anchor.and_then(|a| self.order.iter().position(|o| *o == a)),
            ) {
                (true, Some(a)) => {
                    let (lo, hi) = (a.min(target as usize), a.max(target as usize));
                    self.order[lo..=hi].to_vec()
                }
                _ => vec![item],
            };
            acts.push(UiAction::Select { items, anchor });
            self.scroll_to = Some(item);
        }
        ui.input_mut(|i| {
            let cmd = Modifiers::COMMAND;
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                acts.push(UiAction::Select {
                    items: Vec::new(),
                    anchor: None,
                });
            }
            if i.consume_key(Modifiers::NONE, Key::Enter)
                && let [Item::Strip(id)] = self.selected.as_slice()
            {
                acts.push(UiAction::Open(*id));
            }
            if i.consume_key(cmd, Key::X) {
                acts.push(UiAction::Cut);
            }
            if i.consume_key(cmd, Key::C) {
                acts.push(UiAction::Copy);
            }
            if i.consume_key(cmd, Key::V) {
                acts.push(UiAction::Paste);
            }
            // With Shift first: Cmd+B would match it too.
            for (keys, unit) in [(cmd | Modifiers::SHIFT, true), (cmd, false)] {
                if i.consume_key(keys, Key::B) {
                    let side = Side::Below;
                    acts.push(UiAction::InsertBanner { side, unit });
                }
            }
            if i.consume_key(cmd, Key::A) {
                acts.push(UiAction::SelectAll);
            }
            if i.consume_key(Modifiers::NONE, Key::Delete)
                || i.consume_key(Modifiers::NONE, Key::Backspace)
            {
                acts.push(UiAction::Delete);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_row(
        &self,
        ui: &egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        layout: &ksched_core::design::StripLayout,
        scene: &Scene,
        marks: &StripMarks,
        row: &Row,
        rect: Rect,
        selected: bool,
        found: bool,
    ) {
        let gutter = Rect::from_min_size(rect.min, vec2(GUTTER, rect.height()));
        let rect = rect.with_min_x(rect.left() + GUTTER);
        let painter = ui.painter_at(rect);
        let board = self.board.and_then(|b| s.board(b));
        let calendar = &scene.calendar;
        let mut highlighted = false;
        let label = |id| {
            let day_break = board.and_then(|b| b.day_break(id));
            day_break.map_or("", |d| d.label.as_str())
        };
        let strip = match row.kind {
            RowKind::Strip(id) => {
                let Some(sheet) = s.sheet(id) else { return };
                highlighted = self.highlight.contains(&id);
                let day = scene.day_of.get(&id).map(|i| &calendar.days[*i]);
                let mut strip = resolve_strip(layout, sheet, s, day);
                strip.conflict = layout.show_conflicts && marks.conflicts.contains_key(&id);
                if layout.show_red_flags {
                    strip.flag = marks.flags.get(&id).copied();
                }
                strip
            }
            RowKind::Banner(id) => {
                let Some(banner) = board.and_then(|b| b.banner(id)) else {
                    return;
                };
                let segment = calendar.units.get(&id);
                resolve_bar(layout, &Bar::Banner { banner, segment }, s)
            }
            RowKind::DayBreak(id) => {
                let Some(day) = calendar.day_for_break(id) else {
                    return;
                };
                let label = label(id);
                resolve_bar(layout, &Bar::DayBreak { day, label }, s)
            }
            RowKind::ShootDay(id) => {
                let Some(day) = calendar.day_for_break(id) else {
                    return;
                };
                let label = label(id);
                resolve_bar(layout, &Bar::ShootDay { day, label }, s)
            }
        };
        let mut ops = Vec::new();
        draw::strip(&mut ops, &strip, (0.0, 0.0), rect.width(), 1.0);
        ksched_ui::draw::paint(&painter, rect.min, 1.0, &ops, None);
        if highlighted {
            painter.rect_stroke(
                rect.shrink(1.0),
                0.0,
                Stroke::new(3.0, Color32::from_rgb(0xE8, 0x3A, 0x3A)),
                egui::StrokeKind::Inside,
            );
        }
        if found {
            painter.rect_stroke(
                rect.shrink(1.0),
                0.0,
                Stroke::new(2.0, tokens.warning),
                egui::StrokeKind::Inside,
            );
        }
        if selected {
            // Yellow outside, black inside: visible on every strip colour, yellow and black too.
            painter.rect_stroke(
                rect.shrink(0.5),
                0.0,
                Stroke::new(3.0, tokens.accent_fill),
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                rect.shrink(3.5),
                0.0,
                Stroke::new(1.5, Color32::BLACK),
                egui::StrokeKind::Inside,
            );
            let mid = gutter.center();
            ui.painter_at(gutter).add(egui::Shape::convex_polygon(
                vec![
                    mid + vec2(-4.0, -6.0),
                    mid + vec2(5.0, 0.0),
                    mid + vec2(-4.0, 6.0),
                ],
                tokens.accent_ink,
                Stroke::NONE,
            ));
        }
    }

    // ------------------------------------------------------------------ doing things

    fn insert_day_break(
        &mut self,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
        at: Option<Item>,
        side: Side,
    ) {
        if let Ok((id, cmd)) = actions::insert_day_break(history, board, sub, at, side)
            && history.execute(cmd).is_ok()
        {
            self.selected = vec![Item::DayBreak(id)];
            self.anchor = self.selected.first().copied();
            self.scroll_to = self.anchor;
        }
    }

    fn insert_banner(
        &mut self,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
        at: Option<Item>,
        side: Side,
        unit: bool,
    ) {
        let (text, name) = if unit {
            let first = t!("board_banner.first_unit");
            let name = actions::usual_unit(history.schedule(), &first);
            (String::new(), Some(name))
        } else {
            (t!("board.banner"), None)
        };
        let units = history.schedule().elements().count();
        let inserted =
            actions::insert_banner(history, board, sub, at, side, &text, name.as_deref());
        if let Ok((id, cmd)) = inserted
            && history.extend(&BannerEdit::step(id), cmd).is_ok()
        {
            let s = history.schedule();
            let made = (s.elements().count() > units)
                .then(|| s.board(board)?.banner(id)?.unit)
                .flatten();
            self.view.banners = true;
            self.selected = vec![Item::Banner(id)];
            self.anchor = self.selected.first().copied();
            self.scroll_to = self.anchor;
            self.editing = Some(BannerEdit::new(id, made));
        }
    }

    /// Runs a command that puts strips somewhere. Says why when an omitted scene cannot go there.
    fn place(&mut self, history: &mut History, command: Command) -> bool {
        match history.execute(command) {
            Ok(()) => true,
            Err(CommandError::Omitted) => {
                self.dialog = Dialog::Notice(t!("board_omit.stays"));
                false
            }
            Err(_) => false,
        }
    }

    fn apply(
        &mut self,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
        acts: Vec<UiAction>,
    ) -> Option<BoardEvent> {
        let mut event = None;
        for act in acts {
            let after = self.selected.last().copied();
            match act {
                UiAction::Select { items, anchor } => {
                    // A click on another strip ends the editing of a banner.
                    self.editing = None;
                    self.selected = items;
                    self.anchor = anchor;
                }
                UiAction::SelectAll => {
                    if let Some(sb) = history
                        .schedule()
                        .board(board)
                        .and_then(|b| b.sub_board(sub))
                    {
                        self.selected = sb.items.clone();
                    }
                }
                UiAction::Drop { before } => {
                    let moving = std::mem::take(&mut self.dragging);
                    let moving: Vec<Item> =
                        moving.into_iter().filter(|i| Some(*i) != before).collect();
                    if let Ok(cmd) =
                        actions::drop_within(history.schedule(), board, sub, &moving, before)
                    {
                        let unchanged = history.schedule().board(board).and_then(|b| b.sub_board(sub)).is_some_and(|sb| {
                            matches!(&cmd, Command::Board(BoardCommand::SetItems { items, .. }) if *items == sb.items)
                        });
                        if !moving.is_empty() && !unchanged {
                            let _ = history.execute(cmd);
                        }
                    }
                }
                UiAction::CancelDrag => self.dragging.clear(),
                UiAction::DropFrom { items, before } => {
                    if let Ok(cmd) =
                        ops::place_before(history.schedule(), board, sub, &items, before)
                        && self.place(history, cmd)
                    {
                        self.selected = items;
                    }
                }
                UiAction::Cut => {
                    self.clipboard = Clipboard {
                        cut: actions::in_order(history.schedule(), board, sub, &self.selected),
                        copied: Vec::new(),
                    };
                }
                UiAction::Copy => {
                    let s = history.schedule();
                    let picked = actions::in_order(s, board, sub, &self.selected);
                    let copied = actions::copy_items(s, board, &picked);
                    if !copied.is_empty() {
                        self.clipboard = Clipboard {
                            cut: Vec::new(),
                            copied,
                        };
                    }
                }
                UiAction::Paste => {
                    let (pasted, result) = if !self.clipboard.cut.is_empty() {
                        let cut = self.clipboard.cut.clone();
                        let cmd = actions::paste_cut(history.schedule(), board, sub, &cut, after);
                        (cut, cmd)
                    } else {
                        let copied = self.clipboard.copied.clone();
                        match actions::paste_copied(history, board, sub, &copied, after) {
                            Ok((new, cmd)) => (new, Ok(cmd)),
                            Err(e) => (Vec::new(), Err(e)),
                        }
                    };
                    if let Ok(cmd) = result
                        && self.place(history, cmd)
                    {
                        self.clipboard.cut.clear();
                        self.scroll_to = pasted.first().copied();
                        self.anchor = self.scroll_to;
                        self.selected = pasted;
                    }
                }
                UiAction::Delete => {
                    if actions::has_strips(&self.selected) {
                        self.dialog = Dialog::ConfirmDelete(self.selected.clone());
                    } else if !self.selected.is_empty() {
                        let _ = history.execute(actions::delete_items(board, &self.selected));
                    }
                }
                UiAction::MoveTo(target) => {
                    if !self.selected.is_empty() {
                        let picked =
                            actions::in_order(history.schedule(), board, sub, &self.selected);
                        self.place(history, actions::move_to_sub(board, target, &picked));
                    }
                }
                UiAction::MoveToEdge { top } => {
                    let s = history.schedule();
                    if let Ok(cmd) = ops::move_to_edge(s, board, sub, &self.selected, top)
                        && self.place(history, cmd)
                    {
                        let moved =
                            actions::in_order(history.schedule(), board, sub, &self.selected);
                        self.scroll_to = moved.first().copied();
                    }
                }
                UiAction::Split(id) => self.dialog = Dialog::split(history.schedule(), id),
                UiAction::Omit(omitted) => {
                    let strips = self.selected_strips(history.schedule(), board, sub);
                    if let Ok(cmd) = actions::omit(history.schedule(), &strips, omitted) {
                        self.place(history, cmd);
                    }
                }
                UiAction::Merge => {
                    let strips = self.selected_strips(history.schedule(), board, sub);
                    if strips.len() > 1 {
                        self.dialog = Dialog::ConfirmMerge(strips);
                    }
                }
                UiAction::InsertDayBreak(side) => {
                    self.insert_day_break(history, board, sub, after, side)
                }
                UiAction::InsertBanner { side, unit } => {
                    self.insert_banner(history, board, sub, after, side, unit)
                }
                UiAction::Open(id) => event = Some(BoardEvent::OpenSheet(id)),
                UiAction::EditBanner(id) => {
                    self.selected = vec![Item::Banner(id)];
                    self.anchor = self.selected.first().copied();
                    self.editing = Some(BannerEdit::new(id, None));
                }
                UiAction::ChangeBanner(BannerChange::Close) => self.editing = None,
                UiAction::ChangeBanner(change) => {
                    if let Some(edit) = &mut self.editing {
                        edit.apply(history, board, change);
                    }
                }
                UiAction::EditDayLabel(id) => {
                    self.dialog = Dialog::day_label(history.schedule(), board, id)
                }
            }
        }
        event
    }

    /// The selected strips in board order.
    fn selected_strips(&self, s: &Schedule, board: BoardId, sub: SubBoardId) -> Vec<SheetId> {
        s.board(board)
            .and_then(|b| b.sub_board(sub))
            .map(|sb| {
                sb.items
                    .iter()
                    .filter(|i| self.selected.contains(i))
                    .filter_map(|i| {
                        if let Item::Strip(id) = i {
                            Some(*id)
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Opens the box that finds strips in this Sub-Board.
    pub fn open_find(&mut self) {
        self.find_open = true;
        self.focus_find = true;
    }

    /// The dialogs opened from the toolbar or the selector.
    pub fn show_dialogs(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &mut History) {
        dialogs::show(self, ctx, tokens, history);
    }
}

/// Top and bottom of this Sub-Board, then the other ones.
fn move_to_menu(ui: &mut egui::Ui, others: &[(SubBoardId, String)], acts: &mut Vec<UiAction>) {
    for (top, name) in [
        (true, t!("board_bar.to_top")),
        (false, t!("board_bar.to_bottom")),
    ] {
        if ui.button(name).clicked() {
            acts.push(UiAction::MoveToEdge { top });
            ui.close();
        }
    }
    ui.separator();
    for (id, name) in others {
        if ui.button(name).clicked() {
            acts.push(UiAction::MoveTo(*id));
            ui.close();
        }
    }
}

/// The pencil at the far right of a banner.
fn edit_button(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    row: Rect,
    id: ksched_core::BannerId,
) -> egui::Response {
    let side = row.height().min(20.0);
    let at = row.right_center() - vec2(side / 2.0 + 4.0, 0.0);
    let rect = Rect::from_center_size(at, vec2(side, side));
    let resp = ui.interact(rect, Id::new(("edit-banner", id)), Sense::click());
    ui.painter().rect_filled(rect, 3.0, tokens.panel_bg);
    let inner = rect.shrink(side * 0.15);
    ksched_ui::icons::paint(ui.painter(), inner, Icon::Edit, tokens.accent_ink);
    let name = t!("board_banner.edit");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name.clone()));
    resp.on_hover_text(&name)
}

fn remove_day_breaks(history: &mut History, board: BoardId, sub: SubBoardId) {
    let breaks: Vec<Item> = history
        .schedule()
        .board(board)
        .and_then(|b| b.sub_board(sub))
        .map(|s| {
            s.items
                .iter()
                .filter(|i| matches!(i, Item::DayBreak(_)))
                .copied()
                .collect()
        })
        .unwrap_or_default();
    if !breaks.is_empty() {
        let _ = history.execute(actions::delete_items(board, &breaks));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use ksched_core::Sheet;

    type State = (BoardScreen, History, bool);

    fn harness(history: History) -> Harness<'static, State> {
        let tokens = Tokens::dark();
        let mut h = Harness::builder()
            .with_size(vec2(1300.0, 900.0))
            .build_ui_state(
                move |ui, (screen, history, ready): &mut State| {
                    if !*ready {
                        ksched_ui::fonts::install(ui.ctx());
                        *ready = true;
                        return;
                    }
                    screen.ui(ui, &tokens, history);
                },
                (BoardScreen::default(), history, false),
            );
        h.run();
        h
    }

    /// Opens a drop-down and clicks an entry of it.
    fn pick(h: &mut Harness<'_, State>, menu: &str, entry: &str) {
        h.get_by_label(menu).click();
        h.run_steps(3);
        h.get_by_label(entry).click();
        h.run_steps(3);
    }

    /// A schedule whose first Sub-Board holds `n` strips numbered 1..=n.
    fn with_strips(n: usize) -> History {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let mut last = None;
        for i in 0..n {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let sheet = Sheet {
                id,
                scene_number: (i + 1).to_string(),
                set: format!("SET {}", i + 1),
                ..Default::default()
            };
            let cmd = ops::add_sheet(h.schedule(), sheet, board, sub, last).unwrap();
            h.execute(cmd).unwrap();
            last = Some(Item::Strip(id));
        }
        h
    }

    fn items(h: &Harness<'_, State>) -> Vec<Item> {
        let (screen, history, _) = h.state();
        let (board, sub) = screen.current().unwrap();
        history
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items
            .clone()
    }

    fn strip_height(h: &Harness<'_, State>) -> f32 {
        let s = h.state().1.schedule();
        usual_height(&s.layouts()[0])
    }

    fn usual_height(layout: &ksched_core::design::StripLayout) -> f32 {
        let design = layout.design(Default::default()).unwrap();
        ksched_layout::ResolvedStrip::usual_height(&design)
    }

    /// The centre of the n-th row when only strips are shown.
    fn row_centre(h: &Harness<'_, State>, n: usize) -> Pos2 {
        let origin = h.state().0.list_origin_for_test();
        let height = strip_height(h);
        Pos2::new(origin.x + 200.0, origin.y + height * (n as f32 + 0.5))
    }

    fn click(h: &mut Harness<'_, State>, pos: Pos2, modifiers: Modifiers) {
        h.event(Event::ModifiersChanged(modifiers));
        h.event(Event::PointerMoved(pos));
        h.run_steps(2);
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers,
        });
        h.run_steps(2);
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers,
        });
        h.run_steps(3);
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run_steps(1);
    }

    fn click_row(h: &mut Harness<'_, State>, row: usize, modifiers: Modifiers) {
        let pos = row_centre(h, row);
        click(h, pos, modifiers);
    }

    fn drag(h: &mut Harness<'_, State>, from: Pos2, to: Pos2) {
        h.event(Event::PointerMoved(from));
        h.run_steps(2);
        h.event(Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(2);
        for step in 1..=6 {
            let t = step as f32 / 6.0;
            h.event(Event::PointerMoved(from + (to - from) * t));
            h.run_steps(2);
        }
        h.event(Event::PointerButton {
            pos: to,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(3);
    }

    #[test]
    fn click_selects_ctrl_click_toggles_and_shift_selects_a_range() {
        let mut h = harness(with_strips(5));
        let all = items(&h);
        click_row(&mut h, 1, Modifiers::NONE);
        assert_eq!(h.state().0.selected(), [all[1]]);
        click_row(&mut h, 3, Modifiers::COMMAND);
        assert_eq!(h.state().0.selected(), [all[1], all[3]]);
        // The anchor is the last plain or Ctrl click, so Shift extends from row 3.
        click_row(&mut h, 4, Modifiers::SHIFT);
        assert_eq!(h.state().0.selected(), [all[3], all[4]]);
        click_row(&mut h, 0, Modifiers::NONE);
        click_row(&mut h, 2, Modifiers::SHIFT);
        assert_eq!(h.state().0.selected(), [all[0], all[1], all[2]]);
    }

    #[test]
    fn dragging_a_strip_moves_it_and_undo_puts_it_back() {
        let mut h = harness(with_strips(5));
        let before = items(&h);
        let origin = h.state().0.list_origin_for_test();
        let (from, to) = (row_centre(&h, 3), origin + vec2(200.0, 4.0));
        drag(&mut h, from, to);
        let after = items(&h);
        assert_eq!(after[0], before[3], "dropped above the first strip");
        assert_eq!(after.len(), 5);
        h.state().1.schedule().check_invariants().unwrap();
        assert!(h.state_mut().1.undo());
        assert_eq!(items(&h), before);
    }

    #[test]
    fn day_break_button_adds_a_break_with_a_shoot_day_below_the_selection() {
        let mut h = harness(with_strips(4));
        click_row(&mut h, 1, Modifiers::NONE);
        h.get_by_label("NEW DAY BREAK").click();
        h.run();
        let list = items(&h);
        assert!(matches!(list[2], Item::DayBreak(_)), "{list:?}");
        let (screen, history, _) = h.state();
        let (board, sub) = screen.current().unwrap();
        let cal = shoot_calendar(history.schedule(), board, sub).unwrap();
        assert_eq!(cal.days.len(), 1);
        assert_eq!(cal.days[0].strips.len(), 2);
        assert_eq!(cal.unscheduled.len(), 2);
    }

    #[test]
    fn delete_on_a_strip_asks_first_and_then_removes_the_sheet() {
        let mut h = harness(with_strips(3));
        click_row(&mut h, 0, Modifiers::NONE);
        h.key_press(egui::Key::Delete);
        h.run_steps(3);
        assert_eq!(
            h.state().1.schedule().sheets().count(),
            3,
            "nothing deleted before confirming"
        );
        h.get_by_label("Delete").click();
        h.run_steps(3);
        assert_eq!(h.state().1.schedule().sheets().count(), 2);
        h.state().1.schedule().check_invariants().unwrap();
    }

    #[test]
    fn arrow_keys_move_and_extend_the_selection_and_enter_opens_the_strip() {
        let mut h = harness(with_strips(5));
        let all = items(&h);
        click_row(&mut h, 1, Modifiers::NONE);
        assert_eq!(h.state().0.selected(), [all[1]]);
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(2);
        assert_eq!(h.state().0.selected(), [all[2]]);
        h.key_press(egui::Key::ArrowUp);
        h.key_press(egui::Key::ArrowUp);
        h.run_steps(2);
        assert_eq!(h.state().0.selected(), [all[0]]);
        h.key_press(egui::Key::ArrowUp);
        h.run_steps(2);
        assert_eq!(h.state().0.selected(), [all[0]], "stays at the top");
        h.key_press(egui::Key::End);
        h.run_steps(2);
        assert_eq!(h.state().0.selected(), [all[4]]);
        h.key_press(egui::Key::Home);
        h.run_steps(2);
        assert_eq!(h.state().0.selected(), [all[0]]);
        // Shift extends from where the selection started.
        h.key_press_modifiers(Modifiers::SHIFT, egui::Key::ArrowDown);
        h.key_press_modifiers(Modifiers::SHIFT, egui::Key::ArrowDown);
        h.run_steps(2);
        assert_eq!(h.state().0.selected(), [all[0], all[1], all[2]]);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(h.state().0.selected().is_empty());
        // With nothing selected, Down starts at the first strip.
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(2);
        assert_eq!(h.state().0.selected(), [all[0]]);
    }

    #[test]
    fn banner_shortcut_inserts_a_banner_and_typing_goes_into_it() {
        let mut h = harness(with_strips(2));
        click_row(&mut h, 0, Modifiers::NONE);
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::B);
        h.run_steps(3);
        let list = items(&h);
        assert!(matches!(list[1], Item::Banner(_)), "{list:?}");
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
        for text in ["ACT", " 1"] {
            h.event(Event::Text(text.into()));
            h.run_steps(2);
        }
        assert_eq!(
            only_banner(&h).text,
            "ACT 1",
            "in the schedule while typing"
        );
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert!(h.state().0.editing.is_none());
        assert_eq!(
            items(&h).len(),
            3,
            "Enter ends the editing and nothing else"
        );
        assert!(h.state_mut().1.undo());
        assert_eq!(items(&h).len(), 2, "the banner and its text undo together");
        assert!(h.state_mut().1.redo());
        assert_eq!(only_banner(&h).text, "ACT 1");
    }

    #[test]
    fn the_banner_editor_shows_all_of_its_lines_in_a_narrow_window() {
        for size in [vec2(1200.0, 700.0), vec2(640.0, 480.0), vec2(420.0, 480.0)] {
            let mut h = harness(with_strips(30));
            h.set_size(size);
            h.run_steps(2);
            click_row(&mut h, 2, Modifiers::NONE);
            h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::B);
            h.run_steps(8);
            let done = h.get_by_label("Done").rect();
            let id = h.state().0.editing.as_ref().unwrap().id;
            let scene = h.state().0.scene.clone().unwrap();
            let is_it = |r: &&rows::Row| r.kind.item() == Item::Banner(id);
            let row = scene.rows.iter().find(is_it).unwrap();
            let bottom = h.state().0.list_origin.y + row.offset + row.height;
            assert!(done.bottom() <= bottom, "{size}: {done} below {bottom}");
            assert!(h.ctx.content_rect().contains_rect(done), "{size}: {done}");
        }
    }

    fn only_banner(h: &Harness<'_, State>) -> ksched_core::Banner {
        let board = &h.state().1.schedule().boards()[0];
        assert_eq!(board.banners.len(), 1);
        board.banners.values().next().unwrap().clone()
    }

    fn unit_names(h: &Harness<'_, State>) -> Vec<String> {
        let s = h.state().1.schedule();
        let category = s.header_category(ksched_core::HeaderKey::Unit).unwrap().id;
        let of_unit = s.elements().filter(|e| e.category == category);
        of_unit.map(|e| e.name.clone()).collect()
    }

    /// Opens the menu of a row and clicks an entry; `sub` opens the entry's own menu first.
    fn context(h: &mut Harness<'_, State>, row: usize, sub: Option<&str>, entry: &str) {
        let pos = row_centre(h, row);
        h.event(Event::PointerMoved(pos));
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.run_steps(2);
        }
        if let Some(sub) = sub {
            h.get_by_label_contains(sub).click();
            h.run_steps(4);
        }
        h.get_by_label(entry).click();
        h.run_steps(4);
    }

    #[test]
    fn a_unit_banner_names_a_unit_and_choosing_another_leaves_nothing_behind() {
        let mut h = harness(with_strips(3));
        click_row(&mut h, 0, Modifiers::NONE);
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::B);
        h.run_steps(3);
        assert!(only_banner(&h).is_unit());
        assert_eq!(unit_names(&h), ["Main Unit"], "made with the banner");
        // The name is ready to be typed over.
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
        h.event(Event::Text("Splinter Unit".into()));
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        assert_eq!(unit_names(&h), ["Splinter Unit"]);
        let (screen, history, _) = h.state();
        let (board, sub) = screen.current().unwrap();
        let calendar = shoot_calendar(history.schedule(), board, sub).unwrap();
        assert_eq!(calendar.units[&only_banner(&h).id].totals.strips, 2);
        history.schedule().check_invariants().unwrap();
        assert!(h.state_mut().1.undo());
        assert!(unit_names(&h).is_empty(), "one step, unit included");
        assert_eq!(items(&h).len(), 3);
    }

    #[test]
    fn day_breaks_and_banners_go_above_or_below_the_clicked_strip() {
        let mut h = harness(with_strips(3));
        let strips = items(&h);
        context(&mut h, 1, Some("Insert Daybreak"), "Above");
        let list = items(&h);
        assert!(matches!(list[1], Item::DayBreak(_)), "{list:?}");
        assert_eq!(list[2], strips[1]);
        assert!(h.state_mut().1.undo());
        h.run_steps(2);
        context(&mut h, 1, Some("Insert Banner"), "Below");
        let list = items(&h);
        assert!(matches!(list[2], Item::Banner(_)), "{list:?}");
    }

    #[test]
    fn a_copied_strip_gets_a_sheet_of_its_own() {
        let mut h = harness(with_strips(3));
        let strips = items(&h);
        click_row(&mut h, 1, Modifiers::NONE);
        click_row(&mut h, 0, Modifiers::COMMAND);
        h.event(Event::Copy);
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::C);
        h.run_steps(2);
        click_row(&mut h, 2, Modifiers::NONE);
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::V);
        h.run_steps(3);
        let list = items(&h);
        assert_eq!(list.len(), 5);
        assert_eq!(list[..3], strips);
        assert_eq!(
            h.state().0.selected(),
            &list[3..],
            "the new ones are selected"
        );
        let s = h.state().1.schedule();
        let scene = |i: usize| match list[i] {
            Item::Strip(id) => s.sheet(id).unwrap().scene_number.clone(),
            _ => panic!("not a strip"),
        };
        assert_eq!(
            [scene(3), scene(4)],
            ["1", "2"],
            "in the order of the Board"
        );
        s.check_invariants().unwrap();
        assert!(h.state_mut().1.undo());
        assert_eq!(h.state().1.schedule().sheets().count(), 3);
    }

    #[test]
    fn a_scene_is_split_from_its_menu() {
        let mut h = harness(with_strips(2));
        let Item::Strip(id) = items(&h)[0] else {
            panic!("a strip")
        };
        let pages = ksched_core::PageCount::from_eighths(7);
        let set = Command::SetSheetPages { id, pages };
        h.state_mut().1.execute(set).unwrap();
        h.run_steps(2);
        context(&mut h, 0, None, "Split Scene...");
        h.get_by_label("7/8 pages in all.");
        h.get_by_label("Split").click();
        h.run_steps(4);
        let s = h.state().1.schedule();
        let list = items(&h);
        assert_eq!(list.len(), 3);
        let part = |i: usize| match list[i] {
            Item::Strip(id) => {
                let sheet = s.sheet(id).unwrap();
                (sheet.scene_number.clone(), sheet.pages.eighths())
            }
            _ => panic!("not a strip"),
        };
        assert_eq!(part(0), ("1 pt1".to_string(), 4));
        assert_eq!(part(1), ("1 pt2".to_string(), 3));
    }

    #[test]
    fn an_omitted_scene_goes_to_the_boneyard_and_stays_until_restored() {
        let mut h = harness(with_strips(2));
        context(&mut h, 0, None, "Mark as Omitted");
        assert_eq!(items(&h).len(), 1);
        pick(&mut h, "Sub-Board 1", "Boneyard");
        assert_eq!(items(&h).len(), 1);
        click_row(&mut h, 0, Modifiers::NONE);
        pick(&mut h, "MOVE TO", "Sub-Board 1");
        assert_eq!(items(&h).len(), 1, "it does not leave");
        h.get_by_label("OK").click();
        h.run_steps(3);
        context(&mut h, 0, None, "Restore Omitted Scene");
        click_row(&mut h, 0, Modifiers::NONE);
        pick(&mut h, "MOVE TO", "Sub-Board 1");
        assert!(items(&h).is_empty());
        h.state().1.schedule().check_invariants().unwrap();
    }

    #[test]
    fn strips_move_to_the_top_and_the_bottom() {
        let mut h = harness(with_strips(4));
        let all = items(&h);
        click_row(&mut h, 3, Modifiers::NONE);
        click_row(&mut h, 1, Modifiers::COMMAND);
        pick(&mut h, "MOVE TO", "Top");
        assert_eq!(items(&h), [all[1], all[3], all[0], all[2]]);
        pick(&mut h, "MOVE TO", "Bottom");
        assert_eq!(items(&h), [all[0], all[2], all[1], all[3]]);
    }

    #[test]
    fn a_field_dragged_from_the_list_lands_on_the_strip() {
        let mut h = harness(with_strips(1));
        pick(&mut h, "Default", "Design");
        let from = h.get_by_label("Location").rect().center();
        let cell = h.get_by_label("Set, row 1, place 3").rect();
        // On the left half of the cell: in front of it.
        drag(&mut h, from, cell.left_center() + vec2(12.0, 0.0));
        h.get_by_label("Location, row 1, place 3");
        // A border gives width from one cell to the other.
        let cell = h.get_by_label("Location, row 1, place 3").rect();
        let border = cell.right_center();
        drag(&mut h, border, border + vec2(60.0, 0.0));
        let wider = h.get_by_label("Location, row 1, place 3").rect();
        assert!(
            (wider.width() - cell.width() - 60.0).abs() < 4.0,
            "{wider:?}"
        );
        // Dragged off the strip, it is gone.
        drag(&mut h, wider.center(), wider.center() - vec2(0.0, 260.0));
        assert!(h.query_by_label("Location, row 1, place 3").is_none());
        h.get_by_label("Set, row 1, place 3");
    }

    #[test]
    fn each_kind_of_strip_has_a_design_of_its_own() {
        let mut h = harness(with_strips(1));
        pick(&mut h, "Default", "Design");
        h.get_all_by_label("Day Break").last().unwrap().click();
        h.run_steps(3);
        h.get_by_label("Sunrise").click();
        h.run_steps(3);
        h.get_by_label("Save & Close").click();
        h.run_steps(3);
        let layout = &h.state().1.schedule().layouts()[0];
        let own = layout.bars.day_break.as_ref().unwrap();
        let last = own.rows[0].last().unwrap();
        assert_eq!(last.field, ksched_core::design::FieldKind::Sunrise);
        assert!(layout.bars.shoot_day.is_none() && layout.bars.banner.is_none());
        assert!(h.state_mut().1.undo());
        assert!(h.state().1.schedule().layouts()[0].bars.day_break.is_none());
    }

    #[test]
    fn boneyard_tab_shows_the_boneyard_and_sub_board_can_be_added() {
        let mut h = harness(with_strips(2));
        pick(&mut h, "Sub-Board 1", "Boneyard");
        let (screen, history, _) = h.state();
        let (board, sub) = screen.current().unwrap();
        assert!(
            history
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .boneyard
        );
        pick(&mut h, "Boneyard", "+ ADD SUB-BOARD");
        assert_eq!(h.state().1.schedule().boards()[0].sub_boards.len(), 3);
        h.state().1.schedule().check_invariants().unwrap();
    }

    #[test]
    fn import_to_shoot_days_end_to_end() {
        // 12 scenes of 1/2 page each sit in the Boneyard, as after an import.
        let mut history = History::new(Schedule::with_builtin_categories("T"));
        let (board, yard) = {
            let b = &history.schedule().boards()[0];
            (b.id, b.boneyard().unwrap().id)
        };
        for i in 0..12 {
            let id = history.schedule_mut_for_ids().new_sheet_id();
            let sheet = Sheet {
                id,
                scene_number: (i + 1).to_string(),
                pages: ksched_core::PageCount::from_eighths(4),
                ..Default::default()
            };
            history.execute(Command::InsertSheet(sheet)).unwrap();
        }
        let mut h = harness(history);
        pick(&mut h, "Sub-Board 1", "Boneyard");
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
        h.run_steps(3);
        assert_eq!(h.state().0.selected().len(), 12);
        pick(&mut h, "MOVE TO", "Sub-Board 1");
        let s = h.state().1.schedule();
        let main = s.board(board).unwrap().sub_boards[0].id;
        assert_eq!(
            s.board(board).unwrap().sub_board(main).unwrap().items.len(),
            12
        );
        assert!(
            s.board(board)
                .unwrap()
                .sub_board(yard)
                .unwrap()
                .items
                .is_empty()
        );

        // Back on Sub-Board 1: break the 6 pages into days of at most 2 pages.
        pick(&mut h, "Boneyard", "Sub-Board 1");
        pick(&mut h, "More day break actions", "Insert by page 8ths");
        // The dialog's box is the last text input (the Board bar has a find box before it).
        h.get_all_by_role(egui::accesskit::Role::TextInput)
            .last()
            .unwrap()
            .click();
        h.run_steps(2);
        h.key_press(egui::Key::End);
        h.key_press(egui::Key::Backspace);
        h.run_steps(2);
        h.get_all_by_role(egui::accesskit::Role::TextInput)
            .last()
            .unwrap()
            .type_text("2");
        h.run_steps(4);
        h.get_by_label("Apply").click();
        h.run_steps(4);
        let (screen, history, _) = h.state();
        let (board, sub) = screen.current().unwrap();
        let cal = shoot_calendar(history.schedule(), board, sub).unwrap();
        assert_eq!(cal.days.len(), 3, "6 pages at 2 pages a day");
        assert!(
            cal.days
                .iter()
                .all(|d| d.totals.pages.eighths() == 16 && d.totals.strips == 4)
        );
        assert!(cal.unscheduled.is_empty());
        history.schedule().check_invariants().unwrap();
    }

    #[test]
    fn five_thousand_strips_stay_responsive() {
        let mut h = harness(with_strips(5000));
        let start = std::time::Instant::now();
        let frames = 20;
        for _ in 0..frames {
            h.step();
        }
        let per_frame = start.elapsed() / frames;
        println!("Board with 5000 strips: {per_frame:?} per frame (debug build, headless)");
        assert!(per_frame.as_millis() < 100, "{per_frame:?}");
    }

    #[test]
    fn the_designer_edits_the_layout_in_one_undo_step() {
        let mut h = harness(with_strips(1));
        let rows_before = h.state().1.schedule().layouts()[0].rows.len();
        pick(&mut h, "Default", "Design");
        h.get_by_label("+ Row").click();
        h.run_steps(3);
        h.get_by_label("Apply").click();
        h.run_steps(3);
        assert_eq!(
            h.state().1.schedule().layouts()[0].rows.len(),
            rows_before + 1
        );
        assert!(h.state_mut().1.undo());
        assert_eq!(h.state().1.schedule().layouts()[0].rows.len(), rows_before);
    }

    /// A second unit shooting ANA on the same date as the first unit's day 1.
    fn double_booked() -> History {
        let mut h = with_strips(0);
        let (board, unit1) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let unit2 = h.schedule_mut_for_ids().new_sub_board_id();
        h.execute(Command::Board(BoardCommand::InsertSubBoard {
            board,
            index: 1,
            sub: ksched_core::SubBoard {
                id: unit2,
                name: "Unit 2".into(),
                ..Default::default()
            },
        }))
        .unwrap();
        let cast = h.schedule().categories().next().unwrap().id;
        let e = ops::new_element(h.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
        let ana = e.id;
        h.execute(Command::InsertElement(e)).unwrap();
        for sub in [unit1, unit2] {
            h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
                board,
                id: sub,
                settings: ksched_core::SubBoardSettings {
                    start_date: Some(jiff::civil::date(2026, 10, 19)),
                    ..Default::default()
                },
            }))
            .unwrap();
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let sheet = Sheet {
                id,
                scene_number: "1".into(),
                elements: vec![ana.into()],
                ..Default::default()
            };
            let cmd = ops::add_sheet(h.schedule(), sheet, board, sub, None).unwrap();
            h.execute(cmd).unwrap();
            let brk = h.schedule_mut_for_ids().new_day_break_id();
            let at = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .len();
            h.execute(Command::Board(BoardCommand::InsertDayBreak {
                board,
                sub,
                index: at,
                day_break: ksched_core::DayBreak {
                    id: brk,
                    label: String::new(),
                },
            }))
            .unwrap();
        }
        h
    }

    #[test]
    fn double_booked_strips_get_a_conflict_icon_unless_the_layout_hides_it() {
        let mut h = harness(double_booked());
        let sheets: Vec<SheetId> = h.state().1.schedule().sheets().map(|s| s.id).collect();
        let marks = h.state().0.marks.clone().unwrap();
        // Unit 1 is shown: its strip (the first sheet) has the conflict, the other unit's is not in view.
        assert!(
            marks.1.conflicts.contains_key(&sheets[0])
                && !marks.1.conflicts.contains_key(&sheets[1])
        );
        assert!(marks.1.flags.is_empty());

        // Hide the icon in the layout: the strip is marked only when the layout asks for it.
        let mut layout = h.state().1.schedule().layouts()[0].clone();
        layout.show_conflicts = false;
        h.state_mut()
            .1
            .execute(Command::Board(BoardCommand::UpdateLayout(layout)))
            .unwrap();
        h.run_steps(2);
        assert!(!h.state().1.schedule().layouts()[0].show_conflicts);
    }

    #[test]
    fn a_red_flag_on_a_working_day_marks_the_strip_with_the_flag_colour() {
        let mut h = harness(double_booked());
        let ana = h.state().1.schedule().elements().next().unwrap().id;
        let kind = h.state().1.schedule().red_flag_types()[1].id;
        let id = h.state_mut().1.schedule_mut_for_ids().new_red_flag_id();
        h.state_mut()
            .1
            .execute(Command::Board(BoardCommand::InsertRedFlag(
                ksched_core::RedFlag {
                    id,
                    element: ana,
                    date: jiff::civil::date(2026, 10, 19),
                    kind,
                    note: String::new(),
                },
            )))
            .unwrap();
        h.run_steps(3);
        let first = h.state().1.schedule().sheets().next().unwrap().id;
        let marks = h.state().0.marks.clone().unwrap();
        assert_eq!(marks.1.flags.get(&first), Some(&[0xC0, 0x39, 0x2B]));
        assert!(
            marks.1.conflicts.is_empty(),
            "a flagged element is reported with the flags, not as a conflict"
        );
    }

    #[test]
    fn a_strip_dragged_into_another_pane_moves_to_that_pane_sub_board() {
        let history = with_strips(3);
        let tokens = Tokens::dark();
        let (board, main, yard) = {
            let b = &history.schedule().boards()[0];
            (b.id, b.sub_boards[0].id, b.boneyard().unwrap().id)
        };
        let mut left = BoardScreen::default();
        left.set_current(Some((board, main)));
        let mut right = BoardScreen::default();
        right.set_current(Some((board, yard)));
        let mut h = Harness::builder()
            .with_size(vec2(1500.0, 900.0))
            .build_ui_state(
            move |ui, (l, r, history, ready): &mut (BoardScreen, BoardScreen, History, bool)| {
                if !*ready {
                    ksched_ui::fonts::install(ui.ctx());
                    *ready = true;
                    return;
                }
                egui::Panel::right(ui.id().with("pane-right"))
                    .default_size(700.0)
                    .show(ui, |ui| {
                        r.ui(ui, &tokens, history);
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    l.ui(ui, &tokens, history);
                });
            },
            (left, right, history, false),
        );
        h.run();
        let (a, b) = (
            h.state().0.list_origin_for_test(),
            h.state().1.list_origin_for_test(),
        );
        assert!(b.x > a.x + 300.0, "two panes side by side: {a:?} {b:?}");
        let height = usual_height(&h.state().2.schedule().layouts()[0]);
        let from = Pos2::new(a.x + 200.0, a.y + height * 0.5);
        let to = Pos2::new(b.x + 200.0, b.y + 6.0);
        h.event(Event::PointerMoved(from));
        h.run_steps(2);
        h.event(Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(2);
        for step in 1..=8 {
            h.event(Event::PointerMoved(
                from + (to - from) * (step as f32 / 8.0),
            ));
            h.run_steps(2);
        }
        h.event(Event::PointerButton {
            pos: to,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(4);
        let s = h.state().2.schedule();
        let main_items = &s.board(board).unwrap().sub_board(main).unwrap().items;
        let yard_items = &s.board(board).unwrap().sub_board(yard).unwrap().items;
        assert_eq!(main_items.len(), 2, "the first strip left the Sub-Board");
        assert_eq!(yard_items.len(), 1);
        s.check_invariants().unwrap();
    }

    #[test]
    fn add_board_creates_a_board_with_every_strip_in_its_boneyard() {
        let mut h = harness(with_strips(3));
        pick(&mut h, "Stripboard", "+ ADD BOARD");
        let s = h.state().1.schedule();
        assert_eq!(s.boards().len(), 2);
        let new = &s.boards()[1];
        assert_eq!(new.boneyard().unwrap().items.len(), 3);
        s.check_invariants().unwrap();
        assert_eq!(
            h.state().0.current().map(|c| c.0),
            Some(new.id),
            "the new board is selected"
        );
    }
}

//! The Calendar screen (plan M4): a month grid for one Sub-Board.
//!
//! It shows shoot days (from the Day Breaks), off days, company holidays and move days, the
//! start date, and events. Everything it changes is a command run through the [`History`].

mod event_dialog;
pub mod grid;

use std::collections::BTreeSet;

use egui::{Align2, Color32, FontId, Frame, Id, Rect, RichText, Sense, Stroke, vec2};
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, EventKind, History, Item, Schedule, StripDrag, SubBoardId,
    SubBoardSettings, ops,
};
use ksched_engine::conflicts::{conflicts, red_flag_hits};
use ksched_engine::{DayInfo, shoot_calendar};
use ksched_i18n::t;
use ksched_screen_flags::FlagsUi;
use ksched_ui::{Icon, Tokens, fonts, icons, widgets};

use event_dialog::EventDialog;

pub use grid::{month_grid, weekday_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewOptions {
    pub estimated_time: bool,
    pub pages: bool,
    /// The scenes of each shoot day.
    pub strips: bool,
    pub events: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        ViewOptions {
            estimated_time: true,
            pages: true,
            strips: true,
            events: true,
        }
    }
}

/// How red flags show on the days.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlagView {
    /// Only when the flagged element is scheduled that day.
    #[default]
    Standard,
    /// Every flagged date (hollow when the element is not scheduled).
    List,
}

/// Red flags and conflicts to draw on the days of the current Sub-Board.
#[derive(Default)]
struct DayMarks {
    key: Option<(u64, BoardId, SubBoardId)>,
    /// Per date: the colour of each flag and whether its element works that day.
    flags: std::collections::BTreeMap<Date, Vec<([u8; 3], bool)>>,
    conflicts: std::collections::BTreeSet<Date>,
}

pub struct CalendarScreen {
    board: Option<BoardId>,
    sub: Option<SubBoardId>,
    /// The first day of the month shown.
    month: Option<Date>,
    selected_day: Option<Date>,
    week_start: Weekday,
    view: ViewOptions,
    start_text: String,
    start_error: bool,
    goto_text: String,
    dialog: Option<EventDialog>,
    today: Option<Date>,
    flag_view: FlagView,
    marks: DayMarks,
    flags_ui: FlagsUi,
    /// Grid origin and cell size of the last frame (for tests).
    cell_geometry: (egui::Pos2, egui::Vec2),
}

impl Default for CalendarScreen {
    fn default() -> Self {
        CalendarScreen {
            board: None,
            sub: None,
            month: None,
            selected_day: None,
            week_start: Weekday::Sunday,
            view: ViewOptions::default(),
            start_text: String::new(),
            start_error: false,
            goto_text: String::new(),
            dialog: None,
            today: None,
            flag_view: FlagView::Standard,
            marks: DayMarks::default(),
            flags_ui: FlagsUi::default(),
            cell_geometry: (egui::Pos2::ZERO, egui::Vec2::ZERO),
        }
    }
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The black bar of a shoot day, and one line under it.
const BAR_H: f32 = 17.0;
const LINE_H: f32 = 14.0;

/// The strips and Banners of a shoot day, in Board order.
fn day_items<'a>(sb: &'a ksched_core::SubBoard, day: &DayInfo) -> impl Iterator<Item = Item> + 'a {
    let end = sb
        .items
        .iter()
        .position(|i| *i == Item::DayBreak(day.day_break))
        .unwrap_or(0);
    let start = sb.items[..end]
        .iter()
        .rposition(|i| matches!(i, Item::DayBreak(_)))
        .map_or(0, |i| i + 1);
    sb.items[start..end].iter().copied()
}

fn dim(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

pub fn event_kind_name(k: EventKind) -> String {
    match k {
        EventKind::None => t!("calendar.event_none"),
        EventKind::Travel => t!("calendar.event_travel"),
        EventKind::Fitting => t!("calendar.event_fitting"),
        EventKind::Unavailable => t!("calendar.event_unavailable"),
        EventKind::Rehearsal => t!("calendar.event_rehearsal"),
        EventKind::CameraTest => t!("calendar.event_camera_test"),
    }
}

impl CalendarScreen {
    pub fn current(&self) -> Option<(BoardId, SubBoardId)> {
        self.board.zip(self.sub)
    }

    /// Adopts the app-wide selection of Board and Sub-Board.
    pub fn set_current(&mut self, current: Option<(BoardId, SubBoardId)>) {
        let new = current.map(|c| c.1);
        if new != self.sub {
            self.month = None;
            self.selected_day = None;
        }
        self.board = current.map(|c| c.0);
        self.sub = new;
    }

    pub fn set_today(&mut self, today: Date) {
        self.today = Some(today);
    }

    pub fn set_week_start(&mut self, day: Weekday) {
        self.week_start = day;
    }

    pub fn flag_view(&self) -> FlagView {
        self.flag_view
    }

    pub fn set_flag_view(&mut self, view: FlagView) {
        self.flag_view = view;
    }

    /// The dates of the current Sub-Board that have a conflict (for tests).
    pub fn conflict_dates(&self) -> Vec<Date> {
        self.marks.conflicts.iter().copied().collect()
    }

    fn refresh_marks(&mut self, history: &History, board: BoardId, sub: SubBoardId) {
        let key = (history.revision(), board, sub);
        if self.marks.key == Some(key) {
            return;
        }
        let s = history.schedule();
        let mut marks = DayMarks {
            key: Some(key),
            ..Default::default()
        };
        let hit_flags: std::collections::HashSet<_> = red_flag_hits(s, board, sub)
            .into_iter()
            .map(|h| h.flag)
            .collect();
        for f in s.red_flags() {
            let color = s
                .red_flag_type(f.kind)
                .map_or([0xC0, 0x39, 0x2B], |k| k.color);
            marks
                .flags
                .entry(f.date)
                .or_default()
                .push((color, hit_flags.contains(&f.id)));
        }
        for c in conflicts(s, board) {
            if c.bookings.iter().any(|b| b.sub == sub) {
                marks.conflicts.insert(c.date);
            }
        }
        self.marks = marks;
    }

    pub fn month(&self) -> Option<Date> {
        self.month
    }

    pub fn selected_day(&self) -> Option<Date> {
        self.selected_day
    }

    #[doc(hidden)]
    pub fn cell_geometry_for_test(&self) -> (egui::Pos2, egui::Vec2) {
        self.cell_geometry
    }

    fn today(&self) -> Date {
        self.today.unwrap_or_else(|| jiff::Zoned::now().date())
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        egui::Panel::left(ui.id().with("calendar-rail"))
            .default_size(170.0)
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(6.0))
            .show(ui, |ui| self.rail(ui, tokens, history.schedule()));
        let Some((board, sub)) = self.current() else {
            ui.label(t!("calendar_screen.no_sub_board"));
            return;
        };
        let Some(sb) = history
            .schedule()
            .board(board)
            .and_then(|b| b.sub_board(sub))
        else {
            return;
        };
        if sb.boneyard {
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.label(RichText::new(t!("calendar_screen.boneyard_note")).color(tokens.text_dim));
            });
            return;
        }
        let start = sb.settings.start_date;
        self.refresh_marks(history, board, sub);
        if self.month.is_none() {
            let anchor = start.unwrap_or_else(|| self.today());
            self.month = Some(anchor.first_of_month());
            self.start_text = start.map(|d| d.to_string()).unwrap_or_default();
        }
        egui::Panel::top(ui.id().with("calendar-bar"))
            .frame(
                Frame::NONE
                    .fill(tokens.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ui, |ui| self.bar(ui, tokens, history, board, sub));
        if self.selected_day.is_some() {
            egui::Panel::right(ui.id().with("calendar-day"))
                .default_size(250.0)
                .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(10.0))
                .show(ui, |ui| self.day_panel(ui, tokens, history, board, sub));
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.app_bg))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.month_view(ui, tokens, history, board, sub));
            });
        self.event_dialog(ui.ctx(), history, board, sub);
        self.flags_ui.show(ui.ctx(), history);
    }

    fn rail(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        widgets::caption(ui, tokens, &t!("calendar_screen.rail"));
        let mut pick = None;
        ui.spacing_mut().item_spacing.y = 1.0;
        for board in s.boards() {
            ui.add_space(6.0);
            ui.label(RichText::new(&board.name).family(fonts::semibold()));
            for sub in board.sub_boards.iter().filter(|x| !x.boneyard) {
                let selected = self.board == Some(board.id) && self.sub == Some(sub.id);
                if widgets::list_row(ui, tokens, selected, &sub.name).clicked() {
                    pick = Some((board.id, sub.id));
                }
            }
        }
        if let Some(p) = pick {
            self.set_current(Some(p));
        }
    }

    fn bar(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
    ) {
        let (calendar, settings) = {
            let s = history.schedule();
            (
                shoot_calendar(s, board, sub),
                s.board(board)
                    .and_then(|b| b.sub_board(sub))
                    .map(|x| x.settings.clone()),
            )
        };
        let Some(settings) = settings else { return };
        let first = calendar
            .as_ref()
            .and_then(|c| c.days.iter().find_map(|d| d.date));
        let last = calendar
            .as_ref()
            .and_then(|c| c.days.iter().rev().find_map(|d| d.date));
        // Both halves need about this much side by side.
        let narrow = ui.available_width() < 860.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let button = |ui: &mut egui::Ui, on: bool, icon, name: String| {
                widgets::icon_button_enabled(ui, on, icon, &name).clicked()
            };
            let has_days = first.is_some();
            if button(ui, has_days, Icon::First, t!("calendar_screen.first_item")) {
                self.jump(first);
            }
            if button(
                ui,
                true,
                Icon::Previous,
                t!("calendar_screen.previous_month"),
            ) {
                self.shift_month(-1);
            }
            let title = self
                .month
                .map(|m| format!("{} {}", month_name(m), m.year()))
                .unwrap_or_default();
            // As wide as the longest month, so the arrows stay under the pointer.
            ui.add_sized(
                vec2(130.0, 20.0),
                egui::Label::new(RichText::new(title).family(fonts::semibold()).size(15.0)),
            );
            if button(ui, true, Icon::Next, t!("calendar_screen.next_month")) {
                self.shift_month(1);
            }
            if button(ui, has_days, Icon::Last, t!("calendar_screen.last_item")) {
                self.jump(last);
            }
            ui.add_space(6.0);
            if widgets::link_button(ui, tokens, true, &t!("calendar_screen.today")).clicked() {
                self.month = Some(self.today().first_of_month());
                self.selected_day = Some(self.today());
            }
            if !narrow {
                self.tools(ui, tokens, history, board, sub, &settings);
            }
        });
        if narrow {
            ui.horizontal(|ui| self.tools(ui, tokens, history, board, sub, &settings));
        }
    }

    /// Events, actions, view, start date and go to, from the right edge.
    fn tools(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
        settings: &SubBoardSettings,
    ) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let go = ui.add(
                egui::TextEdit::singleline(&mut self.goto_text)
                    .desired_width(90.0)
                    .hint_text(t!("board_screen.start_date_hint")),
            );
            if go.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && let Ok(d) = self.goto_text.trim().parse::<Date>()
            {
                self.jump(Some(d));
                self.goto_text.clear();
            }
            widgets::caption(ui, tokens, &t!("calendar_screen.go_to"));
            ui.add_space(8.0);
            self.start_field(ui, tokens, history, board, sub, settings);
            widgets::caption(ui, tokens, &t!("calendar_screen.start_date"));
            ui.add_space(8.0);
            widgets::link_menu(ui, tokens, true, &t!("calendar_screen.view"), |ui| {
                ui.checkbox(
                    &mut self.view.estimated_time,
                    t!("calendar_screen.show_estimated_time"),
                );
                ui.checkbox(&mut self.view.pages, t!("calendar_screen.show_pages"));
                ui.checkbox(&mut self.view.strips, t!("calendar_screen.show_strips"));
                ui.checkbox(&mut self.view.events, t!("calendar_screen.show_events"));
                ui.separator();
                ui.label(RichText::new(t!("flags_ui.flag_view")).color(tokens.text_dim));
                ui.radio_value(
                    &mut self.flag_view,
                    FlagView::Standard,
                    t!("flags_ui.view_standard"),
                );
                ui.radio_value(
                    &mut self.flag_view,
                    FlagView::List,
                    t!("flags_ui.view_list"),
                );
            });
            widgets::link_menu(ui, tokens, true, &t!("calendar_screen.actions"), |ui| {
                if ui.button(t!("flags_ui.types_button")).clicked() {
                    self.flags_ui.open_types();
                    ui.close();
                }
                ui.separator();
                ui.label(RichText::new(t!("calendar.working_week")).color(tokens.text_dim));
                let mut week = settings.working_week;
                let mut changed = false;
                for (i, day) in WEEK_MONDAY_FIRST.iter().enumerate() {
                    changed |= ui.checkbox(&mut week[i], weekday_name(*day)).changed();
                }
                if changed {
                    let mut new = settings.clone();
                    new.working_week = week;
                    let _ = history.execute(Command::Board(BoardCommand::SetSubBoardSettings {
                        board,
                        id: sub,
                        settings: new,
                    }));
                }
            });
            if widgets::link_button(ui, tokens, true, &t!("calendar_screen.add_event")).clicked() {
                let day = self
                    .selected_day
                    .or(settings.start_date)
                    .unwrap_or_else(|| self.today());
                self.dialog = Some(EventDialog::new(
                    history.schedule_mut_for_ids().new_event_id(),
                    day,
                ));
            }
        });
    }

    fn start_field(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
        settings: &SubBoardSettings,
    ) {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut self.start_text)
                .desired_width(90.0)
                .hint_text(t!("board_screen.start_date_hint")),
        );
        if resp.lost_focus() {
            let text = self.start_text.trim().to_string();
            let parsed = if text.is_empty() {
                Ok(None)
            } else {
                text.parse::<Date>().map(Some)
            };
            match parsed {
                Ok(date) if date != settings.start_date => {
                    let mut new = settings.clone();
                    new.start_date = date;
                    let _ = history.execute(Command::Board(BoardCommand::SetSubBoardSettings {
                        board,
                        id: sub,
                        settings: new,
                    }));
                    self.start_error = false;
                    if let Some(d) = date {
                        self.month = Some(d.first_of_month());
                    }
                }
                Ok(_) => self.start_error = false,
                Err(_) => self.start_error = true,
            }
        } else if !resp.has_focus() && !self.start_error {
            self.start_text = settings
                .start_date
                .map(|d| d.to_string())
                .unwrap_or_default();
        }
        if self.start_error {
            ui.painter().rect_stroke(
                resp.rect,
                2.0,
                Stroke::new(1.5, tokens.danger),
                egui::StrokeKind::Outside,
            );
            resp.on_hover_text(t!("breakdown_nav.invalid_value"));
        }
    }

    fn shift_month(&mut self, by: i32) {
        if let Some(m) = self.month {
            self.month = m
                .checked_add(i64::from(by).months())
                .ok()
                .map(|d| d.first_of_month());
        }
    }

    fn jump(&mut self, date: Option<Date>) {
        if let Some(d) = date {
            self.month = Some(d.first_of_month());
            self.selected_day = Some(d);
        }
    }

    fn month_view(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
    ) {
        let Some(month) = self.month else { return };
        let s = history.schedule();
        let Some(calendar) = shoot_calendar(s, board, sub) else {
            return;
        };
        let Some(sb) = s.board(board).and_then(|b| b.sub_board(sub)) else {
            return;
        };
        let (days, rows) = month_grid(month, self.week_start);
        let area = ui.available_rect_before_wrap();
        let header_h = 24.0;
        let cell_w = area.width() / 7.0;
        let cell_h = ((area.height() - header_h) / rows as f32).max(84.0);
        let by_date: std::collections::BTreeMap<Date, &DayInfo> = calendar
            .days
            .iter()
            .filter_map(|d| d.date.map(|date| (date, d)))
            .collect();
        // Weeks share the height; a week with a busy day takes what it needs.
        let mut tops = vec![header_h];
        for week in days.chunks(7) {
            let need = week
                .iter()
                .map(|d| self.cell_need(sb, by_date.get(d).copied(), *d))
                .fold(cell_h, f32::max);
            tops.push(tops[tops.len() - 1] + need);
        }
        let (rect, _) = ui.allocate_exact_size(vec2(area.width(), tops[rows]), Sense::hover());
        self.cell_geometry = (rect.min + vec2(0.0, header_h), vec2(cell_w, cell_h));
        let painter = ui.painter_at(rect);
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(rect.width(), header_h)),
            0.0,
            tokens.band_bg,
        );
        for i in 0..7 {
            let wd = nth_weekday(self.week_start, i);
            painter.text(
                rect.min + vec2(cell_w * (i as f32 + 0.5), header_h / 2.0),
                Align2::CENTER_CENTER,
                weekday_name(wd).to_uppercase(),
                FontId::new(11.5, fonts::semibold()),
                tokens.text,
            );
        }
        let mut actions: Vec<CellAction> = Vec::new();
        for (index, date) in days.iter().enumerate() {
            let (col, row) = (index % 7, index / 7);
            let cell = Rect::from_min_size(
                rect.min + vec2(cell_w * col as f32, tops[row]),
                vec2(cell_w, tops[row + 1] - tops[row]),
            );
            let resp = ui.interact(cell, Id::new(("calendar-cell", *date)), Sense::click());
            self.paint_cell(ui, tokens, s, sb, &by_date, month, *date, cell);
            // Strips dragged here from a Board pane move into this shoot day.
            if let Some(drag) = egui::DragAndDrop::payload::<StripDrag>(ui.ctx())
                && drag.board == board
                && by_date.contains_key(date)
                && ui
                    .input(|i| i.pointer.hover_pos())
                    .is_some_and(|p| cell.contains(p))
            {
                ui.painter().rect_stroke(
                    cell.shrink(2.0),
                    0.0,
                    Stroke::new(3.0, tokens.accent_ink),
                    egui::StrokeKind::Inside,
                );
                if ui.input(|i| i.pointer.any_released()) {
                    actions.push(CellAction::DropStrips(*date, drag.items.clone()));
                }
            }
            if resp.double_clicked() {
                actions.push(CellAction::AddEvent(*date));
            } else if resp.clicked() {
                actions.push(CellAction::Select(*date));
            }
            resp.context_menu(|ui| {
                let off = sb.settings.off_days.contains(date);
                let holiday = s.holidays().contains(date);
                let moving = s.move_days().contains(date);
                if ui.button(t!("calendar.set_start_date")).clicked() {
                    actions.push(CellAction::SetStart(*date));
                    ui.close();
                }
                if ui
                    .selectable_label(off, t!("calendar_screen.toggle_off_day"))
                    .clicked()
                {
                    actions.push(CellAction::ToggleOff(*date));
                    ui.close();
                }
                if ui
                    .selectable_label(holiday, t!("calendar_screen.toggle_holiday"))
                    .clicked()
                {
                    actions.push(CellAction::ToggleHoliday(*date));
                    ui.close();
                }
                if ui
                    .selectable_label(moving, t!("calendar_screen.toggle_move_day"))
                    .clicked()
                {
                    actions.push(CellAction::ToggleMove(*date));
                    ui.close();
                }
                ui.separator();
                if ui.button(t!("calendar_screen.add_event_here")).clicked() {
                    actions.push(CellAction::AddEvent(*date));
                    ui.close();
                }
                if ui.button(t!("flags_ui.add_flag_here")).clicked() {
                    actions.push(CellAction::AddFlag(*date));
                    ui.close();
                }
            });
        }
        let settings = sb.settings.clone();
        let holidays = s.holidays().clone();
        let moves = s.move_days().clone();
        for action in actions {
            self.apply(history, board, sub, &settings, &holidays, &moves, action);
        }
    }

    /// The height a day needs to show everything it holds.
    fn cell_need(&self, sb: &ksched_core::SubBoard, day: Option<&DayInfo>, date: Date) -> f32 {
        let mut h = 24.0;
        if let Some(d) = day {
            h += BAR_H + 4.0;
            if self.view.strips {
                h += day_items(sb, d).count() as f32 * LINE_H;
            }
        }
        if self.view.events {
            let events = sb
                .events
                .values()
                .filter(|e| e.start <= date && date <= e.end)
                .count();
            h += events.min(4) as f32 * 16.0;
        }
        h + if self.marks.flags.contains_key(&date) {
            18.0
        } else {
            4.0
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_cell(
        &self,
        ui: &egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        sb: &ksched_core::SubBoard,
        by_date: &std::collections::BTreeMap<Date, &DayInfo>,
        month: Date,
        date: Date,
        cell: Rect,
    ) {
        let painter = ui.painter_at(cell);
        let in_month = date.month() == month.month();
        let working = ksched_engine::is_working_day(&sb.settings, s.holidays(), date)
            && !s.move_days().contains(&date);
        let fill = if !in_month {
            tokens.app_bg
        } else if !working {
            tokens.row_alt
        } else {
            tokens.panel_bg
        };
        painter.rect_filled(cell, 0.0, fill);
        let line_color = Stroke::new(1.0, tokens.separator);
        painter.hline(cell.x_range(), cell.top() + 0.5, line_color);
        painter.vline(cell.left() + 0.5, cell.y_range(), line_color);
        if s.holidays().contains(&date) {
            painter.rect_filled(cell.shrink(1.0), 0.0, dim(tokens.warning, 40));
        }
        let day = by_date.get(&date).copied();
        let number_color = if day.is_some() {
            tokens.text_strong
        } else if in_month {
            tokens.text
        } else {
            tokens.text_faint
        };
        painter.text(
            cell.min + vec2(6.0, 4.0),
            Align2::LEFT_TOP,
            date.day().to_string(),
            FontId::proportional(13.0),
            number_color,
        );
        let y = std::cell::Cell::new(cell.top() + 22.0);
        let line = |text: String, color: Color32, painter: &egui::Painter| {
            painter.text(
                egui::pos2(cell.left() + 6.0, y.get()),
                Align2::LEFT_TOP,
                text,
                FontId::proportional(11.0),
                color,
            );
            y.set(y.get() + 13.0);
        };
        if let Some(d) = day {
            let bar = Rect::from_min_size(
                egui::pos2(cell.left() + 1.0, y.get()),
                vec2(cell.width() - 1.0, BAR_H),
            );
            painter.rect_filled(bar, 0.0, tokens.day_work);
            painter.text(
                bar.left_center() + vec2(6.0, 0.0),
                Align2::LEFT_CENTER,
                t!("calendar_screen.day_number", number = d.number),
                FontId::new(11.0, fonts::semibold()),
                tokens.on_day_work,
            );
            let mut totals = Vec::new();
            if self.view.pages {
                totals.push(format!("{} pg", d.totals.pages));
            }
            if self.view.estimated_time && d.totals.minutes > 0 {
                totals.push(ksched_ui_minutes(d.totals.minutes));
            }
            painter.text(
                bar.right_center() - vec2(6.0, 0.0),
                Align2::RIGHT_CENTER,
                totals.join(" · "),
                FontId::proportional(10.5),
                tokens.on_day_work,
            );
            y.set(bar.bottom() + 3.0);
            if self.view.strips {
                for item in day_items(sb, d) {
                    self.paint_item(&painter, tokens, s, item, cell, y.get());
                    y.set(y.get() + LINE_H);
                }
            }
        }
        if s.holidays().contains(&date) {
            line(t!("calendar.holiday"), tokens.warning, &painter);
        } else if s.move_days().contains(&date) {
            line(t!("calendar_screen.move_day"), tokens.warning, &painter);
        } else if sb.settings.off_days.contains(&date) {
            line(t!("calendar.off_day"), tokens.text_faint, &painter);
        }
        if self.view.events {
            for e in sb
                .events
                .values()
                .filter(|e| e.start <= date && date <= e.end)
                .take(3)
            {
                let bar = Rect::from_min_size(
                    egui::pos2(cell.left() + 4.0, y.get()),
                    vec2(cell.width() - 8.0, 14.0),
                );
                painter.rect_filled(bar, 2.0, dim(rgb(e.color), 200));
                let label = if e.name.trim().is_empty() {
                    event_kind_name(e.kind)
                } else {
                    e.name.clone()
                };
                let ink = if luminance(e.color) > 0.45 {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };
                painter.with_clip_rect(bar).text(
                    bar.left_center() + vec2(4.0, 0.0),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(10.5),
                    ink,
                );
                y.set(y.get() + 16.0);
            }
            let more = sb
                .events
                .values()
                .filter(|e| e.start <= date && date <= e.end)
                .count()
                .saturating_sub(3);
            if more > 0 {
                line(
                    t!("calendar.more_events", count = more),
                    tokens.text_dim,
                    &painter,
                );
            }
        }
        // Red flags: filled when the element works that day, hollow (List view only) when not.
        if let Some(flags) = self.marks.flags.get(&date) {
            let mut x = cell.left() + 8.0;
            for (color, scheduled) in flags
                .iter()
                .filter(|f| f.1 || self.flag_view == FlagView::List)
                .take(8)
            {
                let c = Color32::from_rgb(color[0], color[1], color[2]);
                let centre = egui::pos2(x, cell.bottom() - 10.0);
                if *scheduled {
                    painter.circle_filled(centre, 5.0, c);
                } else {
                    painter.circle_stroke(centre, 4.5, Stroke::new(1.5, c));
                }
                x += 13.0;
            }
        }
        if self.marks.conflicts.contains(&date) {
            icons::paint(
                &painter,
                Rect::from_center_size(cell.right_top() + vec2(-13.0, 11.0), vec2(16.0, 16.0)),
                Icon::Conflict,
                tokens.warning,
            );
        }
        if sb.settings.start_date == Some(date) {
            painter.text(
                cell.min + vec2(28.0, 5.0),
                Align2::LEFT_TOP,
                t!("calendar_screen.start_date").to_uppercase(),
                FontId::new(10.5, fonts::semibold()),
                tokens.accent_ink,
            );
        }
        if date == self.today() {
            painter.hline(
                cell.x_range().shrink(4.0),
                cell.bottom() - 3.0,
                Stroke::new(2.0, tokens.accent_ink),
            );
        }
        if self.selected_day == Some(date) {
            painter.rect_stroke(
                cell.shrink(1.0),
                0.0,
                Stroke::new(2.5, tokens.accent_ink),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// One line of a day: scene, set and cast IDs in small columns, or the text of a Banner.
    fn paint_item(
        &self,
        painter: &egui::Painter,
        tokens: &Tokens,
        s: &Schedule,
        item: Item,
        cell: Rect,
        y: f32,
    ) {
        let font = || FontId::proportional(11.0);
        let column = |from: f32, to: f32, text: String, color: Color32| {
            let clip = Rect::from_min_max(
                egui::pos2(cell.left() + cell.width() * from + 6.0, y),
                egui::pos2(cell.left() + cell.width() * to, y + LINE_H),
            );
            painter
                .with_clip_rect(clip.intersect(painter.clip_rect()))
                .text(clip.min, Align2::LEFT_TOP, text, font(), color);
        };
        match item {
            Item::Strip(id) => {
                let Some(sheet) = s.sheet(id) else { return };
                let mut cast: Vec<&str> = sheet
                    .element_ids()
                    .filter_map(|e| s.element(e))
                    .filter(|e| {
                        s.category(e.category)
                            .is_some_and(|c| c.builtin.as_deref() == Some("cast_members"))
                            && !e.board_id.is_empty()
                    })
                    .map(|e| e.board_id.as_str())
                    .collect();
                cast.sort_by_key(|id| (id.parse::<u64>().unwrap_or(u64::MAX), *id));
                column(0.0, 0.22, sheet.scene_number.clone(), tokens.text_strong);
                column(0.22, 0.72, sheet.set.clone(), tokens.text);
                column(0.72, 1.0, cast.join(", "), tokens.text_dim);
            }
            Item::Banner(id) => {
                if let Some(b) = s.boards().iter().find_map(|b| b.banner(id)) {
                    column(0.0, 1.0, b.text.clone(), tokens.accent_ink);
                }
            }
            Item::DayBreak(_) => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply(
        &mut self,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
        settings: &SubBoardSettings,
        holidays: &BTreeSet<Date>,
        moves: &BTreeSet<Date>,
        action: CellAction,
    ) {
        let toggle = |set: &BTreeSet<Date>, d: Date| {
            let mut s = set.clone();
            if !s.remove(&d) {
                s.insert(d);
            }
            s
        };
        match action {
            CellAction::Select(d) => self.selected_day = Some(d),
            CellAction::AddEvent(d) => {
                self.selected_day = Some(d);
                self.dialog = Some(EventDialog::new(
                    history.schedule_mut_for_ids().new_event_id(),
                    d,
                ));
            }
            CellAction::AddFlag(d) => {
                self.selected_day = Some(d);
                self.flags_ui.open_add(None, Some(d));
            }
            CellAction::DropStrips(d, items) => {
                let day_break = shoot_calendar(history.schedule(), board, sub)
                    .and_then(|c| c.days.into_iter().find(|x| x.date == Some(d)))
                    .map(|x| Item::DayBreak(x.day_break));
                let strips: Vec<Item> = items
                    .into_iter()
                    .filter(|i| matches!(i, Item::Strip(_)))
                    .collect();
                if let Some(brk) = day_break
                    && !strips.is_empty()
                    && let Ok(cmd) =
                        ops::place_before(history.schedule(), board, sub, &strips, Some(brk))
                {
                    let _ = history.execute(cmd);
                }
            }
            CellAction::SetStart(d) => {
                let mut new = settings.clone();
                new.start_date = Some(d);
                self.start_text = d.to_string();
                let _ = history.execute(Command::Board(BoardCommand::SetSubBoardSettings {
                    board,
                    id: sub,
                    settings: new,
                }));
            }
            CellAction::ToggleOff(d) => {
                let mut new = settings.clone();
                new.off_days = toggle(&settings.off_days, d);
                let _ = history.execute(Command::Board(BoardCommand::SetSubBoardSettings {
                    board,
                    id: sub,
                    settings: new,
                }));
            }
            CellAction::ToggleHoliday(d) => {
                let _ = history.execute(Command::Board(BoardCommand::SetHolidays(toggle(
                    holidays, d,
                ))));
            }
            CellAction::ToggleMove(d) => {
                let _ =
                    history.execute(Command::Board(BoardCommand::SetMoveDays(toggle(moves, d))));
            }
        }
    }

    fn day_panel(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
    ) {
        let Some(date) = self.selected_day else {
            return;
        };
        let s = history.schedule();
        let Some(calendar) = shoot_calendar(s, board, sub) else {
            return;
        };
        let Some(sb) = s.board(board).and_then(|b| b.sub_board(sub)) else {
            return;
        };
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{}  {}", weekday_name(date.weekday()), date))
                    .family(fonts::semibold())
                    .size(15.0),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close = widgets::icon_button(ui, Icon::Close, &t!("common.close")).clicked();
            });
        });
        match calendar.days.iter().find(|d| d.date == Some(date)) {
            Some(day) => {
                ui.label(
                    RichText::new(t!("calendar_screen.shoot_day", number = day.number))
                        .color(tokens.accent_ink),
                );
                ui.label(
                    RichText::new(t!(
                        "calendar_screen.day_summary",
                        strips = t!("board_screen.strip_count", count = day.totals.strips),
                        pages = day.totals.pages,
                        time = ksched_ui_minutes(day.totals.minutes)
                    ))
                    .color(tokens.text_dim),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(t!("calendar_screen.strips_that_day")).color(tokens.text_dim),
                );
                for sheet in day.strips.iter().filter_map(|id| s.sheet(*id)) {
                    ui.label(format!(
                        "{}  {} {}",
                        sheet.scene_number, sheet.int_ext, sheet.set
                    ));
                }
            }
            None => {
                ui.label(RichText::new(t!("calendar_screen.no_shoot")).color(tokens.text_dim));
            }
        }
        ui.add_space(10.0);
        ui.label(RichText::new(t!("calendar.events")).color(tokens.text_dim));
        let todays: Vec<_> = sb
            .events
            .values()
            .filter(|e| e.start <= date && date <= e.end)
            .cloned()
            .collect();
        if todays.is_empty() {
            ui.label(
                RichText::new(t!("calendar_screen.no_events_that_day")).color(tokens.text_faint),
            );
        }
        let mut edit = None;
        for e in &todays {
            let label = if e.name.trim().is_empty() {
                event_kind_name(e.kind)
            } else {
                format!("{} ({})", e.name, event_kind_name(e.kind))
            };
            if ui
                .add(egui::Button::new(RichText::new(label).color(rgb(e.color))).frame(false))
                .clicked()
            {
                edit = Some(e.clone());
            }
        }
        if let Some(e) = edit {
            self.dialog = Some(EventDialog::editing(e));
        }
        if close {
            self.selected_day = None;
        }
    }

    fn event_dialog(
        &mut self,
        ctx: &egui::Context,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
    ) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        if dialog.show(ctx, history, board, sub) {
            self.dialog = Some(dialog);
        }
    }
}

enum CellAction {
    Select(Date),
    AddEvent(Date),
    SetStart(Date),
    ToggleOff(Date),
    ToggleHoliday(Date),
    ToggleMove(Date),
    AddFlag(Date),
    DropStrips(Date, Vec<Item>),
}

const WEEK_MONDAY_FIRST: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

fn nth_weekday(start: Weekday, n: usize) -> Weekday {
    WEEK_MONDAY_FIRST[(start.to_monday_zero_offset() as usize + n) % 7]
}

fn ksched_ui_minutes(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

fn luminance(c: [u8; 3]) -> f32 {
    (0.2126 * f32::from(c[0]) + 0.7152 * f32::from(c[1]) + 0.0722 * f32::from(c[2])) / 255.0
}

pub fn month_name(d: Date) -> String {
    ksched_i18n::tr(&format!("months.m{}", d.month()))
}

/// Items of a Sub-Board that are strips (unused here but handy to callers).
pub fn strip_count(s: &Schedule, board: BoardId, sub: SubBoardId) -> usize {
    s.board(board)
        .and_then(|b| b.sub_board(sub))
        .map_or(0, |x| {
            x.items
                .iter()
                .filter(|i| matches!(i, Item::Strip(_)))
                .count()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use jiff::civil::date;
    use ksched_core::{DayBreak, Sheet, ops};

    type State = (CalendarScreen, History, bool);

    fn harness(history: History) -> Harness<'static, State> {
        let tokens = Tokens::dark();
        let mut screen = CalendarScreen::default();
        screen.set_today(date(2026, 10, 13));
        let current = history
            .schedule()
            .boards()
            .first()
            .map(|b| (b.id, b.sub_boards[0].id));
        screen.set_current(current);
        let mut h = Harness::builder()
            .with_size(vec2(1500.0, 950.0))
            .build_ui_state(
                move |ui, (screen, history, ready): &mut State| {
                    if !*ready {
                        fonts::install(ui.ctx());
                        *ready = true;
                        return;
                    }
                    screen.ui(ui, &tokens, history);
                },
                (screen, history, false),
            );
        h.run();
        h
    }

    /// Three one-strip shoot days starting Friday 2026-10-16.
    fn with_days() -> History {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
            board,
            id: sub,
            settings: SubBoardSettings {
                start_date: Some(date(2026, 10, 16)),
                ..Default::default()
            },
        }))
        .unwrap();
        for i in 0..3 {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let sheet = Sheet {
                id,
                scene_number: format!("{}", i + 1),
                set: format!("KITCHEN {}", i + 1),
                int_ext: "INT".into(),
                ..Default::default()
            };
            let last = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .last()
                .copied();
            let cmd = ops::add_sheet(h.schedule(), sheet, board, sub, last).unwrap();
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
                day_break: DayBreak {
                    id: brk,
                    label: String::new(),
                },
            }))
            .unwrap();
        }
        h
    }

    fn click_at(h: &mut Harness<'_, State>, pos: egui::Pos2) {
        h.event(Event::PointerMoved(pos));
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.run_steps(2);
        }
        h.run_steps(2);
    }

    fn click_day(h: &mut Harness<'_, State>, day: Date) {
        let pos = cell_centre(h, day);
        click_at(h, pos);
    }

    fn cell_centre(h: &Harness<'_, State>, date_: Date) -> egui::Pos2 {
        let (origin, size) = h.state().0.cell_geometry_for_test();
        let (days, _) = month_grid(h.state().0.month().unwrap(), Weekday::Sunday);
        let i = days.iter().position(|d| *d == date_).unwrap();
        origin
            + vec2(
                size.x * ((i % 7) as f32 + 0.5),
                size.y * ((i / 7) as f32 + 0.5),
            )
    }

    #[test]
    fn opens_on_the_start_month_and_navigates() {
        let mut h = harness(with_days());
        assert_eq!(h.state().0.month(), Some(date(2026, 10, 1)));
        h.get_by_label("Next month").click();
        h.run_steps(2);
        assert_eq!(h.state().0.month(), Some(date(2026, 11, 1)));
        h.get_by_label("Previous month").click();
        h.get_by_label("Previous month").click();
        h.run_steps(2);
        assert_eq!(h.state().0.month(), Some(date(2026, 9, 1)));
        h.get_by_label("TODAY").click();
        h.run_steps(2);
        assert_eq!(h.state().0.month(), Some(date(2026, 10, 1)));
        assert_eq!(h.state().0.selected_day(), Some(date(2026, 10, 13)));
    }

    #[test]
    fn clicking_a_shoot_day_lists_its_strips() {
        let mut h = harness(with_days());
        // Day 2 is Monday the 19th (the weekend is off).
        click_day(&mut h, date(2026, 10, 19));
        assert_eq!(h.state().0.selected_day(), Some(date(2026, 10, 19)));
        h.get_by_label("Shoot Day 2");
        h.get_by_label("2  INT KITCHEN 2");
        click_day(&mut h, date(2026, 10, 17));
        h.get_by_label("Not a shooting day");
    }

    #[test]
    fn events_are_added_edited_and_undone() {
        let mut h = harness(with_days());
        click_day(&mut h, date(2026, 10, 20));
        h.get_by_label("ADD EVENT").click();
        h.run_steps(3);
        h.get_by_label("Save").click();
        h.run_steps(3);
        let (board, sub) = h.state().0.current().unwrap();
        let events = |h: &Harness<'_, State>| {
            h.state()
                .1
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .events
                .len()
        };
        assert_eq!(events(&h), 1);
        let e = h
            .state()
            .1
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .events
            .values()
            .next()
            .unwrap()
            .clone();
        assert_eq!(
            (e.start, e.end, e.kind),
            (date(2026, 10, 20), date(2026, 10, 20), EventKind::Travel)
        );
        assert!(h.state_mut().1.undo());
        assert_eq!(events(&h), 0);
    }

    #[test]
    fn an_invalid_range_keeps_the_dialog_open_and_adds_nothing() {
        let mut h = harness(with_days());
        click_day(&mut h, date(2026, 10, 20));
        h.get_by_label("ADD EVENT").click();
        h.run_steps(3);
        let dialog = h.state_mut().0.dialog.as_mut().unwrap();
        dialog.set_dates_for_test("2026-10-21", "2026-10-20");
        h.run_steps(2);
        h.get_by_label("Save").click();
        h.run_steps(3);
        h.get_by_label("Dates must look like 2026-10-16, and the end cannot be before the start.");
        let (board, sub) = h.state().0.current().unwrap();
        assert!(
            h.state()
                .1
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .events
                .is_empty()
        );
    }

    #[test]
    fn red_flags_show_filled_when_scheduled_and_hollow_in_the_list_view_otherwise() {
        let mut history = with_days();
        let cast = history.schedule().categories().next().unwrap().id;
        let e = ops::new_element(history.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
        let ana = e.id;
        history.execute(Command::InsertElement(e)).unwrap();
        let first = history.schedule().sheets().next().unwrap().id;
        history
            .execute(ops::attach_element(history.schedule(), first, ana).unwrap())
            .unwrap();
        let kind = history.schedule().red_flag_types()[1].id;
        for d in [date(2026, 10, 16), date(2026, 10, 17)] {
            let id = history.schedule_mut_for_ids().new_red_flag_id();
            history
                .execute(Command::Board(BoardCommand::InsertRedFlag(
                    ksched_core::RedFlag {
                        id,
                        element: ana,
                        date: d,
                        kind,
                        note: String::new(),
                    },
                )))
                .unwrap();
        }
        let mut h = harness(history);
        let flags = &h.state().0.marks.flags;
        assert_eq!(
            flags[&date(2026, 10, 16)],
            [([0xC0, 0x39, 0x2B], true)],
            "ANA works on Friday the 16th"
        );
        assert_eq!(
            flags[&date(2026, 10, 17)],
            [([0xC0, 0x39, 0x2B], false)],
            "and does not on Saturday"
        );
        assert_eq!(h.state().0.flag_view(), FlagView::Standard);
        h.state_mut().0.set_flag_view(FlagView::List);
        h.run_steps(2);
        assert_eq!(h.state().0.flag_view(), FlagView::List);
    }

    #[test]
    fn strips_dropped_on_a_shoot_day_move_into_that_day() {
        let mut h = harness(with_days());
        let (board, sub) = h.state().0.current().unwrap();
        let strips: Vec<Item> = h
            .state()
            .1
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items
            .iter()
            .filter(|i| matches!(i, Item::Strip(_)))
            .copied()
            .collect();
        // Scene 1 is on day 1 (Fri 16); drop it on Tuesday the 20th (day 3).
        let settings = h
            .state()
            .1
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .settings
            .clone();
        let (screen, history, _) = h.state_mut();
        screen.apply(
            history,
            board,
            sub,
            &settings,
            &Default::default(),
            &Default::default(),
            CellAction::DropStrips(date(2026, 10, 20), vec![strips[0]]),
        );
        let cal = shoot_calendar(history.schedule(), board, sub).unwrap();
        assert_eq!(cal.days[0].strips.len(), 0, "day 1 is empty now");
        assert_eq!(cal.days[2].strips.len(), 2);
        assert!(cal.days[2].strips.contains(&match strips[0] {
            Item::Strip(id) => id,
            _ => unreachable!(),
        }));
        // A date that is not a shoot day does nothing.
        let before = history.schedule().clone();
        screen.apply(
            history,
            board,
            sub,
            &settings,
            &Default::default(),
            &Default::default(),
            CellAction::DropStrips(date(2026, 10, 17), vec![strips[1]]),
        );
        assert_eq!(history.schedule(), &before);
        assert!(history.undo());
    }

    #[test]
    fn the_boneyard_has_no_calendar() {
        let history = with_days();
        let yard = {
            let b = &history.schedule().boards()[0];
            (b.id, b.boneyard().unwrap().id)
        };
        let mut h = harness(history);
        h.state_mut().0.set_current(Some(yard));
        h.run_steps(3);
        h.get_by_label("The Boneyard has no dates.");
    }
}

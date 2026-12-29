//! The Day-Out-of-Days screen. The rules live in `ksched_engine::dood`; this screen
//! draws the grid (elements by days, or days by elements), sorts it, and edits the per-element
//! rules of the Sub-Board.

mod letters;
mod sort;

use egui::{Align2, Color32, FontId, Frame, Id, Rect, RichText, Sense, Stroke, vec2};
use jiff::civil::{Date, Weekday};
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, CategoryId, DoodRule, ElementId, History, Schedule, SubBoardId,
};
use ksched_engine::conflicts::conflicts;
use ksched_engine::dood::{self, Code, CompanyDay, Dood, DoodRow, SortRule};
use ksched_i18n::{t, tr};
use ksched_ui::widgets::Named as _;
use ksched_ui::{Icon, Tokens, fonts, icons, widgets};

use letters::LettersDialog;
use sort::SortDialog;

const CELL_W: f32 = 38.0;
const ROW_H: f32 = 24.0;
/// The name column and each total column: they stay in place while the days scroll.
const NAME_W: f32 = 190.0;
const TOTAL_W: f32 = 50.0;
/// Three rows of heading: the week, the date, the shoot day.
const WEEK_H: f32 = 20.0;
const DATE_H: f32 = 32.0;
const NUMBER_H: f32 = 20.0;
const HEADER_H: f32 = WEEK_H + DATE_H + NUMBER_H;
/// Days down the side: the date column, the shoot day column and the height of the names.
const DATE_W: f32 = 110.0;
const NUMBER_W: f32 = 44.0;
const NAMES_H: f32 = 120.0;

/// A rules dialog for one element.
struct RuleDialog {
    element: ElementId,
    rule: DoodRule,
}

/// Conflicts and red flags to mark on the grid, by element and date.
#[derive(Default)]
struct Marks {
    key: Option<(u64, BoardId)>,
    conflicts: std::collections::HashSet<(ElementId, Date)>,
    flags: std::collections::HashMap<(ElementId, Date), [u8; 3]>,
}

pub struct DoodScreen {
    marks: Marks,
    board: Option<BoardId>,
    sub: Option<SubBoardId>,
    category: Option<CategoryId>,
    /// Every element that can be booked, not only one category.
    all: bool,
    horizontal: bool,
    /// Empty is scene order. Kept until another Sub-Board or tab is chosen.
    sort: Vec<SortRule>,
    sort_dialog: Option<SortDialog>,
    letters: Option<LettersDialog>,
    week_start: Weekday,
    dialog: Option<RuleDialog>,
    /// The week to scroll to on the next frame.
    scroll: Option<usize>,
    /// The first week in view.
    week: usize,
    last: Option<Dood>,
}

impl Default for DoodScreen {
    fn default() -> Self {
        DoodScreen {
            marks: Marks::default(),
            board: None,
            sub: None,
            category: None,
            horizontal: false,
            all: false,
            sort: Vec::new(),
            sort_dialog: None,
            letters: None,
            week_start: Weekday::Sunday,
            dialog: None,
            scroll: None,
            week: 0,
            last: None,
        }
    }
}

fn category_name(c: &ksched_core::Category) -> String {
    match &c.builtin {
        Some(key) => tr(&format!("categories.{key}")),
        None => c.name.clone(),
    }
}

/// Fill and text colour for a code; blank days show the empty grid.
fn code_colors(tokens: &Tokens, code: Code) -> Option<(Color32, Color32)> {
    Some(match code {
        Code::Work { .. } => (tokens.day_work, tokens.on_day_work),
        Code::Hold => (tokens.day_hold, tokens.on_day_hold),
        Code::Travel
        | Code::Fitting
        | Code::Rehearsal
        | Code::Unavailable
        | Code::Holiday
        | Code::Move => (tokens.day_event, tokens.on_day_event),
        Code::Off => (tokens.pressed, tokens.text_dim),
        Code::Blank => return None,
    })
}

impl DoodScreen {
    pub fn current(&self) -> Option<(BoardId, SubBoardId)> {
        self.board.zip(self.sub)
    }

    pub fn set_current(&mut self, current: Option<(BoardId, SubBoardId)>) {
        if self.sub != current.map(|c| c.1) {
            self.leave();
        }
        self.board = current.map(|c| c.0);
        self.sub = current.map(|c| c.1);
    }

    /// The user went to another tab: the order is not kept.
    pub fn leave(&mut self) {
        self.sort.clear();
        self.sort_dialog = None;
    }

    /// The grid drawn in the last frame.
    pub fn last_grid(&self) -> Option<&Dood> {
        self.last.as_ref()
    }

    /// Whether the grid marks a conflict for this element on this date (for tests).
    pub fn has_conflict_mark(&self, element: ElementId, date: Date) -> bool {
        self.marks.conflicts.contains(&(element, date))
    }

    pub fn has_flag_mark(&self, element: ElementId, date: Date) -> bool {
        self.marks.flags.contains_key(&(element, date))
    }

    fn refresh_marks(&mut self, history: &History, board: BoardId) {
        let key = (history.revision(), board);
        if self.marks.key == Some(key) {
            return;
        }
        let s = history.schedule();
        let mut marks = Marks {
            key: Some(key),
            ..Default::default()
        };
        for c in conflicts(s, board) {
            marks.conflicts.insert((c.element, c.date));
        }
        for f in s.red_flags() {
            let color = s
                .red_flag_type(f.kind)
                .map_or([0xC0, 0x39, 0x2B], |k| k.color);
            marks.flags.insert((f.element, f.date), color);
        }
        self.marks = marks;
    }

    pub fn set_week_start(&mut self, day: Weekday) {
        self.week_start = day;
    }

    pub fn is_horizontal(&self) -> bool {
        self.horizontal
    }

    #[doc(hidden)]
    pub fn open_rules_for_test(&mut self, s: &Schedule, element: ElementId) {
        self.open_rules(s, element);
    }

    fn open_rules(&mut self, s: &Schedule, element: ElementId) {
        if let Some((board, sub)) = self.current() {
            self.dialog = Some(RuleDialog {
                element,
                rule: dood::rule_for(s, board, sub, element),
            });
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        let Some((board, sub)) = self.current() else {
            ui.label(t!("dood_screen.no_sub_board"));
            return;
        };
        let s = history.schedule();
        let Some(sb) = s.board(board).and_then(|b| b.sub_board(sub)) else {
            return;
        };
        if sb.boneyard {
            ui.add_space(20.0);
            ui.label(RichText::new(t!("dood_screen.boneyard_note")).color(tokens.text_dim));
            return;
        }
        if self.category.is_none_or(|c| s.category(c).is_none()) {
            self.category = s.categories().next().map(|c| c.id);
        }
        let Some(category) = self.category else {
            return;
        };

        egui::Panel::top(ui.id().with("dood-bar"))
            .frame(
                Frame::NONE
                    .fill(tokens.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ui, |ui| self.bar(ui, tokens, s));

        self.refresh_marks(history, board);
        let grid = if self.all {
            dood::compute_all(s, board, sub, self.week_start)
        } else {
            dood::compute(s, board, sub, category, self.week_start)
        };
        let mut grid = grid.unwrap_or_default();
        if !self.horizontal {
            dood::sort_rows(s, &mut grid.rows, &self.sort);
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.app_bg))
            .show(ui, |ui| {
                if grid.needs_start_date {
                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.label(
                            RichText::new(t!("dood_screen.needs_start_date")).color(tokens.warning),
                        );
                    });
                } else if grid.rows.is_empty() {
                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.label(RichText::new(t!("dood_screen.no_rows")).color(tokens.text_dim));
                    });
                } else if let Some(element) = {
                    let numbers: std::collections::HashMap<Date, u32> =
                        ksched_engine::shoot_calendar(s, board, sub)
                            .map(|c| {
                                c.days
                                    .iter()
                                    .filter_map(|d| Some((d.date?, d.number)))
                                    .collect()
                            })
                            .unwrap_or_default();
                    self.grid(ui, tokens, s, &grid, &numbers)
                } {
                    self.open_rules(s, element);
                }
            });
        self.last = Some(grid);
        self.rules_dialog(ui.ctx(), tokens, history, board, sub);
        if let Some(mut dialog) = self.sort_dialog.take() {
            match dialog.show(ui.ctx()) {
                sort::Answer::Open => self.sort_dialog = Some(dialog),
                sort::Answer::Cancel => {}
                sort::Answer::Sort(rules) => self.sort = rules,
            }
        }
        if let Some(mut dialog) = self.letters.take()
            && dialog.show(ui.ctx(), tokens, history)
        {
            self.letters = Some(dialog);
        }
    }

    fn bar(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        ui.horizontal_wrapped(|ui| {
            widgets::caption(ui, tokens, &t!("dood_screen.category"));
            let current = match self.category.and_then(|c| s.category(c)) {
                _ if self.all => t!("calendar_screen.all_categories"),
                Some(c) => category_name(c),
                None => String::new(),
            };
            egui::ComboBox::from_id_salt("dood-category")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    let name = t!("calendar_screen.all_categories");
                    if ui.selectable_label(self.all, name).clicked() {
                        self.all = true;
                    }
                    for c in s.all_categories() {
                        let on = !self.all && self.category == Some(c.id);
                        if ui.selectable_label(on, category_name(c)).clicked() {
                            self.all = false;
                            self.category = Some(c.id);
                        }
                    }
                })
                .response
                .named(t!("access.category"));
            ui.separator();
            // The order is for the elements down the side.
            let text = match self.sort.len() {
                0 => t!("dood_screen.sort"),
                n => format!("{} ({n})", t!("dood_screen.sort")),
            };
            if widgets::link_button(ui, tokens, !self.horizontal, &text).clicked() {
                self.sort_dialog = Some(SortDialog::new(&self.sort));
            }
            if widgets::link_button(ui, tokens, true, &t!("dood_screen.letters")).clicked() {
                self.letters = Some(LettersDialog::new(s));
            }
            if widgets::icon_button(ui, Icon::Swap, &t!("dood.switch_view")).clicked() {
                self.horizontal = !self.horizontal;
                self.scroll = Some(self.week);
            }
        });
        let weeks = self.last.as_ref().map_or(0, |g| g.dates.len().div_ceil(7));
        if weeks == 0 {
            return;
        }
        let week = self.week.min(weeks - 1);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let mut to = |ui: &mut egui::Ui, on: bool, icon, name: String, week: usize| {
                if widgets::icon_button_enabled(ui, on, icon, &name).clicked() {
                    self.scroll = Some(week);
                }
            };
            let (back, on) = (week > 0, week + 1 < weeks);
            to(ui, back, Icon::First, t!("dood_screen.first_week"), 0);
            to(
                ui,
                back,
                Icon::Previous,
                t!("dood_screen.previous_week"),
                week.saturating_sub(1),
            );
            let range = self.last.as_ref().map(|g| week_range(&g.dates, week));
            ui.add_sized(
                vec2(190.0, 20.0),
                egui::Label::new(
                    RichText::new(range.unwrap_or_default()).family(fonts::semibold()),
                ),
            );
            to(ui, on, Icon::Next, t!("dood_screen.next_week"), week + 1);
            to(ui, on, Icon::Last, t!("dood_screen.last_week"), weeks - 1);
        });
    }

    /// Draws the grid. Returns the element whose name was clicked.
    fn grid(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        grid: &Dood,
        numbers: &std::collections::HashMap<Date, u32>,
    ) -> Option<ElementId> {
        let (days, rows) = (grid.dates.len() as f32, grid.rows.len() as f32);
        let heads = total_heads(grid);
        let side = NAME_W + heads.len() as f32 * TOTAL_W;
        let (size, week_len) = if self.horizontal {
            (
                vec2(
                    DATE_W + NUMBER_W + rows * CELL_W,
                    NAMES_H + (days + heads.len() as f32) * ROW_H,
                ),
                7.0 * ROW_H,
            )
        } else {
            (
                vec2(side + days * CELL_W, HEADER_H + rows * ROW_H),
                7.0 * CELL_W,
            )
        };
        let mut area = egui::ScrollArea::both().auto_shrink([false, false]);
        if let Some(week) = self.scroll.take() {
            let offset = week as f32 * week_len;
            area = if self.horizontal {
                area.vertical_scroll_offset(offset)
            } else {
                area.horizontal_scroll_offset(offset)
            };
        }
        let mut clicked = None;
        area.show_viewport(ui, |ui, viewport| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let offset = if self.horizontal {
                viewport.min.y
            } else {
                viewport.min.x
            };
            self.week = (offset / week_len).round().max(0.0) as usize;
            let view = GridView {
                tokens,
                s,
                grid,
                numbers,
                heads: &heads,
                origin: rect.min,
                viewport,
                painter: ui.painter().clone(),
            };
            clicked = if self.horizontal {
                self.paint_horizontal(ui, &view)
            } else {
                self.paint_vertical(ui, &view)
            };
        });
        clicked
    }

    /// Elements down the side, days across the top.
    fn paint_vertical(&self, ui: &egui::Ui, v: &GridView) -> Option<ElementId> {
        let (tokens, painter) = (v.tokens, &v.painter);
        let side = NAME_W + v.heads.len() as f32 * TOTAL_W;
        let bottom = HEADER_H + v.grid.rows.len() as f32 * ROW_H;
        let day_x = |c: usize| side + c as f32 * CELL_W;
        let shown = |c: usize| {
            let x = day_x(c);
            x + CELL_W > v.viewport.min.x + side && x < v.viewport.max.x
        };
        let row_y = |r: usize| HEADER_H + r as f32 * ROW_H;
        let row_shown = |r: usize| {
            row_y(r) + ROW_H > v.viewport.min.y + HEADER_H && row_y(r) < v.viewport.max.y
        };
        for (r, row) in v
            .grid
            .rows
            .iter()
            .enumerate()
            .filter(|(r, _)| row_shown(*r))
        {
            if r % 2 == 1 {
                let band = v.rect(side, row_y(r), v.grid.dates.len() as f32 * CELL_W, ROW_H);
                painter.rect_filled(band, 0.0, tokens.row_alt);
            }
            for c in (0..v.grid.dates.len()).filter(|c| shown(*c)) {
                let cell = v.rect(day_x(c), row_y(r), CELL_W, ROW_H);
                self.paint_cell(v, cell, row, c, cell.shrink2(vec2(0.5, 3.0)));
            }
        }
        for c in (0..v.grid.dates.len()).filter(|c| shown(*c)) {
            let x = v.origin.x + day_x(c);
            let line = v.day_line(c, self.week_start);
            painter.vline(x, v.origin.y..=v.origin.y + bottom, line);
        }
        // The heading stays at the top.
        let top = v.viewport.min.y;
        let right = v
            .viewport
            .max
            .x
            .max(side + v.grid.dates.len() as f32 * CELL_W);
        painter.rect_filled(
            v.rect(v.viewport.min.x, top, right - v.viewport.min.x, HEADER_H),
            0.0,
            tokens.band_bg,
        );
        for c in (0..v.grid.dates.len()).filter(|c| shown(*c)) {
            let date = v.grid.dates[c];
            if c % 7 == 0 {
                painter.vline(
                    v.origin.x + day_x(c),
                    v.origin.y + top..=v.origin.y + top + HEADER_H,
                    v.day_line(c, self.week_start),
                );
                v.text(
                    v.rect(day_x(c) + 6.0, top, 7.0 * CELL_W, WEEK_H)
                        .left_center(),
                    Align2::LEFT_CENTER,
                    week_range(&v.grid.dates, c / 7),
                    11.0,
                    tokens.text,
                );
            }
            let cell = v.rect(day_x(c), top + WEEK_H, CELL_W, DATE_H);
            v.text(
                cell.center() - vec2(0.0, 7.0),
                Align2::CENTER_CENTER,
                weekday_short(date.weekday()),
                10.5,
                tokens.text_dim,
            );
            v.text(
                cell.center() + vec2(0.0, 7.0),
                Align2::CENTER_CENTER,
                month_day(date),
                10.5,
                tokens.text,
            );
            v.number(v.rect(day_x(c), top + WEEK_H + DATE_H, CELL_W, NUMBER_H), c);
        }
        // Names and totals stay at the left.
        let left = v.viewport.min.x;
        let mut clicked = None;
        for (r, row) in v
            .grid
            .rows
            .iter()
            .enumerate()
            .filter(|(r, _)| row_shown(*r))
        {
            let whole = v.rect(left, row_y(r), side, ROW_H);
            let visible = whole.with_min_y(whole.top().max(v.origin.y + top + HEADER_H));
            let painter = painter.with_clip_rect(visible.intersect(painter.clip_rect()));
            painter.rect_filled(
                whole,
                0.0,
                if r % 2 == 1 {
                    tokens.row_alt
                } else {
                    tokens.panel_bg
                },
            );
            let mut x = whole.left() + 8.0;
            if self.marks.flags.keys().any(|(e, _)| *e == row.element) {
                let icon =
                    Rect::from_center_size(egui::pos2(x + 6.0, whole.center().y), vec2(13.0, 13.0));
                icons::paint(&painter, icon, Icon::Flag, tokens.danger);
                x += 18.0;
            }
            let name = whole.with_max_x(whole.left() + NAME_W);
            painter
                .with_clip_rect(name.intersect(painter.clip_rect()))
                .text(
                    egui::pos2(x, whole.center().y),
                    Align2::LEFT_CENTER,
                    element_label(v.s, row.element),
                    FontId::proportional(12.5),
                    tokens.text_strong,
                );
            for (i, (_, value)) in v.heads.iter().enumerate() {
                painter.text(
                    egui::pos2(
                        whole.left() + NAME_W + (i as f32 + 0.5) * TOTAL_W,
                        whole.center().y,
                    ),
                    Align2::CENTER_CENTER,
                    value(row).to_string(),
                    FontId::proportional(12.0),
                    tokens.text,
                );
            }
            if visible.height() > 0.0 {
                clicked = self
                    .name_click(ui, v, visible.with_max_x(name.right()), row.element)
                    .or(clicked);
            }
        }
        let corner = v.rect(left, top, side, HEADER_H);
        painter.rect_filled(corner, 0.0, tokens.band_bg);
        for (i, (head, _)) in v.heads.iter().enumerate() {
            v.text(
                corner.left_bottom() + vec2(NAME_W + (i as f32 + 0.5) * TOTAL_W, -11.0),
                Align2::CENTER_CENTER,
                head.clone(),
                11.0,
                tokens.text,
            );
        }
        let edge = Stroke::new(1.0, tokens.field_border);
        painter.vline(corner.right(), corner.top()..=v.origin.y + bottom, edge);
        painter.hline(
            corner.left()..=v.origin.x + right,
            corner.bottom(),
            Stroke::new(1.0, tokens.separator),
        );
        clicked
    }

    /// Days down the side, elements across the top.
    fn paint_horizontal(&self, ui: &egui::Ui, v: &GridView) -> Option<ElementId> {
        let (tokens, painter) = (v.tokens, &v.painter);
        let side = DATE_W + NUMBER_W;
        let days = v.grid.dates.len();
        let width = v
            .viewport
            .max
            .x
            .max(side + v.grid.rows.len() as f32 * CELL_W);
        let row_y = |r: usize| NAMES_H + r as f32 * ROW_H;
        let row_shown =
            |r: usize| row_y(r) + ROW_H > v.viewport.min.y + NAMES_H && row_y(r) < v.viewport.max.y;
        let col_x = |c: usize| side + c as f32 * CELL_W;
        let col_shown =
            |c: usize| col_x(c) + CELL_W > v.viewport.min.x + side && col_x(c) < v.viewport.max.x;
        for r in (0..days).filter(|r| row_shown(*r)) {
            for (c, row) in v
                .grid
                .rows
                .iter()
                .enumerate()
                .filter(|(c, _)| col_shown(*c))
            {
                let cell = v.rect(col_x(c), row_y(r), CELL_W, ROW_H);
                self.paint_cell(v, cell, row, r, cell.shrink2(vec2(2.0, 0.5)));
            }
            painter.hline(
                v.origin.x..=v.origin.x + width,
                v.origin.y + row_y(r),
                v.day_line(r, self.week_start),
            );
        }
        for (i, (_, value)) in v
            .heads
            .iter()
            .enumerate()
            .filter(|(i, _)| row_shown(days + i))
        {
            for (c, row) in v
                .grid
                .rows
                .iter()
                .enumerate()
                .filter(|(c, _)| col_shown(*c))
            {
                v.text(
                    v.rect(col_x(c), row_y(days + i), CELL_W, ROW_H).center(),
                    Align2::CENTER_CENTER,
                    value(row).to_string(),
                    12.0,
                    tokens.text,
                );
            }
        }
        // Dates stay at the left, then names at the top, then the corner over both.
        let (left, top) = (v.viewport.min.x, v.viewport.min.y);
        for r in (0..days + v.heads.len()).filter(|r| row_shown(*r)) {
            let whole = v.rect(left, row_y(r), side, ROW_H);
            painter.rect_filled(whole, 0.0, tokens.band_bg);
            let label = if r < days {
                let date = v.grid.dates[r];
                v.number(v.rect(left + DATE_W, row_y(r), NUMBER_W, ROW_H), r);
                format!("{}  {}", weekday_short(date.weekday()), month_day(date))
            } else {
                v.heads[r - days].0.clone()
            };
            v.text(
                whole.left_center() + vec2(8.0, 0.0),
                Align2::LEFT_CENTER,
                label,
                11.5,
                tokens.text,
            );
        }
        painter.rect_filled(
            v.rect(left, top, width - left, NAMES_H),
            0.0,
            tokens.band_bg,
        );
        let mut clicked = None;
        for (c, row) in v
            .grid
            .rows
            .iter()
            .enumerate()
            .filter(|(c, _)| col_shown(*c))
        {
            let rect = v.rect(col_x(c), top, CELL_W, NAMES_H);
            let galley = painter.layout_no_wrap(
                element_label(v.s, row.element),
                FontId::proportional(12.0),
                tokens.text_strong,
            );
            let pos = egui::pos2(rect.center().x - galley.size().y / 2.0, rect.bottom() - 6.0);
            painter
                .with_clip_rect(rect.intersect(painter.clip_rect()))
                .add(
                    egui::epaint::TextShape::new(pos, galley, tokens.text_strong)
                        .with_angle(-std::f32::consts::FRAC_PI_2),
                );
            let visible = rect.with_min_x(rect.left().max(v.origin.x + left + side));
            clicked = self.name_click(ui, v, visible, row.element).or(clicked);
        }
        let corner = v.rect(left, top, side, NAMES_H);
        painter.rect_filled(corner, 0.0, tokens.band_bg);
        painter.hline(
            corner.left()..=v.origin.x + width,
            corner.bottom(),
            Stroke::new(1.0, tokens.field_border),
        );
        clicked
    }

    /// One day of one element. `bar` is the part that takes the colour of the code.
    fn paint_cell(&self, v: &GridView, cell: Rect, row: &DoodRow, day: usize, bar: Rect) {
        if v.grid.company[day] != CompanyDay::Working {
            v.painter.rect_filled(cell, 0.0, v.tokens.day_off);
        }
        let code = row.codes[day];
        if let Some((fill, ink)) = code_colors(v.tokens, code) {
            v.painter.rect_filled(bar, 0.0, fill);
            let text = code.label(v.s.labels());
            let size = if text.chars().count() > 3 { 9.5 } else { 11.0 };
            v.text(bar.center(), Align2::CENTER_CENTER, text, size, ink);
        }
        self.paint_marks(v, bar, row.element, v.grid.dates[day]);
    }

    /// The name opens the rules; a pencil says so when the pointer is on it.
    fn name_click(
        &self,
        ui: &egui::Ui,
        v: &GridView,
        rect: Rect,
        element: ElementId,
    ) -> Option<ElementId> {
        let resp = ui.interact(rect, Id::new(("dood-name", element)), Sense::click());
        if resp.hovered() {
            let at = Rect::from_min_size(rect.right_top() + vec2(-22.0, 4.0), vec2(16.0, 16.0));
            let painter = ui.painter();
            painter.rect_filled(at.expand(2.0), 3.0, v.tokens.hover);
            icons::paint(painter, at, Icon::Edit, v.tokens.accent_ink);
        }
        let category = v.s.element(element).and_then(|e| v.s.category(e.category));
        let category = category.map(category_name).unwrap_or_default();
        let hint = t!(
            "dood_screen.edit_rules",
            element = element_label(v.s, element)
        );
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, hint.clone())
        });
        let resp = resp.on_hover_text(format!("{hint}\n{category}"));
        resp.clicked().then_some(element)
    }

    /// A red triangle (in the flag's colour) in a corner for a red flag, an amber one for a
    /// conflict.
    fn paint_marks(&self, v: &GridView, rect: Rect, element: ElementId, date: Date) {
        let painter = &v.painter;
        if let Some(c) = self.marks.flags.get(&(element, date)) {
            let o = rect.left_top();
            painter.add(egui::Shape::convex_polygon(
                vec![o, o + vec2(9.0, 0.0), o + vec2(0.0, 9.0)],
                Color32::from_rgb(c[0], c[1], c[2]),
                Stroke::NONE,
            ));
        }
        if self.marks.conflicts.contains(&(element, date)) {
            let o = rect.right_top();
            painter.add(egui::Shape::convex_polygon(
                vec![o, o - vec2(9.0, 0.0), o + vec2(0.0, 9.0)],
                v.tokens.warning,
                Stroke::NONE,
            ));
        }
    }

    fn rules_dialog(
        &mut self,
        ctx: &egui::Context,
        tokens: &Tokens,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
    ) {
        let Some(dialog) = self.dialog.as_mut() else {
            return;
        };
        let name = history
            .schedule()
            .element(dialog.element)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let mut answer = None;
        egui::Window::new(t!("dood_screen.rules_title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(RichText::new(name).family(fonts::semibold()));
                ui.checkbox(&mut dialog.rule.allow_hold, t!("elements.allow_hold_days"));
                ui.add_enabled_ui(dialog.rule.allow_hold, |ui| {
                    ui.checkbox(
                        &mut dialog.rule.allow_drop,
                        t!("elements.allow_drop_pickup"),
                    );
                    ui.horizontal(|ui| {
                        ui.label(t!("elements.min_days_between_drop_pickup"));
                        ui.add(egui::DragValue::new(&mut dialog.rule.min_days).range(0..=365))
                            .named(t!("elements.min_days_between_drop_pickup"));
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if widgets::primary_button(ui, tokens, t!("board_screen.apply")).clicked() {
                        answer = Some(Some(true));
                    }
                    if ui.button(t!("dood_screen.use_defaults")).clicked() {
                        answer = Some(None);
                    }
                    if ui.button(t!("common.cancel")).clicked() {
                        answer = Some(Some(false));
                    }
                });
            });
        let Some(answer) = answer else { return };
        let (element, mut rule) = (dialog.element, dialog.rule);
        rule.allow_drop &= rule.allow_hold;
        match answer {
            Some(true) => {
                let _ = history.execute(Command::Board(BoardCommand::SetDoodRule {
                    board,
                    sub,
                    element,
                    rule: Some(rule),
                }));
            }
            None => {
                let _ = history.execute(Command::Board(BoardCommand::SetDoodRule {
                    board,
                    sub,
                    element,
                    rule: None,
                }));
            }
            Some(false) => {}
        }
        self.dialog = None;
    }
}

type TotalHead = (String, fn(&DoodRow) -> u32);

/// The total columns. Travel and Fitting only show when somebody has them.
fn total_heads(grid: &Dood) -> Vec<TotalHead> {
    let mut heads: Vec<TotalHead> = vec![
        (t!("dood.worked"), |r| r.tally.worked),
        (t!("dood.held"), |r| r.tally.held),
        (t!("dood_screen.total"), |r| r.tally.worked + r.tally.held),
    ];
    if grid.rows.iter().any(|r| r.tally.travel > 0) {
        heads.push((t!("dood_screen.travel"), |r| r.tally.travel));
    }
    if grid.rows.iter().any(|r| r.tally.fitting > 0) {
        heads.push((t!("dood_screen.fitting"), |r| r.tally.fitting));
    }
    heads
}

/// What the painters of the grid share. Positions are in the grid, before scrolling.
struct GridView<'a> {
    tokens: &'a Tokens,
    s: &'a Schedule,
    grid: &'a Dood,
    numbers: &'a std::collections::HashMap<Date, u32>,
    heads: &'a [TotalHead],
    origin: egui::Pos2,
    viewport: Rect,
    painter: egui::Painter,
}

impl GridView<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.origin + vec2(x, y), vec2(w, h))
    }

    fn text(&self, at: egui::Pos2, anchor: Align2, text: String, size: f32, color: Color32) {
        self.painter
            .text(at, anchor, text, FontId::proportional(size), color);
    }

    /// Weeks are split by a stronger line than days.
    fn day_line(&self, day: usize, week_start: Weekday) -> Stroke {
        if self.grid.dates[day].weekday() == week_start {
            Stroke::new(1.5, self.tokens.field_border)
        } else {
            Stroke::new(1.0, self.tokens.separator)
        }
    }

    /// The shoot day number of a date, or that it is off.
    fn number(&self, rect: Rect, day: usize) {
        let text = match self.numbers.get(&self.grid.dates[day]) {
            Some(n) => n.to_string(),
            None if self.grid.company[day] == CompanyDay::Off => t!("dood_screen.off"),
            None => String::new(),
        };
        let (fill, ink) = if self.numbers.contains_key(&self.grid.dates[day]) {
            (self.tokens.day_work, self.tokens.on_day_work)
        } else {
            (self.tokens.day_off, self.tokens.text_dim)
        };
        self.painter.rect_filled(rect.shrink(0.5), 0.0, fill);
        self.painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(10.5, fonts::semibold()),
            ink,
        );
    }
}

fn element_label(s: &Schedule, id: ElementId) -> String {
    match s.element(id) {
        Some(e) if e.board_id.is_empty() => e.name.clone(),
        Some(e) => format!("{}  {}", e.board_id, e.name),
        None => String::new(),
    }
}

fn short(text: String) -> String {
    text.chars().take(3).collect()
}

fn month_day(d: Date) -> String {
    format!(
        "{} {}",
        short(tr(&format!("months.m{}", d.month()))),
        d.day()
    )
}

/// `Mar 1 - Mar 7, 2027`.
fn week_range(dates: &[Date], week: usize) -> String {
    match dates
        .chunks(7)
        .nth(week)
        .and_then(|w| w.first().zip(w.last()))
    {
        Some((a, b)) => format!("{} - {}, {}", month_day(*a), month_day(*b), b.year()),
        None => String::new(),
    }
}

fn weekday_short(w: Weekday) -> String {
    ksched_i18n::tr(&format!(
        "weekdays.{}",
        match w {
            Weekday::Monday => "mon",
            Weekday::Tuesday => "tue",
            Weekday::Wednesday => "wed",
            Weekday::Thursday => "thu",
            Weekday::Friday => "fri",
            Weekday::Saturday => "sat",
            Weekday::Sunday => "sun",
        }
    ))
}

/// A convenience for callers that want the date range of a grid.
pub fn date_range(grid: &Dood) -> Option<(Date, Date)> {
    Some((*grid.dates.first()?, *grid.dates.last()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use jiff::civil::date;
    use ksched_core::{DayBreak, Sheet, SubBoardSettings, ops};

    type State = (DoodScreen, History, bool);

    fn harness(history: History) -> Harness<'static, State> {
        let tokens = Tokens::dark();
        let mut screen = DoodScreen::default();
        screen.set_current(
            history
                .schedule()
                .boards()
                .first()
                .map(|b| (b.id, b.sub_boards[0].id)),
        );
        let mut h = Harness::builder()
            .with_size(vec2(1400.0, 800.0))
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

    /// ANA works on days 1 and 3 (Fri 16 and Tue 20 Oct 2026); BEN on day 2.
    fn schedule(start: Option<Date>) -> History {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let cast = h.schedule().categories().next().unwrap().id;
        let mut ids = Vec::new();
        for name in ["ANA", "BEN"] {
            let e = ops::new_element(h.schedule_mut_for_ids(), cast, name, None).unwrap();
            ids.push(e.id);
            h.execute(Command::InsertElement(e)).unwrap();
        }
        h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
            board,
            id: sub,
            settings: SubBoardSettings {
                start_date: start,
                ..Default::default()
            },
        }))
        .unwrap();
        for cast_on_day in [vec![ids[0]], vec![ids[1]], vec![ids[0]]] {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let last = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .last()
                .copied();
            let cmd = ops::add_sheet(
                h.schedule(),
                Sheet {
                    id,
                    elements: cast_on_day.into_iter().map(Into::into).collect(),
                    ..Default::default()
                },
                board,
                sub,
                last,
            )
            .unwrap();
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

    #[test]
    fn the_grid_is_computed_for_the_selected_category() {
        let h = harness(schedule(Some(date(2026, 10, 16))));
        let grid = h.state().0.last_grid().unwrap();
        assert_eq!(grid.rows.len(), 2);
        assert_eq!(grid.dates.len() % 7, 0);
        let ana = grid
            .rows
            .iter()
            .find(|r| h.state().1.schedule().element(r.element).unwrap().name == "ANA")
            .unwrap();
        assert_eq!(ana.tally.worked, 2);
        assert_eq!(ana.tally.first, Some(date(2026, 10, 16)));
        assert_eq!(ana.tally.last, Some(date(2026, 10, 20)));
    }

    #[test]
    fn it_asks_for_a_start_date() {
        let h = harness(schedule(None));
        h.get_by_label(
            "Set a start date on this Sub-Board (Calendar tab) to see the Day-Out-of-Days.",
        );
    }

    #[test]
    fn switch_view_toggles_the_orientation() {
        let mut h = harness(schedule(Some(date(2026, 10, 16))));
        assert!(!h.state().0.is_horizontal());
        h.get_by_label("Switch view").click();
        h.run_steps(3);
        assert!(h.state().0.is_horizontal());
        h.get_by_label("Switch view").click();
        h.run_steps(3);
        assert!(!h.state().0.is_horizontal());
    }

    #[test]
    fn rules_turn_on_holds_and_drops_and_one_undo_removes_them() {
        let mut h = harness(schedule(Some(date(2026, 10, 16))));
        let ana = h
            .state()
            .1
            .schedule()
            .elements()
            .find(|e| e.name == "ANA")
            .unwrap()
            .id;
        let (board, sub) = h.state().0.current().unwrap();
        assert_eq!(
            h.state()
                .0
                .last_grid()
                .unwrap()
                .rows
                .iter()
                .map(|r| r.tally.held)
                .sum::<u32>(),
            0
        );

        let schedule = h.state().1.schedule().clone();
        h.state_mut().0.open_rules_for_test(&schedule, ana);
        h.run_steps(3);
        h.get_by_label("Allow Hold Days").click();
        h.run_steps(3);
        h.get_by_label("Apply").click();
        h.run_steps(4);
        let rule = h
            .state()
            .1
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .dood_rules[&ana];
        assert!(rule.allow_hold && !rule.allow_drop);
        // Fri 16 and Tue 20: Mon 19 is a working day in between, so it is a hold.
        let row = h
            .state()
            .0
            .last_grid()
            .unwrap()
            .rows
            .iter()
            .find(|r| r.element == ana)
            .unwrap();
        assert_eq!(row.tally.held, 1);
        assert!(h.state_mut().1.undo());
        h.run_steps(3);
        assert!(
            h.state()
                .1
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .dood_rules
                .is_empty()
        );
    }

    fn names(h: &Harness<'_, State>) -> Vec<String> {
        let (screen, history, _) = h.state();
        let rows = screen.last_grid().unwrap().rows.iter();
        rows.map(|r| history.schedule().element(r.element).unwrap().name.clone())
            .collect()
    }

    #[test]
    fn the_order_is_chosen_in_a_dialog_and_forgotten_on_leaving() {
        let mut h = harness(schedule(Some(date(2026, 10, 16))));
        assert_eq!(names(&h), ["ANA", "BEN"], "scene order");
        h.get_by_label("SORT").click();
        h.run_steps(3);
        h.state_mut().0.sort_dialog.as_mut().unwrap().rules =
            vec![SortRule::down(dood::SortField::Name)];
        h.run_steps(3);
        h.get_all_by_label("Sort").last().unwrap().click();
        h.run_steps(3);
        assert_eq!(names(&h), ["BEN", "ANA"]);
        h.get_by_label("SORT (1)");
        // The other way round keeps scene order.
        h.get_by_label("Switch view").click();
        h.run_steps(3);
        assert_eq!(names(&h), ["ANA", "BEN"]);
        h.get_by_label("Switch view").click();
        h.state_mut().0.leave();
        h.run_steps(3);
        assert_eq!(names(&h), ["ANA", "BEN"]);
    }

    #[test]
    fn all_elements_are_shown_together() {
        let mut history = schedule(Some(date(2026, 10, 16)));
        let mut sheet = history.schedule().sheets().next().unwrap().clone();
        sheet.location = "Stage 1".into();
        history.execute(Command::UpdateSheet(sheet)).unwrap();
        let mut h = harness(history);
        h.state_mut().0.all = true;
        h.run_steps(3);
        assert_eq!(names(&h), ["ANA", "BEN", "Stage 1"]);
    }

    #[test]
    fn the_letters_of_the_codes_can_be_changed() {
        let mut h = harness(schedule(Some(date(2026, 10, 16))));
        h.get_by_label("CODES").click();
        h.run_steps(3);
        h.state_mut()
            .0
            .letters
            .as_mut()
            .unwrap()
            .set_for_test("W", "X");
        h.run_steps(2);
        h.get_by_label("Save & Close").click();
        h.run_steps(3);
        assert_eq!(h.state().1.schedule().labels().dood_code("W"), "X");
        assert!(h.state().0.letters.is_none());
        assert!(h.state_mut().1.undo(), "one step");
        assert_eq!(h.state().1.schedule().labels().dood_code("W"), "W");
    }

    #[test]
    fn red_flags_are_marked_on_the_grid() {
        let mut history = schedule(Some(date(2026, 10, 16)));
        let ana = history
            .schedule()
            .elements()
            .find(|e| e.name == "ANA")
            .unwrap()
            .id;
        let kind = history.schedule().red_flag_types()[1].id;
        let id = history.schedule_mut_for_ids().new_red_flag_id();
        history
            .execute(Command::Board(BoardCommand::InsertRedFlag(
                ksched_core::RedFlag {
                    id,
                    element: ana,
                    date: date(2026, 10, 16),
                    kind,
                    note: String::new(),
                },
            )))
            .unwrap();
        let h = harness(history);
        assert!(h.state().0.has_flag_mark(ana, date(2026, 10, 16)));
        assert!(!h.state().0.has_flag_mark(ana, date(2026, 10, 17)));
        assert!(!h.state().0.has_conflict_mark(ana, date(2026, 10, 16)));
    }

    #[test]
    fn use_defaults_removes_the_override() {
        let mut h = harness(schedule(Some(date(2026, 10, 16))));
        let ana = h
            .state()
            .1
            .schedule()
            .elements()
            .find(|e| e.name == "ANA")
            .unwrap()
            .id;
        let (board, sub) = h.state().0.current().unwrap();
        h.state_mut()
            .1
            .execute(Command::Board(BoardCommand::SetDoodRule {
                board,
                sub,
                element: ana,
                rule: Some(DoodRule {
                    allow_hold: true,
                    allow_drop: false,
                    min_days: 0,
                }),
            }))
            .unwrap();
        let schedule = h.state().1.schedule().clone();
        h.state_mut().0.open_rules_for_test(&schedule, ana);
        h.run_steps(3);
        h.get_by_label("Use defaults").click();
        h.run_steps(3);
        assert!(
            h.state()
                .1
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .dood_rules
                .is_empty()
        );
    }
}

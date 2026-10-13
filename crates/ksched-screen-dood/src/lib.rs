//! The Day-Out-of-Days screen (plan M4). The rules live in `ksched_engine::dood`; this screen
//! draws the grid (elements by days, or days by elements), sorts it, and edits the per-element
//! rules of the Sub-Board.

use egui::{Align2, Color32, FontId, Frame, Id, Rect, RichText, Sense, Stroke, vec2};
use jiff::civil::{Date, Weekday};
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, CategoryId, DoodRule, ElementId, History, Schedule, SubBoardId,
};
use ksched_engine::conflicts::conflicts;
use ksched_engine::dood::{self, Code, Dood, SortRule};
use ksched_i18n::{t, tr};
use ksched_ui::{Tokens, fonts};

const CELL_W: f32 = 28.0;
const ROW_H: f32 = 22.0;
const NAME_W: f32 = 210.0;
const TOTAL_W: f32 = 52.0;
const HEADER_H: f32 = 54.0;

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
    horizontal: bool,
    sort: [Option<SortRule>; 4],
    week_start: Weekday,
    dialog: Option<RuleDialog>,
    scroll: Option<Scroll>,
    last: Option<Dood>,
}

#[derive(Clone, Copy)]
enum Scroll {
    First,
    Last,
}

impl Default for DoodScreen {
    fn default() -> Self {
        DoodScreen {
            marks: Marks::default(),
            board: None,
            sub: None,
            category: None,
            horizontal: false,
            sort: [Some(SortRule::BoardId), Some(SortRule::Name), None, None],
            week_start: Weekday::Sunday,
            dialog: None,
            scroll: None,
            last: None,
        }
    }
}

fn rule_name(r: SortRule) -> String {
    match r {
        SortRule::BoardId => t!("dood_screen.sort_board_id"),
        SortRule::Name => t!("dood_screen.sort_name"),
        SortRule::FirstDay => t!("dood_screen.sort_first"),
        SortRule::LastDay => t!("dood_screen.sort_last"),
        SortRule::WorkedDays => t!("dood_screen.sort_worked"),
        SortRule::HeldDays => t!("dood_screen.sort_held"),
    }
}

fn category_name(c: &ksched_core::Category) -> String {
    match &c.builtin {
        Some(key) => tr(&format!("categories.{key}")),
        None => c.name.clone(),
    }
}

fn faded(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Fill and text colour for a code.
fn code_colors(tokens: &Tokens, code: Code, company_off: bool) -> (Color32, Color32) {
    match code {
        Code::Work { .. } => (faded(tokens.success, 190), Color32::WHITE),
        Code::Hold => (faded(tokens.warning, 170), Color32::BLACK),
        Code::Travel | Code::Fitting | Code::Rehearsal => {
            (faded(tokens.accent, 200), tokens.on_accent)
        }
        Code::Unavailable => (faded(tokens.danger, 170), Color32::WHITE),
        Code::Holiday | Code::Move => (tokens.pressed, tokens.text),
        Code::Off => (tokens.pressed, tokens.text_faint),
        Code::Blank => (
            if company_off {
                tokens.pressed
            } else {
                tokens.panel_bg
            },
            tokens.text_dim,
        ),
    }
}

impl DoodScreen {
    pub fn current(&self) -> Option<(BoardId, SubBoardId)> {
        self.board.zip(self.sub)
    }

    pub fn set_current(&mut self, current: Option<(BoardId, SubBoardId)>) {
        self.board = current.map(|c| c.0);
        self.sub = current.map(|c| c.1);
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
            .show(ui, |ui| self.bar(ui, s));

        self.refresh_marks(history, board);
        let mut grid = dood::compute(s, board, sub, category, self.week_start).unwrap_or_default();
        let rules: Vec<SortRule> = self.sort.iter().flatten().copied().collect();
        dood::sort_rows(s, &mut grid.rows, &rules);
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
                } else if let Some(element) = self.grid(ui, tokens, s, &grid) {
                    self.open_rules(s, element);
                }
            });
        self.last = Some(grid);
        self.rules_dialog(ui.ctx(), history, board, sub);
    }

    fn bar(&mut self, ui: &mut egui::Ui, s: &Schedule) {
        ui.horizontal_wrapped(|ui| {
            ui.label(t!("dood_screen.category"));
            let current = self
                .category
                .and_then(|c| s.category(c))
                .map(category_name)
                .unwrap_or_default();
            egui::ComboBox::from_id_salt("dood-category")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for c in s.categories() {
                        if ui
                            .selectable_label(self.category == Some(c.id), category_name(c))
                            .clicked()
                        {
                            self.category = Some(c.id);
                        }
                    }
                });
            if ui.button(t!("dood.switch_view")).clicked() {
                self.horizontal = !self.horizontal;
            }
            ui.separator();
            ui.label(t!("dood_screen.sort_by"));
            for (i, slot) in self.sort.iter_mut().enumerate() {
                egui::ComboBox::from_id_salt(("dood-sort", i))
                    .width(96.0)
                    .selected_text(slot.map_or_else(|| "-".to_string(), rule_name))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(slot, None, "-");
                        for r in SortRule::ALL {
                            ui.selectable_value(slot, Some(r), rule_name(r));
                        }
                    });
            }
            ui.separator();
            if ui
                .button("⏮")
                .on_hover_text(t!("dood_screen.first_week"))
                .clicked()
            {
                self.scroll = Some(Scroll::First);
            }
            if ui
                .button("⏭")
                .on_hover_text(t!("dood_screen.last_week"))
                .clicked()
            {
                self.scroll = Some(Scroll::Last);
            }
        });
    }

    /// Draws the grid. Returns the element whose name was clicked.
    fn grid(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        grid: &Dood,
    ) -> Option<ElementId> {
        let (days, rows) = (grid.dates.len(), grid.rows.len());
        let horizontal = self.horizontal;
        let (width, height) = if horizontal {
            (
                NAME_W.min(120.0) + rows as f32 * CELL_W + 2.0 * CELL_W,
                HEADER_H + 100.0 + days as f32 * ROW_H,
            )
        } else {
            (
                NAME_W + days as f32 * CELL_W + 4.0 * TOTAL_W,
                HEADER_H + rows as f32 * ROW_H,
            )
        };
        let scroll = self.scroll.take();
        let mut clicked = None;
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                let painter = ui.painter_at(area.intersect(ui.clip_rect()));
                let at = |x: f32, y: f32| area.min + vec2(x, y);
                let faint = Stroke::new(1.0, tokens.separator);
                let strong = Stroke::new(2.0, tokens.text_faint);
                if let Some(which) = scroll {
                    let (x, y) = if horizontal {
                        (
                            0.0,
                            match which {
                                Scroll::First => 0.0,
                                Scroll::Last => height,
                            },
                        )
                    } else {
                        (
                            match which {
                                Scroll::First => 0.0,
                                Scroll::Last => width,
                            },
                            0.0,
                        )
                    };
                    ui.scroll_to_rect(
                        Rect::from_min_size(at(x, y), vec2(10.0, 10.0)),
                        Some(match which {
                            Scroll::First => egui::Align::Min,
                            Scroll::Last => egui::Align::Max,
                        }),
                    );
                }
                if horizontal {
                    clicked = self.paint_horizontal(
                        ui, tokens, s, grid, area, viewport, &painter, faint, strong,
                    );
                } else {
                    clicked = self.paint_vertical(
                        ui, tokens, s, grid, area, viewport, &painter, faint, strong,
                    );
                }
            });
        clicked
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_vertical(
        &self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        grid: &Dood,
        area: Rect,
        viewport: Rect,
        painter: &egui::Painter,
        faint: Stroke,
        strong: Stroke,
    ) -> Option<ElementId> {
        let days = grid.dates.len();
        let at = |x: f32, y: f32| area.min + vec2(x, y);
        // Header: month at the start of each week, day of month, weekday letter.
        for (c, date) in grid.dates.iter().enumerate() {
            let x = NAME_W + c as f32 * CELL_W;
            if x + CELL_W < viewport.min.x + NAME_W || x > viewport.max.x {
                continue;
            }
            if date.weekday() == self.week_start {
                painter.text(
                    at(x + 3.0, 4.0),
                    Align2::LEFT_TOP,
                    format!(
                        "{} {}",
                        ksched_i18n::tr(&format!("months.m{}", date.month()))
                            .chars()
                            .take(3)
                            .collect::<String>(),
                        date.day()
                    ),
                    FontId::proportional(10.5),
                    tokens.text_dim,
                );
                painter.vline(area.min.x + x, area.min.y + 2.0..=area.max.y, strong);
            }
            painter.text(
                at(x + CELL_W / 2.0, 28.0),
                Align2::CENTER_CENTER,
                date.day().to_string(),
                FontId::proportional(11.0),
                tokens.text,
            );
            painter.text(
                at(x + CELL_W / 2.0, 44.0),
                Align2::CENTER_CENTER,
                weekday_letter(date.weekday()),
                FontId::proportional(10.0),
                tokens.text_faint,
            );
        }
        let total_x = NAME_W + days as f32 * CELL_W;
        for (i, head) in [
            t!("dood.worked"),
            t!("dood.held"),
            t!("dood_screen.travel"),
            t!("dood_screen.fitting"),
        ]
        .iter()
        .enumerate()
        {
            painter.text(
                at(total_x + TOTAL_W * (i as f32 + 0.5), 40.0),
                Align2::CENTER_CENTER,
                head,
                FontId::proportional(10.5),
                tokens.text_dim,
            );
        }
        let mut clicked = None;
        for (r, row) in grid.rows.iter().enumerate() {
            let y = HEADER_H + r as f32 * ROW_H;
            if y + ROW_H < viewport.min.y || y > viewport.max.y {
                continue;
            }
            for (c, code) in row.codes.iter().enumerate() {
                let x = NAME_W + c as f32 * CELL_W;
                if x + CELL_W < viewport.min.x || x > viewport.max.x {
                    continue;
                }
                let rect = Rect::from_min_size(at(x, y), vec2(CELL_W, ROW_H));
                let (fill, ink) = code_colors(
                    tokens,
                    *code,
                    matches!(grid.company[c], dood::CompanyDay::Off),
                );
                painter.rect_filled(rect.shrink(0.5), 0.0, fill);
                self.paint_marks(painter, rect, row.element, grid.dates[c]);
                let text = code.text();
                let size = if text.len() > 2 { 9.0 } else { 11.0 };
                if !text.is_empty() {
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(size),
                        ink,
                    );
                }
            }
            painter.hline(area.min.x..=area.max.x, area.min.y + y + ROW_H, faint);
            for (i, v) in [
                row.tally.worked,
                row.tally.held,
                row.tally.travel,
                row.tally.fitting,
            ]
            .iter()
            .enumerate()
            {
                painter.text(
                    at(total_x + TOTAL_W * (i as f32 + 0.5), y + ROW_H / 2.0),
                    Align2::CENTER_CENTER,
                    v.to_string(),
                    FontId::monospace(12.0),
                    tokens.text,
                );
            }
            // Sticky name column: follows the horizontal scroll.
            let name_rect = Rect::from_min_size(at(viewport.min.x, y), vec2(NAME_W, ROW_H));
            painter.rect_filled(name_rect, 0.0, tokens.panel_bg);
            let element = s.element(row.element);
            let label = element
                .map(|e| {
                    if e.board_id.is_empty() {
                        e.name.clone()
                    } else {
                        format!("{}  {}", e.board_id, e.name)
                    }
                })
                .unwrap_or_default();
            painter.text(
                name_rect.left_center() + vec2(8.0, 0.0),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.5),
                tokens.text_strong,
            );
            let resp = ui.interact(
                name_rect,
                Id::new(("dood-name", row.element)),
                Sense::click(),
            );
            if resp.clicked() {
                clicked = Some(row.element);
            }
            resp.on_hover_text(t!("dood_screen.rules_title"));
        }
        clicked
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_horizontal(
        &self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        grid: &Dood,
        area: Rect,
        viewport: Rect,
        painter: &egui::Painter,
        faint: Stroke,
        strong: Stroke,
    ) -> Option<ElementId> {
        let date_w = 120.0;
        let head_h = 100.0;
        let at = |x: f32, y: f32| area.min + vec2(x, y);
        let mut clicked = None;
        // Element names run up the columns.
        for (c, row) in grid.rows.iter().enumerate() {
            let x = date_w + c as f32 * CELL_W;
            let rect = Rect::from_min_size(at(x, 0.0), vec2(CELL_W, head_h));
            let label = s
                .element(row.element)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            let galley =
                painter.layout_no_wrap(label, FontId::proportional(12.0), tokens.text_strong);
            let pos = at(x + CELL_W / 2.0 - galley.size().y / 2.0, head_h - 4.0);
            painter.add(
                egui::epaint::TextShape::new(pos, galley, tokens.text_strong)
                    .with_angle(-std::f32::consts::FRAC_PI_2),
            );
            let resp = ui.interact(rect, Id::new(("dood-col", row.element)), Sense::click());
            if resp.clicked() {
                clicked = Some(row.element);
            }
            resp.on_hover_text(t!("dood_screen.rules_title"));
        }
        let total_x = date_w + grid.rows.len() as f32 * CELL_W;
        painter.text(
            at(total_x + CELL_W / 2.0, head_h - 10.0),
            Align2::CENTER_CENTER,
            "Σ",
            FontId::proportional(13.0),
            tokens.text_dim,
        );
        for (r, date) in grid.dates.iter().enumerate() {
            let y = head_h + r as f32 * ROW_H;
            if y + ROW_H < viewport.min.y || y > viewport.max.y {
                continue;
            }
            for (c, row) in grid.rows.iter().enumerate() {
                let x = date_w + c as f32 * CELL_W;
                if x + CELL_W < viewport.min.x || x > viewport.max.x {
                    continue;
                }
                let rect = Rect::from_min_size(at(x, y), vec2(CELL_W, ROW_H));
                let code = row.codes[r];
                let (fill, ink) = code_colors(
                    tokens,
                    code,
                    matches!(grid.company[r], dood::CompanyDay::Off),
                );
                painter.rect_filled(rect.shrink(0.5), 0.0, fill);
                self.paint_marks(painter, rect, row.element, grid.dates[r]);
                let text = code.text();
                let size = if text.len() > 2 { 9.0 } else { 11.0 };
                if !text.is_empty() {
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(size),
                        ink,
                    );
                }
            }
            if date.weekday() == self.week_start {
                painter.hline(area.min.x..=area.max.x, area.min.y + y, strong);
            } else {
                painter.hline(area.min.x..=area.max.x, area.min.y + y, faint);
            }
            let label_rect = Rect::from_min_size(at(viewport.min.x, y), vec2(date_w, ROW_H));
            painter.rect_filled(label_rect, 0.0, tokens.panel_bg);
            painter.text(
                label_rect.left_center() + vec2(8.0, 0.0),
                Align2::LEFT_CENTER,
                format!("{} {}", weekday_letter(date.weekday()), date),
                FontId::proportional(11.5),
                tokens.text,
            );
        }
        // Totals per element under the grid.
        let base = head_h + grid.dates.len() as f32 * ROW_H;
        for (c, row) in grid.rows.iter().enumerate() {
            let x = date_w + c as f32 * CELL_W + CELL_W / 2.0;
            painter.text(
                at(x, base + 12.0),
                Align2::CENTER_CENTER,
                row.tally.worked.to_string(),
                FontId::monospace(11.0),
                tokens.text,
            );
            painter.text(
                at(x, base + 30.0),
                Align2::CENTER_CENTER,
                row.tally.held.to_string(),
                FontId::monospace(11.0),
                tokens.warning,
            );
        }
        painter.text(
            at(viewport.min.x + 8.0, base + 12.0),
            Align2::LEFT_CENTER,
            t!("dood.worked"),
            FontId::proportional(11.0),
            tokens.text_dim,
        );
        painter.text(
            at(viewport.min.x + 8.0, base + 30.0),
            Align2::LEFT_CENTER,
            t!("dood.held"),
            FontId::proportional(11.0),
            tokens.text_dim,
        );
        clicked
    }

    /// A red triangle (in the flag's colour) in a corner for a red flag, an amber one for a
    /// conflict.
    fn paint_marks(&self, painter: &egui::Painter, rect: Rect, element: ElementId, date: Date) {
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
                Color32::from_rgb(0xF0, 0xA9, 0x3B),
                Stroke::NONE,
            ));
        }
    }

    fn rules_dialog(
        &mut self,
        ctx: &egui::Context,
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
                        ui.add(egui::DragValue::new(&mut dialog.rule.min_days).range(0..=365));
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(t!("board_screen.apply")).clicked() {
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

fn weekday_letter(w: Weekday) -> String {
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
    .chars()
    .take(1)
    .collect()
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
                    elements: cast_on_day,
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

//! The month grid: what each day shows, and what can be done on it.

use std::collections::{BTreeMap, HashMap};

use egui::{Align2, Color32, DragAndDrop, FontId, Id, Pos2, Rect, Sense, Stroke, pos2, vec2};
use jiff::civil::{Date, Weekday};
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, Event, EventId, History, Item, Schedule, StripDrag, SubBoard,
    SubBoardId, SubBoardSettings, ops,
};
use ksched_engine::{DayInfo, shoot_calendar};
use ksched_i18n::t;
use ksched_layout::{
    ResolvedStrip, default_calendar_strip, draw, minutes_text, resolve_calendar_strip,
};
use ksched_ui::month::{month_grid, weekday_name};
use ksched_ui::{Icon, Tokens, fonts, icons};

use crate::event_dialog::EventDialog;
use crate::{CalendarScreen, WEEK_MONDAY_FIRST, event_kind_name, rgb};

/// The black bar of a shoot day, one line under it, and an event.
const BAR_H: f32 = 17.0;
const LINE_H: f32 = 14.0;
const EVENT_H: f32 = 16.0;
const HEADER_H: f32 = 24.0;
/// The events a day names; the rest are only counted.
const MAX_EVENTS: usize = 3;

/// Where things are in the last frame.
#[derive(Default)]
pub struct Drawn {
    pub days: HashMap<Date, Rect>,
    pub items: HashMap<Item, Rect>,
    pub events: Vec<(Date, Rect)>,
    /// The flags shown, and whether they are filled.
    pub flags: Vec<(Date, bool)>,
}

/// An event being dragged, by one of its days.
#[derive(Clone, Copy, Debug)]
struct EventDrag {
    id: EventId,
    from: Date,
}

/// A strip or Banner on a day.
struct Line {
    item: Item,
    /// `None` for a Banner.
    strip: Option<ResolvedStrip>,
    height: f32,
}

/// What a day holds, after the filter.
struct Day<'a> {
    date: Date,
    info: Option<&'a DayInfo>,
    lines: Vec<Line>,
    events: Vec<&'a Event>,
    /// Colour, and whether it is filled.
    flags: Vec<([u8; 3], bool)>,
}

enum Action {
    Select(Date),
    /// A strip was clicked; with Command it joins those chosen.
    Pick(Date, Item, bool),
    AddEvent(Date),
    EditEvent(EventId),
    MoveEvent(EventDrag, Date),
    AddFlag(Date),
    DropStrips(Date, Vec<Item>),
    SetStart(Date),
    MakeWorking(Date),
    ToggleOff(Date),
    ToggleHoliday(Date),
    ToggleMove(Date),
}

fn bytes(c: Color32) -> [u8; 3] {
    [c.r(), c.g(), c.b()]
}

/// The background and text of a strip on a day.
pub fn strip_colors(tokens: &Tokens) -> ([u8; 3], [u8; 3]) {
    (bytes(tokens.panel_bg), bytes(tokens.text_strong))
}

fn dim(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

fn nth_weekday(start: Weekday, n: usize) -> Weekday {
    WEEK_MONDAY_FIRST[(start.to_monday_zero_offset() as usize + n) % 7]
}

fn luminance(c: [u8; 3]) -> f32 {
    (0.2126 * f32::from(c[0]) + 0.7152 * f32::from(c[1]) + 0.0722 * f32::from(c[2])) / 255.0
}

/// The strips and Banners of a shoot day, in Board order.
fn day_items<'a>(sb: &'a SubBoard, day: &DayInfo) -> impl Iterator<Item = Item> + 'a {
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

impl CalendarScreen {
    /// The names of the weekdays, which stay in place when the weeks scroll.
    pub(crate) fn week_header(&self, ui: &mut egui::Ui, tokens: &Tokens) {
        let size = vec2(ui.available_width(), HEADER_H);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, tokens.band_bg);
        for i in 0..7 {
            painter.text(
                rect.min + vec2(rect.width() / 7.0 * (i as f32 + 0.5), HEADER_H / 2.0),
                Align2::CENTER_CENTER,
                weekday_name(nth_weekday(self.week_start, i)).to_uppercase(),
                FontId::new(11.5, fonts::semibold()),
                tokens.text,
            );
        }
    }

    pub(crate) fn month_view(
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
        let (dates, rows) = month_grid(month, self.week_start);
        let area = ui.available_rect_before_wrap();
        let cell_w = area.width() / 7.0;
        let cell_h = (area.height() / rows as f32).max(84.0);
        let days = self.days(tokens, s, sb, &calendar.days, &dates, cell_w);
        // Weeks share the height; a week with a busy day takes what it needs.
        let mut tops = vec![0.0];
        for week in days.chunks(7) {
            let need = week.iter().map(|d| self.need(d)).fold(cell_h, f32::max);
            tops.push(tops[tops.len() - 1] + need);
        }
        let (rect, _) = ui.allocate_exact_size(vec2(area.width(), tops[rows]), Sense::hover());
        self.drawn = Drawn::default();
        let mut actions: Vec<Action> = Vec::new();
        for (index, day) in days.iter().enumerate() {
            let (col, row) = (index % 7, index / 7);
            let cell = Rect::from_min_size(
                rect.min + vec2(cell_w * col as f32, tops[row]),
                vec2(cell_w, tops[row + 1] - tops[row]),
            );
            self.drawn.days.insert(day.date, cell);
            let id = Id::new(("calendar-cell", sub, day.date));
            let resp = ui.interact(cell, id, Sense::click());
            if resp.double_clicked() {
                actions.push(Action::AddEvent(day.date));
            } else if resp.clicked() {
                actions.push(Action::Select(day.date));
            }
            resp.context_menu(|ui| day_menu(ui, s, sb, day.date, &mut actions));
            self.background(ui, tokens, s, sb, month, day, cell);
            self.contents(ui, tokens, s, (board, sb), day, cell, &mut actions);
            drop_here(ui, tokens, board, day, cell, &mut actions);
        }
        for action in actions {
            self.apply(ui, history, board, sub, action);
        }
    }

    /// What the days hold, with the filter and the view options applied.
    fn days<'a>(
        &self,
        tokens: &Tokens,
        s: &Schedule,
        sb: &'a SubBoard,
        shot: &'a [DayInfo],
        dates: &[Date],
        cell_w: f32,
    ) -> Vec<Day<'a>> {
        let by_date: BTreeMap<Date, &DayInfo> =
            shot.iter().filter_map(|d| Some((d.date?, d))).collect();
        let design = s.calendar_strip().cloned();
        let design = design.unwrap_or_else(|| default_calendar_strip(s));
        let line = |item: Item, info: &DayInfo| match item {
            Item::Strip(id) => {
                let sheet = s.sheet(id).filter(|x| self.filter.has_sheet(s, x))?;
                let colors = strip_colors(tokens);
                let strip = resolve_calendar_strip(&design, sheet, s, Some(info), colors);
                Some(Line {
                    item,
                    height: draw::strip_height(&strip, cell_w - 2.0, 1.0),
                    strip: Some(strip),
                })
            }
            Item::Banner(_) if self.filter.is_on() => None,
            Item::Banner(_) => Some(Line {
                item,
                strip: None,
                height: LINE_H,
            }),
            Item::DayBreak(_) => None,
        };
        let day = |date: &Date| {
            let info = by_date.get(date).copied();
            let shown = info.filter(|_| self.view.strips);
            let events = sb.events.values();
            let marks = self.marks.flags.get(date).into_iter().flatten();
            let flags = marks.filter(|f| self.filter.has(s, f.element));
            Day {
                date: *date,
                info,
                lines: shown
                    .into_iter()
                    .flat_map(|d| day_items(sb, d).filter_map(move |i| line(i, d)))
                    .collect(),
                events: events
                    .filter(|_| self.view.events)
                    .filter(|e| e.start <= *date && *date <= e.end)
                    .filter(|e| self.filter.has_any(s, &e.elements))
                    .collect(),
                flags: flags
                    .filter_map(|f| {
                        let filled = f.clash && self.view.clashes;
                        (filled || self.view.flags).then_some((f.color, filled))
                    })
                    .collect(),
            }
        };
        dates.iter().map(day).collect()
    }

    /// The height a day needs to show everything it holds.
    fn need(&self, day: &Day) -> f32 {
        let mut h = 24.0;
        if day.info.is_some() && self.has_bar() {
            h += BAR_H + 4.0;
        }
        h += day.lines.iter().map(|l| l.height).sum::<f32>();
        h += day.events.len().min(MAX_EVENTS + 1) as f32 * EVENT_H;
        h + if day.flags.is_empty() { 4.0 } else { 18.0 }
    }

    fn has_bar(&self) -> bool {
        let v = self.view;
        v.shoot_days || v.scenes || v.pages || v.estimated_time
    }

    /// The colour of the day, its date and its marks.
    #[allow(clippy::too_many_arguments)]
    fn background(
        &mut self,
        ui: &egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        sb: &SubBoard,
        month: Date,
        day: &Day,
        cell: Rect,
    ) {
        let date = day.date;
        let painter = ui.painter_at(cell);
        let in_month = date.month() == month.month();
        let working = ksched_engine::is_working_day(&sb.settings, s.holidays(), date)
            && !s.move_days().contains(&date);
        let fill = match () {
            _ if !in_month => tokens.app_bg,
            _ if !working => tokens.row_alt,
            _ => tokens.panel_bg,
        };
        painter.rect_filled(cell, 0.0, fill);
        let line_color = Stroke::new(1.0, tokens.separator);
        painter.hline(cell.x_range(), cell.top() + 0.5, line_color);
        painter.vline(cell.left() + 0.5, cell.y_range(), line_color);
        if s.holidays().contains(&date) {
            painter.rect_filled(cell.shrink(1.0), 0.0, dim(tokens.warning, 40));
        }
        let ink = match () {
            _ if day.info.is_some() => tokens.text_strong,
            _ if in_month => tokens.text,
            _ => tokens.text_faint,
        };
        painter.text(
            cell.min + vec2(6.0, 4.0),
            Align2::LEFT_TOP,
            date.day().to_string(),
            FontId::proportional(13.0),
            ink,
        );
        if sb.settings.start_date == Some(date) {
            painter.text(
                cell.min + vec2(28.0, 5.0),
                Align2::LEFT_TOP,
                t!("calendar_screen.start_date").to_uppercase(),
                FontId::new(10.5, fonts::semibold()),
                tokens.accent_ink,
            );
        }
        for (i, (color, filled)) in day.flags.iter().enumerate().take(8) {
            self.drawn.flags.push((date, *filled));
            let centre = cell.left_bottom() + vec2(8.0 + 13.0 * i as f32, -10.0);
            if *filled {
                painter.circle_filled(centre, 5.0, rgb(*color));
            } else {
                painter.circle_stroke(centre, 4.5, Stroke::new(1.5, rgb(*color)));
            }
        }
        let found = self.marks.conflicts.get(&date);
        let mut found = found.into_iter().flatten();
        if self.view.conflicts && found.any(|c| self.filter.has(s, c.element)) {
            icons::paint(
                &painter,
                Rect::from_center_size(cell.right_top() + vec2(-13.0, 11.0), vec2(16.0, 16.0)),
                Icon::Conflict,
                tokens.warning,
            );
        }
        if date == self.today() {
            let line = Stroke::new(2.0, tokens.accent_ink);
            painter.hline(cell.x_range().shrink(4.0), cell.bottom() - 3.0, line);
        }
    }

    /// The day bar, the strips, what kind of day it is, and the events.
    #[allow(clippy::too_many_arguments)]
    fn contents(
        &mut self,
        ui: &egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        (board, sb): (BoardId, &SubBoard),
        day: &Day,
        cell: Rect,
        actions: &mut Vec<Action>,
    ) {
        let date = day.date;
        let painter = ui.painter_at(cell);
        let mut y = cell.top() + 22.0;
        if let Some(info) = day.info.filter(|_| self.has_bar()) {
            let at = pos2(cell.left() + 1.0, y);
            let bar = Rect::from_min_size(at, vec2(cell.width() - 1.0, BAR_H));
            painter.rect_filled(bar, 0.0, tokens.day_work);
            let mut left = bar.left();
            if self.view.shoot_days {
                let drawn = painter.text(
                    bar.left_center() + vec2(6.0, 0.0),
                    Align2::LEFT_CENTER,
                    t!("calendar_screen.day_number", number = info.number),
                    FontId::new(11.0, fonts::semibold()),
                    tokens.on_day_work,
                );
                left = drawn.right();
            }
            let mut totals = Vec::new();
            if self.view.scenes {
                let count = info.totals.strips;
                totals.push(t!("calendar_screen.scene_count", count = count));
            }
            if self.view.pages {
                totals.push(t!("report.pages_short", pages = info.totals.pages));
            }
            if self.view.estimated_time && info.totals.minutes > 0 {
                totals.push(minutes_text(info.totals.minutes));
            }
            // What does not fit beside the day number is left out, first the count of the scenes that
            // are listed below. The day's panel has it all.
            let (font, ink) = (FontId::proportional(10.0), tokens.on_day_work);
            while !totals.is_empty() {
                let text = painter.layout_no_wrap(totals.join(" · "), font.clone(), ink);
                let at = bar.right_center() - vec2(6.0 + text.size().x, text.size().y / 2.0);
                if at.x >= left + 6.0 {
                    painter.galley(at, text, ink);
                    break;
                }
                totals.remove(0);
            }
            y = bar.bottom() + 3.0;
        }
        for line in &day.lines {
            let at = pos2(cell.left() + 1.0, y);
            let rect = Rect::from_min_size(at, vec2(cell.width() - 2.0, line.height));
            self.line(ui, tokens, s, (board, sb.id), date, line, rect, actions);
            y += line.height;
        }
        let kind = match () {
            _ if s.holidays().contains(&date) => Some((t!("calendar.holiday"), tokens.warning)),
            _ if s.move_days().contains(&date) => {
                Some((t!("calendar_screen.move_day"), tokens.warning))
            }
            _ if sb.settings.off_days.contains(&date) => {
                Some((t!("calendar.off_day"), tokens.text_faint))
            }
            _ => None,
        };
        let small = |y: f32, text: String, color: Color32| {
            let font = FontId::proportional(11.0);
            painter.text(
                pos2(cell.left() + 6.0, y),
                Align2::LEFT_TOP,
                text,
                font,
                color,
            );
        };
        if let Some((text, color)) = kind {
            small(y, text, color);
            y += 13.0;
        }
        for event in day.events.iter().take(MAX_EVENTS) {
            let at = pos2(cell.left() + 4.0, y);
            let bar = Rect::from_min_size(at, vec2(cell.width() - 8.0, 14.0));
            self.event(ui, tokens, date, event, bar, actions);
            y += EVENT_H;
        }
        if day.events.len() > MAX_EVENTS {
            let more = day.events.len() - MAX_EVENTS;
            small(y, t!("calendar.more_events", count = more), tokens.text_dim);
        }
        if self.selected_day == Some(date) {
            let edge = Stroke::new(2.5, tokens.accent_ink);
            painter.rect_stroke(cell.shrink(1.0), 0.0, edge, egui::StrokeKind::Inside);
        }
    }

    /// A strip, which can be dragged to another day, or the text of a Banner.
    #[allow(clippy::too_many_arguments)]
    fn line(
        &mut self,
        ui: &egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        (board, sub): (BoardId, SubBoardId),
        date: Date,
        line: &Line,
        rect: Rect,
        actions: &mut Vec<Action>,
    ) {
        let Some(strip) = &line.strip else {
            if let Item::Banner(id) = line.item
                && let Some(b) = s.boards().iter().find_map(|b| b.banner(id))
            {
                ui.painter_at(rect).text(
                    rect.min + vec2(5.0, 0.0),
                    Align2::LEFT_TOP,
                    &b.text,
                    FontId::proportional(11.0),
                    tokens.accent_ink,
                );
            }
            return;
        };
        self.drawn.items.insert(line.item, rect);
        let id = Id::new(("calendar-strip", sub, line.item));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        let chosen = self.picked.contains(&line.item);
        let mut strip = strip.clone();
        if chosen {
            strip.fill = bytes(tokens.row_selected);
        } else if resp.hovered() {
            strip.fill = bytes(tokens.hover);
        }
        let mut ops = Vec::new();
        draw::strip(&mut ops, &strip, (0.0, 0.0), rect.width(), 1.0);
        ksched_ui::draw::paint(&ui.painter_at(rect), rect.min, 1.0, &ops, None);
        if resp.drag_started() {
            let items = if chosen {
                self.picked.clone()
            } else {
                vec![line.item]
            };
            resp.dnd_set_drag_payload(StripDrag { board, sub, items });
        }
        if resp.clicked() {
            let more = ui.input(|i| i.modifiers.command);
            actions.push(Action::Pick(date, line.item, more));
        }
    }

    fn event(
        &mut self,
        ui: &egui::Ui,
        tokens: &Tokens,
        date: Date,
        event: &Event,
        bar: Rect,
        actions: &mut Vec<Action>,
    ) {
        self.drawn.events.push((date, bar));
        let id = Id::new(("calendar-event", event.id, date));
        let resp = ui.interact(bar, id, Sense::click_and_drag());
        let painter = ui.painter_at(bar);
        painter.rect_filled(bar, 2.0, dim(rgb(event.color), 200));
        let label = match event.name.trim() {
            "" => event_kind_name(event.kind),
            name => name.to_string(),
        };
        let ink = if luminance(event.color) > 0.45 {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        painter.text(
            bar.left_center() + vec2(4.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(10.5),
            ink,
        );
        if resp.hovered() {
            let edge = Stroke::new(1.0, tokens.text_strong);
            painter.rect_stroke(bar, 2.0, edge, egui::StrokeKind::Inside);
        }
        let from = date;
        resp.dnd_set_drag_payload(EventDrag { id: event.id, from });
        if resp.double_clicked() {
            actions.push(Action::EditEvent(event.id));
        } else if resp.clicked() {
            actions.push(Action::Select(date));
        }
    }

    fn apply(
        &mut self,
        ui: &egui::Ui,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
        action: Action,
    ) {
        let s = history.schedule();
        let Some(sb) = s.board(board).and_then(|b| b.sub_board(sub)) else {
            return;
        };
        if self.selected_day.is_none() {
            let wait = |o: &egui::Options| o.input_options.max_double_click_delay;
            let wait = ui.ctx().options(wait);
            let now = ui.input(|i| i.time);
            self.panel_from = now + wait;
        }
        let settings = |change: &dyn Fn(&mut SubBoardSettings)| {
            let mut settings = sb.settings.clone();
            change(&mut settings);
            let id = sub;
            BoardCommand::SetSubBoardSettings {
                board,
                id,
                settings,
            }
        };
        let toggled = |set: &std::collections::BTreeSet<Date>, d: Date| {
            let mut set = set.clone();
            if !set.remove(&d) {
                set.insert(d);
            }
            set
        };
        let command = match action {
            Action::Select(d) => {
                self.selected_day = Some(d);
                self.picked.clear();
                return;
            }
            Action::Pick(d, item, more) => {
                self.selected_day = Some(d);
                if !more {
                    self.picked = vec![item];
                } else if let Some(at) = self.picked.iter().position(|i| *i == item) {
                    self.picked.remove(at);
                } else {
                    self.picked.push(item);
                }
                return;
            }
            Action::AddEvent(d) => {
                self.selected_day = Some(d);
                let id = history.schedule_mut_for_ids().new_event_id();
                self.dialog = Some(EventDialog::new(id, d));
                return;
            }
            Action::EditEvent(id) => {
                self.dialog = sb.events.get(&id).cloned().map(EventDialog::editing);
                return;
            }
            Action::AddFlag(d) => {
                self.selected_day = Some(d);
                self.flags_ui.open_add(None, Some(d));
                return;
            }
            Action::MoveEvent(EventDrag { id, from }, to) => {
                let moved = |d: Date| d.checked_add(to - from);
                let Some(event) = sb.events.get(&id) else {
                    return;
                };
                let (Ok(start), Ok(end)) = (moved(event.start), moved(event.end)) else {
                    return;
                };
                let event = Event {
                    start,
                    end,
                    ..event.clone()
                };
                Command::Board(BoardCommand::UpdateEvent { board, sub, event })
            }
            Action::DropStrips(d, items) => {
                let days = shoot_calendar(s, board, sub).map(|c| c.days);
                let day = days.into_iter().flatten().find(|x| x.date == Some(d));
                // Those already there stay where they are.
                let moving = |i: &Item| match i {
                    Item::Strip(id) => day.as_ref().is_some_and(|x| !x.strips.contains(id)),
                    _ => false,
                };
                let strips: Vec<Item> = items.into_iter().filter(moving).collect();
                let Some(day) = day.as_ref().filter(|_| !strips.is_empty()) else {
                    return;
                };
                let end = Some(Item::DayBreak(day.day_break));
                let Ok(cmd) = ops::place_before(s, board, sub, &strips, end) else {
                    return;
                };
                self.picked.clear();
                cmd
            }
            Action::SetStart(d) => {
                self.start_text = d.to_string();
                Command::Board(settings(&|x| x.start_date = Some(d)))
            }
            Action::ToggleOff(d) => {
                Command::Board(settings(&|x| x.off_days = toggled(&x.off_days, d)))
            }
            Action::ToggleHoliday(d) => {
                Command::Board(BoardCommand::SetHolidays(toggled(s.holidays(), d)))
            }
            Action::ToggleMove(d) => {
                Command::Board(BoardCommand::SetMoveDays(toggled(s.move_days(), d)))
            }
            Action::MakeWorking(d) => {
                let mut all = Vec::new();
                if sb.settings.off_days.contains(&d) {
                    all.push(settings(&|x| x.off_days = toggled(&x.off_days, d)));
                }
                if s.holidays().contains(&d) {
                    all.push(BoardCommand::SetHolidays(toggled(s.holidays(), d)));
                }
                if s.move_days().contains(&d) {
                    all.push(BoardCommand::SetMoveDays(toggled(s.move_days(), d)));
                }
                Command::Compound(all.into_iter().map(Command::Board).collect())
            }
        };
        let _ = history.execute(command);
    }
}

fn day_menu(ui: &mut egui::Ui, s: &Schedule, sb: &SubBoard, date: Date, actions: &mut Vec<Action>) {
    if ui.button(t!("calendar.set_start_date")).clicked() {
        actions.push(Action::SetStart(date));
        ui.close();
    }
    let off = sb.settings.off_days.contains(&date);
    let holiday = s.holidays().contains(&date);
    let moving = s.move_days().contains(&date);
    let marked = off || holiday || moving;
    let working = egui::Button::selectable(!marked, t!("calendar_screen.working_day"));
    if ui.add_enabled(marked, working).clicked() {
        actions.push(Action::MakeWorking(date));
        ui.close();
    }
    for (on, name, action) in [
        (
            off,
            t!("calendar_screen.toggle_off_day"),
            Action::ToggleOff(date),
        ),
        (
            holiday,
            t!("calendar_screen.toggle_holiday"),
            Action::ToggleHoliday(date),
        ),
        (
            moving,
            t!("calendar_screen.toggle_move_day"),
            Action::ToggleMove(date),
        ),
    ] {
        if ui.selectable_label(on, name).clicked() {
            actions.push(action);
            ui.close();
        }
    }
    ui.separator();
    if ui.button(t!("calendar_screen.add_event_here")).clicked() {
        actions.push(Action::AddEvent(date));
        ui.close();
    }
    if ui.button(t!("flags_ui.add_flag_here")).clicked() {
        actions.push(Action::AddFlag(date));
        ui.close();
    }
}

/// Strips dropped on a shoot day move into it, from another day or from a Board pane. Events go to
/// any date.
fn drop_here(
    ui: &egui::Ui,
    tokens: &Tokens,
    board: BoardId,
    day: &Day,
    cell: Rect,
    actions: &mut Vec<Action>,
) {
    let pointer: Option<Pos2> = ui.input(|i| i.pointer.interact_pos());
    if !pointer.is_some_and(|p| cell.contains(p) && ui.clip_rect().contains(p)) {
        return;
    }
    let strips = DragAndDrop::payload::<StripDrag>(ui.ctx())
        .filter(|d| d.board == board && day.info.is_some());
    let event = DragAndDrop::payload::<EventDrag>(ui.ctx());
    if strips.is_none() && event.is_none() {
        return;
    }
    let edge = Stroke::new(3.0, tokens.accent_ink);
    let inside = egui::StrokeKind::Inside;
    ui.painter()
        .rect_stroke(cell.shrink(2.0), 0.0, edge, inside);
    if ui.input(|i| i.pointer.any_released()) {
        if let Some(drag) = strips {
            actions.push(Action::DropStrips(day.date, drag.items.clone()));
        } else if let Some(drag) = event.filter(|d| d.from != day.date) {
            actions.push(Action::MoveEvent(*drag, day.date));
        }
    }
}

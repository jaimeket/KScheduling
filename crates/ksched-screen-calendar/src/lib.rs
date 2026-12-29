//! The Calendar screen (plan M4): a month grid for one Sub-Board.
//!
//! It shows shoot days (from the Day Breaks), off days, company holidays and move days, the
//! start date, and events. Everything it changes is a command run through the [`History`].

mod designer;
mod event_dialog;
mod filter;
mod month;

use ksched_ui::widgets::Named as _;
use std::collections::BTreeMap;

use egui::{Color32, Frame, RichText, Stroke, vec2};
use jiff::civil::{Date, Weekday};
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, ElementId, EventKind, History, Item, RedFlagId, Schedule, SubBoardId,
    SubBoardSettings,
};
use ksched_engine::conflicts::{Conflict, conflicts, red_flag_hits};
use ksched_engine::shoot_calendar;
use ksched_i18n::t;
use ksched_layout::minutes_text;
use ksched_screen_flags::FlagsUi;
use ksched_ui::month::{month_name, shifted, weekday_name};
use ksched_ui::{Icon, Tokens, fonts, widgets};

use designer::StripDesigner;
pub use event_dialog::EventDialog;
use filter::Filter;

/// What the days show. Each is on or off by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewOptions {
    /// The black bar with the day number.
    pub shoot_days: bool,
    pub scenes: bool,
    pub pages: bool,
    pub estimated_time: bool,
    /// The strips of each shoot day.
    pub strips: bool,
    pub events: bool,
    /// Red flags of elements that work that day: filled.
    pub clashes: bool,
    /// Every red flag, whether or not its element works that day: hollow.
    pub flags: bool,
    pub conflicts: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        ViewOptions {
            shoot_days: true,
            scenes: true,
            pages: true,
            estimated_time: true,
            strips: true,
            events: true,
            clashes: true,
            flags: false,
            conflicts: true,
        }
    }
}

/// Red flags and conflicts to draw on the days of the current Sub-Board.
#[derive(Default)]
struct DayMarks {
    key: Option<(u64, BoardId, SubBoardId)>,
    flags: BTreeMap<Date, Vec<DayFlag>>,
    conflicts: BTreeMap<Date, Vec<Conflict>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DayFlag {
    id: RedFlagId,
    element: ElementId,
    color: [u8; 3],
    /// Its element works that day.
    clash: bool,
}

pub struct CalendarScreen {
    board: Option<BoardId>,
    sub: Option<SubBoardId>,
    /// The first day of the month shown.
    month: Option<Date>,
    selected_day: Option<Date>,
    /// When the panel of the day opens. Not at once: it moves the days, and a second click must find
    /// what the first one did.
    panel_from: f64,
    week_start: Weekday,
    view: ViewOptions,
    start_text: String,
    start_error: bool,
    goto_text: String,
    dialog: Option<EventDialog>,
    today: Option<Date>,
    designer: Option<StripDesigner>,
    filter: Filter,
    /// The strips to drag together.
    picked: Vec<Item>,
    marks: DayMarks,
    flags_ui: FlagsUi,
    /// Where the days, strips and events of the last frame are (for tests).
    drawn: month::Drawn,
}

impl Default for CalendarScreen {
    fn default() -> Self {
        CalendarScreen {
            board: None,
            sub: None,
            month: None,
            selected_day: None,
            panel_from: 0.0,
            week_start: Weekday::Sunday,
            view: ViewOptions::default(),
            start_text: String::new(),
            start_error: false,
            goto_text: String::new(),
            dialog: None,
            today: None,
            designer: None,
            filter: Filter::default(),
            picked: Vec::new(),
            marks: DayMarks::default(),
            flags_ui: FlagsUi::default(),
            drawn: Default::default(),
        }
    }
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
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
            self.picked.clear();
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

    pub fn view(&self) -> ViewOptions {
        self.view
    }

    pub fn set_view(&mut self, view: ViewOptions) {
        self.view = view;
    }

    /// The dates of the current Sub-Board that have a conflict (for tests).
    pub fn conflict_dates(&self) -> Vec<Date> {
        self.marks.conflicts.keys().copied().collect()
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
            marks.flags.entry(f.date).or_default().push(DayFlag {
                id: f.id,
                element: f.element,
                color,
                clash: hit_flags.contains(&f.id),
            });
        }
        for c in conflicts(s, board) {
            if c.bookings.iter().any(|b| b.sub == sub) {
                marks.conflicts.entry(c.date).or_default().push(c);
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

    fn today(&self) -> Date {
        self.today.unwrap_or_else(|| jiff::Zoned::now().date())
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        egui::Panel::left(ui.id().with("calendar-rail"))
            .default_size(170.0)
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(6.0))
            .show(ui, |ui| {
                self.rail(ui, tokens, history.schedule());
                ui.add_space(12.0);
                self.filter.ui(ui, tokens, history.schedule());
            });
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
        let wait = self.panel_from - ui.input(|i| i.time);
        if self.selected_day.is_some() && wait > 0.0 {
            let wait = std::time::Duration::from_secs_f64(wait);
            ui.ctx().request_repaint_after(wait);
        } else if self.selected_day.is_some() {
            egui::Panel::right(ui.id().with("calendar-day"))
                .default_size(250.0)
                .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(10.0))
                .show(ui, |ui| self.day_panel(ui, tokens, history, board, sub));
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.app_bg))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.week_header(ui, tokens);
                egui::ScrollArea::vertical()
                    .id_salt(("calendar-month", sub, self.month))
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.month_view(ui, tokens, history, board, sub));
            });
        self.event_dialog(ui.ctx(), history, board, sub);
        self.flags_ui.show(ui.ctx(), history);
        if let Some(mut designer) = self.designer.take()
            && designer.show(ui.ctx(), tokens, history)
        {
            self.designer = Some(designer);
        }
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
        // The first and last thing there is: a shoot day or an event.
        let events = history.schedule().board(board);
        let events = events.and_then(|b| b.sub_board(sub));
        let events = events.into_iter().flat_map(|x| x.events.values());
        let dates: Vec<(Date, Date)> = events.map(|e| (e.start, e.end)).collect();
        let shot = calendar.iter().flat_map(|c| &c.days);
        let shot: Vec<Date> = shot.filter_map(|d| d.date).collect();
        let first = shot.iter().copied().chain(dates.iter().map(|d| d.0)).min();
        let last = shot.iter().copied().chain(dates.iter().map(|d| d.1)).max();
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
            let go = ui
                .add(
                    egui::TextEdit::singleline(&mut self.goto_text)
                        .desired_width(90.0)
                        .hint_text(t!("board_screen.start_date_hint")),
                )
                .named(t!("access.go_to_date"));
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
                let v = &mut self.view;
                let entries = [
                    (&mut v.shoot_days, t!("calendar_screen.show_shoot_days")),
                    (&mut v.scenes, t!("calendar_screen.show_scene_count")),
                    (&mut v.pages, t!("calendar_screen.show_pages")),
                    (
                        &mut v.estimated_time,
                        t!("calendar_screen.show_estimated_time"),
                    ),
                    (&mut v.strips, t!("calendar_screen.show_strips")),
                    (&mut v.events, t!("calendar_screen.show_events")),
                    (&mut v.flags, t!("calendar_screen.show_flags")),
                    (&mut v.clashes, t!("calendar_screen.show_clashes")),
                    (&mut v.conflicts, t!("calendar_screen.show_conflicts")),
                ];
                for (i, (on, name)) in entries.into_iter().enumerate() {
                    if i == 6 {
                        ui.separator();
                    }
                    ui.checkbox(on, name);
                }
            });
            widgets::link_menu(ui, tokens, true, &t!("calendar_screen.actions"), |ui| {
                if ui.button(t!("calendar_screen.designer")).clicked() {
                    self.designer = Some(StripDesigner::new(history.schedule()));
                    ui.close();
                }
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
        let resp = ui
            .add(
                egui::TextEdit::singleline(&mut self.start_text)
                    .desired_width(90.0)
                    .hint_text(t!("board_screen.start_date_hint")),
            )
            .named(t!("board.start_date"));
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
            self.month = Some(shifted(m, i64::from(by)));
        }
    }

    fn jump(&mut self, date: Option<Date>) {
        if let Some(d) = date {
            self.month = Some(d.first_of_month());
            self.selected_day = Some(d);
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
                        time = minutes_text(day.totals.minutes)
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
        ui.add_space(10.0);
        self.warnings(ui, tokens, s, sb, date);
        if let Some(e) = edit {
            self.dialog = Some(EventDialog::editing(e));
        }
        if close {
            self.selected_day = None;
        }
    }

    /// The conflicts and red flags of a day, in words.
    fn warnings(
        &self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        sb: &ksched_core::SubBoard,
        date: Date,
    ) {
        let name = |e: ElementId| s.element(e).map_or("", |e| e.name.as_str()).to_string();
        if let Some(found) = self.marks.conflicts.get(&date) {
            ui.label(RichText::new(t!("flags_ui.conflicts")).color(tokens.warning));
            for c in found {
                let others = c.bookings.iter().filter(|b| b.sub != sb.id);
                let board = self.board.and_then(|b| s.board(b));
                let units = others.filter_map(|b| board.and_then(|x| x.sub_board(b.sub)));
                let units: Vec<&str> = units.map(|x| x.name.as_str()).collect();
                let units = units.join(", ");
                let text = t!(
                    "calendar_screen.also_in",
                    element = name(c.element),
                    units = units
                );
                ui.label(text);
            }
            ui.add_space(6.0);
        }
        if let Some(flags) = self.marks.flags.get(&date) {
            ui.label(RichText::new(t!("flags_ui.red_flags")).color(tokens.danger));
            for f in flags {
                let flag = s.red_flag(f.id);
                let kind = flag.and_then(|x| s.red_flag_type(x.kind));
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("●").color(rgb(f.color)));
                    ui.label(name(f.element));
                    let kind = kind.map_or("", |k| k.name.as_str());
                    ui.label(RichText::new(kind).color(tokens.text_dim));
                    if f.clash {
                        let text = t!("calendar_screen.works_today");
                        ui.label(RichText::new(text).color(tokens.danger));
                    }
                    if let Some(note) = flag.map(|x| &x.note).filter(|n| !n.is_empty()) {
                        ui.label(RichText::new(note).color(tokens.text_dim));
                    }
                });
            }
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

const WEEK_MONDAY_FIRST: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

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
            .with_step_dt(1.0 / 60.0)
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
        // The panel of the day opens a moment later.
        h.run_steps(25);
    }

    fn click_day(h: &mut Harness<'_, State>, day: Date) {
        let pos = cell_centre(h, day);
        click_at(h, pos);
    }

    fn cell_centre(h: &Harness<'_, State>, date_: Date) -> egui::Pos2 {
        h.state().0.drawn.days[&date_].center_bottom() - vec2(0.0, 24.0)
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
        let marks = &h.state().0.marks.flags;
        let marks = marks.iter().map(|(d, list)| {
            let list: Vec<_> = list.iter().map(|f| (f.color, f.clash)).collect();
            (*d, list)
        });
        let flags: BTreeMap<Date, Vec<([u8; 3], bool)>> = marks.collect();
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
        let shown = |h: &Harness<'_, State>| h.state().0.drawn.flags.clone();
        assert_eq!(shown(&h), [(date(2026, 10, 16), true)], "clashes only");
        h.get_by_label("VIEW").click();
        h.run_steps(3);
        h.get_by_label("Show all red flags").click();
        h.run_steps(3);
        assert_eq!(
            shown(&h),
            [(date(2026, 10, 16), true), (date(2026, 10, 17), false)]
        );
        // The panel says what they are.
        click_day(&mut h, date(2026, 10, 16));
        h.get_by_label("ANA");
        h.get_by_label("works this day");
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
        // Scene 1 is on day 1 (Fri 16); drag it to Tuesday the 20th (day 3).
        let from = h.state().0.drawn.items[&strips[0]].center();
        let to = cell_centre(&h, date(2026, 10, 20));
        drag(&mut h, from, to);
        let history = &h.state().1;
        let cal = shoot_calendar(history.schedule(), board, sub).unwrap();
        assert_eq!(cal.days[0].strips.len(), 0, "day 1 is empty now");
        assert_eq!(cal.days[2].strips.len(), 2);
        assert!(cal.days[2].strips.contains(&match strips[0] {
            Item::Strip(id) => id,
            _ => unreachable!(),
        }));
        // A date that is not a shoot day does nothing.
        let before = history.schedule().clone();
        let from = h.state().0.drawn.items[&strips[1]].center();
        let to = cell_centre(&h, date(2026, 10, 17));
        drag(&mut h, from, to);
        let history = &mut h.state_mut().1;
        assert_eq!(history.schedule(), &before);
        assert!(history.undo());
    }

    fn drag(h: &mut Harness<'_, State>, from: egui::Pos2, to: egui::Pos2) {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.event(Event::PointerMoved(from));
        h.run_steps(2);
        h.event(button(from, true));
        h.run_steps(2);
        for share in [0.3, 0.7, 1.0] {
            h.event(Event::PointerMoved(from + (to - from) * share));
            h.run_steps(2);
        }
        h.event(button(to, false));
        h.run_steps(3);
    }

    /// Adds an event to the Sub-Board.
    fn add_event(history: &mut History, start: Date, end: Date, elements: &[ElementId]) {
        let b = &history.schedule().boards()[0];
        let (board, sub) = (b.id, b.sub_boards[0].id);
        let id = history.schedule_mut_for_ids().new_event_id();
        let event = ksched_core::Event {
            id,
            name: "FLIGHT".into(),
            kind: EventKind::Travel,
            start,
            end,
            elements: elements.to_vec(),
            ..Default::default()
        };
        let cmd = BoardCommand::InsertEvent { board, sub, event };
        history.execute(Command::Board(cmd)).unwrap();
    }

    fn events(h: &Harness<'_, State>) -> Vec<(Date, Date)> {
        let sub = &h.state().1.schedule().boards()[0].sub_boards[0];
        sub.events.values().map(|e| (e.start, e.end)).collect()
    }

    #[test]
    fn events_are_dragged_with_their_length_and_opened_with_a_double_click() {
        let mut history = with_days();
        add_event(&mut history, date(2026, 10, 12), date(2026, 10, 14), &[]);
        let mut h = harness(history);
        let on = |h: &Harness<'_, State>, day| {
            let bars = &h.state().0.drawn.events;
            bars.iter().find(|b| b.0 == day).unwrap().1.center()
        };
        // Taken by its second day: it goes where that day is dropped.
        let from = on(&h, date(2026, 10, 13));
        let to = cell_centre(&h, date(2026, 10, 21));
        drag(&mut h, from, to);
        assert_eq!(events(&h), [(date(2026, 10, 20), date(2026, 10, 22))]);
        assert!(h.state_mut().1.undo(), "one step");
        assert_eq!(events(&h), [(date(2026, 10, 12), date(2026, 10, 14))]);
        h.run_steps(20);
        let pos = on(&h, date(2026, 10, 12));
        h.event(Event::PointerMoved(pos));
        for pressed in [true, false, true, false] {
            h.event(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.step();
        }
        h.run_steps(3);
        assert!(h.state().0.dialog.is_some());
    }

    #[test]
    fn the_first_and_last_arrows_reach_events_too() {
        let mut history = with_days();
        add_event(&mut history, date(2026, 8, 3), date(2026, 8, 3), &[]);
        let mut h = harness(history);
        h.get_by_label("First scheduled day or event").click();
        h.run_steps(2);
        assert_eq!(h.state().0.selected_day(), Some(date(2026, 8, 3)));
        h.get_by_label("Last scheduled day or event").click();
        h.run_steps(2);
        assert_eq!(h.state().0.selected_day(), Some(date(2026, 10, 20)));
    }

    #[test]
    fn the_filter_leaves_the_days_of_one_element() {
        let mut history = with_days();
        let cast = history.schedule().categories().next().unwrap().id;
        let e = ops::new_element(history.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
        let ana = e.id;
        history.execute(Command::InsertElement(e)).unwrap();
        let first = history.schedule().sheets().next().unwrap().id;
        let cmd = ops::attach_element(history.schedule(), first, ana).unwrap();
        history.execute(cmd).unwrap();
        add_event(&mut history, date(2026, 10, 12), date(2026, 10, 12), &[ana]);
        add_event(&mut history, date(2026, 10, 13), date(2026, 10, 13), &[]);
        let mut h = harness(history);
        let count = |h: &Harness<'_, State>| {
            let drawn = &h.state().0.drawn;
            (drawn.items.len(), drawn.events.len())
        };
        assert_eq!(count(&h), (3, 2));
        h.state_mut().0.filter.set(Some(cast), [ana]);
        h.run_steps(3);
        assert_eq!(count(&h), (1, 1), "her scene and her flight");
        h.get_by_label("Show everything").click();
        h.run_steps(3);
        assert_eq!(count(&h), (3, 2));
    }

    #[test]
    fn the_designer_changes_the_strips_of_the_calendar_in_one_step() {
        let mut h = harness(with_days());
        h.get_by_label("ACTIONS").click();
        h.run_steps(3);
        h.get_by_label("Calendar Strip Designer...").click();
        h.run_steps(3);
        h.get_by_label("+ Row").click();
        h.run_steps(3);
        h.get_by_label("Save & Close").click();
        h.run_steps(3);
        assert!(h.state().0.designer.is_none());
        let design = h.state().1.schedule().calendar_strip().cloned().unwrap();
        assert_eq!(design.rows.len(), 2);
        assert!(h.state_mut().1.undo());
        assert!(h.state().1.schedule().calendar_strip().is_none());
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

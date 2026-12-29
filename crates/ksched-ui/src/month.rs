//! Months: the dates of a month grid, and a small calendar to pick dates on.

use std::collections::BTreeSet;

use egui::{Align2, FontId, Rect, Sense, Stroke, vec2};
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use ksched_i18n::{t, tr};

use crate::{Icon, Tokens, fonts, widgets};

/// The dates of the month grid for the month containing `month`, from the first day of the first
/// week to the last day of the last, and the number of week rows.
pub fn month_grid(month: Date, week_start: Weekday) -> (Vec<Date>, usize) {
    let first = month.first_of_month();
    let lead = (i64::from(first.weekday().to_monday_zero_offset()) + 7
        - i64::from(week_start.to_monday_zero_offset()))
        % 7;
    let total = lead + i64::from(first.days_in_month());
    let rows = ((total + 6) / 7) as usize;
    let start = first.checked_sub(lead.days()).unwrap_or(first);
    let dates = (0..rows as i64 * 7)
        .filter_map(|i| start.checked_add(i.days()).ok())
        .collect();
    (dates, rows)
}

pub fn weekday_name(w: Weekday) -> String {
    match w {
        Weekday::Monday => t!("weekdays.mon"),
        Weekday::Tuesday => t!("weekdays.tue"),
        Weekday::Wednesday => t!("weekdays.wed"),
        Weekday::Thursday => t!("weekdays.thu"),
        Weekday::Friday => t!("weekdays.fri"),
        Weekday::Saturday => t!("weekdays.sat"),
        Weekday::Sunday => t!("weekdays.sun"),
    }
}

pub fn month_name(d: Date) -> String {
    tr(&format!("months.m{}", d.month()))
}

/// The month `by` months away.
pub fn shifted(month: Date, by: i64) -> Date {
    let to = month.first_of_month().checked_add(by.months());
    to.unwrap_or(month)
}

const DAY: egui::Vec2 = vec2(32.0, 26.0);

/// Several dates picked on a month grid. A click picks or drops a date; with Shift, all from the last
/// one clicked.
#[derive(Clone, Debug, Default)]
pub struct DatePicker {
    pub picked: BTreeSet<Date>,
    /// The month shown.
    pub month: Option<Date>,
    last: Option<Date>,
}

impl DatePicker {
    pub fn click(&mut self, date: Date, range: bool) {
        match self.last.filter(|_| range) {
            Some(from) => {
                let (a, b) = (from.min(date), from.max(date));
                // Not more than somebody would click.
                let days = a.series(1.day()).take_while(|d| *d <= b).take(366);
                self.picked.extend(days);
            }
            None if !self.picked.remove(&date) => {
                self.picked.insert(date);
            }
            None => {}
        }
        self.last = Some(date);
    }

    /// Shows the month. `marks` are dates to put a dot on, in a colour.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        week_start: Weekday,
        usual: Date,
        marks: &dyn Fn(Date) -> Option<[u8; 3]>,
    ) {
        let month = *self.month.get_or_insert(usual.first_of_month());
        ui.horizontal(|ui| {
            if widgets::icon_button(ui, Icon::Previous, &t!("calendar_screen.previous_month"))
                .clicked()
            {
                self.month = Some(shifted(month, -1));
            }
            let name = format!("{} {}", month_name(month), month.year());
            let name = egui::RichText::new(name).family(fonts::semibold());
            let width = 7.0 * DAY.x - 2.0 * (24.0 + ui.spacing().item_spacing.x);
            ui.add_sized(vec2(width, 20.0), egui::Label::new(name));
            if widgets::icon_button(ui, Icon::Next, &t!("calendar_screen.next_month")).clicked() {
                self.month = Some(shifted(month, 1));
            }
        });
        let (dates, rows) = month_grid(month, week_start);
        let size = vec2(7.0 * DAY.x, 18.0 + rows as f32 * DAY.y);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter().clone();
        for (i, date) in dates.into_iter().enumerate() {
            let (col, row) = ((i % 7) as f32, (i / 7) as f32);
            if i < 7 {
                let at = area.min + vec2((col + 0.5) * DAY.x, 8.0);
                let name = weekday_name(date.weekday());
                let font = FontId::proportional(11.0);
                painter.text(at, Align2::CENTER_CENTER, name, font, tokens.text_dim);
            }
            let min = area.min + vec2(col * DAY.x, 18.0 + row * DAY.y);
            let cell = Rect::from_min_size(min, DAY);
            let resp = ui.interact(cell, ui.id().with(("pick", date)), Sense::click());
            let picked = self.picked.contains(&date);
            let (fill, ink) = match () {
                _ if picked => (tokens.accent_fill, tokens.on_accent),
                _ if resp.hovered() => (tokens.hover, tokens.text_strong),
                _ if date.month() != month.month() => (tokens.panel_bg, tokens.text_faint),
                _ => (tokens.field_bg, tokens.text),
            };
            painter.rect_filled(cell.shrink(1.0), 3.0, fill);
            if resp.has_focus() {
                let edge = Stroke::new(1.5, tokens.accent_ink);
                painter.rect_stroke(cell.shrink(1.0), 3.0, edge, egui::StrokeKind::Inside);
            }
            let font = FontId::proportional(12.5);
            let text = date.day().to_string();
            painter.text(cell.center(), Align2::CENTER_CENTER, text, font, ink);
            if let Some(c) = marks(date) {
                let at = cell.right_top() + vec2(-6.0, 6.0);
                painter.circle_filled(at, 3.0, crate::draw::rgb(c));
            }
            resp.widget_info(|| {
                let kind = egui::WidgetType::SelectableLabel;
                egui::WidgetInfo::selected(kind, true, picked, date.to_string())
            });
            if resp.clicked() {
                self.click(date, ui.input(|i| i.modifiers.shift));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn october_2026_starts_on_a_thursday() {
        // Sunday-first grid: Sep 27 .. Oct 31 is 5 weeks.
        let (dates, rows) = month_grid(date(2026, 10, 1), Weekday::Sunday);
        assert_eq!((rows, dates.len()), (5, 35));
        assert_eq!(dates[0], date(2026, 9, 27));
        assert_eq!(dates[34], date(2026, 10, 31));
        // Monday-first needs the same 5 weeks but starts a day later.
        let (dates, rows) = month_grid(date(2026, 10, 17), Weekday::Monday);
        assert_eq!((rows, dates[0]), (5, date(2026, 9, 28)));
    }

    #[test]
    fn a_month_can_need_six_rows_or_four() {
        // February 2026 starts on a Sunday and has 28 days: 4 rows with Sunday-first.
        let (dates, rows) = month_grid(date(2026, 2, 10), Weekday::Sunday);
        assert_eq!((rows, dates[0]), (4, date(2026, 2, 1)));
        // August 2026 starts on a Saturday and has 31 days: 6 rows with Sunday-first.
        let (_, rows) = month_grid(date(2026, 8, 1), Weekday::Sunday);
        assert_eq!(rows, 6);
    }

    #[test]
    fn dates_are_picked_one_by_one_or_as_a_range() {
        let mut p = DatePicker::default();
        p.click(date(2026, 10, 5), false);
        p.click(date(2026, 10, 9), true);
        assert_eq!(p.picked.len(), 5);
        p.click(date(2026, 10, 7), false);
        assert!(!p.picked.contains(&date(2026, 10, 7)));
        p.click(date(2026, 10, 6), true);
        assert_eq!(p.picked.len(), 5, "backwards, and what is there stays");
    }
}

//! Calendar Report: one month per page with shoot days, events, off days and holidays.

use std::collections::BTreeMap;

use jiff::ToSpan;
use jiff::civil::Date;
use ksched_core::EventKind;
use ksched_engine::{DayInfo, is_working_day};
use ksched_i18n::{t, tr};

use super::{BAND, Ctx, minutes_text};
use crate::defs::ReportError;
use crate::doc::{Align, Cell, Rgb, Row, RowKind, Section};

const OFF: Rgb = [0xD9, 0xD9, 0xD9];
const HOLIDAY: Rgb = [0xFF, 0xE3, 0xA8];
const OUTSIDE: Rgb = [0xF2, 0xF2, 0xF2];
/// Lines every day cell reserves: day number, day, scenes, estimate, one event.
const MIN_LINES: usize = 5;

fn kind_name(k: EventKind) -> String {
    match k {
        EventKind::None => t!("calendar.event_none"),
        EventKind::Travel => t!("calendar.event_travel"),
        EventKind::Fitting => t!("calendar.event_fitting"),
        EventKind::Unavailable => t!("calendar.event_unavailable"),
        EventKind::Rehearsal => t!("calendar.event_rehearsal"),
        EventKind::CameraTest => t!("calendar.event_camera_test"),
    }
}

pub(super) fn build(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let sub = ctx.first_sub();
    let start = sub.settings.start_date.ok_or(ReportError::NeedsStartDate)?;
    let calendar = ctx.calendar(sub);
    let last = calendar
        .days
        .iter()
        .rev()
        .find_map(|d| d.date)
        .unwrap_or(start);
    let first_month = ctx.def.from.unwrap_or(start).first_of_month();
    let last_month = ctx.def.to.unwrap_or(last).first_of_month().max(first_month);
    let by_date: BTreeMap<Date, &DayInfo> = calendar
        .days
        .iter()
        .filter_map(|d| d.date.map(|x| (x, d)))
        .collect();

    let mut sections = Vec::new();
    let mut month = first_month;
    while month <= last_month && sections.len() < 36 {
        let first_day = ctx.def.week_start.weekday();
        let lead = i64::from(
            (month.weekday().to_monday_zero_offset() + 7 - first_day.to_monday_zero_offset()) % 7,
        );
        let weeks = ((lead + i64::from(month.days_in_month()) + 6) / 7) as usize;
        let grid_start = month.checked_sub(lead.days()).unwrap_or(month);
        let title = format!(
            "{} {}",
            tr(&format!("months.m{}", month.month())),
            month.year()
        );
        let mut rows =
            vec![Row::single(vec![ctx.cell(title.clone(), 1.0).bold()]).kind(RowKind::Heading)];
        let monday_first = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
        let shift = first_day.to_monday_zero_offset() as usize;
        let names: Vec<&str> = (0..7).map(|i| monday_first[(shift + i) % 7]).collect();
        rows.push(
            Row::single(
                names
                    .iter()
                    .map(|n| {
                        ctx.cell(tr(&format!("weekdays.{n}")), 1.0)
                            .bold()
                            .align(Align::Center)
                    })
                    .collect(),
            )
            .with_fill(BAND)
            .kind(RowKind::Header),
        );
        for w in 0..weeks {
            let mut cells = Vec::new();
            for d in 0..7 {
                let date = grid_start
                    .checked_add((w * 7 + d) as i64 * 1.day())
                    .unwrap_or(month);
                if date.month() != month.month() {
                    cells.push(
                        Cell::new("\n".repeat(MIN_LINES - 1), 1.0, ctx.base * 0.85).fill(OUTSIDE),
                    );
                    continue;
                }
                let mut lines = vec![date.day().to_string()];
                if let Some(day) = by_date.get(&date) {
                    lines.push(t!("report.day_title", number = day.number));
                    lines.push(format!(
                        "{} {} · {}",
                        day.totals.strips,
                        t!("report.sc_short"),
                        t!("report.pages_short", pages = day.totals.pages)
                    ));
                    if day.totals.minutes > 0 {
                        lines.push(format!(
                            "{} {}",
                            t!("report.estimated"),
                            minutes_text(day.totals.minutes)
                        ));
                    }
                }
                let holiday = ctx.s.holidays().contains(&date);
                if holiday {
                    lines.push(t!("report.holiday"));
                } else if ctx.s.move_days().contains(&date) {
                    lines.push(t!("report.move_day"));
                }
                for e in sub
                    .events
                    .values()
                    .filter(|e| e.start <= date && date <= e.end)
                {
                    lines.push(if e.name.trim().is_empty() {
                        kind_name(e.kind)
                    } else {
                        e.name.clone()
                    });
                }
                let working = is_working_day(&sub.settings, ctx.s.holidays(), date)
                    && !ctx.s.move_days().contains(&date);
                // Every day gets the same minimum height, so the weeks line up.
                while lines.len() < MIN_LINES {
                    lines.push(String::new());
                }
                let mut cell = Cell::new(lines.join("\n"), 1.0, ctx.base * 0.85).wrapped();
                if holiday {
                    cell.fill = Some(HOLIDAY);
                } else if !working {
                    cell.fill = Some(OFF);
                }
                cells.push(cell);
            }
            // Equal-height weeks: pad the row with blank lines so cells line up.
            rows.push(Row::single(cells));
        }
        sections.push(Section {
            name: title,
            landscape: true,
            rows,
        });
        match month.checked_add(1.month()) {
            Ok(next) => month = next.first_of_month(),
            Err(_) => break,
        }
    }
    Ok(sections)
}

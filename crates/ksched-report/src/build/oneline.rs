//! One-line Schedule and Shooting Schedule.

use ksched_core::{Item, Sheet};
use ksched_engine::DayInfo;
use ksched_i18n::t;
use ksched_layout::{resolve_strip, text_color_for};

use super::{BAND, BLACK, Ctx, DARK, SOFT, date_text, minutes_text, segments};
use crate::defs::{PageBreak, ReportError};
use crate::doc::{Align, Cell, Row, RowKind, Section};

/// One strip as a row: one line per layout row, filled with the strip colour.
fn strip_row(ctx: &Ctx, sheet: &Sheet, day: Option<&DayInfo>) -> Row {
    let strip = resolve_strip(&ctx.layout, sheet, ctx.s, day);
    let ink = text_color_for(strip.fill);
    let lines = strip
        .rows
        .iter()
        .map(|cells| {
            cells
                .iter()
                .map(|c| {
                    let size = ctx.base * c.size.points() / 12.0;
                    let mut cell = Cell::new(c.text.clone(), c.weight as f32, size).color(ink);
                    cell.align = match c.align {
                        ksched_core::design::Align::Left => Align::Left,
                        ksched_core::design::Align::Center => Align::Center,
                        ksched_core::design::Align::Right => Align::Right,
                    };
                    cell
                })
                .collect()
        })
        .collect();
    Row {
        lines,
        fill: Some(strip.fill),
        ..Default::default()
    }
}

/// The category lists under a strip (Shooting Schedule).
fn category_rows(ctx: &Ctx, sheet: &Sheet) -> Vec<Row> {
    ctx.categories()
        .into_iter()
        .filter_map(|cat| {
            let names: Vec<String> = sheet
                .elements
                .iter()
                .filter_map(|e| ctx.s.element(*e))
                .filter(|e| e.category == cat)
                .map(|e| e.name.clone())
                .collect();
            (!names.is_empty()).then(|| {
                Row::single(vec![
                    ctx.cell(ctx.category_name(cat), 2.0).bold(),
                    ctx.cell(names.join(", "), 8.0).wrapped(),
                ])
                .with_fill(SOFT)
            })
        })
        .collect()
}

pub(super) fn build(ctx: &Ctx, with_categories: bool) -> Result<Vec<Section>, ReportError> {
    let mut rows: Vec<Row> = Vec::new();
    for (n, sub) in ctx.subs.iter().enumerate() {
        let calendar = ctx.calendar(sub);
        if ctx.subs.len() > 1 {
            let mut banner = Row::single(vec![
                ctx.cell(format!("{} — {}", ctx.board.name, sub.name), 1.0)
                    .bold()
                    .align(Align::Center),
            ])
            .with_fill(DARK);
            banner.page_break_before = n > 0;
            rows.push(banner);
        }
        let selected = ctx.def.only_items.is_some();
        let items: Vec<Item> = match &ctx.def.only_items {
            Some(only) => sub
                .items
                .iter()
                .filter(|i| only.contains(i))
                .copied()
                .collect(),
            None => sub.items.clone(),
        };
        let segs = if selected {
            vec![super::Segment { items, day: None }]
        } else {
            segments(&items)
        };
        for seg in &segs {
            let day = seg.day.and_then(|d| calendar.days.get(d));
            let filtering = ctx.def.from.is_some() || ctx.def.to.is_some();
            if filtering && !ctx.in_range(day.and_then(|d| d.date)) {
                continue;
            }
            let first = rows.len();
            for item in &seg.items {
                match item {
                    Item::Strip(id) => {
                        let Some(sheet) = ctx.s.sheet(*id) else {
                            continue;
                        };
                        let mut row = strip_row(ctx, sheet, day);
                        if with_categories {
                            let extra = category_rows(ctx, sheet);
                            row.keep_with_next = !extra.is_empty();
                            rows.push(row);
                            rows.extend(extra);
                        } else {
                            rows.push(row);
                        }
                    }
                    Item::Banner(id) => {
                        if !ctx.def.show_banners {
                            continue;
                        }
                        let Some(b) = ctx.board.banner(*id) else {
                            continue;
                        };
                        let mut text = b.text.clone();
                        if b.duration_minutes > 0 {
                            text.push_str(&format!("  ({})", minutes_text(b.duration_minutes)));
                        }
                        let size = if matches!(b.size, ksched_core::BannerSize::Thin) {
                            ctx.base * 0.8
                        } else {
                            ctx.base * 1.15
                        };
                        rows.push(
                            Row::single(vec![
                                Cell::new(text, 1.0, size).bold().align(Align::Center),
                            ])
                            .with_fill(BAND),
                        );
                    }
                    Item::DayBreak(id) => {
                        let Some(d) = day else { continue };
                        if ctx.def.show_shoot_days {
                            let mut text = t!("report.shoot_day_line", number = d.number);
                            if let Some(date) = d.date {
                                text.push_str(&format!("   {}", date_text(date)));
                            }
                            if let Some(label) = ctx
                                .board
                                .day_break(*id)
                                .map(|x| x.label.clone())
                                .filter(|l| !l.is_empty())
                            {
                                text.push_str(&format!("   {label}"));
                            }
                            rows.push(
                                Row::single(vec![
                                    ctx.cell(text, 7.0).bold().color([255, 255, 255]),
                                    ctx.cell(
                                        t!("board_screen.strip_count", count = d.totals.strips),
                                        3.0,
                                    )
                                    .align(Align::Right)
                                    .color([255, 255, 255]),
                                ])
                                .with_fill(BLACK),
                            );
                        }
                        let totals = t!(
                            "board_screen.end_of_day_totals",
                            strips = t!("board_screen.strip_count", count = d.totals.strips),
                            pages = d.totals.pages,
                            time = minutes_text(d.totals.minutes)
                        );
                        rows.push(
                            Row::single(vec![
                                ctx.cell(t!("report.end_of_day_line", number = d.number), 4.0)
                                    .bold(),
                                ctx.cell(totals, 6.0).align(Align::Right),
                            ])
                            .with_fill(BAND),
                        );
                    }
                }
            }
            if ctx.def.page_break == PageBreak::PerDay && first > 0 && rows.len() > first {
                rows[first].page_break_before = true;
            }
        }
    }
    let _ = RowKind::Normal;
    Ok(vec![Section {
        name: "Schedule".into(),
        landscape: true,
        rows,
    }])
}

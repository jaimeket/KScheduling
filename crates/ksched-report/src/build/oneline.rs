//! One-line Schedule and Shooting Schedule.

use std::collections::HashMap;

use ksched_core::{Item, Sheet, SheetId};
use ksched_engine::conflicts::{StripMarks, strip_marks};
use ksched_engine::{Calendar, DayInfo};
use ksched_layout::{Bar, resolve_bar, resolve_strip};

use super::{Ctx, DARK, SOFT, segments};
use crate::defs::{PageBreak, ReportError};
use crate::doc::{Align, Row, Section};

/// The size of the Board's text on paper.
fn scale(ctx: &Ctx) -> f32 {
    ctx.base / 12.0
}

fn strip_row(ctx: &Ctx, sheet: &Sheet, day: Option<&DayInfo>, marks: &StripMarks) -> Row {
    let mut strip = resolve_strip(&ctx.layout, sheet, ctx.s, day);
    strip.conflict = ctx.layout.show_conflicts && marks.conflicts.contains_key(&sheet.id);
    if ctx.layout.show_red_flags {
        strip.flag = marks.flags.get(&sheet.id).copied();
    }
    Row::strip(strip, scale(ctx))
}

fn bar_row(ctx: &Ctx, bar: Bar) -> Row {
    Row::strip(resolve_bar(&ctx.layout, &bar, ctx.s), scale(ctx))
}

/// The day each strip is shot on.
fn days_of(calendar: &Calendar) -> HashMap<SheetId, &DayInfo> {
    let days = calendar.days.iter();
    days.flat_map(|d| d.strips.iter().map(move |s| (*s, d)))
        .collect()
}

/// The category lists under a strip (Shooting Schedule).
fn category_rows(ctx: &Ctx, sheet: &Sheet) -> Vec<Row> {
    ctx.categories()
        .into_iter()
        .filter_map(|cat| {
            let names: Vec<String> = sheet
                .all_element_ids()
                .filter_map(|e| ctx.s.element(e))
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
        let day_of = days_of(&calendar);
        let marks = strip_marks(ctx.s, ctx.board.id, sub.id);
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
                        let mut row = strip_row(ctx, sheet, day_of.get(id).copied(), &marks);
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
                        let segment = calendar.units.get(id);
                        rows.push(bar_row(ctx, Bar::Banner { banner: b, segment }));
                    }
                    Item::DayBreak(id) => {
                        let Some(day) = calendar.day_for_break(*id) else {
                            continue;
                        };
                        let label = ctx.board.day_break(*id).map_or("", |d| d.label.as_str());
                        if ctx.def.show_shoot_days {
                            let mut row = bar_row(ctx, Bar::ShootDay { day, label });
                            // It is never alone at the foot of a page.
                            row.keep_with_next = true;
                            rows.push(row);
                        }
                        rows.push(bar_row(ctx, Bar::DayBreak { day, label }));
                    }
                }
            }
            if ctx.def.page_break == PageBreak::PerDay && first > 0 && rows.len() > first {
                rows[first].page_break_before = true;
            }
        }
    }
    Ok(vec![Section {
        name: "Schedule".into(),
        landscape: true,
        rows,
    }])
}

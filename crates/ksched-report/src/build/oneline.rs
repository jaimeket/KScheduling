//! One-line Schedule and Shooting Schedule.

use std::collections::HashMap;

use ksched_core::{Item, Sheet, SheetId};
use ksched_engine::DayInfo;
use ksched_engine::conflicts::{StripMarks, strip_marks};
use ksched_i18n::t;
use ksched_layout::{Bar, resolve_bar, resolve_strip};

use super::strips::days;
use super::{Ctx, DARK, SOFT, element_text};
use crate::defs::ReportError;
use crate::doc::{Align, Row, Section};
use crate::page::LineMode;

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
    if !ctx.def.strip_colors {
        strip.fill = [0xFF, 0xFF, 0xFF];
        strip.ink = [0, 0, 0];
    }
    Row::strip(strip, scale(ctx))
}

fn bar_row(ctx: &Ctx, bar: Bar) -> Row {
    Row::strip(resolve_bar(&ctx.layout, &bar, ctx.s), scale(ctx))
}

/// The name of a unit above its strips of a day.
fn unit_row(ctx: &Ctx, name: &str) -> Row {
    let cell = ctx.cell(name, 1.0).bold().align(Align::Center);
    Row::single(vec![cell]).with_fill(DARK).keep_with_next()
}

/// Columns of category lists across a page.
const COLUMNS: usize = 4;

/// The category lists under a strip (Shooting Schedule).
fn category_rows(ctx: &Ctx, sheet: &Sheet) -> Vec<Row> {
    let lists = ctx.categories().into_iter().filter_map(|cat| {
        let names: Vec<String> = element_text(ctx, sheet, cat, true);
        (!names.is_empty()).then(|| (ctx.category_name(cat), names))
    });
    let lists: Vec<(String, Vec<String>)> = lists.collect();
    let mut rows: Vec<Row> = if ctx.def.one_column {
        let row = |(name, names): (String, Vec<String>)| {
            Row::single(vec![
                ctx.cell(name, 2.0).bold(),
                ctx.cell(names.join(", "), 8.0).wrapped(),
            ])
        };
        lists.into_iter().map(row).collect()
    } else {
        // Every row has all the columns, so that they line up from scene to scene.
        let row = |lists: &[(String, Vec<String>)]| {
            let mut names = Vec::new();
            let mut elements = Vec::new();
            for at in 0..COLUMNS {
                let list = lists.get(at);
                let title = list.map(|l| l.0.clone()).unwrap_or_default();
                let bullets = list.map(|l| l.1.iter().map(|n| format!("\u{2022} {n}")));
                let bullets: Vec<String> = bullets.into_iter().flatten().collect();
                names.push(ctx.cell(title, 1.0).bold());
                elements.push(ctx.cell(bullets.join("\n"), 1.0).wrapped());
            }
            Row {
                lines: vec![names, elements],
                ..Default::default()
            }
        };
        lists.chunks(COLUMNS).map(row).collect()
    };
    for row in &mut rows {
        row.fill = Some(SOFT);
        row.lines_as = Some(match ctx.def.category_frame {
            true => LineMode::Grid,
            false => LineMode::None,
        });
        row.keep_with_next = true;
    }
    if let Some(last) = rows.last_mut() {
        last.keep_with_next = false;
    }
    rows
}

pub(super) fn build(ctx: &Ctx, with_categories: bool) -> Result<Vec<Section>, ReportError> {
    let days = days(ctx);
    let marks: Vec<StripMarks> = days
        .units
        .iter()
        .map(|(sub, _)| strip_marks(ctx.s, ctx.board.id, sub.id))
        .collect();
    // The day each strip is shot on.
    let day_of: Vec<HashMap<SheetId, &DayInfo>> = days
        .units
        .iter()
        .map(|(_, calendar)| {
            let all = calendar.days.iter();
            all.flat_map(|d| d.strips.iter().map(move |s| (*s, d)))
                .collect()
        })
        .collect();
    let mut rows: Vec<Row> = Vec::new();
    for (group, part) in days.parts.iter().enumerate() {
        let (sub, calendar) = &days.units[part.unit];
        let first = rows.len();
        if days.merged() {
            rows.push(unit_row(ctx, &sub.name));
        }
        for item in &part.items {
            match item {
                Item::Strip(id) => {
                    let Some(sheet) = ctx.s.sheet(*id) else {
                        continue;
                    };
                    let day = day_of[part.unit].get(id).copied();
                    let mut row = strip_row(ctx, sheet, day, &marks[part.unit]);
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
                    let banner = ctx.board.banner(*id).filter(|_| ctx.def.show_banners);
                    if let Some(banner) = banner {
                        let segment = calendar.units.get(id);
                        rows.push(bar_row(ctx, Bar::Banner { banner, segment }));
                    }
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
                    let mut row = bar_row(ctx, Bar::DayBreak { day, label });
                    if days.merged() {
                        let title = t!("board.end_of_day", number = day.number);
                        // Across a Letter page on its side; A4 is wider.
                        row.rename(&title, &format!("{title} {}", sub.name), 720.0);
                    }
                    rows.push(row);
                }
            }
        }
        if rows.len() > first {
            rows[first].page_break_before = part.page_break;
        }
        if with_categories {
            for row in &mut rows[first..] {
                row.group = Some(group);
            }
        }
    }
    Ok(vec![Section {
        name: "Schedule".into(),
        landscape: true,
        rows,
    }])
}

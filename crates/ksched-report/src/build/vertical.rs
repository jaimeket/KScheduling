//! One-line Vertical: one strip per row, with a grid of cast ID columns so that each cast member
//! keeps the same column on every strip. A cover page lists the IDs.

use ksched_core::design::strip_color;
use ksched_core::{Element, Item, Sheet};
use ksched_i18n::t;
use ksched_layout::text_color_for;

use super::{BAND, BLACK, Ctx, DARK, date_text, minutes_text, segments};
use crate::defs::{PageBreak, ReportError};
use crate::doc::{Align, Cell, Row, RowKind, Section};

/// Columns the grid can hold on a page.
pub const MAX_COLUMNS: usize = 36;

/// The elements of the grid in column order: Board ID order, then name.
fn grid_elements<'a>(ctx: &Ctx<'a>) -> Vec<&'a Element> {
    let cat = ctx.categories().into_iter().next();
    let mut list: Vec<&Element> = ctx
        .s
        .elements()
        .filter(|e| Some(e.category) == cat)
        .collect();
    list.sort_by(|a, b| {
        ksched_core::ops::natural_cmp(&a.board_id, &b.board_id)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    list
}

/// What a grid column is headed with: the Board ID, or its number when the element has none.
fn column_label(element: &Element, index: usize) -> String {
    if element.board_id.trim().is_empty() {
        (index + 1).to_string()
    } else {
        element.board_id.trim().to_string()
    }
}

pub(super) fn build(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let all = grid_elements(ctx);
    let columns: Vec<&Element> = all.iter().take(MAX_COLUMNS).copied().collect();
    let labels: Vec<String> = columns
        .iter()
        .enumerate()
        .map(|(i, e)| column_label(e, i))
        .collect();
    let mut sections = Vec::new();

    // Cover page: the ID of every element, and how often it works.
    if !columns.is_empty() {
        let sub = ctx.first_sub();
        let scenes_of = |id| {
            sub.items
                .iter()
                .filter_map(|i| {
                    if let Item::Strip(s) = i {
                        ctx.s.sheet(*s)
                    } else {
                        None
                    }
                })
                .filter(|sh| sh.elements.contains(&id))
                .count()
        };
        let cat_name = columns
            .first()
            .map(|e| ctx.category_name(e.category))
            .unwrap_or_default();
        let mut rows = vec![
            Row::single(vec![
                ctx.cell(
                    format!("{} — {}", t!("vertical.cover_title"), cat_name),
                    1.0,
                )
                .bold(),
            ])
            .kind(RowKind::Heading)
            .keep_with_next(),
            Row::single(vec![
                ctx.cell(t!("report.board_id"), 1.0).bold(),
                ctx.cell(t!("report.name"), 5.0).bold(),
                ctx.cell(t!("report.scenes"), 1.5)
                    .bold()
                    .align(Align::Right),
            ])
            .with_fill(BAND)
            .kind(RowKind::Header),
        ];
        for (e, label) in columns.iter().zip(&labels) {
            rows.push(Row::single(vec![
                ctx.cell(label.clone(), 1.0).bold(),
                ctx.cell(e.name.clone(), 5.0),
                ctx.cell(scenes_of(e.id).to_string(), 1.5)
                    .align(Align::Right),
            ]));
        }
        if all.len() > MAX_COLUMNS {
            rows.push(Row::single(vec![
                ctx.cell(t!("vertical.too_many", max = MAX_COLUMNS), 1.0)
                    .wrapped(),
            ]));
        }
        sections.push(Section {
            name: "Cast ID grid".into(),
            landscape: false,
            rows,
        });
    }

    // The schedule.
    let id_w = 0.75;
    let heading = |ctx: &Ctx| {
        let mut cells = vec![
            ctx.cell(t!("scene_header.scenes"), 1.3).bold(),
            ctx.cell(t!("scene_header.interior_exterior"), 1.0).bold(),
            ctx.cell(t!("scene_header.set"), 4.5).bold(),
            ctx.cell(t!("strip_fields.day_night"), 1.4).bold(),
            ctx.cell(t!("vertical.page_short"), 1.2)
                .bold()
                .align(Align::Right),
        ];
        cells.extend(labels.iter().map(|l| {
            Cell::new(l.clone(), id_w, ctx.base * 0.8)
                .bold()
                .align(Align::Center)
        }));
        Row::single(cells).with_fill(BAND).kind(RowKind::Header)
    };
    let mut rows = vec![heading(ctx)];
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
        for seg in segments(&sub.items) {
            let day = seg.day.and_then(|d| calendar.days.get(d));
            if (ctx.def.from.is_some() || ctx.def.to.is_some())
                && !ctx.in_range(day.and_then(|d| d.date))
            {
                continue;
            }
            let first = rows.len();
            for item in &seg.items {
                match item {
                    Item::Strip(id) => {
                        let Some(sheet) = ctx.s.sheet(*id) else {
                            continue;
                        };
                        rows.push(strip_row(ctx, sheet, &columns, id_w));
                    }
                    Item::Banner(id) => {
                        if let (true, Some(b)) = (ctx.def.show_banners, ctx.board.banner(*id)) {
                            rows.push(
                                Row::single(vec![
                                    ctx.cell(b.text.clone(), 1.0).bold().align(Align::Center),
                                ])
                                .with_fill(BAND),
                            );
                        }
                    }
                    Item::DayBreak(_) => {
                        let Some(d) = day else { continue };
                        if ctx.def.show_shoot_days {
                            let mut text = t!("report.shoot_day_line", number = d.number);
                            if let Some(date) = d.date {
                                text.push_str(&format!("   {}", date_text(date)));
                            }
                            rows.push(
                                Row::single(vec![
                                    ctx.cell(text, 1.0).bold().color([255, 255, 255]),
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
            if ctx.def.page_break == PageBreak::PerDay && first > 1 && rows.len() > first {
                rows[first].page_break_before = true;
            }
        }
    }
    sections.push(Section {
        name: "Schedule".into(),
        landscape: true,
        rows,
    });
    Ok(sections)
}

fn strip_row(ctx: &Ctx, sheet: &Sheet, columns: &[&Element], id_w: f32) -> Row {
    let fill = strip_color(ctx.s.color_rules(), &sheet.int_ext, &sheet.time_of_day);
    let ink = text_color_for(fill);
    let mut cells = vec![
        ctx.cell(sheet.scene_number.clone(), 1.3).bold().color(ink),
        ctx.cell(sheet.int_ext.clone(), 1.0).color(ink),
        ctx.cell(sheet.set.clone(), 4.5).color(ink),
        ctx.cell(sheet.time_of_day.clone(), 1.4).color(ink),
        ctx.cell(sheet.pages.to_string(), 1.2)
            .align(Align::Right)
            .color(ink),
    ];
    for (i, e) in columns.iter().enumerate() {
        let present = sheet.elements.contains(&e.id);
        let text = if present {
            column_label(e, i)
        } else {
            String::new()
        };
        let mut cell = Cell::new(text, id_w, ctx.base * 0.8)
            .align(Align::Center)
            .bold();
        // The column keeps its place on every strip; a filled box marks who is in the scene.
        cell.fill = Some(if present {
            [0xFF, 0xFF, 0xFF]
        } else {
            [0xEC, 0xEC, 0xEC]
        });
        cells.push(cell);
    }
    Row::single(cells).with_fill(fill)
}

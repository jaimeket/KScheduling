//! Element List and Element Detail.

use ksched_core::{CategoryId, Element, ElementId, Item};
use ksched_engine::Calendar;
use ksched_i18n::t;

use super::{BAND, Ctx, date_text};
use crate::defs::{PageBreak, ReportError};
use crate::doc::{Align, Cell, CellImage, Row, RowKind, Section};

/// Elements of a category in Board ID order (numbers first), then by name.
fn elements_of<'a>(ctx: &Ctx<'a>, cat: CategoryId) -> Vec<&'a Element> {
    let mut list: Vec<&Element> = ctx.s.elements().filter(|e| e.category == cat).collect();
    if let Some(only) = ctx.def.element {
        list.retain(|e| e.id == only);
    }
    list.sort_by(|a, b| {
        ksched_core::ops::natural_cmp(&a.board_id, &b.board_id)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    list
}

/// The strips of the Sub-Board in order, with the shooting day each is on.
fn scheduled<'a>(
    ctx: &'a Ctx,
    calendar: &'a Calendar,
) -> Vec<(&'a ksched_core::Sheet, Option<&'a ksched_engine::DayInfo>)> {
    ctx.first_sub()
        .items
        .iter()
        .filter_map(|i| {
            if let Item::Strip(id) = i {
                ctx.s.sheet(*id)
            } else {
                None
            }
        })
        .map(|sh| (sh, calendar.day_of(sh.id)))
        .collect()
}

pub(super) fn list(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let calendar = ctx.calendar(ctx.first_sub());
    let strips = scheduled(ctx, &calendar);
    let mut rows: Vec<Row> = Vec::new();
    for cat in ctx.categories() {
        let elements = elements_of(ctx, cat);
        if elements.is_empty() {
            continue;
        }
        rows.push(
            Row::single(vec![ctx.cell(ctx.category_name(cat), 1.0).bold()])
                .kind(RowKind::Heading)
                .keep_with_next(),
        );
        rows.push(
            Row::single(vec![
                ctx.cell(t!("report.board_id"), 1.0).bold(),
                ctx.cell(t!("report.name"), 4.0).bold(),
                ctx.cell(t!("report.scenes"), 1.2)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.scene"), 5.0).bold(),
                ctx.cell(t!("report.days"), 1.2).bold().align(Align::Right),
                ctx.cell(t!("report.day"), 4.0).bold(),
            ])
            .with_fill(BAND)
            .kind(RowKind::Header),
        );
        for e in elements {
            let mine: Vec<_> = strips
                .iter()
                .filter(|(sh, _)| sh.elements.contains(&e.id))
                .collect();
            let mut days: Vec<u32> = mine
                .iter()
                .filter_map(|(_, d)| d.map(|d| d.number))
                .collect();
            days.dedup();
            days.sort_unstable();
            days.dedup();
            rows.push(Row::single(vec![
                ctx.cell(e.board_id.clone(), 1.0),
                ctx.cell(e.name.clone(), 4.0),
                ctx.cell(mine.len().to_string(), 1.2).align(Align::Right),
                ctx.cell(
                    mine.iter()
                        .map(|(sh, _)| sh.scene_number.clone())
                        .collect::<Vec<_>>()
                        .join(", "),
                    5.0,
                )
                .wrapped(),
                ctx.cell(days.len().to_string(), 1.2).align(Align::Right),
                ctx.cell(
                    days.iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", "),
                    4.0,
                )
                .wrapped(),
            ]));
        }
    }
    Ok(vec![Section {
        name: "Elements".into(),
        landscape: false,
        rows,
    }])
}

pub(super) fn detail(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let calendar = ctx.calendar(ctx.first_sub());
    let strips = scheduled(ctx, &calendar);
    let mut rows: Vec<Row> = Vec::new();
    let chosen: Vec<ElementId> = ctx
        .categories()
        .into_iter()
        .flat_map(|c| elements_of(ctx, c))
        .map(|e| e.id)
        .collect();
    for id in chosen {
        let Some(e) = ctx.s.element(id) else { continue };
        let mine: Vec<_> = strips
            .iter()
            .filter(|(sh, day)| {
                sh.elements.contains(&id)
                    && (ctx.def.from.is_none() && ctx.def.to.is_none()
                        || ctx.in_range(day.and_then(|d| d.date)))
            })
            .collect();
        if mine.is_empty() {
            continue;
        }
        let first = rows.len();
        let label = if e.board_id.is_empty() {
            e.name.clone()
        } else {
            format!("{}  {}", e.board_id, e.name)
        };
        let mut heading = vec![
            ctx.cell(label, 6.0).bold(),
            ctx.cell(ctx.category_name(e.category), 4.0)
                .align(Align::Right),
        ];
        // The element's first picture, small, at the right of its heading.
        let picture = e
            .images
            .first()
            .and_then(|h| ctx.s.image(h))
            .and_then(|i| CellImage::new(&i.hash, i.data.clone(), 80.0));
        if picture.is_some() {
            heading.push(
                Cell::new("", 2.5, ctx.base)
                    .align(Align::Right)
                    .with_image(picture),
            );
        }
        rows.push(
            Row::single(heading)
                .with_fill(BAND)
                .kind(RowKind::Heading)
                .keep_with_next(),
        );
        rows.push(
            Row::single(vec![
                ctx.cell(t!("report.date"), 3.0).bold(),
                ctx.cell(t!("report.day"), 1.0).bold(),
                ctx.cell(t!("report.scene"), 1.5).bold(),
                ctx.cell(t!("scene_header.set"), 6.0).bold(),
            ])
            .kind(RowKind::Header),
        );
        for (sh, day) in mine {
            rows.push(Row::single(vec![
                ctx.cell(
                    day.and_then(|d| d.date).map(date_text).unwrap_or_default(),
                    3.0,
                ),
                ctx.cell(day.map(|d| d.number.to_string()).unwrap_or_default(), 1.0),
                ctx.cell(sh.scene_number.clone(), 1.5),
                ctx.cell(format!("{} {}", sh.int_ext, sh.set).trim().to_string(), 6.0),
            ]));
        }
        if ctx.def.page_break == PageBreak::PerDay && first > 0 {
            rows[first].page_break_before = true;
        }
    }
    Ok(vec![Section {
        name: "Element Detail".into(),
        landscape: false,
        rows,
    }])
}

//! Breakdown Report: the breakdown sheets on paper, by strip or merged by day.

use std::collections::BTreeMap;

use ksched_core::{CategoryId, Item, Sheet};
use ksched_engine::DayInfo;
use ksched_i18n::t;

use super::{BAND, Ctx, SOFT, date_text, minutes_text, segments};
use crate::defs::{GroupBy, ReportError};
use crate::doc::{Align, Row, RowKind, Section};

fn day_text(day: Option<&DayInfo>) -> String {
    match day {
        Some(d) => {
            let mut s = t!("report.day_title", number = d.number);
            if let Some(date) = d.date {
                s.push_str(&format!("  {}", date_text(date)));
            }
            s
        }
        None => String::new(),
    }
}

fn fact_lines(ctx: &Ctx, sheet: &Sheet) -> Vec<Row> {
    let facts: Vec<(String, String)> = [
        (t!("scene_header.pages"), sheet.pages.to_string()),
        (t!("scene_header.script_pages"), sheet.script_pages.clone()),
        (t!("scene_header.location"), sheet.location.clone()),
        (t!("scene_header.unit"), sheet.unit.clone()),
        (t!("scene_header.sequence"), sheet.sequence.clone()),
        (t!("scene_header.episode"), sheet.episode.clone()),
        (t!("scene_header.script_day"), sheet.script_day.clone()),
        (
            t!("scene_header.shoot_time"),
            sheet.shoot_time.map(|x| x.to_string()).unwrap_or_default(),
        ),
        (
            t!("scene_header.screen_time"),
            sheet.screen_time.map(|x| x.to_string()).unwrap_or_default(),
        ),
        (
            t!("scene_header.sunrise"),
            sheet.sunrise.map(|x| x.to_string()).unwrap_or_default(),
        ),
        (
            t!("scene_header.sunset"),
            sheet.sunset.map(|x| x.to_string()).unwrap_or_default(),
        ),
    ]
    .into_iter()
    .filter(|(_, v)| !v.trim().is_empty() && v != "0")
    .collect();
    facts
        .chunks(4)
        .map(|chunk| {
            let mut cells: Vec<_> = chunk
                .iter()
                .map(|(k, v)| ctx.cell(format!("{k}: {v}"), 1.0))
                .collect();
            // Always four columns, so the facts line up from one line to the next.
            cells.resize_with(4, || ctx.cell("", 1.0));
            Row::single(cells)
        })
        .collect()
}

fn text_rows(ctx: &Ctx, sheet: &Sheet) -> Vec<Row> {
    let mut rows = Vec::new();
    for (label, text) in [
        (t!("scene_header.synopsis"), &sheet.description),
        (t!("scene_header.comments"), &sheet.comments),
    ] {
        if !text.trim().is_empty() {
            rows.push(Row::single(vec![
                ctx.cell(label, 2.0).bold(),
                ctx.cell(text.clone(), 8.0).wrapped(),
            ]));
        }
    }
    rows
}

pub(super) fn build(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let sub = ctx.first_sub();
    let calendar = ctx.calendar(sub);
    let cats = ctx.categories();
    let mut rows: Vec<Row> = Vec::new();
    for seg in segments(&sub.items) {
        let day = seg.day.and_then(|d| calendar.days.get(d));
        let filtering = ctx.def.from.is_some() || ctx.def.to.is_some();
        if filtering && !ctx.in_range(day.and_then(|d| d.date)) {
            continue;
        }
        let strips: Vec<&Sheet> = seg
            .items
            .iter()
            .filter_map(|i| {
                if let Item::Strip(id) = i {
                    ctx.s.sheet(*id)
                } else {
                    None
                }
            })
            .collect();
        if strips.is_empty() {
            continue;
        }
        match ctx.def.group_by {
            GroupBy::Strip => {
                for sheet in strips {
                    let first = rows.len();
                    rows.push(
                        Row::single(vec![
                            ctx.cell(
                                format!("{} {}", t!("report.scene"), sheet.scene_number),
                                2.0,
                            )
                            .bold(),
                            ctx.cell(
                                format!(
                                    "{} {} {}",
                                    sheet.int_ext,
                                    sheet.set,
                                    if sheet.time_of_day.is_empty() {
                                        String::new()
                                    } else {
                                        format!("- {}", sheet.time_of_day)
                                    }
                                )
                                .trim()
                                .to_string(),
                                6.0,
                            )
                            .bold(),
                            ctx.cell(day_text(day), 3.0).align(Align::Right),
                        ])
                        .with_fill(BAND)
                        .kind(RowKind::Heading)
                        .keep_with_next(),
                    );
                    rows.extend(fact_lines(ctx, sheet));
                    rows.extend(text_rows(ctx, sheet));
                    for cat in &cats {
                        let names: Vec<String> = sheet
                            .elements
                            .iter()
                            .filter_map(|e| ctx.s.element(*e))
                            .filter(|e| e.category == *cat)
                            .map(|e| e.name.clone())
                            .collect();
                        if !names.is_empty() {
                            rows.push(
                                Row::single(vec![
                                    ctx.cell(ctx.category_name(*cat), 2.0).bold(),
                                    ctx.cell(names.join(", "), 8.0).wrapped(),
                                ])
                                .with_fill(SOFT),
                            );
                        }
                    }
                    if first > 0 {
                        rows[first].page_break_before = true;
                    }
                }
            }
            GroupBy::Day => {
                let first = rows.len();
                let totals = day.map(|d| {
                    t!(
                        "board_screen.end_of_day_totals",
                        strips = t!("board_screen.strip_count", count = d.totals.strips),
                        pages = d.totals.pages,
                        time = minutes_text(d.totals.minutes)
                    )
                });
                rows.push(
                    Row::single(vec![
                        ctx.cell(day_text(day), 4.0).bold(),
                        ctx.cell(totals.unwrap_or_default(), 6.0)
                            .align(Align::Right),
                    ])
                    .with_fill(BAND)
                    .kind(RowKind::Heading)
                    .keep_with_next(),
                );
                let scenes: Vec<String> = strips
                    .iter()
                    .map(|s| format!("{} {}", s.scene_number, s.set).trim().to_string())
                    .collect();
                rows.push(Row::single(vec![
                    ctx.cell(t!("report.scenes"), 2.0).bold(),
                    ctx.cell(scenes.join("; "), 8.0).wrapped(),
                ]));
                // One merged block per category: each element once, with the scenes it is in.
                for cat in &cats {
                    let mut by_element: BTreeMap<String, Vec<String>> = BTreeMap::new();
                    for sheet in &strips {
                        for e in sheet
                            .elements
                            .iter()
                            .filter_map(|e| ctx.s.element(*e))
                            .filter(|e| e.category == *cat)
                        {
                            by_element
                                .entry(e.name.clone())
                                .or_default()
                                .push(sheet.scene_number.clone());
                        }
                    }
                    if !by_element.is_empty() {
                        let text = by_element
                            .iter()
                            .map(|(n, sc)| format!("{n} [{}]", sc.join(", ")))
                            .collect::<Vec<_>>()
                            .join(", ");
                        rows.push(
                            Row::single(vec![
                                ctx.cell(ctx.category_name(*cat), 2.0).bold(),
                                ctx.cell(text, 8.0).wrapped(),
                            ])
                            .with_fill(SOFT),
                        );
                    }
                }
                if first > 0 {
                    rows[first].page_break_before = true;
                }
            }
        }
    }
    let _ = CategoryId::default();
    Ok(vec![Section {
        name: "Breakdown".into(),
        landscape: false,
        rows,
    }])
}

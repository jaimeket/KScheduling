//! Conflict Report (one row per conflicting strip) and Red Flag Report.

use ksched_core::SubBoardId;
use ksched_engine::conflicts::{conflicts, red_flag_hits};
use ksched_i18n::t;

use super::{BAND, Ctx, date_text, text_on};
use crate::defs::ReportError;
use crate::doc::{Align, Row, RowKind, Section};

fn sub_name(ctx: &Ctx, sub: SubBoardId) -> String {
    ctx.board
        .sub_board(sub)
        .map(|x| x.name.clone())
        .unwrap_or_default()
}

fn element_label(ctx: &Ctx, id: ksched_core::ElementId) -> String {
    ctx.s
        .element(id)
        .map(|e| e.name.clone())
        .unwrap_or_default()
}

pub(super) fn conflicts_report(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let mut rows = vec![
        Row::single(vec![
            ctx.cell(t!("report.date"), 2.5).bold(),
            ctx.cell(t!("flags_report.element"), 3.0).bold(),
            ctx.cell(t!("flags_report.unit"), 3.0).bold(),
            ctx.cell(t!("report.day"), 1.0).bold(),
            ctx.cell(t!("report.scene"), 1.5).bold(),
            ctx.cell(t!("scene_header.set"), 4.0).bold(),
        ])
        .with_fill(BAND)
        .kind(RowKind::Header),
    ];
    for c in conflicts(ctx.s, ctx.board.id)
        .iter()
        .filter(|c| ctx.in_range(Some(c.date)))
    {
        for booking in &c.bookings {
            for sheet in booking.sheets.iter().filter_map(|id| ctx.s.sheet(*id)) {
                rows.push(Row::single(vec![
                    ctx.cell(date_text(c.date), 2.5),
                    ctx.cell(element_label(ctx, c.element), 3.0).bold(),
                    ctx.cell(sub_name(ctx, booking.sub), 3.0),
                    ctx.cell(booking.day_number.to_string(), 1.0),
                    ctx.cell(sheet.scene_number.clone(), 1.5),
                    ctx.cell(
                        format!("{} {}", sheet.int_ext, sheet.set)
                            .trim()
                            .to_string(),
                        4.0,
                    ),
                ]));
            }
        }
    }
    if rows.len() == 1 {
        rows.push(Row::single(vec![
            ctx.cell(t!("flags_report.no_conflicts"), 1.0),
        ]));
    }
    Ok(vec![Section {
        name: "Conflicts".into(),
        landscape: false,
        rows,
    }])
}

pub(super) fn red_flags(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let mut rows = vec![
        Row::single(vec![
            ctx.cell(t!("report.date"), 2.5).bold(),
            ctx.cell(t!("flags_report.element"), 3.0).bold(),
            ctx.cell(t!("flags_report.type"), 2.5).bold(),
            ctx.cell(t!("flags_report.note"), 4.0).bold(),
            ctx.cell(t!("flags_report.status"), 5.0).bold(),
        ])
        .with_fill(BAND)
        .kind(RowKind::Header),
    ];
    let hits: Vec<_> = ctx
        .subs
        .iter()
        .flat_map(|sub| red_flag_hits(ctx.s, ctx.board.id, sub.id))
        .collect();
    let categories = ctx.def.categories.clone();
    let mut flags: Vec<_> = ctx
        .s
        .red_flags()
        .filter(|f| ctx.in_range(Some(f.date)))
        .filter(|f| {
            categories.is_empty()
                || ctx
                    .s
                    .element(f.element)
                    .is_some_and(|e| categories.contains(&e.category))
        })
        .filter(|f| ctx.def.element.is_none_or(|e| e == f.element))
        .filter(|f| {
            let only = ctx.def.only_flags.as_ref();
            only.is_none_or(|only| only.contains(&f.id))
        })
        .collect();
    flags.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| element_label(ctx, a.element).cmp(&element_label(ctx, b.element)))
    });
    for flag in flags {
        let kind = ctx.s.red_flag_type(flag.kind);
        let scheduled: Vec<String> = hits
            .iter()
            .filter(|h| h.flag == flag.id)
            .map(|h| {
                let scenes: Vec<String> = h
                    .sheets
                    .iter()
                    .filter_map(|id| ctx.s.sheet(*id))
                    .map(|s| s.scene_number.clone())
                    .collect();
                format!(
                    "{}: {} {}, {} {}",
                    sub_name(ctx, h.sub),
                    t!("report.day"),
                    h.day_number,
                    t!("report.scene"),
                    scenes.join(", ")
                )
            })
            .collect();
        let mut type_cell = ctx
            .cell(kind.map(|k| k.name.clone()).unwrap_or_default(), 2.5)
            .bold();
        if let Some(k) = kind {
            type_cell = type_cell.fill(k.color).color(text_on(k.color));
        }
        rows.push(Row::single(vec![
            ctx.cell(date_text(flag.date), 2.5),
            ctx.cell(element_label(ctx, flag.element), 3.0).bold(),
            type_cell,
            ctx.cell(flag.note.clone(), 4.0).wrapped(),
            if scheduled.is_empty() {
                ctx.cell(t!("flags_report.not_scheduled"), 5.0)
                    .color([0x66, 0x66, 0x66])
            } else {
                ctx.cell(scheduled.join("; "), 5.0)
                    .wrapped()
                    .bold()
                    .align(Align::Left)
            },
        ]));
    }
    if rows.len() == 1 {
        rows.push(Row::single(vec![
            ctx.cell(t!("flags_report.no_flags"), 1.0),
        ]));
    }
    Ok(vec![Section {
        name: "Red Flags".into(),
        landscape: false,
        rows,
    }])
}

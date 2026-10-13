//! Daily Category Total: headcounts per category per shooting day.

use std::collections::BTreeSet;

use ksched_core::{CategoryId, ElementId};
use ksched_i18n::t;

use super::{BAND, Ctx, date_text};
use crate::defs::{QuantityMode, ReportError};
use crate::doc::{Align, Row, RowKind, Section};

pub(super) fn build(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let sub = ctx.first_sub();
    let calendar = ctx.calendar(sub);
    if calendar.days.is_empty() {
        return Err(ReportError::NeedsDayBreaks);
    }
    // Chosen categories, or the ones that have any element on a scheduled strip.
    let used: BTreeSet<CategoryId> = calendar
        .days
        .iter()
        .flat_map(|d| d.strips.iter())
        .filter_map(|id| ctx.s.sheet(*id))
        .flat_map(|sh| sh.elements.iter())
        .filter_map(|e| ctx.s.element(*e))
        .map(|e| e.category)
        .collect();
    let cats: Vec<CategoryId> = if ctx.def.categories.is_empty() {
        ctx.categories()
            .into_iter()
            .filter(|c| used.contains(c))
            .collect()
    } else {
        ctx.categories()
    };
    let w = 1.2;
    let mut head = vec![
        ctx.cell(t!("report.day"), 1.0).bold(),
        ctx.cell(t!("report.date"), 2.5).bold(),
    ];
    head.extend(cats.iter().map(|c| {
        ctx.cell(ctx.category_name(*c), w)
            .bold()
            .align(Align::Right)
            .wrapped()
    }));
    head.push(ctx.cell(t!("report.total"), w).bold().align(Align::Right));
    let mut rows = vec![Row::single(head).with_fill(BAND).kind(RowKind::Header)];

    let mut sums = vec![0u32; cats.len()];
    for day in calendar.days.iter().filter(|d| ctx.in_range(d.date)) {
        let mut cells = vec![
            ctx.cell(day.number.to_string(), 1.0),
            ctx.cell(day.date.map(date_text).unwrap_or_default(), 2.5),
        ];
        let mut total = 0;
        for (i, cat) in cats.iter().enumerate() {
            let per_strip: Vec<Vec<ElementId>> = day
                .strips
                .iter()
                .filter_map(|id| ctx.s.sheet(*id))
                .map(|sh| {
                    sh.elements
                        .iter()
                        .copied()
                        .filter(|e| ctx.s.element(*e).is_some_and(|el| el.category == *cat))
                        .collect()
                })
                .collect();
            let count = match ctx.def.quantity {
                QuantityMode::Daily => per_strip.iter().flatten().collect::<BTreeSet<_>>().len(),
                QuantityMode::Full => per_strip.iter().map(Vec::len).sum(),
            } as u32;
            sums[i] += count;
            total += count;
            cells.push(ctx.cell(count.to_string(), w).align(Align::Right));
        }
        cells.push(ctx.cell(total.to_string(), w).bold().align(Align::Right));
        rows.push(Row::single(cells));
    }
    let mut last = vec![ctx.cell("", 1.0), ctx.cell(t!("report.total"), 2.5).bold()];
    last.extend(
        sums.iter()
            .map(|v| ctx.cell(v.to_string(), w).bold().align(Align::Right)),
    );
    last.push(
        ctx.cell(sums.iter().sum::<u32>().to_string(), w)
            .bold()
            .align(Align::Right),
    );
    rows.push(Row::single(last).with_fill(BAND));
    Ok(vec![Section {
        name: "Daily Totals".into(),
        landscape: cats.len() > 5,
        rows,
    }])
}

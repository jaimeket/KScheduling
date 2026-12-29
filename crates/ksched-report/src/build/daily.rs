//! Daily Category Total: how many of each category every shooting day needs. A `*` marks a total
//! that leaves out what "Use in Daily Qty" is unticked for.

use std::collections::BTreeSet;

use ksched_core::{CategoryId, Sheet};
use ksched_engine::quantity::{self, Quantity};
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
        .flat_map(|sh| sh.element_ids())
        .filter_map(|e| ctx.s.element(e))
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

    let mut sums = vec![Quantity::default(); cats.len()];
    for day in calendar.days.iter().filter(|d| ctx.in_range(d.date)) {
        let mut cells = vec![
            ctx.cell(day.number.to_string(), 1.0),
            ctx.cell(day.date.map(date_text).unwrap_or_default(), 2.5),
        ];
        let sheets: Vec<&Sheet> = day
            .strips
            .iter()
            .filter_map(|id| ctx.s.sheet(*id))
            .collect();
        let mut total = Quantity::default();
        for (sum, cat) in sums.iter_mut().zip(&cats) {
            let strips = sheets.iter().copied();
            let count = match ctx.def.quantity {
                QuantityMode::Daily => quantity::daily(ctx.s, *cat, strips),
                QuantityMode::Full => quantity::full(ctx.s, *cat, strips),
            };
            *sum = *sum + count;
            total = total + count;
            cells.push(ctx.cell(count.text(), w).align(Align::Right));
        }
        cells.push(ctx.cell(total.text(), w).bold().align(Align::Right));
        rows.push(Row::single(cells));
    }
    let mut last = vec![ctx.cell("", 1.0), ctx.cell(t!("report.total"), 2.5).bold()];
    let all: Quantity = sums.iter().copied().sum();
    last.extend(
        sums.iter()
            .chain([&all])
            .map(|v| ctx.cell(v.number(), w).bold().align(Align::Right)),
    );
    rows.push(Row::single(last).with_fill(BAND));
    Ok(vec![Section {
        name: "Daily Totals".into(),
        landscape: cats.len() > 5,
        rows,
    }])
}

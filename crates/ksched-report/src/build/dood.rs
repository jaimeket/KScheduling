//! DOOD Report (the grid, two weeks at a time) and DOOD Summary (totals).

use jiff::civil::Weekday;
use ksched_engine::dood::{self, Code, CompanyDay, DoodRow, SortField, SortRule};
use ksched_i18n::{t, tr};

use super::{BAND, Ctx, date_text};
use crate::defs::ReportError;
use crate::doc::{Align, Cell, Rgb, Row, RowKind, Section};

/// Days per page-width of the grid.
const CHUNK: usize = 14;

fn code_fill(code: Code, company: CompanyDay) -> Option<Rgb> {
    match code {
        Code::Work { .. } => Some([0xC9, 0xE8, 0xC9]),
        Code::Hold => Some([0xFF, 0xE0, 0xA0]),
        Code::Travel | Code::Fitting | Code::Rehearsal => Some([0xF3, 0xD8, 0x75]),
        Code::Unavailable => Some([0xF4, 0xB6, 0xAE]),
        Code::Holiday | Code::Move | Code::Off => Some([0xD6, 0xD6, 0xD6]),
        Code::Blank => matches!(company, CompanyDay::Off).then_some([0xD6, 0xD6, 0xD6]),
    }
}

fn weekday_letter(w: Weekday) -> String {
    let key = match w {
        Weekday::Monday => "mon",
        Weekday::Tuesday => "tue",
        Weekday::Wednesday => "wed",
        Weekday::Thursday => "thu",
        Weekday::Friday => "fri",
        Weekday::Saturday => "sat",
        Weekday::Sunday => "sun",
    };
    tr(&format!("weekdays.{key}")).chars().take(1).collect()
}

fn label(ctx: &Ctx, row: &DoodRow) -> String {
    ctx.s
        .element(row.element)
        .map(|e| {
            if e.board_id.is_empty() {
                e.name.clone()
            } else {
                format!("{}  {}", e.board_id, e.name)
            }
        })
        .unwrap_or_default()
}

/// The grids of every chosen category that has rows. Errors only if there is nothing but a
/// missing start date to blame.
fn grids(ctx: &Ctx) -> Result<Vec<(ksched_core::CategoryId, dood::Dood)>, ReportError> {
    let sub = ctx.first_sub();
    if sub.boneyard {
        return Err(ReportError::NoBoard);
    }
    let mut out = Vec::new();
    let mut needs_start = false;
    for cat in ctx.categories() {
        let Some(mut grid) = dood::compute(
            ctx.s,
            ctx.board.id,
            sub.id,
            cat,
            ctx.def.week_start.weekday(),
        ) else {
            continue;
        };
        needs_start |= grid.needs_start_date;
        if grid.rows.is_empty() {
            continue;
        }
        dood::sort_rows(
            ctx.s,
            &mut grid.rows,
            &[
                SortRule::up(SortField::BoardId),
                SortRule::up(SortField::Name),
            ],
        );
        out.push((cat, grid));
    }
    // Without dates a grid would be partial and misleading: ask for the start date instead.
    if needs_start {
        return Err(ReportError::NeedsStartDate);
    }
    Ok(out)
}

pub(super) fn report(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let mut sections = Vec::new();
    for (cat, grid) in grids(ctx)? {
        let chunks: Vec<(usize, &[jiff::civil::Date])> = grid
            .dates
            .chunks(CHUNK)
            .scan(0, |at, c| {
                let start = *at;
                *at += c.len();
                Some((start, c))
            })
            .collect();
        let last_chunk = chunks.len().saturating_sub(1);
        let mut rows: Vec<Row> = Vec::new();
        for (ci, (start, dates)) in chunks.iter().enumerate() {
            if !dates.iter().any(|d| ctx.in_range(Some(*d))) {
                continue;
            }
            let first_row = rows.len();
            let (a, b) = (dates[0], dates[dates.len() - 1]);
            let mut heading = Row::single(vec![
                ctx.cell(
                    format!(
                        "{}: {} – {}",
                        ctx.category_name(cat),
                        date_text(a),
                        date_text(b)
                    ),
                    1.0,
                )
                .bold(),
            ])
            .kind(RowKind::Heading)
            .keep_with_next();
            heading.page_break_before = ci > 0 && first_row > 0;
            rows.push(heading);
            // Day numbers over weekday letters.
            let mut head = vec![ctx.cell(String::new(), 6.0)];
            for i in 0..CHUNK {
                let text = dates
                    .get(i)
                    .map(|d| format!("{}\n{}", d.day(), weekday_letter(d.weekday())))
                    .unwrap_or_default();
                head.push(
                    Cell::new(text, 1.0, ctx.base * 0.85)
                        .align(Align::Center)
                        .bold(),
                );
            }
            if ci == last_chunk {
                for h in [
                    t!("report.worked"),
                    t!("report.held"),
                    t!("report.travel"),
                    t!("report.fitting"),
                    t!("report.total"),
                ] {
                    head.push(
                        Cell::new(h, 1.5, ctx.base * 0.8)
                            .align(Align::Center)
                            .bold(),
                    );
                }
            }
            rows.push(Row::single(head).with_fill(BAND).kind(RowKind::Header));
            for row in &grid.rows {
                let mut cells = vec![ctx.cell(label(ctx, row), 6.0)];
                for i in 0..CHUNK {
                    match dates.get(i) {
                        Some(_) => {
                            let idx = start + i;
                            let code = row.codes[idx];
                            let mut c = Cell::new(code.label(ctx.s.labels()), 1.0, ctx.base * 0.9)
                                .align(Align::Center);
                            c.fill = code_fill(code, grid.company[idx]);
                            cells.push(c);
                        }
                        None => cells.push(Cell::new("", 1.0, ctx.base)),
                    }
                }
                if ci == last_chunk {
                    for v in [
                        row.tally.worked,
                        row.tally.held,
                        row.tally.travel,
                        row.tally.fitting,
                        row.tally.worked + row.tally.held,
                    ] {
                        cells.push(
                            Cell::new(v.to_string(), 1.5, ctx.base)
                                .align(Align::Center)
                                .bold(),
                        );
                    }
                }
                rows.push(Row::single(cells));
            }
        }
        if !rows.is_empty() {
            sections.push(Section {
                name: ctx.category_name(cat),
                landscape: true,
                rows,
            });
        }
    }
    Ok(sections)
}

pub(super) fn summary(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let mut rows: Vec<Row> = Vec::new();
    for (cat, grid) in grids(ctx)? {
        rows.push(
            Row::single(vec![ctx.cell(ctx.category_name(cat), 1.0).bold()])
                .kind(RowKind::Heading)
                .keep_with_next(),
        );
        rows.push(
            Row::single(vec![
                ctx.cell(t!("report.board_id"), 1.0).bold(),
                ctx.cell(t!("report.name"), 5.0).bold(),
                ctx.cell(t!("report.worked"), 1.3)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.held"), 1.3).bold().align(Align::Right),
                ctx.cell(t!("report.travel"), 1.3)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.fitting"), 1.3)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.rehearsal"), 1.3)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.total"), 1.3).bold().align(Align::Right),
                ctx.cell(t!("report.first"), 2.2).bold(),
                ctx.cell(t!("report.last"), 2.2).bold(),
            ])
            .with_fill(BAND)
            .kind(RowKind::Header),
        );
        let mut totals = [0u32; 6];
        for row in &grid.rows {
            let e = ctx.s.element(row.element);
            let t = &row.tally;
            let date = |d: Option<jiff::civil::Date>| d.map(date_text).unwrap_or_default();
            // Held days are paid too: what the engagement comes to.
            let total = t.worked + t.held;
            let all = [t.worked, t.held, t.travel, t.fitting, t.rehearsal, total];
            for (slot, v) in totals.iter_mut().zip(all) {
                *slot += v;
            }
            rows.push(Row::single(vec![
                ctx.cell(e.map(|e| e.board_id.clone()).unwrap_or_default(), 1.0),
                ctx.cell(e.map(|e| e.name.clone()).unwrap_or_default(), 5.0),
                ctx.cell(t.worked.to_string(), 1.3).align(Align::Right),
                ctx.cell(t.held.to_string(), 1.3).align(Align::Right),
                ctx.cell(t.travel.to_string(), 1.3).align(Align::Right),
                ctx.cell(t.fitting.to_string(), 1.3).align(Align::Right),
                ctx.cell(t.rehearsal.to_string(), 1.3).align(Align::Right),
                ctx.cell(total.to_string(), 1.3).align(Align::Right),
                ctx.cell(date(t.first), 2.2),
                ctx.cell(date(t.last), 2.2),
            ]));
        }
        let mut sum = vec![ctx.cell("", 1.0), ctx.cell(t!("report.total"), 5.0).bold()];
        sum.extend(
            totals
                .iter()
                .map(|v| ctx.cell(v.to_string(), 1.3).bold().align(Align::Right)),
        );
        sum.extend([ctx.cell("", 2.2), ctx.cell("", 2.2)]);
        rows.push(Row::single(sum).with_fill(BAND));
    }
    Ok(vec![Section {
        name: "DOOD Summary".into(),
        landscape: false,
        rows,
    }])
}

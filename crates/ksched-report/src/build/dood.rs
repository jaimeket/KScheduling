//! DOOD Report (the grid, two weeks at a time) and DOOD Summary (totals).

use jiff::civil::Weekday;
use ksched_core::{HeaderKey, Sheet};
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

/// The grid of a category, for the whole schedule or for an episode.
struct Grid {
    category: ksched_core::CategoryId,
    episode: Option<String>,
    grid: dood::Dood,
}

impl Grid {
    fn name(&self, ctx: &Ctx) -> String {
        let category = ctx.category_name(self.category);
        match &self.episode {
            Some(e) => t!("report.episode_grid", episode = e, category = category),
            None => category,
        }
    }
}

/// The grids of every chosen category that has rows, then those of each episode if they are asked for.
/// Errors only if there is nothing but a missing start date to blame.
fn grids(ctx: &Ctx, episodes: bool) -> Result<Vec<Grid>, ReportError> {
    let sub = ctx.first_sub();
    if sub.boneyard {
        return Err(ReportError::NoBoard);
    }
    let mut parts = vec![None];
    if let Some(key) = ctx
        .s
        .header_category(HeaderKey::Episode)
        .filter(|_| episodes)
    {
        let all = ksched_core::ops::elements_in_order(ctx.s, key.id);
        parts.extend(all.into_iter().map(|e| Some(e.name.clone())));
    }
    let mut out = Vec::new();
    let mut needs_start = false;
    let week = ctx.def.week_start.weekday();
    for episode in parts {
        for category in ctx.categories() {
            let (board, sub) = (ctx.board.id, sub.id);
            let grid = match &episode {
                None => dood::compute(ctx.s, board, sub, category, week),
                Some(name) => {
                    let of_it = |x: &Sheet| x.episode == *name;
                    dood::compute_scenes(ctx.s, board, sub, category, &of_it, week)
                }
            };
            let Some(mut grid) = grid else { continue };
            needs_start |= grid.needs_start_date;
            if grid.rows.is_empty() {
                continue;
            }
            let order = [SortField::BoardId, SortField::Name].map(SortRule::up);
            dood::sort_rows(ctx.s, &mut grid.rows, &order);
            out.push(Grid {
                category,
                episode: episode.clone(),
                grid,
            });
        }
    }
    // Without dates a grid would be partial and misleading: ask for the start date instead.
    if needs_start {
        return Err(ReportError::NeedsStartDate);
    }
    Ok(out)
}

/// `A`, `Z`, `AA`: the name of a column in a spreadsheet.
fn column(mut at: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (at % 26) as u8) as char);
        if at < 26 {
            return name;
        }
        at = at / 26 - 1;
    }
}

/// Counts the codes of a row, so that the totals follow a letter changed in the spreadsheet. `None` if
/// that does not come to `total`, such as when two codes were given the same letters: then the number
/// is written as it is.
fn count_formula(
    row: &[String],
    from: &str,
    to: &str,
    codes: &[String],
    total: u32,
) -> Option<String> {
    let same = |a: &String, b: &String| a.to_lowercase() == b.to_lowercase();
    let found = row.iter().filter(|c| codes.iter().any(|x| same(x, c)));
    if found.count() != total as usize || codes.iter().any(|c| c.is_empty() || c.contains('[')) {
        return None;
    }
    let mut list: Vec<String> = Vec::new();
    for code in codes {
        // `*`, `?` and `~` mean something to Excel, and a quote would end the text.
        let mut text = String::from("\"=");
        for c in code.chars() {
            match c {
                '*' | '?' | '~' => text.extend(['~', c]),
                '"' => text.push_str("\"\""),
                _ => text.push(c),
            }
        }
        text.push('"');
        if !list.contains(&text) {
            list.push(text);
        }
    }
    let list = list.join(",");
    Some(format!("SUMPRODUCT(COUNTIF({from}[0]:{to}[0],{{{list}}}))"))
}

/// The DOOD Report as one wide table with live totals.
fn spreadsheet(ctx: &Ctx, g: &Grid) -> Section {
    let grid = &g.grid;
    let labels = ctx.s.labels();
    let shown: Vec<usize> = (0..grid.dates.len())
        // Whole weeks, as on paper.
        .filter(|i| {
            let week = grid.dates.chunks(7).nth(i / 7).unwrap_or_default();
            week.iter().any(|d| ctx.in_range(Some(*d)))
        })
        .collect();
    let head = |text: String| ctx.cell(text, 1.0).bold().align(Align::Center);
    let mut titles = vec![
        ctx.cell(t!("report.board_id"), 1.0).bold(),
        ctx.cell(t!("report.name"), 5.0).bold(),
    ];
    let date = |i: &usize| {
        let d = grid.dates[*i];
        head(format!("{}\n{}", date_text(d), weekday_letter(d.weekday())))
    };
    titles.extend(shown.iter().map(date));
    let totals = ["worked", "held", "travel", "fitting", "total"];
    titles.extend(totals.map(|k| head(tr(&format!("report.{k}")))));
    let mut rows = vec![Row::single(titles).with_fill(BAND).kind(RowKind::Header)];

    let first = column(2);
    let last = column(1 + shown.len().max(1));
    let at = |n: usize| column(2 + shown.len() + n);
    let mut works = Vec::new();
    for bits in 0..16u8 {
        let on = |bit: u8| bits & bit != 0;
        let code = Code::Work {
            start: on(1),
            finish: on(2),
            pickup: on(4),
            drop: on(8),
        };
        works.push(code.label(labels));
    }
    let label = |code: Code| code.label(labels);
    works.extend([Code::Travel, Code::Fitting, Code::Rehearsal].map(label));
    let mut company = works.clone();
    // Holidays and company moves are paid to whoever is on hold.
    company.extend([Code::Holiday, Code::Move].map(label));
    for row in &grid.rows {
        let e = ctx.s.element(row.element);
        let mut cells = vec![
            ctx.cell(e.map(|e| e.board_id.clone()).unwrap_or_default(), 1.0),
            ctx.cell(e.map(|e| e.name.clone()).unwrap_or_default(), 5.0),
        ];
        let mut codes = Vec::new();
        for i in &shown {
            let text = row.codes[*i].label(labels);
            let mut cell = ctx.cell(text.clone(), 1.0).align(Align::Center);
            cell.fill = code_fill(row.codes[*i], grid.company[*i]);
            cells.push(cell);
            codes.push(text);
        }
        let t = &row.tally;
        let count = |codes_of: &[String], n| count_formula(&codes, &first, &last, codes_of, n);
        let worked = count(&works, t.worked).or_else(|| count(&company, t.worked));
        let one = |code: Code, n| count(&[label(code)], n);
        let sum = format!("{}[0]+{}[0]", at(0), at(1));
        for (n, formula) in [
            (t.worked, worked),
            (t.held, one(Code::Hold, t.held)),
            (t.travel, one(Code::Travel, t.travel)),
            (t.fitting, one(Code::Fitting, t.fitting)),
            (t.worked + t.held, Some(sum)),
        ] {
            let cell = ctx.cell(n.to_string(), 1.0).bold().align(Align::Center);
            cells.push(cell.formula(formula));
        }
        rows.push(Row::single(cells));
    }
    let mut foot = vec![ctx.cell("", 1.0), ctx.cell(t!("report.total"), 5.0).bold()];
    foot.extend(shown.iter().map(|_| ctx.cell("", 1.0)));
    let tallies = || grid.rows.iter().map(|r| &r.tally);
    let all: [u32; 5] = [
        tallies().map(|t| t.worked).sum(),
        tallies().map(|t| t.held).sum(),
        tallies().map(|t| t.travel).sum(),
        tallies().map(|t| t.fitting).sum(),
        tallies().map(|t| t.worked + t.held).sum(),
    ];
    for (n, total) in all.into_iter().enumerate() {
        let c = at(n);
        let sum = format!("SUM({c}[-{}]:{c}[-1])", grid.rows.len());
        let cell = ctx.cell(total.to_string(), 1.0).bold().align(Align::Center);
        foot.push(cell.formula(Some(sum)));
    }
    rows.push(Row::single(foot).with_fill(BAND));
    Section {
        name: g.name(ctx),
        landscape: true,
        rows,
    }
}

pub(super) fn report(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let mut sections = Vec::new();
    for g in grids(ctx, ctx.def.per_episode)? {
        if ctx.sheet {
            sections.push(spreadsheet(ctx, &g));
            continue;
        }
        let grid = &g.grid;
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
                    format!("{}: {} – {}", g.name(ctx), date_text(a), date_text(b)),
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
                name: g.name(ctx),
                landscape: true,
                rows,
            });
        }
    }
    if ctx.def.summary && !sections.is_empty() {
        sections.extend(summary(ctx)?);
    }
    Ok(sections)
}

pub(super) fn summary(ctx: &Ctx) -> Result<Vec<Section>, ReportError> {
    let mut rows: Vec<Row> = Vec::new();
    for g in grids(ctx, false)? {
        let grid = &g.grid;
        rows.push(
            Row::single(vec![ctx.cell(g.name(ctx), 1.0).bold()])
                .kind(RowKind::Heading)
                .keep_with_next(),
        );
        rows.push(
            Row::single(vec![
                ctx.cell(t!("report.board_id"), 1.0).bold(),
                ctx.cell(t!("report.name"), 4.0).bold(),
                ctx.cell(t!("report.worked"), 1.6)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.held"), 1.6).bold().align(Align::Right),
                ctx.cell(t!("report.travel"), 1.6)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.fitting"), 1.6)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.rehearsal"), 1.9)
                    .bold()
                    .align(Align::Right),
                ctx.cell(t!("report.total"), 1.6).bold().align(Align::Right),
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
                ctx.cell(e.map(|e| e.name.clone()).unwrap_or_default(), 4.0),
                ctx.cell(t.worked.to_string(), 1.6).align(Align::Right),
                ctx.cell(t.held.to_string(), 1.6).align(Align::Right),
                ctx.cell(t.travel.to_string(), 1.6).align(Align::Right),
                ctx.cell(t.fitting.to_string(), 1.6).align(Align::Right),
                ctx.cell(t.rehearsal.to_string(), 1.9).align(Align::Right),
                ctx.cell(total.to_string(), 1.6).align(Align::Right),
                ctx.cell(date(t.first), 2.2),
                ctx.cell(date(t.last), 2.2),
            ]));
        }
        let mut sum = vec![ctx.cell("", 1.0), ctx.cell(t!("report.total"), 4.0).bold()];
        sum.extend(
            totals
                .iter()
                .zip([1.6, 1.6, 1.6, 1.6, 1.9, 1.6])
                .map(|(v, w)| ctx.cell(v.to_string(), w).bold().align(Align::Right)),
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

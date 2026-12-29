//! Report builders: each turns a schedule and a [`ReportDef`] into a [`Document`].

mod breakdown;
mod calendar;
mod daily;
mod dood;
mod elements;
mod flags;
mod oneline;
mod strips;
mod vertical;

use jiff::civil::Date;
use ksched_core::design::StripLayout;
use ksched_core::{Board, CategoryId, HeaderLayout, Item, Schedule, Sheet, SubBoard};
use ksched_engine::Calendar;
use ksched_i18n::{t, tr};

use crate::defs::{ReportDef, ReportError, ReportKind};
use crate::doc::{Cell, Cover, Document, HeaderInfo, PageTexts, Rgb, Row, Section};
use crate::page::{Page, page_frame};

pub(crate) const DARK: Rgb = [0x2B, 0x2B, 0x2B];
pub(crate) const BLACK: Rgb = [0, 0, 0];
pub(crate) const BAND: Rgb = [0xE4, 0xE4, 0xE4];
pub(crate) const SOFT: Rgb = [0xF4, 0xF4, 0xF4];

/// Everything a builder needs, resolved once.
pub(crate) struct Ctx<'a> {
    pub s: &'a Schedule,
    pub def: &'a ReportDef,
    pub board: &'a Board,
    pub subs: Vec<&'a SubBoard>,
    pub layout: StripLayout,
    /// Base font size in points.
    pub base: f32,
    /// For a spreadsheet: no pages to fit on.
    pub sheet: bool,
}

impl<'a> Ctx<'a> {
    fn new(s: &'a Schedule, def: &'a ReportDef) -> Result<Self, ReportError> {
        let board = match def.board {
            Some(id) => s.board(id),
            None => s.boards().first(),
        }
        .ok_or(ReportError::NoBoard)?;
        let mut subs: Vec<&SubBoard> = def
            .subs
            .iter()
            .filter_map(|id| board.sub_board(*id))
            .collect();
        if subs.is_empty() {
            subs.extend(
                board
                    .sub_boards
                    .iter()
                    .find(|x| !x.boneyard)
                    .or(board.sub_boards.first()),
            );
        }
        if subs.is_empty() {
            return Err(ReportError::NoBoard);
        }
        let layout = s
            .layout(def.layout.unwrap_or(board.layout))
            .or_else(|| s.layout(board.layout))
            .or_else(|| s.layouts().first())
            .cloned()
            .ok_or(ReportError::NoBoard)?;
        Ok(Ctx {
            s,
            def,
            board,
            subs,
            layout,
            base: def.font.points(),
            sheet: false,
        })
    }

    pub fn cell(&self, text: impl Into<String>, weight: f32) -> Cell {
        Cell::new(text, weight, self.base)
    }

    pub fn first_sub(&self) -> &'a SubBoard {
        self.subs[0]
    }

    pub fn calendar(&self, sub: &SubBoard) -> Calendar {
        ksched_engine::shoot_calendar(self.s, self.board.id, sub.id).unwrap_or_default()
    }

    /// The categories to list: the chosen ones, else every category (in order).
    pub fn categories(&self) -> Vec<CategoryId> {
        if self.def.categories.is_empty() {
            self.s.categories().map(|c| c.id).collect()
        } else {
            self.def
                .categories
                .iter()
                .copied()
                .filter(|c| self.s.category(*c).is_some())
                .collect()
        }
    }

    pub fn category_name(&self, id: CategoryId) -> String {
        self.s
            .category(id)
            .map(|c| match &c.builtin {
                Some(key) => tr(&format!("categories.{key}")),
                None => c.name.clone(),
            })
            .unwrap_or_default()
    }

    pub fn in_range(&self, date: Option<Date>) -> bool {
        if self.def.from.is_none() && self.def.to.is_none() {
            return true;
        }
        let Some(d) = date else { return false };
        self.def.from.is_none_or(|f| d >= f) && self.def.to.is_none_or(|t| d <= t)
    }

    /// A note row for a report with nothing to show.
    pub fn nothing(&self) -> Section {
        Section {
            name: "Report".into(),
            landscape: false,
            rows: vec![Row::single(vec![
                self.cell(t!("report.nothing_to_show"), 1.0).wrapped(),
            ])],
        }
    }
}

/// Items of a Sub-Board cut into days: everything up to and including a Day Break is one day.
pub(crate) struct Segment {
    pub items: Vec<Item>,
    /// Index into [`Calendar::days`]; `None` for the strips below the last Day Break.
    pub day: Option<usize>,
}

pub(crate) fn segments(items: &[Item]) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut current = Vec::new();
    let mut day = 0;
    for item in items {
        current.push(*item);
        if matches!(item, Item::DayBreak(_)) {
            out.push(Segment {
                items: std::mem::take(&mut current),
                day: Some(day),
            });
            day += 1;
        }
    }
    if !current.is_empty() {
        out.push(Segment {
            items: current,
            day: None,
        });
    }
    out
}

/// Black or white, whichever reads better on `fill`.
pub(crate) fn text_on(fill: Rgb) -> Rgb {
    let l =
        (0.2126 * f32::from(fill[0]) + 0.7152 * f32::from(fill[1]) + 0.0722 * f32::from(fill[2]))
            / 255.0;
    if l > 0.5 { [0, 0, 0] } else { [255, 255, 255] }
}

pub(crate) fn minutes_text(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

pub(crate) fn date_text(date: Date) -> String {
    ksched_layout::format_date(date)
}

fn header(s: &Schedule, def: &ReportDef, today: Date) -> HeaderInfo {
    let p = s.production();
    let title = if p.title.trim().is_empty() {
        s.name().to_string()
    } else {
        p.title.clone()
    };
    HeaderInfo {
        production: title,
        company: p.company.clone(),
        show_production: def.header.production,
        show_date: def.header.date,
        show_page_numbers: def.header.page_numbers,
        printed: today.strftime("%b %d, %Y").to_string(),
        layout: None,
    }
}

pub fn kind_title(kind: ReportKind) -> String {
    match kind {
        ReportKind::OneLine => t!("report_kinds.one_line"),
        ReportKind::OneLineVertical => t!("report_kinds.one_line_vertical"),
        ReportKind::ShootingSchedule => t!("report_kinds.shooting"),
        ReportKind::Dood => t!("report_kinds.dood"),
        ReportKind::DoodSummary => t!("report_kinds.dood_summary"),
        ReportKind::DailyCategoryTotal => t!("report_kinds.daily_total"),
        ReportKind::Breakdown => t!("report_kinds.breakdown"),
        ReportKind::Calendar => t!("report_kinds.calendar"),
        ReportKind::ElementList => t!("report_kinds.element_list"),
        ReportKind::ElementDetail => t!("report_kinds.element_detail"),
        ReportKind::Conflict => t!("flags_report.conflict"),
        ReportKind::RedFlag => t!("flags_report.red_flag"),
    }
}

/// The names of a scene's elements of a category, with how many. `ids` puts the Board ID first.
pub(crate) fn element_text(
    ctx: &Ctx,
    sheet: &Sheet,
    category: CategoryId,
    ids: bool,
) -> Vec<String> {
    let mut out = Vec::new();
    for id in sheet.all_element_ids() {
        let Some(e) = ctx.s.element(id).filter(|e| e.category == category) else {
            continue;
        };
        let mut text = e.name.clone();
        if ids && !e.board_id.trim().is_empty() {
            text = format!("{}. {text}", e.board_id.trim());
        }
        let mut assigned = sheet.elements.iter().filter(|a| a.element == id);
        if let Some(n) = assigned.find_map(|a| a.quantity) {
            text = format!("{text} ({n})");
        }
        out.push(text);
    }
    out
}

/// The fields of a header layout, as they are written in it.
pub const HEADER_FIELDS: [&str; 13] = [
    "title",
    "company",
    "producer",
    "director",
    "first_ad",
    "prepared_by",
    "report",
    "board",
    "sub_boards",
    "dates",
    "date",
    "page",
    "pages",
];

/// The header a new header layout starts with. It looks like the usual one.
pub fn new_header_layout(name: &str) -> HeaderLayout {
    let line = |t: &str| t.to_string();
    HeaderLayout {
        name: name.into(),
        left: vec![line("{title}"), line("{company}")],
        center: vec![line("{report}"), line("{sub_boards}")],
        right: vec![line("{date}"), line("{dates}")],
        footer: [
            line("{prepared_by}"),
            String::new(),
            line("{page} / {pages}"),
        ],
    }
}

/// Puts the values in a line. `None` for a line whose fields are all empty, such as `Director: ` for a
/// production without one.
fn fill_line(line: &str, values: &[(&str, String)]) -> Option<String> {
    let mut out = line.to_string();
    let (mut fields, mut empty) = (0, 0);
    for (name, value) in values {
        let field = format!("{{{name}}}");
        if out.contains(&field) {
            fields += 1;
            empty += usize::from(value.is_empty());
            out = out.replace(&field, value);
        }
    }
    let numbers = line.contains("{page}") || line.contains("{pages}");
    (numbers || fields == 0 || empty < fields).then_some(out)
}

/// The first and last date of the days that print.
fn dates_text(ctx: &Ctx) -> String {
    let calendars = ctx.subs.iter().map(|sub| ctx.calendar(sub));
    let days = calendars.flat_map(|c| c.days).filter_map(|d| d.date);
    let dates: Vec<Date> = days.filter(|d| ctx.in_range(Some(*d))).collect();
    match (dates.iter().min(), dates.iter().max()) {
        (Some(a), Some(b)) if a == b => date_text(*a),
        (Some(a), Some(b)) => format!("{} \u{2013} {}", date_text(*a), date_text(*b)),
        _ => String::new(),
    }
}

/// Fills in the header layout and the cover.
fn dress(ctx: &Ctx, doc: &mut Document, layout: Option<&HeaderLayout>) {
    let p = ctx.s.production();
    let dates = dates_text(ctx);
    let sub_boards = sub_boards(ctx);
    if let Some(layout) = layout {
        let values = [
            ("title", doc.header.production.clone()),
            ("company", p.company.clone()),
            ("producer", p.producer.clone()),
            ("director", p.director.clone()),
            ("first_ad", p.first_ad.clone()),
            ("prepared_by", p.prepared_by.clone()),
            ("report", doc.title.clone()),
            ("board", ctx.board.name.clone()),
            ("sub_boards", sub_boards.clone()),
            ("dates", dates.clone()),
            ("date", doc.header.printed.clone()),
        ];
        let lines = |lines: &[String]| -> Vec<String> {
            lines.iter().filter_map(|l| fill_line(l, &values)).collect()
        };
        doc.header.layout = Some(PageTexts {
            top: [
                lines(&layout.left),
                lines(&layout.center),
                lines(&layout.right),
            ],
            foot: layout
                .footer
                .each_ref()
                .map(|l| fill_line(l, &values).unwrap_or_default()),
        });
    }
    if ctx.def.cover {
        let people = [
            (t!("reports_screen.production_producer"), &p.producer),
            (t!("reports_screen.production_director"), &p.director),
            (t!("reports_screen.production_first_ad"), &p.first_ad),
            (t!("reports_screen.production_prepared_by"), &p.prepared_by),
        ];
        let known = people
            .into_iter()
            .filter(|(_, name)| !name.trim().is_empty());
        let about = [sub_boards, dates, doc.header.printed.clone()];
        doc.cover = Some(Cover {
            title: doc.header.production.clone(),
            company: p.company.clone(),
            report: doc.title.clone(),
            about: about.into_iter().filter(|x| !x.is_empty()).collect(),
            people: known.map(|(role, name)| (role, name.clone())).collect(),
        });
    }
}

fn sub_boards(ctx: &Ctx) -> String {
    let names: Vec<&str> = ctx.subs.iter().map(|x| x.name.as_str()).collect();
    names.join(", ")
}

/// A report with its title and nothing in it.
fn bare(ctx: &Ctx, today: Date) -> Document {
    let title = match ctx.def.title.trim() {
        "" => kind_title(ctx.def.kind),
        own => own.to_string(),
    };
    Document {
        title,
        subtitle: format!("{} — {}", ctx.board.name, sub_boards(ctx)),
        header: header(ctx.s, ctx.def, today),
        ..Default::default()
    }
}

/// How a header layout looks on this report.
pub fn header_preview(
    s: &Schedule,
    def: &ReportDef,
    layout: &HeaderLayout,
    today: Date,
) -> Result<Page, ReportError> {
    let ctx = Ctx::new(s, def)?;
    let mut doc = bare(&ctx, today);
    dress(&ctx, &mut doc, Some(layout));
    Ok(page_frame(&doc, &def.page))
}

/// Builds a report. `today` is printed in the page header.
pub fn build(s: &Schedule, def: &ReportDef, today: Date) -> Result<Document, ReportError> {
    build_with(Ctx::new(s, def)?, today)
}

/// Builds a report for a spreadsheet, where a table can be as wide as it needs.
pub fn build_sheet(s: &Schedule, def: &ReportDef, today: Date) -> Result<Document, ReportError> {
    let ctx = Ctx::new(s, def)?;
    build_with(Ctx { sheet: true, ..ctx }, today)
}

fn build_with(ctx: Ctx, today: Date) -> Result<Document, ReportError> {
    let (s, def) = (ctx.s, ctx.def);
    let sections = match def.kind {
        ReportKind::OneLine => oneline::build(&ctx, false)?,
        ReportKind::OneLineVertical => vertical::build(&ctx)?,
        ReportKind::ShootingSchedule => oneline::build(&ctx, true)?,
        ReportKind::Dood => dood::report(&ctx)?,
        ReportKind::DoodSummary => dood::summary(&ctx)?,
        ReportKind::DailyCategoryTotal => daily::build(&ctx)?,
        ReportKind::Breakdown => breakdown::build(&ctx)?,
        ReportKind::Calendar => calendar::build(&ctx)?,
        ReportKind::ElementList => elements::list(&ctx)?,
        ReportKind::ElementDetail => elements::detail(&ctx)?,
        ReportKind::Conflict => flags::conflicts_report(&ctx)?,
        ReportKind::RedFlag => flags::red_flags(&ctx)?,
    };
    let sections = if sections.iter().all(|sec| sec.rows.is_empty()) {
        vec![ctx.nothing()]
    } else {
        sections
    };
    let mut doc = bare(&ctx, today);
    doc.sections = sections;
    let mut layouts = s.header_layouts().iter();
    let layout = layouts.find(|l| l.name == def.header_layout);
    dress(&ctx, &mut doc, layout);
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::{GroupBy, PageBreak, QuantityMode, ReportDef, ReportKind};
    use crate::doc::RowKind;
    use crate::fixture::{Fixture, production, start};
    use crate::page::PageStyle;
    use crate::{paginate, pdf};
    use jiff::civil::date;
    use ksched_core::{BoardCommand, Command};

    fn doc(f: &Fixture, def: &ReportDef) -> Document {
        build(f.history.schedule(), def, date(2026, 10, 13)).unwrap()
    }

    fn lines(d: &Document) -> Vec<String> {
        d.dump().lines().map(str::to_string).collect()
    }

    #[test]
    fn one_line_has_strips_banners_shoot_days_and_end_of_day_rows() {
        let f = production();
        let d = doc(&f, &ReportDef::new(ReportKind::OneLine));
        assert_eq!(d.title, "One-line Schedule");
        assert_eq!(d.header.production, "Night Train");
        assert_eq!(d.header.printed, "Oct 13, 2026");
        let rows = &d.sections[0].rows;
        // strip 1, strip 2, shoot day, end of day, banner, strip 3, shoot day, end, strip 4, shoot day, end, strip 5
        assert_eq!(rows.len(), 12, "{}", d.dump());
        assert!(rows[0].text().starts_with("1\tINT\tKITCHEN\tDAY"));
        assert_eq!(rows[0].lines.len(), 2, "two layout rows");
        assert_eq!(
            rows[0].fill,
            Some([0xF2, 0xF2, 0xF2]),
            "interior day is white"
        );
        assert!(rows[2].text().contains("Shoot Day #1") && rows[2].text().contains("Fri Oct 16"));
        assert!(rows[3].text().contains("End of Day #1") && rows[3].text().contains("2 strips"));
        assert!(rows[4].text().contains("STATION UNIT") && rows[4].text().contains("0:30"));
        assert!(rows[6].text().contains("Shoot Day #2") && rows[6].text().contains("Mon Oct 19"));
        assert_eq!(
            rows[11].text().split('\t').next(),
            Some("5"),
            "the unscheduled strip is last"
        );
    }

    #[test]
    fn one_line_filters_by_date_and_breaks_pages_per_day() {
        let f = production();
        let mut def = ReportDef::new(ReportKind::OneLine);
        def.from = Some(date(2026, 10, 19));
        def.to = Some(date(2026, 10, 19));
        let rows = &doc(&f, &def).sections[0].rows;
        assert_eq!(rows.len(), 4, "banner, strip 3, shoot day, end of day");
        assert!(rows.iter().any(|r| r.text().contains("Mon Oct 19")));

        let mut def = ReportDef::new(ReportKind::OneLine);
        def.page_break = PageBreak::PerDay;
        let rows = &doc(&f, &def).sections[0].rows;
        let breaks: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.page_break_before)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(
            breaks,
            [4, 8, 11],
            "each day after the first, and the unscheduled tail"
        );
        let pages = paginate(&doc(&f, &def), &PageStyle::default());
        assert_eq!(pages.len(), 4);
    }

    #[test]
    fn one_line_can_hide_banners_and_shoot_days_or_print_a_selection() {
        let f = production();
        let mut def = ReportDef::new(ReportKind::OneLine);
        def.show_banners = false;
        def.show_shoot_days = false;
        assert_eq!(doc(&f, &def).sections[0].rows.len(), 12 - 1 - 3);

        let items = &f
            .history
            .schedule()
            .board(f.board)
            .unwrap()
            .sub_board(f.sub)
            .unwrap()
            .items;
        let mut def = ReportDef::new(ReportKind::OneLine);
        def.only_items = Some(vec![items[0], items[1]]);
        let rows = &doc(&f, &def).sections[0].rows;
        assert_eq!(rows.len(), 2);

        // A selected day break prints, with the numbers of its whole day.
        def.only_items = Some(vec![items[1], items[2]]);
        let d = doc(&f, &def);
        let text = d.dump();
        assert!(text.contains("End of Day #1"), "{text}");
        assert!(text.contains("2 strips"), "{text}");
    }

    #[test]
    fn strips_print_with_the_marks_and_the_lines_the_layout_and_the_report_ask_for() {
        use crate::page::{LineMode, Op};
        let mut f = production();
        with_double_booking(&mut f);
        let def = ReportDef::new(ReportKind::OneLine);
        let count = |f: &Fixture, style: &PageStyle| {
            let pages = paginate(&doc(f, &def), style);
            let ops = pages.iter().flat_map(|p| &p.ops);
            let marks = ops.clone().filter(|o| matches!(o, Op::Mark { .. })).count();
            let lines = ops.filter(|o| matches!(o, Op::Line { .. })).count();
            (marks, lines)
        };
        let usual = PageStyle::default();
        let (marks, lines) = count(&f, &usual);
        assert_eq!(marks, 1, "ANA is on two units on the first day");
        let bare = PageStyle {
            lines: LineMode::None,
            ..usual
        };
        assert!(count(&f, &bare).1 < lines);

        let mut layout = f.history.schedule().layouts()[0].clone();
        layout.show_conflicts = false;
        let change = BoardCommand::UpdateLayout(layout);
        f.history
            .execute(ksched_core::Command::Board(change))
            .unwrap();
        assert_eq!(count(&f, &usual).0, 0);
    }

    /// The layouts of the two reference pictures: Movie Magic Scheduling 10's Board (four rows, a
    /// Shoot Day of four rows) and version 6's (a scene number over two rows, INT over D/N).
    fn reference_layouts(s: &Schedule) -> [ksched_core::design::StripLayout; 2] {
        use ksched_core::design::{BarDesign, Cell, FieldKind as F, FontSize, StripLayout};
        let cats: Vec<CategoryId> = s.categories().map(|c| c.id).collect();
        let mut all = s.categories();
        let extras = all.find(|c| c.builtin.as_deref() == Some("background_actors"));
        let (cast, extras) = (cats[0], extras.unwrap().id);
        let cell = Cell::new;
        let text = |t: &str| F::CustomText(t.into());
        let below = |mut c: Cell| {
            c.style.merge_down = 1;
            c.style.bold = true;
            c
        };
        let quantities = vec![
            cell(F::ElementQuantity(cast), 2),
            cell(F::ElementQuantity(extras), 3),
        ];
        let light = vec![cell(F::Sunrise, 2), cell(F::Sunset, 3)];
        let mut modern = StripLayout {
            rows: vec![
                vec![
                    cell(F::SceneNumber, 6),
                    cell(F::IntExt, 6),
                    cell(F::Set, 20),
                    cell(F::DayNight, 18),
                    cell(text("Cast"), 10),
                    cell(F::IdList(cast), 20),
                ],
                vec![
                    cell(F::Space, 6),
                    cell(F::Synopsis, 44),
                    cell(F::Location, 20),
                    cell(F::ScreenTime, 10),
                ],
                light.clone(),
                quantities.clone(),
            ],
            ..s.layouts()[0].clone()
        };
        modern.bars.shoot_day = Some(BarDesign {
            rows: vec![
                vec![cell(F::DayTitle, 2), cell(F::ShootingDate, 3)],
                light,
                quantities,
            ],
            fill: Some([0x22; 3]),
            ..Default::default()
        });
        let mut legacy = StripLayout {
            rows: vec![
                vec![
                    below(cell(F::SceneNumber, 8)),
                    cell(F::IntExt, 6),
                    cell(F::Set, 40),
                    cell(text("Pag:"), 5),
                    cell(F::Pages, 6),
                    below(cell(F::IdList(cast), 14)),
                    below(cell(F::Location, 21)),
                ],
                vec![
                    cell(F::DayNight, 6),
                    cell(F::Synopsis, 40),
                    cell(text("Est:"), 5),
                    cell(F::ShootTime, 6),
                ],
            ],
            ..s.layouts()[0].clone()
        };
        for c in legacy.rows.iter_mut().flatten() {
            c.size = FontSize::Small;
        }
        [modern, legacy]
    }

    #[test]
    fn the_reference_layouts_can_be_made_and_print_as_the_board_shows_them() {
        use crate::page::Op;
        use ksched_core::{Command, Item};
        let mut f = production();
        let mut layouts = reference_layouts(f.history.schedule());
        let of_day_one = [
            vec![
                "Shoot Day #1",
                "Sunrise 00:00",
                "Sunset 00:00",
                "Cast Members (2)",
                "Background Actors (0)",
                "Synopsis of scene 1.",
            ],
            vec!["KITCHEN", "Pag:", "Est:", "02:00", "Synopsis of scene 1."],
        ];
        for (layout, wanted) in layouts.iter_mut().zip(of_day_one) {
            let change = BoardCommand::UpdateLayout(layout.clone());
            f.history.execute(Command::Board(change)).unwrap();
            let s = f.history.schedule();
            let style = PageStyle::default();
            let page = &paginate(&doc(&f, &ReportDef::new(ReportKind::OneLine)), &style)[0];
            for text in wanted {
                assert!(page.texts().contains(&text), "{text}: {:?}", page.texts());
            }

            // What the Board draws, one strip below the other, at its own size.
            let board = s.board(f.board).unwrap();
            let sub = board.sub_board(f.sub).unwrap();
            let calendar = ksched_engine::shoot_calendar(s, f.board, f.sub).unwrap();
            let scale = ReportDef::new(ReportKind::OneLine).font.points() / 12.0;
            let width = (page.width - 2.0 * style.margin) / scale;
            let (mut screen, mut y) = (Vec::new(), 0.0);
            let mut put = |strip: &ksched_layout::ResolvedStrip| {
                y += ksched_layout::draw::strip(&mut screen, strip, (0.0, y), width, 1.0);
            };
            for item in &sub.items[..3] {
                match item {
                    Item::Strip(id) => {
                        let day = Some(&calendar.days[0]);
                        let sheet = s.sheet(*id).unwrap();
                        put(&ksched_layout::resolve_strip(layout, sheet, s, day));
                    }
                    Item::DayBreak(_) => {
                        let (day, label) = (&calendar.days[0], "");
                        let shoot = ksched_layout::Bar::ShootDay { day, label };
                        put(&ksched_layout::resolve_bar(layout, &shoot, s));
                        let end = ksched_layout::Bar::DayBreak { day, label };
                        put(&ksched_layout::resolve_bar(layout, &end, s));
                    }
                    Item::Banner(_) => unreachable!("the first day has none"),
                }
            }
            assert!(screen.len() > 20);
            // The same operations on paper, moved and scaled. The page's own heading is first.
            let is_rect = |o: &Op| matches!(o, Op::Rect { .. });
            let printed = &page.ops[page.ops.iter().position(is_rect).unwrap()..];
            assert!(printed.len() >= screen.len());
            let (Op::Rect { x: x0, y: y0, .. }, Op::Rect { .. }) = (&printed[0], &screen[0]) else {
                panic!("a strip starts with its colour");
            };
            let on_paper = |x: f32, y: f32| (x0 + x * scale, y0 + y * scale);
            let near = |a: (f32, f32), b: (f32, f32)| {
                assert!(
                    (a.0 - b.0).abs() < 0.1 && (a.1 - b.1).abs() < 0.1,
                    "{a:?} {b:?}"
                );
            };
            for (a, b) in screen.iter().zip(printed) {
                match (a, b) {
                    (
                        Op::Text {
                            x, y, text, color, ..
                        },
                        Op::Text {
                            x: px,
                            y: py,
                            text: printed,
                            color: ink,
                            ..
                        },
                    ) => {
                        assert_eq!((text, color), (printed, ink));
                        near(on_paper(*x, *y), (*px, *py));
                    }
                    (
                        Op::Rect { x, y, fill, .. },
                        Op::Rect {
                            x: px,
                            y: py,
                            fill: printed,
                            ..
                        },
                    ) => {
                        assert_eq!(fill, printed);
                        near(on_paper(*x, *y), (*px, *py));
                    }
                    (Op::Line { x2, y2, .. }, Op::Line { x2: px, y2: py, .. }) => {
                        near(on_paper(*x2, *y2), (*px, *py))
                    }
                    _ => panic!("{a:?} is printed as {b:?}"),
                }
            }
        }
    }

    #[test]
    fn several_sub_boards_print_in_one_document_with_unit_banners() {
        let mut f = production();
        let id = f.history.schedule_mut_for_ids().new_sub_board_id();
        f.history
            .execute(ksched_core::command::Command::Board(
                BoardCommand::InsertSubBoard {
                    board: f.board,
                    index: 1,
                    sub: ksched_core::SubBoard {
                        id,
                        name: "Unit 2".into(),
                        ..Default::default()
                    },
                },
            ))
            .unwrap();
        let mut def = ReportDef::new(ReportKind::OneLine);
        def.subs = vec![f.sub, id];
        let d = doc(&f, &def);
        // The second unit has nothing to shoot: no banner, and no empty day.
        assert!(!d.dump().contains("Unit 2"), "{}", d.dump());
        // The second one shoots scene 3 again on the first unit's second day.
        let first = f.history.schedule().board(f.board).unwrap();
        let settings = first.sub_board(f.sub).unwrap().settings.clone();
        let set = BoardCommand::SetSubBoardSettings {
            board: f.board,
            id,
            settings: ksched_core::SubBoardSettings {
                start_date: Some(date(2026, 10, 19)),
                ..settings
            },
        };
        f.history.execute(Command::Board(set)).unwrap();
        let mut sheet = f.history.schedule().sheets().next().unwrap().clone();
        sheet.id = f.history.schedule_mut_for_ids().new_sheet_id();
        sheet.scene_number = "77".into();
        let add = ksched_core::ops::add_sheet(f.history.schedule(), sheet, f.board, id, None);
        f.history.execute(add.unwrap()).unwrap();
        let day = f.history.schedule_mut_for_ids().new_day_break_id();
        let add = BoardCommand::InsertDayBreak {
            board: f.board,
            sub: id,
            index: 1,
            day_break: ksched_core::DayBreak {
                id: day,
                label: String::new(),
            },
        };
        f.history.execute(Command::Board(add)).unwrap();
        def.page_break = PageBreak::PerDay;
        let d = doc(&f, &def);
        let text = lines(&d);
        let at = |part: &str| text.iter().position(|l| l.starts_with(part)).expect(part);
        // By date: day 2 of the first unit and day 1 of the second share Monday.
        assert!(at("End of Day #2 Sub-Board 1") < at("Unit 2"), "{text:#?}");
        assert!(at("Unit 2") < at("77\t") && at("77\t") < at("End of Day #1 Unit 2"));
        assert!(at("End of Day #1 Unit 2") < at("End of Day #3 Sub-Board 1"));
        assert_eq!(
            text.last().unwrap().split('\t').next(),
            Some("5"),
            "no date: last"
        );
        let rows = &d.sections[0].rows;
        assert!(!rows[at("Unit 2")].page_break_before, "the same date");
        assert_eq!(rows.iter().filter(|r| r.page_break_before).count(), 3);
        assert!(d.subtitle.contains("Sub-Board 1, Unit 2"));
    }

    #[test]
    fn one_line_vertical_keeps_each_cast_member_in_the_same_column() {
        let f = production();
        let d = doc(&f, &ReportDef::new(ReportKind::OneLineVertical));
        assert_eq!(d.sections.len(), 2, "cover page and schedule");
        let cover = &d.sections[0];
        let text: Vec<String> = cover.rows.iter().map(|r| r.text()).collect();
        assert!(
            text[0].starts_with("Cast ID grid — Cast Members"),
            "{text:?}"
        );
        assert!(
            text.contains(&"1\tANA\t3".to_string()),
            "ANA is in 3 scenes: {text:?}"
        );
        assert!(text.contains(&"3\tCARLA\t2".to_string()));

        let schedule = &d.sections[1];
        assert!(schedule.landscape);
        let header: Vec<&str> = schedule.rows[0].lines[0]
            .iter()
            .map(|c| c.text.as_str())
            .collect();
        assert_eq!(
            &header[5..],
            ["1", "2", "3"],
            "ANA, BEN and CARLA keep columns 1, 2, 3"
        );
        let strips: Vec<&Row> = schedule
            .rows
            .iter()
            .filter(|r| r.lines[0].len() == 8)
            .skip(1)
            .collect();
        let ids = |row: &Row| {
            row.lines[0][5..]
                .iter()
                .map(|c| c.text.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(strips[0]), ["1", "2", ""], "scene 1: ANA and BEN");
        assert_eq!(ids(strips[2]), ["1", "", "3"], "scene 3: ANA and CARLA");
        assert_eq!(strips[0].fill, Some([0xF2, 0xF2, 0xF2]));
        // Present cells are white boxes, absent ones are grey, so the grid reads at a glance.
        assert_eq!(strips[0].lines[0][5].fill, Some([0xFF, 0xFF, 0xFF]));
        assert_eq!(strips[0].lines[0][7].fill, Some([0xEC, 0xEC, 0xEC]));
        assert!(
            schedule
                .rows
                .iter()
                .any(|r| r.text().contains("Shoot Day #1"))
        );
    }

    #[test]
    fn one_line_vertical_limits_the_grid_and_says_so() {
        let f = production();
        let mut def = ReportDef::new(ReportKind::OneLineVertical);
        def.categories = vec![f.history.schedule().categories().nth(6).unwrap().id];
        let d = doc(&f, &def);
        assert!(d.sections[0].rows[0].text().contains("Props"));
        let ids: Vec<&str> = d.sections[1].rows[0].lines[0][5..]
            .iter()
            .map(|c| c.text.as_str())
            .collect();
        assert_eq!(
            ids,
            ["1"],
            "only the GUN, numbered 1 since props have no Board IDs"
        );
    }

    #[test]
    fn shooting_schedule_lists_the_categories_under_each_strip() {
        let f = production();
        let d = doc(&f, &ReportDef::new(ReportKind::ShootingSchedule));
        let text = d.dump();
        assert!(text.contains("\u{2022} 1. ANA / \u{2022} 2. BEN"), "{text}");
        assert!(
            text.contains(
                "Cast Members\tProps\t\t | \u{2022} 1. ANA / \u{2022} 3. CARLA\t\u{2022} GUN"
            ),
            "{text}"
        );
        let mut lists = ReportDef::new(ReportKind::ShootingSchedule);
        lists.look.one_column = true;
        let text = doc(&f, &lists).dump();
        assert!(text.contains("Cast Members\t1. ANA, 2. BEN"), "{text}");
        let rows = &d.sections[0].rows;
        assert!(rows[0].keep_with_next, "a strip stays with its lists");

        let mut def = ReportDef::new(ReportKind::ShootingSchedule);
        def.categories = vec![f.history.schedule().categories().nth(6).unwrap().id];
        let text = doc(&f, &def).dump();
        // The names of the cast; the End of Day still counts them.
        assert!(text.contains("Props\t\t\t | \u{2022} GUN") && !text.contains("Cast Members\t"));
    }

    #[test]
    fn an_element_filter_drops_the_days_without_a_match_and_old_reports_still_open() {
        let f = production();
        let mut def = ReportDef::new(ReportKind::OneLine);
        def.elements = vec![f.carla];
        let text = doc(&f, &def).dump();
        assert!(
            text.contains("End of Day #2") && !text.contains("End of Day #1"),
            "{text}"
        );
        assert!(!text.contains("KITCHEN"), "{text}");

        // It is kept in the schedule whole, and one without the newer settings is read too.
        def.look.title = "Carla's days".into();
        def.look.cover = true;
        let saved = def.save_as("Mine");
        assert_eq!(ReportDef::from_saved(&saved), Some(def));
        let mut old = saved.clone();
        for key in ["look", "elements", "layout", "categories"] {
            old.settings.as_object_mut().unwrap().remove(key);
        }
        let usual = ReportDef::new(ReportKind::OneLine);
        assert_eq!(ReportDef::from_saved(&old), Some(usual));
        old.settings = Default::default();
        assert_eq!(ReportDef::from_saved(&old), None);
    }

    #[test]
    fn a_header_layout_fills_its_fields_and_the_cover_has_no_number() {
        let mut f = production();
        let mut layout = new_header_layout("Mine");
        layout.left.push("Director: {director}".into());
        layout.left.push("Confidential".into());
        let set = BoardCommand::SetHeaderLayouts(vec![layout]);
        f.history.execute(Command::Board(set)).unwrap();
        let mut def = ReportDef::new(ReportKind::OneLine);
        def.page_break = PageBreak::PerDay;
        def.look.header_layout = "Mine".into();
        def.look.cover = true;
        let pages = paginate(&doc(&f, &def), &PageStyle::default());
        assert_eq!(pages.len(), 5);
        let cover = pages[0].texts();
        assert!(cover.contains(&"Night Train") && cover.contains(&"One-line Schedule"));
        assert!(!cover.iter().any(|t| t.contains("/ 4")), "{cover:?}");
        let texts = pages[1].texts();
        assert!(
            texts.contains(&"Confidential") && texts.contains(&"1 / 4"),
            "{texts:?}"
        );
        assert!(!texts.iter().any(|t| t.contains("Director")), "it has none");
        assert!(pages[4].texts().contains(&"4 / 4"));
        // A layout that was deleted: the usual header.
        def.look.header_layout = "Gone".into();
        let pages = paginate(&doc(&f, &def), &PageStyle::default());
        assert!(!pages[1].texts().contains(&"Confidential"));
    }

    #[test]
    fn a_dood_for_each_episode_counts_only_its_scenes() {
        let mut f = production();
        for (at, sheet) in f.history.schedule().clone().sheets().enumerate() {
            let mut sheet = sheet.clone();
            sheet.episode = if at < 2 { "101" } else { "102" }.into();
            f.history.execute(Command::UpdateSheet(sheet)).unwrap();
        }
        let mut def = ReportDef::new(ReportKind::Dood);
        def.look.per_episode = true;
        def.look.summary = false;
        let d = doc(&f, &def);
        let names: Vec<&str> = d.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Cast Members",
                "Props",
                "Episode 101, Cast Members",
                "Episode 102, Cast Members",
                "Episode 102, Props"
            ]
        );
        let first = d.sections[2].rows.iter().map(Row::text).collect::<String>();
        assert!(first.contains("ANA") && !first.contains("CARLA"), "{first}");
        assert!(first.contains("SWF"), "ANA has one day in it: {first}");
    }

    #[test]
    fn a_day_moves_to_the_next_page_rather_than_be_cut() {
        use crate::doc::Cell;
        let row = |text: String, group| Row {
            group: Some(group),
            ..Row::single(vec![Cell::new(text, 1.0, 10.0)])
        };
        // Three days of eighteen rows; two fit on a page.
        let rows = (0..54).map(|i| row(format!("d{} r{i}", i / 18), i / 18));
        let document = Document {
            sections: vec![Section {
                rows: rows.collect(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let pages = paginate(&document, &PageStyle::default());
        assert_eq!(pages.len(), 2);
        assert!(pages[1].texts().contains(&"d2 r36") && !pages[0].texts().contains(&"d2 r36"));
        // A day longer than a page flows on as before.
        let rows = (0..200).map(|i| row(format!("r{i}"), 1));
        let document = Document {
            sections: vec![Section {
                rows: rows.collect(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let pages = paginate(&document, &PageStyle::default());
        assert!(pages.len() > 3 && pages[0].texts().len() > 30);
    }

    #[test]
    fn dood_report_shows_codes_per_element_and_totals() {
        let f = production();
        let mut def = ReportDef::new(ReportKind::Dood);
        let last = doc(&f, &def).sections.pop().unwrap();
        assert_eq!(last.name, "DOOD Summary", "it comes after the grids");
        def.look.summary = false;
        let d = doc(&f, &def);
        let names: Vec<&str> = d.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Cast Members", "Props"], "categories with rows");
        let rows = &d.sections[0].rows;
        let ana = rows.iter().find(|r| r.text().contains("1  ANA")).unwrap();
        let cells: Vec<&str> = ana.lines[0].iter().map(|c| c.text.as_str()).collect();
        // Fri 16 SW, Sat 17 off, Sun 18 off, Mon 19 W, Tue 20 WF: dates start Sunday 11.
        assert_eq!(&cells[1 + 5], &"SW");
        assert_eq!(&cells[1 + 8], &"W");
        assert_eq!(&cells[1 + 9], &"WF");
        let totals: Vec<&str> = cells.iter().rev().take(5).rev().copied().collect();
        assert_eq!(totals, ["3", "0", "0", "0", "3"], "and worked + held");
        let carla = rows.iter().find(|r| r.text().contains("CARLA")).unwrap();
        assert!(
            carla.lines[0].iter().any(|c| c.text == "FT"),
            "the fitting shows"
        );
        assert!(
            ana.lines[0].iter().skip(1).any(|c| c.fill.is_some()),
            "codes are coloured"
        );
        assert!(d.sections[0].landscape);
    }

    #[test]
    fn dood_report_needs_a_start_date_and_summary_totals_add_up() {
        let f = production();
        let d = doc(&f, &ReportDef::new(ReportKind::DoodSummary));
        let text = d.dump();
        let ana = text.lines().find(|l| l.contains("ANA")).unwrap();
        assert!(ana.contains("\t3\t0\t0\t0\t0\t"), "{ana}");
        assert!(ana.contains("Fri Oct 16") && ana.contains("Tue Oct 20"));
        let carla = text.lines().find(|l| l.contains("CARLA")).unwrap();
        assert!(
            carla.contains("\t2\t0\t0\t1\t0\t"),
            "work + fitting: {carla}"
        );
        assert!(text.lines().any(|l| l.contains("Total")));

        let mut g = production();
        g.history
            .execute(ksched_core::command::Command::Board(
                BoardCommand::SetSubBoardSettings {
                    board: g.board,
                    id: g.sub,
                    settings: Default::default(),
                },
            ))
            .unwrap();
        let err = build(
            g.history.schedule(),
            &ReportDef::new(ReportKind::Dood),
            date(2026, 10, 13),
        )
        .unwrap_err();
        assert_eq!(err, ReportError::NeedsStartDate);
    }

    #[test]
    fn daily_category_total_counts_daily_or_full_and_needs_day_breaks() {
        let f = production();
        let d = doc(&f, &ReportDef::new(ReportKind::DailyCategoryTotal));
        let l = lines(&d);
        assert!(l[0].contains("Cast Members") && l[0].contains("Props"));
        assert!(l[1].starts_with("1\tFri Oct 16\t2\t0\t2"), "{}", l[1]);
        assert!(l[2].starts_with("2\tMon Oct 19\t2\t1\t3"), "{}", l[2]);
        assert!(l[3].starts_with("3\tTue Oct 20\t1\t0\t1"), "{}", l[3]);
        assert!(l[4].contains("Total\t5\t1\t6"), "{}", l[4]);

        let mut def = ReportDef::new(ReportKind::DailyCategoryTotal);
        def.quantity = QuantityMode::Full;
        // Day 1: ANA once + BEN twice (scenes 1 and 2) = 3 cast.
        assert!(lines(&doc(&f, &def))[1].starts_with("1\tFri Oct 16\t3"));

        let mut empty =
            ksched_core::History::new(ksched_core::Schedule::with_builtin_categories("E"));
        let _ = &mut empty;
        let err = build(
            empty.schedule(),
            &ReportDef::new(ReportKind::DailyCategoryTotal),
            date(2026, 10, 13),
        )
        .unwrap_err();
        assert_eq!(err, ReportError::NeedsDayBreaks);
    }

    #[test]
    fn daily_totals_add_quantities_and_mark_what_is_left_out() {
        let mut f = production();
        let s = f.history.schedule();
        let sheet = |n: &str| s.sheets().find(|x| x.scene_number == n).unwrap().clone();
        // BEN is in scenes 1 and 2, both on day 1. Cast Members must count for the boxes to matter.
        let (mut one, mut two) = (sheet("1"), sheet("2"));
        one.elements[1].quantity = Some(30);
        two.elements[0].quantity = Some(30);
        two.elements[0].in_daily_qty = false;
        let mut cast = s.categories().next().unwrap().clone();
        cast.use_in_daily_quantity = true;
        for command in [
            ksched_core::Command::UpdateCategory(cast),
            ksched_core::Command::UpdateSheet(one),
            ksched_core::Command::UpdateSheet(two),
        ] {
            f.history.execute(command).unwrap();
        }
        let mut def = ReportDef::new(ReportKind::DailyCategoryTotal);
        let l = lines(&doc(&f, &def));
        assert!(l[1].starts_with("1\tFri Oct 16\t31*\t0\t31*"), "{}", l[1]);
        assert!(l[4].contains("Total\t34*\t1\t35*"), "{}", l[4]);
        def.quantity = QuantityMode::Full;
        let l = lines(&doc(&f, &def));
        assert!(l[1].starts_with("1\tFri Oct 16\t61\t0\t61"), "{}", l[1]);
    }

    #[test]
    fn breakdown_by_strip_has_a_page_per_sheet_and_by_day_merges_the_categories() {
        let f = production();
        let d = doc(&f, &ReportDef::new(ReportKind::Breakdown));
        let rows = &d.sections[0].rows;
        let headings: Vec<&Row> = rows.iter().filter(|r| r.kind == RowKind::Heading).collect();
        assert_eq!(headings.len(), 5);
        assert!(
            headings[0]
                .text()
                .starts_with("Scene 1\tINT KITCHEN - DAY\tDay 1  Fri Oct 16")
        );
        assert!(
            headings.iter().skip(1).all(|r| r.page_break_before) && !headings[0].page_break_before
        );
        assert!(d.dump().contains("Synopsis\tSynopsis of scene 3."));
        assert!(d.dump().contains("Cast Members\tANA, CARLA"));

        let mut def = ReportDef::new(ReportKind::Breakdown);
        def.group_by = GroupBy::Day;
        let d = doc(&f, &def);
        let text = d.dump();
        assert!(text.contains("Day 1  Fri Oct 16\t"));
        assert!(text.contains("ANA [1], BEN [1, 2]"), "{text}");
        assert!(text.contains("Scenes\t1 KITCHEN; 2 ROOF"));
    }

    #[test]
    fn calendar_report_has_a_month_with_days_events_and_totals() {
        let f = production();
        let d = doc(&f, &ReportDef::new(ReportKind::Calendar));
        assert_eq!(d.sections.len(), 1);
        assert_eq!(d.sections[0].name, "October 2026");
        // Heading, weekday header and 5 weeks.
        assert_eq!(d.sections[0].rows.len(), 7);
        let text = d.dump();
        assert!(text.contains("Day 1") && text.contains("Day 3"));
        assert!(text.contains("Wardrobe"), "the fitting event: {text}");
        assert!(
            text.contains("2 sc · 12/8".replace("12/8", "1 4/8").as_str())
                || text.contains("2 sc ·"),
            "{text}"
        );
        let grey = d.sections[0].rows[2..]
            .iter()
            .flat_map(|r| r.lines[0].iter())
            .filter(|c| c.fill == Some([0xD9, 0xD9, 0xD9]))
            .count();
        assert!(grey >= 4, "weekends are shaded: {grey}");
    }

    #[test]
    fn the_week_can_start_on_monday() {
        let f = production();
        let mut def = ReportDef::new(ReportKind::Calendar);
        def.week_start = ksched_core::WeekStart::Monday;
        let d = doc(&f, &def);
        let header: Vec<&str> = d.sections[0].rows[1].lines[0]
            .iter()
            .map(|c| c.text.as_str())
            .collect();
        assert_eq!(header, ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]);
        // Oct 1 2026 is a Thursday: three blank cells first, then the 1st.
        let first_week = &d.sections[0].rows[2].lines[0];
        assert_eq!(
            first_week
                .iter()
                .filter(|c| c.fill == Some([0xF2, 0xF2, 0xF2]))
                .count(),
            3
        );
        assert!(first_week[3].text.starts_with('1'));
        // Day-Out-of-Days grids start the week on Monday as well.
        let mut def = ReportDef::new(ReportKind::Dood);
        def.week_start = ksched_core::WeekStart::Monday;
        let text = doc(&f, &def).dump();
        assert!(text.contains("Cast Members: Mon Oct 12"), "{text}");
    }

    #[test]
    fn element_list_and_detail() {
        let f = production();
        let d = doc(&f, &ReportDef::new(ReportKind::ElementList));
        let text = d.dump();
        assert!(text.contains("1\tANA\t3\t1, 3, 4\t3\t1, 2, 3"), "{text}");
        assert!(text.contains("Props") && text.contains("GUN"));

        let mut def = ReportDef::new(ReportKind::ElementDetail);
        def.element = Some(f.ana);
        let text = doc(&f, &def).dump();
        assert!(text.contains("1  ANA\tCast Members"));
        assert!(text.contains("Fri Oct 16\t1\t1\tINT KITCHEN"));
        assert!(text.contains("Tue Oct 20\t3\t4\tEXT PLATFORM"));
        assert!(!text.contains("BEN"));
    }

    /// A tiny valid PNG.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 30]))
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn element_detail_shows_the_elements_picture_and_the_pdf_embeds_it() {
        use ksched_core::ops::{ImageOwner, add_image};
        let mut f = production();
        let picture = ksched_core::Image::new("ana.png", "png", png(120, 160));
        f.history
            .execute(add_image(f.history.schedule(), ImageOwner::Element(f.ana), picture).unwrap())
            .unwrap();
        let mut def = ReportDef::new(ReportKind::ElementDetail);
        def.element = Some(f.ana);
        let d = doc(&f, &def);
        let heading = d.sections[0]
            .rows
            .iter()
            .find(|r| r.kind == RowKind::Heading)
            .unwrap();
        let image = heading.lines[0]
            .last()
            .unwrap()
            .image
            .as_ref()
            .expect("a picture in the heading");
        assert_eq!((image.width, image.height), (120, 160));
        // Drawn at most 80 pt tall, aspect kept.
        let (w, h) = image.display_size(500.0);
        assert!(
            (h - 80.0).abs() < 0.01 && (w - 60.0).abs() < 0.01,
            "{w} x {h}"
        );
        let pages = paginate(&d, &PageStyle::default());
        let drawn: Vec<_> = pages[0]
            .ops
            .iter()
            .filter(|o| matches!(o, crate::page::Op::Image { .. }))
            .collect();
        assert_eq!(drawn.len(), 1);
        // The heading row made room for it.
        assert!(crate::page::row_height(heading, 540.0) > 80.0);
        // A PDF with a picture is valid and bigger than the same report without it.
        let with = pdf::write(&pages).unwrap();
        assert!(lopdf::Document::load_mem(&with).is_ok());
        let plain = doc(&production(), &{
            let mut d = ReportDef::new(ReportKind::ElementDetail);
            d.element = Some(production().ana);
            d
        });
        let without = pdf::write(&paginate(&plain, &PageStyle::default())).unwrap();
        assert!(with.len() > without.len());
    }

    #[test]
    fn an_empty_report_says_so_instead_of_printing_nothing() {
        let f = production();
        let mut def = ReportDef::new(ReportKind::ElementDetail);
        def.element = Some(f.gun);
        def.from = Some(date(2027, 1, 1));
        let d = doc(&f, &def);
        assert!(d.dump().contains("Nothing to show"));
    }

    #[test]
    fn every_report_becomes_a_valid_pdf() {
        let f = production();
        for kind in ReportKind::ALL {
            let d = doc(&f, &ReportDef::new(kind));
            let pages = paginate(&d, &PageStyle::default());
            let bytes = pdf::write(&pages).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            let parsed =
                lopdf::Document::load_mem(&bytes).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert_eq!(parsed.get_pages().len(), pages.len(), "{kind:?}");
            assert!(!pages[0].ops.is_empty(), "{kind:?}");
        }
    }

    /// A second unit shooting scene 9 with ANA on the same Friday as unit 1's day 1.
    fn with_double_booking(f: &mut Fixture) -> ksched_core::SubBoardId {
        use ksched_core::command::Command;
        let id = f.history.schedule_mut_for_ids().new_sub_board_id();
        f.history
            .execute(Command::Board(BoardCommand::InsertSubBoard {
                board: f.board,
                index: 1,
                sub: ksched_core::SubBoard {
                    id,
                    name: "Unit 2".into(),
                    ..Default::default()
                },
            }))
            .unwrap();
        f.history
            .execute(Command::Board(BoardCommand::SetSubBoardSettings {
                board: f.board,
                id,
                settings: ksched_core::SubBoardSettings {
                    start_date: Some(start()),
                    ..Default::default()
                },
            }))
            .unwrap();
        let sheet = ksched_core::Sheet {
            id: f.history.schedule_mut_for_ids().new_sheet_id(),
            scene_number: "9".into(),
            set: "BRIDGE".into(),
            int_ext: "EXT".into(),
            elements: vec![f.ana.into()],
            ..Default::default()
        };
        let cmd =
            ksched_core::ops::add_sheet(f.history.schedule(), sheet, f.board, id, None).unwrap();
        f.history.execute(cmd).unwrap();
        let brk = f.history.schedule_mut_for_ids().new_day_break_id();
        let at = f
            .history
            .schedule()
            .board(f.board)
            .unwrap()
            .sub_board(id)
            .unwrap()
            .items
            .len();
        f.history
            .execute(Command::Board(BoardCommand::InsertDayBreak {
                board: f.board,
                sub: id,
                index: at,
                day_break: ksched_core::DayBreak {
                    id: brk,
                    label: String::new(),
                },
            }))
            .unwrap();
        id
    }

    #[test]
    fn conflict_report_has_a_row_per_conflicting_strip() {
        let mut f = production();
        let empty = doc(&f, &ReportDef::new(ReportKind::Conflict)).dump();
        assert!(empty.contains("No conflicts."), "{empty}");
        with_double_booking(&mut f);
        let text = doc(&f, &ReportDef::new(ReportKind::Conflict)).dump();
        let rows: Vec<&str> = text.lines().filter(|l| l.contains("ANA")).collect();
        assert_eq!(rows.len(), 2, "{text}");
        assert!(
            rows.iter()
                .any(|r| r.starts_with("Fri Oct 16\tANA\tSub-Board 1\t1\t1\t")),
            "{text}"
        );
        assert!(
            rows.iter()
                .any(|r| r.starts_with("Fri Oct 16\tANA\tUnit 2\t1\t9\tEXT BRIDGE")),
            "{text}"
        );
        // Unit 1's ANA on Monday is not a conflict.
        assert!(!text.contains("Mon Oct 19"));
    }

    #[test]
    fn red_flag_report_shows_flags_and_where_the_element_is_scheduled() {
        use ksched_core::command::Command;
        let mut f = production();
        let kind = f.history.schedule().red_flag_types()[1].id;
        for (el, d, note) in [
            (f.carla, date(2026, 10, 19), "family trip"),
            (f.ben, date(2026, 10, 30), "on leave"),
        ] {
            let id = f.history.schedule_mut_for_ids().new_red_flag_id();
            f.history
                .execute(Command::Board(BoardCommand::InsertRedFlag(
                    ksched_core::RedFlag {
                        id,
                        element: el,
                        date: d,
                        kind,
                        note: note.into(),
                    },
                )))
                .unwrap();
        }
        let d = doc(&f, &ReportDef::new(ReportKind::RedFlag));
        let text = d.dump();
        let carla = text.lines().find(|l| l.contains("CARLA")).unwrap();
        assert!(
            carla.contains("Unavailable\tfamily trip\tSub-Board 1: Day 2, Scene 3"),
            "{carla}"
        );
        let ben = text.lines().find(|l| l.contains("BEN")).unwrap();
        assert!(ben.ends_with("Not scheduled"), "{ben}");
        // The type cell carries the flag colour.
        let row = d.sections[0]
            .rows
            .iter()
            .find(|r| r.text().contains("CARLA"))
            .unwrap();
        assert_eq!(row.lines[0][2].fill, Some([0xC0, 0x39, 0x2B]));

        let mut def = ReportDef::new(ReportKind::RedFlag);
        def.to = Some(date(2026, 10, 20));
        let text = doc(&f, &def).dump();
        assert!(text.contains("CARLA") && !text.contains("BEN"));

        // Only the flags asked for, as from the Red Flags tab; none at all is not the same as all.
        let ben = f
            .history
            .schedule()
            .red_flags()
            .find(|x| x.element == f.ben);
        let mut def = ReportDef::new(ReportKind::RedFlag);
        def.only_flags = Some(vec![ben.unwrap().id]);
        let text = doc(&f, &def).dump();
        assert!(text.contains("BEN") && !text.contains("CARLA"), "{text}");
        def.only_flags = Some(Vec::new());
        let text = doc(&f, &def).dump();
        assert!(!text.contains("BEN") && !text.contains("CARLA"), "{text}");
    }

    #[test]
    fn the_day_out_of_days_prints_the_letters_of_the_schedule() {
        use ksched_core::command::Command;
        let mut f = production();
        let report = ReportDef::new(ReportKind::Dood);
        let ana = |f: &crate::fixture::Fixture| {
            let text = doc(f, &report).dump();
            let row = text.lines().find(|l| l.contains("ANA"));
            row.expect("a row").to_string()
        };
        assert!(ana(&f).contains("SW"), "{}", ana(&f));
        let mut labels = f.history.schedule().labels().clone();
        labels.dood.insert("W".into(), "T".into());
        let set = Command::Board(BoardCommand::SetLabels(labels));
        f.history.execute(set).unwrap();
        let row = ana(&f);
        assert!(row.contains("ST") && !row.contains('W'), "{row}");
    }

    #[test]
    fn start_date_is_the_fridays() {
        assert_eq!(start().weekday(), jiff::civil::Weekday::Friday);
    }
}

#[cfg(test)]
mod samples {
    use super::*;
    use crate::defs::{ReportDef, ReportKind};
    use crate::fixture::production;
    use crate::{paginate, pdf};

    /// Writes one PDF per report to `$KSCHED_SAMPLE_DIR` for a visual check:
    /// `KSCHED_SAMPLE_DIR=/tmp/x cargo test -p ksched-report write_samples -- --ignored`.
    #[test]
    #[ignore]
    fn write_samples() {
        let Ok(dir) = std::env::var("KSCHED_SAMPLE_DIR") else {
            return;
        };
        let mut f = production();
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_fn(90, 120, |x, y| {
            image::Rgb([(x * 2) as u8, (y * 2) as u8, 160])
        })
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
        let picture = ksched_core::Image::new("ana.png", "png", out.into_inner());
        let add = ksched_core::ops::add_image(
            f.history.schedule(),
            ksched_core::ops::ImageOwner::Element(f.ana),
            picture,
        )
        .unwrap();
        f.history.execute(add).unwrap();
        for kind in ReportKind::ALL {
            let doc = build(
                f.history.schedule(),
                &ReportDef::new(kind),
                jiff::civil::date(2026, 10, 13),
            )
            .unwrap();
            let bytes = pdf::write(&paginate(&doc, &Default::default())).unwrap();
            std::fs::write(format!("{dir}/{kind:?}.pdf"), bytes).unwrap();
        }
    }
}

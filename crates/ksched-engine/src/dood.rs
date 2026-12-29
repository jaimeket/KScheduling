//! Day-Out-of-Days (program.md §3.7).
//!
//! [`element_row`] is the rule engine: a pure function from one element's work days, events and
//! rule, plus what kind of day each calendar date is for the company, to a code per date. The
//! rest of this module gathers those inputs from a Sub-Board.
//!
//! The manual describes the rules in prose. Where it is silent the choice made here is listed
//! in `docs/behaviour-notes.md` and marked unverified.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use ksched_core::{
    BoardId, CategoryId, DoodRule, ElementId, Event, EventKind, Item, Labels, PageCount, Schedule,
    Sheet, SubBoardId,
};

use crate::{is_working_day, shoot_calendar};

/// What a calendar date is for the whole company.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompanyDay {
    Working,
    /// A non-working weekday or an off day of the Sub-Board.
    Off,
    Holiday,
    Move,
}

/// What one cell of the grid shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// Not working, not tracked.
    Blank,
    /// Company off day (grey).
    Off,
    /// `W`, `SW`, `WF`, `SWF`, `WD`, `SWD`, `PW`, `PWF`, `PWD`.
    Work {
        start: bool,
        finish: bool,
        pickup: bool,
        drop: bool,
    },
    Hold,
    Travel,
    Fitting,
    Rehearsal,
    /// An Unavailable event.
    Unavailable,
    Holiday,
    Move,
}

impl Code {
    pub fn text(self) -> String {
        match self {
            Code::Blank | Code::Off => String::new(),
            Code::Work {
                start,
                finish,
                pickup,
                drop,
            } => {
                let mut t = String::new();
                if start {
                    t.push('S');
                }
                if pickup {
                    t.push('P');
                }
                t.push('W');
                if finish {
                    t.push('F');
                }
                if drop {
                    t.push('D');
                }
                t
            }
            Code::Hold => "H".into(),
            Code::Travel => "TR".into(),
            Code::Fitting => "FT".into(),
            Code::Rehearsal => "R".into(),
            Code::Unavailable => "U".into(),
            Code::Holiday => "/".into(),
            Code::Move => "M".into(),
        }
    }

    /// The code in the letters the user chose. `SWF` is made of three: start, work and finish.
    pub fn label(self, labels: &Labels) -> String {
        let usual = self.text();
        match self {
            Code::Work { .. } => {
                let mut letter = [0; 4];
                let parts = usual.chars();
                parts
                    .map(|c| labels.dood_code(c.encode_utf8(&mut letter)).to_string())
                    .collect()
            }
            _ => labels.dood_code(&usual).to_string(),
        }
    }

    /// The usual codes that can have other letters, in the order of the key.
    pub const LETTERS: [&str; 12] = ["W", "S", "F", "H", "D", "P", "TR", "FT", "R", "U", "/", "M"];
}

/// Totals for one element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// W days, TR, FT and R days, and `/` and `M` days when holds are on.
    pub worked: u32,
    pub held: u32,
    pub travel: u32,
    pub fitting: u32,
    pub rehearsal: u32,
    /// First and last day the element works in a scheduled strip.
    pub first: Option<Date>,
    pub last: Option<Date>,
}

/// Which gaps of an element become a drop, among those long enough and with nothing in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropRule {
    First,
    /// The first of them, if several are as long.
    Longest,
    Every,
}

/// The manual says "the first available slot", so an element is dropped once. Change it here if
/// the real program is seen to do otherwise.
pub const DROP_RULE: DropRule = DropRule::First;

/// The rules of the Day-Out-of-Days for one element.
///
/// - `work`: dates of the element's strips (the days it works).
/// - `events`: Travel, Fitting, Rehearsal and Unavailable events by date.
/// - `company`: what each date is for the company.
pub fn element_row(
    dates: &[Date],
    work: &BTreeSet<Date>,
    events: &BTreeMap<Date, EventKind>,
    company: &dyn Fn(Date) -> CompanyDay,
    rule: DoodRule,
    drop_rule: DropRule,
) -> (Vec<Code>, Tally) {
    let holds = rule.allow_hold;
    let drops = rule.allow_hold && rule.allow_drop;
    let first = work.iter().next().copied();
    let last = work.iter().next_back().copied();
    let blocks = |d: &Date| {
        matches!(
            events.get(d),
            Some(EventKind::Travel | EventKind::Fitting | EventKind::Rehearsal)
        )
    };

    // Gaps between consecutive work days that become drops: (last work day, pick-up day).
    let days: Vec<Date> = work.iter().copied().collect();
    let mut dropped: Vec<(Date, Date)> = Vec::new();
    if drops {
        for pair in days.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let between = (b - a).get_days() - 1;
            let long_enough =
                between >= 1 && between >= i32::try_from(rule.min_days).unwrap_or(i32::MAX);
            let blocked =
                (1..=between).any(|n| a.checked_add(i64::from(n).days()).is_ok_and(|d| blocks(&d)));
            if long_enough && !blocked {
                dropped.push((a, b));
            }
        }
    }
    match drop_rule {
        DropRule::First => dropped.truncate(1),
        DropRule::Longest => {
            let longest = dropped.iter().map(|(a, b)| (*b - *a).get_days()).max();
            dropped.retain(|(a, b)| Some((*b - *a).get_days()) == longest);
            dropped.truncate(1);
        }
        DropRule::Every => {}
    }
    let in_drop = |d: Date| dropped.iter().any(|(a, b)| *a < d && d < *b);
    let drop_after = |d: Date| dropped.iter().any(|(a, _)| *a == d);
    let pickup_on = |d: Date| dropped.iter().any(|(_, b)| *b == d);
    let within = |d: Date| matches!((first, last), (Some(f), Some(l)) if f < d && d < l);

    let mut tally = Tally {
        first,
        last,
        ..Default::default()
    };
    let codes = dates
        .iter()
        .map(|&d| {
            let code = if work.contains(&d) {
                Code::Work {
                    start: Some(d) == first,
                    finish: Some(d) == last,
                    pickup: pickup_on(d),
                    drop: drop_after(d),
                }
            } else if let Some(kind) = events
                .get(&d)
                .filter(|k| !matches!(k, EventKind::None | EventKind::CameraTest))
            {
                match kind {
                    EventKind::Travel => Code::Travel,
                    EventKind::Fitting => Code::Fitting,
                    EventKind::Rehearsal => Code::Rehearsal,
                    _ => Code::Unavailable,
                }
            } else {
                match company(d) {
                    CompanyDay::Holiday | CompanyDay::Move => {
                        if within(d) && !in_drop(d) {
                            if company(d) == CompanyDay::Holiday {
                                Code::Holiday
                            } else {
                                Code::Move
                            }
                        } else {
                            Code::Off
                        }
                    }
                    CompanyDay::Off => Code::Off,
                    CompanyDay::Working => {
                        if holds && within(d) && !in_drop(d) {
                            Code::Hold
                        } else {
                            Code::Blank
                        }
                    }
                }
            };
            match code {
                Code::Work { .. } => tally.worked += 1,
                Code::Hold => tally.held += 1,
                Code::Travel => {
                    tally.worked += 1;
                    tally.travel += 1;
                }
                Code::Fitting => {
                    tally.worked += 1;
                    tally.fitting += 1;
                }
                Code::Rehearsal => {
                    tally.worked += 1;
                    tally.rehearsal += 1;
                }
                Code::Holiday | Code::Move if holds => tally.worked += 1,
                _ => {}
            }
            code
        })
        .collect();
    (codes, tally)
}

/// The rule that applies to an element on a Sub-Board: the Sub-Board's own rule, else the
/// element's Allow Hold Days with the category's drop defaults.
pub fn rule_for(s: &Schedule, board: BoardId, sub: SubBoardId, element: ElementId) -> DoodRule {
    if let Some(rule) = s
        .board(board)
        .and_then(|b| b.sub_board(sub))
        .and_then(|x| x.dood_rules.get(&element))
    {
        return DoodRule {
            allow_drop: rule.allow_drop && rule.allow_hold,
            ..*rule
        };
    }
    let Some(e) = s.element(element) else {
        return DoodRule::default();
    };
    let cat = s.category(e.category);
    DoodRule {
        allow_hold: e.allow_hold_days,
        allow_drop: e.allow_hold_days && cat.is_some_and(|c| c.allow_drop_pickup),
        min_days: cat.map_or(0, |c| c.min_days_drop_pickup),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoodRow {
    pub element: ElementId,
    pub codes: Vec<Code>,
    pub tally: Tally,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dood {
    /// Consecutive calendar dates, padded to whole weeks.
    pub dates: Vec<Date>,
    pub company: Vec<CompanyDay>,
    pub rows: Vec<DoodRow>,
    /// The Sub-Board has day breaks but no start date: there are no dates to show.
    pub needs_start_date: bool,
}

fn event_days(events: &[&Event], element: ElementId) -> BTreeMap<Date, EventKind> {
    let mut map = BTreeMap::new();
    for e in events.iter().filter(|e| e.elements.contains(&element)) {
        let mut d = e.start;
        while d <= e.end {
            // A blocking event wins over a milder one on the same day.
            let slot = map.entry(d).or_insert(e.kind);
            if matches!(
                e.kind,
                EventKind::Travel | EventKind::Fitting | EventKind::Rehearsal
            ) {
                *slot = e.kind;
            }
            match d.checked_add(1.day()) {
                Ok(next) => d = next,
                Err(_) => break,
            }
        }
    }
    map
}

/// The company day type of a date on a Sub-Board.
pub fn company_day(s: &Schedule, board: BoardId, sub: SubBoardId, date: Date) -> CompanyDay {
    let Some(settings) = s
        .board(board)
        .and_then(|b| b.sub_board(sub))
        .map(|x| &x.settings)
    else {
        return CompanyDay::Off;
    };
    if s.holidays().contains(&date) {
        CompanyDay::Holiday
    } else if s.move_days().contains(&date) {
        CompanyDay::Move
    } else if is_working_day(settings, s.holidays(), date) {
        CompanyDay::Working
    } else {
        CompanyDay::Off
    }
}

/// The grid for one category of a Sub-Board, in scene order: whoever works in the first scene of the
/// Sub-Board is first. `None` if the Board or Sub-Board is missing.
/// `week_start` pads the first and last week (the manual shows weeks Sunday to Saturday).
pub fn compute(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    category: CategoryId,
    week_start: Weekday,
) -> Option<Dood> {
    let only = |c: CategoryId| c == category;
    compute_with(s, board, sub, &only, &|_| true, week_start, DROP_RULE)
}

/// The grid of a category for some of the scenes, such as those of an episode. Starts, finishes and
/// holds are those of these scenes. Whoever is in none of them is left out, whatever their events.
pub fn compute_scenes(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    category: CategoryId,
    scenes: &dyn Fn(&Sheet) -> bool,
    week_start: Weekday,
) -> Option<Dood> {
    let only = |c: CategoryId| c == category;
    let mut grid = compute_with(s, board, sub, &only, scenes, week_start, DROP_RULE)?;
    grid.rows.retain(|r| r.tally.first.is_some());
    Some(grid)
}

/// The grid of every element that can be booked, in the order of the categories.
pub fn compute_all(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    week_start: Weekday,
) -> Option<Dood> {
    let places: HashMap<CategoryId, usize> = s.all_categories().map(|c| c.id).zip(0..).collect();
    let bookable: BTreeSet<CategoryId> = s.bookable_elements().map(|e| e.category).collect();
    let only = |c: CategoryId| bookable.contains(&c);
    let mut grid = compute_with(s, board, sub, &only, &|_| true, week_start, DROP_RULE)?;
    let place = |r: &DoodRow| s.element(r.element).and_then(|e| places.get(&e.category));
    grid.rows.sort_by_key(place);
    Some(grid)
}

/// Whether anyone would be dropped more than once if every gap counted, as in KScheduling 1.0.
/// Their Day-Out-of-Days reads differently now.
pub fn had_more_drops(s: &Schedule) -> bool {
    let twice = |row: &DoodRow| {
        let drops = row.codes.iter();
        let drops = drops.filter(|c| matches!(c, Code::Work { drop: true, .. }));
        drops.count() > 1
    };
    s.boards().iter().any(|b| {
        b.sub_boards.iter().any(|sub| {
            s.all_categories().any(|c| {
                let only = |id: CategoryId| id == c.id;
                compute_with(
                    s,
                    b.id,
                    sub.id,
                    &only,
                    &|_| true,
                    Weekday::Sunday,
                    DropRule::Every,
                )
                .is_some_and(|grid| grid.rows.iter().any(twice))
            })
        })
    })
}

fn compute_with(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    category: &dyn Fn(CategoryId) -> bool,
    scenes: &dyn Fn(&Sheet) -> bool,
    week_start: Weekday,
    drop_rule: DropRule,
) -> Option<Dood> {
    let b = s.board(board)?;
    let sb = b.sub_board(sub)?;
    let calendar = shoot_calendar(s, board, sub)?;
    let mut out = Dood::default();
    if sb.boneyard {
        return Some(out);
    }
    if !calendar.days.is_empty() && calendar.days.iter().any(|d| d.date.is_none()) {
        out.needs_start_date = true;
    }
    let events: Vec<&Event> = sb.events.values().collect();

    // Work days of each element of the category, and the order they first appear in.
    let mut order: Vec<ElementId> = Vec::new();
    let mut work: BTreeMap<ElementId, BTreeSet<Date>> = BTreeMap::new();
    for day in &calendar.days {
        let Some(date) = day.date else { continue };
        for strip in &day.strips {
            for e in s
                .sheet(*strip)
                .filter(|x| scenes(x))
                .into_iter()
                .flat_map(|x| x.all_element_ids())
            {
                if s.element(e).is_some_and(|el| category(el.category)) {
                    let days = work.entry(e).or_default();
                    if days.is_empty() {
                        order.push(e);
                    }
                    days.insert(date);
                }
            }
        }
    }
    let evented: BTreeSet<ElementId> = events
        .iter()
        .filter(|e| !matches!(e.kind, EventKind::None | EventKind::CameraTest))
        .flat_map(|e| e.elements.iter().copied())
        .filter(|id| s.element(*id).is_some_and(|el| category(el.category)))
        .collect();
    // Those with nothing but events go last.
    let mut ids = order;
    ids.extend(evented.iter().filter(|e| !work.contains_key(e)));
    if ids.is_empty() {
        return Some(out);
    }

    // The date range: every work day and event day of the rows, padded to whole weeks.
    let mut all: Vec<Date> = work.values().flatten().copied().collect();
    for id in &ids {
        all.extend(event_days(&events, *id).keys().copied());
    }
    let (min, max) = (*all.iter().min()?, *all.iter().max()?);
    let back = i64::from(
        (min.weekday().to_sunday_zero_offset() + 7 - week_start.to_sunday_zero_offset()) % 7,
    );
    let start = min.checked_sub(back.days()).ok()?;
    let mut end = max;
    while (end - start).get_days() % 7 != 6 {
        end = end.checked_add(1.day()).ok()?;
    }
    // A runaway event must not build a huge grid.
    if (end - start).get_days() > 1500 {
        return Some(out);
    }
    let mut d = start;
    while d <= end {
        out.dates.push(d);
        out.company.push(company_day(s, board, sub, d));
        d = d.checked_add(1.day()).ok()?;
    }
    let company = |date: Date| company_day(s, board, sub, date);
    for id in ids {
        let w = work.remove(&id).unwrap_or_default();
        let ev = event_days(&events, id);
        let rule = rule_for(s, board, sub, id);
        let (codes, tally) = element_row(&out.dates, &w, &ev, &company, rule, drop_rule);
        out.rows.push(DoodRow {
            element: id,
            codes,
            tally,
        });
    }
    Some(out)
}

/// What the grid's rows can be ordered by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortField {
    BoardId,
    Name,
    FirstDay,
    LastDay,
    WorkedDays,
    HeldDays,
}

impl SortField {
    pub const ALL: [SortField; 6] = [
        SortField::BoardId,
        SortField::Name,
        SortField::FirstDay,
        SortField::LastDay,
        SortField::WorkedDays,
        SortField::HeldDays,
    ];
}

/// One rule of the order; up to [`MAX_SORT`] apply in turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortRule {
    pub field: SortField,
    pub descending: bool,
}

pub const MAX_SORT: usize = 4;

impl SortRule {
    pub fn up(field: SortField) -> Self {
        SortRule {
            field,
            descending: false,
        }
    }

    pub fn down(field: SortField) -> Self {
        SortRule {
            field,
            descending: true,
        }
    }
}

/// Orders the rows. Those with nothing to sort by go last in both directions, and equal ones stay as
/// they were.
pub fn sort_rows(s: &Schedule, rows: &mut [DoodRow], rules: &[SortRule]) {
    use std::cmp::Ordering;
    /// Compares what both have; whoever has nothing is last.
    fn known<T>(
        a: Option<T>,
        b: Option<T>,
        down: bool,
        cmp: impl Fn(&T, &T) -> Ordering,
    ) -> Ordering {
        match (a, b) {
            (Some(a), Some(b)) if down => cmp(&b, &a),
            (Some(a), Some(b)) => cmp(&a, &b),
            (a, b) => b.is_some().cmp(&a.is_some()),
        }
    }
    let id = |r: &DoodRow| {
        let e = s.element(r.element)?;
        Some(e.board_id.as_str()).filter(|id| !id.trim().is_empty())
    };
    let name = |r: &DoodRow| s.element(r.element).map(|e| e.name.to_lowercase());
    rows.sort_by(|a, b| {
        let compare = |rule: &SortRule| {
            let down = rule.descending;
            let (x, y) = (&a.tally, &b.tally);
            match rule.field {
                SortField::BoardId => known(id(a), id(b), down, |a, b| {
                    ksched_core::ops::natural_cmp(a, b)
                }),
                SortField::Name => known(name(a), name(b), down, Ord::cmp),
                SortField::FirstDay => known(x.first, y.first, down, Ord::cmp),
                SortField::LastDay => known(x.last, y.last, down, Ord::cmp),
                SortField::WorkedDays => known(Some(x.worked), Some(y.worked), down, Ord::cmp),
                SortField::HeldDays => known(Some(x.held), Some(y.held), down, Ord::cmp),
            }
        };
        let mut found = rules.iter().take(MAX_SORT).map(compare);
        found.find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
    });
}

/// How much an element is used: the scenes of the schedule, and its days on one Sub-Board.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub scenes: usize,
    pub pages: PageCount,
    /// The days it is shot on: End of Day number and, with a start date, the date.
    pub days: Vec<(u32, Option<Date>)>,
    pub events: usize,
}

impl Usage {
    pub fn start(&self) -> Option<Date> {
        self.days.iter().find_map(|d| d.1)
    }

    pub fn finish(&self) -> Option<Date> {
        self.days.iter().rev().find_map(|d| d.1)
    }
}

/// The usage of every element that has any. Without a Sub-Board only the scenes are counted.
pub fn usage(s: &Schedule, sub: Option<(BoardId, SubBoardId)>) -> HashMap<ElementId, Usage> {
    let mut out: HashMap<ElementId, Usage> = HashMap::new();
    for sheet in s.sheets() {
        for e in sheet.all_element_ids() {
            let u = out.entry(e).or_default();
            u.scenes += 1;
            u.pages = PageCount::from_eighths(u.pages.eighths() + sheet.pages.eighths());
        }
    }
    let Some((board, sub)) = sub else { return out };
    for day in shoot_calendar(s, board, sub)
        .into_iter()
        .flat_map(|c| c.days)
    {
        let here = (day.number, day.date);
        for sheet in day.strips.iter().filter_map(|id| s.sheet(*id)) {
            for e in sheet.all_element_ids() {
                let days = &mut out.entry(e).or_default().days;
                if days.last() != Some(&here) {
                    days.push(here);
                }
            }
        }
    }
    let events = s.board(board).and_then(|b| b.sub_board(sub));
    for event in events.into_iter().flat_map(|b| b.events.values()) {
        for e in &event.elements {
            out.entry(*e).or_default().events += 1;
        }
    }
    out
}

/// Items of a Sub-Board that are strips (helper for callers that list a day's strips).
pub fn strips_of(items: &[Item]) -> impl Iterator<Item = ksched_core::SheetId> + '_ {
    items.iter().filter_map(|i| {
        if let Item::Strip(id) = i {
            Some(*id)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::command::Command;
    use ksched_core::{BoardCommand, DayBreak, History, SubBoardSettings, ops};

    /// Two weeks starting on Sunday 2026-10-11: offsets 0 and 7 are Sundays.
    fn day(offset: i64) -> Date {
        jiff::civil::date(2026, 10, 11)
            .checked_add(offset.days())
            .unwrap()
    }

    fn dates() -> Vec<Date> {
        (0..14).map(day).collect()
    }

    /// Weekends are off; `holidays` and `moves` are company days.
    fn company_with(holidays: &[i64], moves: &[i64]) -> impl Fn(Date) -> CompanyDay {
        let (h, m): (Vec<Date>, Vec<Date>) = (
            holidays.iter().map(|d| day(*d)).collect(),
            moves.iter().map(|d| day(*d)).collect(),
        );
        move |d| {
            if h.contains(&d) {
                CompanyDay::Holiday
            } else if m.contains(&d) {
                CompanyDay::Move
            } else if matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday) {
                CompanyDay::Off
            } else {
                CompanyDay::Working
            }
        }
    }

    const NO_HOLD: DoodRule = DoodRule {
        allow_hold: false,
        allow_drop: false,
        min_days: 0,
    };
    const HOLD: DoodRule = DoodRule {
        allow_hold: true,
        allow_drop: false,
        min_days: 0,
    };

    fn drop_rule(min_days: u32) -> DoodRule {
        DoodRule {
            allow_hold: true,
            allow_drop: true,
            min_days,
        }
    }

    struct Case<'a> {
        work: &'a [i64],
        events: &'a [(i64, EventKind)],
        holidays: &'a [i64],
        moves: &'a [i64],
        rule: DoodRule,
    }

    /// The codes for the 14 days joined by spaces, with `.` for blank and `#` for company off.
    fn run(c: Case) -> (String, Tally) {
        run_with(c, DROP_RULE)
    }

    fn run_with(c: Case, drop_rule: DropRule) -> (String, Tally) {
        let work = c.work.iter().map(|d| day(*d)).collect();
        let events = c.events.iter().map(|(d, k)| (day(*d), *k)).collect();
        let company = company_with(c.holidays, c.moves);
        let (codes, tally) = element_row(&dates(), &work, &events, &company, c.rule, drop_rule);
        let text: Vec<String> = codes
            .iter()
            .map(|code| match code {
                Code::Blank => ".".into(),
                Code::Off => "#".into(),
                other => other.text(),
            })
            .collect();
        (text.join(" "), tally)
    }

    fn case<'a>(work: &'a [i64], rule: DoodRule) -> Case<'a> {
        Case {
            work,
            events: &[],
            holidays: &[],
            moves: &[],
            rule,
        }
    }

    #[test]
    fn start_work_finish_and_plain_work() {
        let (row, t) = run(case(&[1, 2, 3], NO_HOLD));
        assert_eq!(row, "# SW W WF . . # # . . . . . #");
        assert_eq!((t.worked, t.held), (3, 0));
        assert_eq!((t.first, t.last), (Some(day(1)), Some(day(3))));
    }

    #[test]
    fn single_day_engagement_is_swf() {
        let (row, t) = run(case(&[2], NO_HOLD));
        assert_eq!(row.split(' ').nth(2), Some("SWF"));
        assert_eq!(t.worked, 1);
    }

    #[test]
    fn weekend_work_is_ordinary_work() {
        let (row, _) = run(case(&[5, 6, 8], NO_HOLD));
        let cells: Vec<&str> = row.split(' ').collect();
        assert_eq!(
            (cells[5], cells[6], cells[7]),
            ("SW", "W", "#"),
            "Sunday between is a company off day"
        );
        assert_eq!(cells[8], "WF");
    }

    #[test]
    fn holds_fill_working_days_between_first_and_last_only_when_allowed() {
        // Monday and the next Monday: Tue-Fri are working days, the weekend is off.
        let (row, t) = run(case(&[1, 8], HOLD));
        assert_eq!(row, "# SW H H H H # # WF . . . . #");
        assert_eq!((t.worked, t.held), (2, 4));
        let (row, t) = run(case(&[1, 8], NO_HOLD));
        assert_eq!(row, "# SW . . . . # # WF . . . . #");
        assert_eq!((t.worked, t.held), (2, 0));
    }

    #[test]
    fn days_the_element_already_works_are_not_holds() {
        let (row, t) = run(case(&[1, 3, 5], HOLD));
        assert_eq!(
            row.split(' ').skip(1).take(5).collect::<Vec<_>>(),
            ["SW", "H", "W", "H", "WF"]
        );
        assert_eq!((t.worked, t.held), (3, 2));
    }

    #[test]
    fn holiday_and_move_days_inside_the_engagement_show_and_count_only_with_holds() {
        let mut c = case(&[1, 5], HOLD);
        c.holidays = &[3];
        c.moves = &[4];
        let (row, t) = run(c);
        assert_eq!(
            row.split(' ').skip(1).take(5).collect::<Vec<_>>(),
            ["SW", "H", "/", "M", "WF"]
        );
        assert_eq!((t.worked, t.held), (4, 1), "2 work + / + M; one hold");

        let mut c = case(&[1, 5], NO_HOLD);
        c.holidays = &[3];
        c.moves = &[4];
        let (row, t) = run(c);
        assert_eq!(
            row.split(' ').skip(1).take(5).collect::<Vec<_>>(),
            ["SW", ".", "/", "M", "WF"]
        );
        assert_eq!(t.worked, 2, "shown but not counted without holds");
    }

    #[test]
    fn slash_and_m_are_hidden_before_start_after_finish_and_with_no_work() {
        let mut c = case(&[2, 3], HOLD);
        c.holidays = &[1, 4];
        c.moves = &[5];
        let (row, t) = run(c);
        // Monday (before SW), Thursday and Friday (after WF): grey, not / or M.
        assert_eq!(
            row.split(' ').skip(1).take(5).collect::<Vec<_>>(),
            ["#", "SW", "WF", "#", "#"]
        );
        assert_eq!(t.worked, 2);

        let mut c = case(&[], HOLD);
        c.holidays = &[3];
        let (row, t) = run(c);
        assert!(!row.contains('/'));
        assert_eq!(t, Tally::default());
    }

    #[test]
    fn a_drop_blanks_the_gap_and_marks_the_last_and_first_work_days() {
        // Monday, then the next Monday: 6 calendar days between.
        let (row, t) = run(case(&[1, 8], drop_rule(3)));
        assert_eq!(row, "# SWD . . . . # # PWF . . . . #");
        assert_eq!((t.worked, t.held), (2, 0), "dropped days are not tallied");
    }

    #[test]
    fn no_slash_or_hold_inside_a_drop() {
        let mut c = case(&[1, 8], drop_rule(3));
        c.holidays = &[3];
        let (row, _) = run(c);
        assert_eq!(
            row.split(' ').nth(3),
            Some("#"),
            "holiday inside a drop is grey"
        );
    }

    #[test]
    fn a_gap_shorter_than_the_minimum_is_held_not_dropped() {
        // Monday and Thursday: 2 days between, minimum 3.
        let (row, t) = run(case(&[1, 4], drop_rule(3)));
        assert_eq!(
            row.split(' ').skip(1).take(4).collect::<Vec<_>>(),
            ["SW", "H", "H", "WF"]
        );
        assert_eq!(t.held, 2);
        // Minimum 2 is met: it drops.
        let (row, _) = run(case(&[1, 4], drop_rule(2)));
        assert_eq!(
            row.split(' ').skip(1).take(4).collect::<Vec<_>>(),
            ["SWD", ".", ".", "PWF"]
        );
    }

    #[test]
    fn travel_fitting_and_rehearsal_block_a_drop() {
        for (kind, text) in [
            (EventKind::Travel, "TR"),
            (EventKind::Fitting, "FT"),
            (EventKind::Rehearsal, "R"),
        ] {
            let mut c = case(&[1, 8], drop_rule(3));
            let events = [(3, kind)];
            c.events = &events;
            let (row, t) = run(c);
            let cells: Vec<&str> = row.split(' ').collect();
            assert_eq!(cells[1], "SW", "no drop: {kind:?}");
            assert_eq!(cells[3], text);
            assert_eq!(cells[2], "H");
            assert_eq!(t.held, 3, "Tue, Thu and Fri are held; Wed is the event");
        }
    }

    #[test]
    fn unavailable_events_do_not_block_a_drop_and_are_not_tallied() {
        let mut c = case(&[1, 8], drop_rule(3));
        c.events = &[(3, EventKind::Unavailable)];
        let (row, t) = run(c);
        let cells: Vec<&str> = row.split(' ').collect();
        assert_eq!((cells[1], cells[3]), ("SWD", "U"));
        assert_eq!(t.worked, 2);
    }

    #[test]
    fn events_alone_show_and_count() {
        let mut c = case(&[], NO_HOLD);
        c.events = &[
            (2, EventKind::Travel),
            (3, EventKind::Fitting),
            (4, EventKind::Rehearsal),
            (5, EventKind::CameraTest),
            (1, EventKind::None),
        ];
        let (row, t) = run(c);
        assert_eq!(
            row.split(' ').skip(1).take(5).collect::<Vec<_>>(),
            [".", "TR", "FT", "R", "."]
        );
        assert_eq!((t.worked, t.travel, t.fitting, t.rehearsal), (3, 1, 1, 1));
        assert_eq!((t.first, t.last), (None, None));
    }

    #[test]
    fn a_work_day_wins_over_an_event_on_the_same_day() {
        let mut c = case(&[2], NO_HOLD);
        c.events = &[(2, EventKind::Travel)];
        let (row, t) = run(c);
        assert_eq!(row.split(' ').nth(2), Some("SWF"));
        assert_eq!((t.worked, t.travel), (1, 0));
    }

    #[test]
    fn several_drops_make_pickup_and_drop_on_the_same_day() {
        let work = [1, 5, 9];
        let (row, _) = run_with(case(&work, drop_rule(2)), DropRule::Every);
        let cells: Vec<&str> = row.split(' ').collect();
        assert_eq!(cells[1], "SWD");
        assert_eq!(cells[5], "PWD", "Friday picks up and drops again");
        assert_eq!(cells[9], "PWF");
    }

    #[test]
    fn an_element_is_dropped_once_in_the_first_gap_that_is_long_enough() {
        // Gaps of 1, 2, 4 and 2 days, with a minimum of 2.
        let work = [0, 2, 5, 10, 13];
        let row = |rule| run_with(case(&work, drop_rule(2)), rule).0;
        assert_eq!(DROP_RULE, DropRule::First);
        let cells = |rule| {
            let row = row(rule);
            let row: Vec<&str> = row.split(' ').collect();
            work.map(|d| row[d as usize].to_string())
        };
        assert_eq!(cells(DropRule::First), ["SW", "WD", "PW", "W", "WF"]);
        assert_eq!(cells(DropRule::Longest), ["SW", "W", "WD", "PW", "WF"]);
        assert_eq!(cells(DropRule::Every), ["SW", "WD", "PWD", "PWD", "PWF"]);
        // The gaps that were not used are held.
        assert!(row(DropRule::First).starts_with("SW H WD . . PW # # H H W"));
    }

    #[test]
    fn dropping_needs_holds_to_be_allowed() {
        let rule = DoodRule {
            allow_hold: false,
            allow_drop: true,
            min_days: 1,
        };
        let (row, _) = run(case(&[1, 8], rule));
        assert!(!row.contains('D'));
    }

    #[test]
    fn codes_render_as_the_manual_spells_them() {
        let w = |start, finish, pickup, drop| {
            Code::Work {
                start,
                finish,
                pickup,
                drop,
            }
            .text()
        };
        assert_eq!(w(false, false, false, false), "W");
        assert_eq!(w(true, false, false, false), "SW");
        assert_eq!(w(false, true, false, false), "WF");
        assert_eq!(w(true, true, false, false), "SWF");
        assert_eq!(w(false, false, false, true), "WD");
        assert_eq!(w(true, false, false, true), "SWD");
        assert_eq!(w(false, false, true, false), "PW");
        assert_eq!(w(false, true, true, false), "PWF");
    }

    // ------------------------------------------------------------ whole Sub-Board

    /// Strips become shoot days of one strip each; `days[i]` lists the cast on day i+1.
    fn schedule_with_days(
        days: &[&[&str]],
        start: Option<Date>,
    ) -> (History, BoardId, SubBoardId, CategoryId) {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let cast = h.schedule().categories().next().unwrap().id;
        let mut by_name: BTreeMap<String, ElementId> = BTreeMap::new();
        for names in days {
            for n in *names {
                if !by_name.contains_key(*n) {
                    let e = ops::new_element(h.schedule_mut_for_ids(), cast, n, None).unwrap();
                    by_name.insert((*n).into(), e.id);
                    h.execute(Command::InsertElement(e)).unwrap();
                }
            }
        }
        h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
            board,
            id: sub,
            settings: SubBoardSettings {
                start_date: start,
                ..Default::default()
            },
        }))
        .unwrap();
        for names in days {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let sheet = ksched_core::Sheet {
                id,
                elements: names.iter().map(|n| by_name[*n].into()).collect(),
                location: "Stage 1".into(),
                ..Default::default()
            };
            let last = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .last()
                .copied();
            let cmd = ops::add_sheet(h.schedule(), sheet, board, sub, last).unwrap();
            h.execute(cmd).unwrap();
            let brk = h.schedule_mut_for_ids().new_day_break_id();
            let at = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .len();
            h.execute(Command::Board(BoardCommand::InsertDayBreak {
                board,
                sub,
                index: at,
                day_break: DayBreak {
                    id: brk,
                    label: String::new(),
                },
            }))
            .unwrap();
        }
        (h, board, sub, cast)
    }

    fn name_of(h: &History, id: ElementId) -> String {
        h.schedule().element(id).unwrap().name.clone()
    }

    #[test]
    fn a_sub_board_becomes_a_grid_padded_to_whole_weeks() {
        // Start Friday 2026-10-16: days on Fri 16, Mon 19, Tue 20.
        let (h, board, sub, cast) =
            schedule_with_days(&[&["ANA", "BEN"], &["ANA"], &["BEN", "ANA"]], Some(day(5)));
        let dood = compute(h.schedule(), board, sub, cast, Weekday::Sunday).unwrap();
        assert_eq!(
            dood.dates.first(),
            Some(&day(0)),
            "starts on the Sunday of the first week"
        );
        assert_eq!(dood.dates.len() % 7, 0);
        assert_eq!(dood.dates.last().unwrap().weekday(), Weekday::Saturday);
        assert_eq!(dood.rows.len(), 2);
        let ana = dood
            .rows
            .iter()
            .find(|r| name_of(&h, r.element) == "ANA")
            .unwrap();
        assert_eq!(ana.tally.worked, 3);
        let texts: Vec<String> = ana.codes.iter().map(|c| c.text()).collect();
        assert_eq!(&texts[5], "SW");
        assert_eq!(&texts[8], "W");
        assert_eq!(&texts[9], "WF");
        assert!(!dood.needs_start_date);
    }

    #[test]
    fn a_location_has_a_day_out_of_days_too() {
        let (h, board, sub, _) = schedule_with_days(&[&["ANA"], &["BEN"]], Some(day(1)));
        let location = h
            .schedule()
            .header_category(ksched_core::HeaderKey::Location);
        let id = location.unwrap().id;
        let dood = compute(h.schedule(), board, sub, id, Weekday::Sunday).unwrap();
        assert_eq!(dood.rows.len(), 1);
        assert_eq!(name_of(&h, dood.rows[0].element), "Stage 1");
        let texts: Vec<String> = dood.rows[0].codes.iter().map(|c| c.text()).collect();
        assert_eq!(&texts[..4], ["", "SW", "WF", ""]);
    }

    #[test]
    fn without_a_start_date_the_grid_asks_for_one() {
        let (h, board, sub, cast) = schedule_with_days(&[&["ANA"]], None);
        let dood = compute(h.schedule(), board, sub, cast, Weekday::Sunday).unwrap();
        assert!(dood.needs_start_date);
        assert!(dood.rows.is_empty());
    }

    #[test]
    fn the_boneyard_has_no_dood() {
        let (h, board, _, cast) = schedule_with_days(&[&["ANA"]], Some(day(1)));
        let yard = h.schedule().board(board).unwrap().boneyard().unwrap().id;
        assert_eq!(
            compute(h.schedule(), board, yard, cast, Weekday::Sunday).unwrap(),
            Dood::default()
        );
    }

    #[test]
    fn sub_board_rules_override_the_defaults_and_holidays_come_from_the_schedule() {
        // ANA works Mon 12 and Fri 16 with a company holiday on Wed 14.
        let (mut h, board, sub, cast) =
            schedule_with_days(&[&["ANA"], &[], &[], &[], &["ANA"]], Some(day(1)));
        let ana = h.schedule().panel_elements().next().unwrap().id;
        h.execute(Command::Board(BoardCommand::SetHolidays([day(3)].into())))
            .unwrap();
        let none = compute(h.schedule(), board, sub, cast, Weekday::Sunday).unwrap();
        let row = &none.rows[0];
        assert_eq!(row.tally.held, 0, "holds are off by default");

        h.execute(Command::Board(BoardCommand::SetDoodRule {
            board,
            sub,
            element: ana,
            rule: Some(HOLD),
        }))
        .unwrap();
        let holds = compute(h.schedule(), board, sub, cast, Weekday::Sunday).unwrap();
        let row = &holds.rows[0];
        // The holiday is not a shooting day: day 5 is Monday the 19th.
        assert_eq!(row.tally.held, 3, "Tue, Thu and Fri; Wed is a holiday");
        assert_eq!(row.codes[3].text(), "/");
        assert_eq!(row.tally.worked, 3, "2 work + the holiday");
        assert_eq!(rule_for(h.schedule(), board, sub, ana), HOLD);
    }

    #[test]
    fn schedules_with_someone_dropped_twice_before_are_recognised() {
        let days: &[&[&str]] = &[&["ANA"], &[], &["ANA"], &[], &["ANA"]];
        let (mut h, board, sub, _) = schedule_with_days(days, Some(day(1)));
        assert!(!had_more_drops(h.schedule()), "no holds, no drops");
        let ana = h.schedule().panel_elements().next().unwrap().id;
        let mut set = |min_days| {
            h.execute(Command::Board(BoardCommand::SetDoodRule {
                board,
                sub,
                element: ana,
                rule: Some(drop_rule(min_days)),
            }))
            .unwrap();
            had_more_drops(h.schedule())
        };
        assert!(set(1), "two gaps of a day");
        assert!(!set(10), "neither is long enough");
    }

    #[test]
    fn rows_sort_by_up_to_four_rules() {
        let (h, board, sub, cast) =
            schedule_with_days(&[&["ZED", "ANA"], &["ANA"], &["MIA"]], Some(day(1)));
        let mut dood = compute(h.schedule(), board, sub, cast, Weekday::Sunday).unwrap();
        let names = |d: &Dood| {
            d.rows
                .iter()
                .map(|r| name_of(&h, r.element))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&dood), ["ZED", "ANA", "MIA"], "scene order");
        let mut sorted = |rules: &[SortRule]| {
            sort_rows(h.schedule(), &mut dood.rows, rules);
            names(&dood)
        };
        use SortField::*;
        assert_eq!(sorted(&[SortRule::up(Name)]), ["ANA", "MIA", "ZED"]);
        assert_eq!(sorted(&[SortRule::down(Name)]), ["ZED", "MIA", "ANA"]);
        let worked = [SortRule::down(WorkedDays), SortRule::up(Name)];
        assert_eq!(sorted(&worked), ["ANA", "MIA", "ZED"], "ANA works 2 days");
        let days = [SortRule::up(FirstDay), SortRule::up(LastDay)];
        assert_eq!(sorted(&days), ["ZED", "ANA", "MIA"], "ZED ends Monday");
        assert_eq!(sorted(&[SortRule::down(BoardId)]), ["MIA", "ANA", "ZED"]);
    }

    #[test]
    fn rows_with_nothing_to_sort_by_go_last_both_ways() {
        let (mut h, board, sub, cast) =
            schedule_with_days(&[&["ANA", "BEN", "CARLA"]], Some(day(1)));
        let ana = h.schedule().panel_elements().next().unwrap().clone();
        h.execute(Command::UpdateElement(ksched_core::Element {
            board_id: String::new(),
            ..ana
        }))
        .unwrap();
        let mut dood = compute(h.schedule(), board, sub, cast, Weekday::Sunday).unwrap();
        for rule in [SortRule::up, SortRule::down] {
            sort_rows(h.schedule(), &mut dood.rows, &[rule(SortField::BoardId)]);
            assert_eq!(name_of(&h, dood.rows[2].element), "ANA");
        }
    }

    #[test]
    fn other_letters_replace_each_part_of_a_code() {
        let mut labels = Labels::default();
        labels.dood.insert("S".into(), "A".into());
        labels.dood.insert("TR".into(), "V".into());
        labels.dood.insert("H".into(), " ".into());
        let code = Code::Work {
            start: true,
            finish: true,
            pickup: false,
            drop: false,
        };
        assert_eq!(code.label(&labels), "AWF");
        assert_eq!(Code::Travel.label(&labels), "V");
        assert_eq!(Code::Hold.label(&labels), "H", "blank is the usual one");
        assert_eq!(Code::Off.label(&labels), "");
    }

    #[test]
    fn all_elements_and_their_usage() {
        let (h, board, sub, _) =
            schedule_with_days(&[&["ANA"], &["BEN", "ANA"], &["ANA"]], Some(day(1)));
        let all = compute_all(h.schedule(), board, sub, Weekday::Sunday).unwrap();
        let names: Vec<_> = all.rows.iter().map(|r| name_of(&h, r.element)).collect();
        assert_eq!(names, ["ANA", "BEN", "Stage 1"], "the location is last");
        let used = usage(h.schedule(), Some((board, sub)));
        let ana = &used[&all.rows[0].element];
        assert_eq!((ana.scenes, ana.events), (3, 0));
        let days: Vec<_> = (1..=3).map(|n| (n, Some(day(i64::from(n))))).collect();
        assert_eq!(ana.days, days);
        assert_eq!((ana.start(), ana.finish()), (Some(day(1)), Some(day(3))));
        assert!(
            usage(h.schedule(), None)[&all.rows[0].element]
                .days
                .is_empty()
        );
    }
}

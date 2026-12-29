//! Derived data (plan §3.4): never edited, always computed from the document.
//!
//! - [`shoot_calendar`]: day numbers, dates and totals for a Sub-Board.
//! - [`auto_day_breaks`]: a proposal of day breaks for a limit.
//! - [`quantity`]: how many of each thing a day needs.
//!
//! Omitted scenes count for nothing in any of them.

pub mod conflicts;
pub mod dood;
pub mod quantity;

use std::collections::HashMap;

use jiff::ToSpan;
use jiff::civil::Date;
use ksched_core::board::SubBoardSettings;
use ksched_core::command::{Command, CommandError};
use ksched_core::{
    BannerId, BoardCommand, BoardId, ClockTime, DayBreak, DayBreakId, History, Item, PageCount,
    Schedule, ScreenTime, Sheet, SheetId, SubBoardId,
};

/// Totals of what is scheduled in one day (or any run of items).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub strips: usize,
    pub pages: PageCount,
    /// Estimated time: the strips' Shoot Time read as a duration, plus banner durations.
    pub minutes: u32,
    pub screen_time: ScreenTime,
    /// Earliest sunrise and latest sunset among the strips.
    pub sunrise: Option<ClockTime>,
    pub sunset: Option<ClockTime>,
}

impl Totals {
    fn add_strip(&mut self, sheet: &Sheet) {
        self.strips += 1;
        self.pages = self.pages + sheet.pages;
        self.minutes += sheet
            .shoot_time
            .map_or(0, |t| u32::from(t.hour()) * 60 + u32::from(t.minute()));
        self.screen_time = ScreenTime::from_seconds(
            self.screen_time.seconds() + sheet.screen_time.map_or(0, |t| t.seconds()),
        );
        self.sunrise = match (self.sunrise, sheet.sunrise) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        self.sunset = match (self.sunset, sheet.sunset) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
    }
}

/// One shooting day: the strips above a Day Break, back to the previous one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayInfo {
    pub day_break: DayBreakId,
    /// 1-based: counted from the Day Breaks of the Sub-Board.
    pub number: u32,
    /// `None` in the Boneyard, without a start date, or when no day of the week is working.
    pub date: Option<Date>,
    pub strips: Vec<SheetId>,
    pub totals: Totals,
}

/// The strips a Unit Banner is about: those below it, down to the next Unit Banner or Day Break.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Segment {
    pub strips: Vec<SheetId>,
    /// With the durations of the banners among them, and its own.
    pub totals: Totals,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calendar {
    pub days: Vec<DayInfo>,
    /// One for each Unit Banner. The days still total everything.
    pub units: HashMap<BannerId, Segment>,
    /// Strips below the last Day Break: not part of any day yet.
    pub unscheduled: Vec<SheetId>,
}

impl Calendar {
    /// The day a strip is shot on: the first Day Break below it.
    pub fn day_of(&self, strip: SheetId) -> Option<&DayInfo> {
        self.days.iter().find(|d| d.strips.contains(&strip))
    }

    pub fn day_for_break(&self, id: DayBreakId) -> Option<&DayInfo> {
        self.days.iter().find(|d| d.day_break == id)
    }
}

pub fn is_working_day(
    settings: &SubBoardSettings,
    holidays: &std::collections::BTreeSet<Date>,
    date: Date,
) -> bool {
    let weekday = date.weekday().to_monday_zero_offset() as usize;
    settings.working_week[weekday]
        && !settings.off_days.contains(&date)
        && !holidays.contains(&date)
}

/// The dates of the first `count` working days from the start date (day 1 is the start date
/// itself when it is a working day, else the next working day).
pub fn working_dates(
    settings: &SubBoardSettings,
    holidays: &std::collections::BTreeSet<Date>,
    count: usize,
) -> Vec<Date> {
    let Some(start) = settings.start_date else {
        return Vec::new();
    };
    if !settings.working_week.iter().any(|d| *d) {
        return Vec::new();
    }
    let mut dates = Vec::with_capacity(count);
    let mut day = start;
    // Bounded so a calendar full of off days cannot loop for long.
    for _ in 0..(count.max(1) * 14 + 4000) {
        if dates.len() == count {
            break;
        }
        if is_working_day(settings, holidays, day) {
            dates.push(day);
        }
        match day.checked_add(1.day()) {
            Ok(next) => day = next,
            Err(_) => break,
        }
    }
    dates
}

/// Day numbers, dates and totals for a Sub-Board. `None` if the Board or Sub-Board is missing.
pub fn shoot_calendar(s: &Schedule, board: BoardId, sub: SubBoardId) -> Option<Calendar> {
    let b = s.board(board)?;
    let sb = b.sub_board(sub)?;
    let break_count = sb
        .items
        .iter()
        .filter(|i| matches!(i, Item::DayBreak(_)))
        .count();
    let dates = if sb.boneyard {
        Vec::new()
    } else {
        working_dates(&sb.settings, s.holidays(), break_count)
    };

    let mut calendar = Calendar::default();
    let mut strips = Vec::new();
    let mut totals = Totals::default();
    let mut unit: Option<BannerId> = None;
    for item in &sb.items {
        match item {
            Item::Strip(id) => {
                if let Some(sheet) = s.sheet(*id).filter(|x| !x.is_omitted()) {
                    strips.push(*id);
                    totals.add_strip(sheet);
                    if let Some(segment) = unit.and_then(|u| calendar.units.get_mut(&u)) {
                        segment.strips.push(*id);
                        segment.totals.add_strip(sheet);
                    }
                }
            }
            Item::Banner(id) => {
                let Some(banner) = b.banner(*id) else {
                    continue;
                };
                totals.minutes += banner.duration_minutes;
                if banner.is_unit() {
                    unit = Some(*id);
                    calendar.units.insert(*id, Segment::default());
                }
                if let Some(segment) = unit.and_then(|u| calendar.units.get_mut(&u)) {
                    segment.totals.minutes += banner.duration_minutes;
                }
            }
            Item::DayBreak(id) => {
                unit = None;
                let number = calendar.days.len() as u32 + 1;
                calendar.days.push(DayInfo {
                    day_break: *id,
                    number,
                    date: dates.get(number as usize - 1).copied(),
                    strips: std::mem::take(&mut strips),
                    totals: std::mem::take(&mut totals),
                });
            }
        }
    }
    calendar.unscheduled = strips;
    Some(calendar)
}

/// What limits the length of a day for [`auto_day_breaks`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayLimit {
    PageEighths(u32),
    ShootMinutes(u32),
    ScreenSeconds(u32),
}

impl DayLimit {
    fn amount(self, sheet: &Sheet) -> u32 {
        match self {
            DayLimit::PageEighths(_) => sheet.pages.eighths(),
            DayLimit::ShootMinutes(_) => sheet
                .shoot_time
                .map_or(0, |t| u32::from(t.hour()) * 60 + u32::from(t.minute())),
            DayLimit::ScreenSeconds(_) => sheet.screen_time.map_or(0, |t| t.seconds()),
        }
    }

    fn max(self) -> u32 {
        match self {
            DayLimit::PageEighths(n) | DayLimit::ShootMinutes(n) | DayLimit::ScreenSeconds(n) => n,
        }
    }
}

/// Where the day breaks go for `limit`, as indexes into the Sub-Board's item list *without* its
/// current day breaks. A day ends when the next strip would exceed the limit (a strip that is
/// over the limit alone gets a day of its own), and the last day is closed too. Banners right
/// before the strip that starts a day stay with that day.
pub fn propose_day_breaks(s: &Schedule, items: &[Item], limit: DayLimit) -> Vec<usize> {
    let mut breaks = Vec::new();
    let mut used = 0u32;
    let mut in_day = 0usize;
    // Index where the current run of banners (just before the next strip) began.
    let mut banner_run: Option<usize> = None;
    for (i, item) in items.iter().enumerate() {
        match item {
            Item::Banner(_) => {
                banner_run.get_or_insert(i);
            }
            Item::DayBreak(_) => {}
            Item::Strip(id) => {
                let amount = s.sheet(*id).map_or(0, |sheet| limit.amount(sheet));
                if in_day > 0 && used + amount > limit.max() {
                    breaks.push(banner_run.unwrap_or(i));
                    used = 0;
                    in_day = 0;
                }
                used += amount;
                in_day += 1;
                banner_run = None;
            }
        }
    }
    if in_day > 0 {
        breaks.push(items.len());
    }
    breaks
}

/// Replaces every Day Break of the Sub-Board with the proposal for `limit` (one undo step).
pub fn auto_day_breaks(
    history: &mut History,
    board: BoardId,
    sub: SubBoardId,
    limit: DayLimit,
) -> Result<Command, CommandError> {
    let s = history.schedule();
    let b = s.board(board).ok_or(CommandError::NoBoard)?;
    let target = b.sub_board(sub).ok_or(CommandError::NoSubBoard)?;
    let old: Vec<DayBreakId> = target
        .items
        .iter()
        .filter_map(|i| {
            if let Item::DayBreak(id) = i {
                Some(*id)
            } else {
                None
            }
        })
        .collect();
    let rest: Vec<Item> = target
        .items
        .iter()
        .filter(|i| !matches!(i, Item::DayBreak(_)))
        .copied()
        .collect();
    let positions = propose_day_breaks(s, &rest, limit);

    let mut commands: Vec<Command> = old
        .into_iter()
        .map(|id| Command::Board(BoardCommand::RemoveDayBreak { board, id }))
        .collect();
    // Insert in ascending final position: each earlier insert shifts later ones by one.
    for (n, position) in positions.into_iter().enumerate() {
        let id = history.schedule_mut_for_ids().new_day_break_id();
        commands.push(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub,
            index: position + n,
            day_break: DayBreak {
                id,
                label: String::new(),
            },
        }));
    }
    Ok(Command::Compound(commands))
}

/// Day totals keyed by Day Break, for quick lookups when drawing.
pub fn totals_by_break(calendar: &Calendar) -> HashMap<DayBreakId, &Totals> {
    calendar
        .days
        .iter()
        .map(|d| (d.day_break, &d.totals))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::{History, Sheet};

    /// A history with `pages` (in eighths) scheduled as strips in the first Sub-Board.
    fn board_with(pages: &[u32]) -> (History, BoardId, SubBoardId) {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        for (i, p) in pages.iter().enumerate() {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let cmd = ksched_core::ops::add_sheet(
                h.schedule(),
                Sheet {
                    id,
                    scene_number: (i + 1).to_string(),
                    pages: PageCount::from_eighths(*p),
                    ..Default::default()
                },
                board,
                sub,
                h.schedule()
                    .board(board)
                    .unwrap()
                    .sub_board(sub)
                    .unwrap()
                    .items
                    .last()
                    .copied(),
            )
            .unwrap();
            h.execute(cmd).unwrap();
        }
        (h, board, sub)
    }

    fn date(y: i16, m: i8, d: i8) -> Date {
        Date::new(y, m, d).unwrap()
    }

    #[test]
    fn days_are_counted_from_day_breaks_and_strips_below_are_unscheduled() {
        let (mut h, board, sub) = board_with(&[8, 16, 4, 4]);
        let day = h.schedule_mut_for_ids().new_day_break_id();
        h.execute(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub,
            index: 2,
            day_break: DayBreak {
                id: day,
                label: String::new(),
            },
        }))
        .unwrap();
        let cal = shoot_calendar(h.schedule(), board, sub).unwrap();
        assert_eq!(cal.days.len(), 1);
        assert_eq!(cal.days[0].number, 1);
        assert_eq!(cal.days[0].totals.strips, 2);
        assert_eq!(cal.days[0].totals.pages, PageCount::from_eighths(24));
        assert_eq!(cal.unscheduled.len(), 2);
        assert!(cal.day_of(cal.days[0].strips[0]).is_some());
        assert!(cal.day_of(cal.unscheduled[0]).is_none());
    }

    #[test]
    fn dates_follow_the_working_week_off_days_and_holidays() {
        // Friday 2026-10-16 start; Mon-Fri week; Monday the 19th is a holiday; Tuesday off.
        let settings = SubBoardSettings {
            start_date: Some(date(2026, 10, 16)),
            off_days: [date(2026, 10, 20)].into(),
            ..Default::default()
        };
        let holidays = [date(2026, 10, 19)].into();
        let dates = working_dates(&settings, &holidays, 4);
        assert_eq!(
            dates,
            [
                date(2026, 10, 16),
                date(2026, 10, 21),
                date(2026, 10, 22),
                date(2026, 10, 23)
            ]
        );
        // A start date on a weekend begins on the next working day.
        let weekend = SubBoardSettings {
            start_date: Some(date(2026, 10, 17)),
            ..Default::default()
        };
        assert_eq!(
            working_dates(&weekend, &Default::default(), 1),
            [date(2026, 10, 19)]
        );
        // No start date, or no working day at all: no dates.
        assert!(working_dates(&SubBoardSettings::default(), &Default::default(), 3).is_empty());
        let never = SubBoardSettings {
            start_date: Some(date(2026, 1, 1)),
            working_week: [false; 7],
            ..Default::default()
        };
        assert!(working_dates(&never, &Default::default(), 3).is_empty());
    }

    #[test]
    fn the_boneyard_has_no_dates() {
        let (mut h, board, sub) = board_with(&[8]);
        let yard = h.schedule().board(board).unwrap().boneyard().unwrap().id;
        let day = h.schedule_mut_for_ids().new_day_break_id();
        h.execute(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub: yard,
            index: 0,
            day_break: DayBreak {
                id: day,
                label: String::new(),
            },
        }))
        .unwrap();
        h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
            board,
            id: yard,
            settings: SubBoardSettings {
                start_date: Some(date(2026, 1, 5)),
                ..Default::default()
            },
        }))
        .unwrap();
        let cal = shoot_calendar(h.schedule(), board, yard).unwrap();
        assert_eq!(cal.days[0].number, 1);
        assert_eq!(cal.days[0].date, None);
        let _ = sub;
    }

    #[test]
    fn day_totals_include_time_screen_time_and_sun() {
        let (mut h, board, sub) = board_with(&[8, 8]);
        let ids: Vec<_> = h.schedule().sheets().map(|s| s.id).collect();
        for (id, shoot, screen, rise, set) in [
            (ids[0], "02:30", "01:00", "06:10", "18:00"),
            (ids[1], "01:15", "00:30", "05:55", "19:20"),
        ] {
            let mut sh = h.schedule().sheet(id).unwrap().clone();
            sh.shoot_time = shoot.parse().ok();
            sh.screen_time = screen.parse().ok();
            sh.sunrise = rise.parse().ok();
            sh.sunset = set.parse().ok();
            h.execute(Command::UpdateSheet(sh)).unwrap();
        }
        let banner = h.schedule_mut_for_ids().new_banner_id();
        h.execute(Command::Board(BoardCommand::InsertBanner {
            board,
            sub,
            index: 1,
            banner: ksched_core::Banner {
                id: banner,
                text: "LUNCH".into(),
                duration_minutes: 30,
                ..Default::default()
            },
        }))
        .unwrap();
        let day = h.schedule_mut_for_ids().new_day_break_id();
        h.execute(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub,
            index: 3,
            day_break: DayBreak {
                id: day,
                label: String::new(),
            },
        }))
        .unwrap();
        let t = &shoot_calendar(h.schedule(), board, sub).unwrap().days[0].totals;
        assert_eq!(t.minutes, 150 + 75 + 30);
        assert_eq!(t.screen_time.seconds(), 90, "01:00 + 00:30 as MM:SS");
        assert_eq!(t.sunrise.unwrap().to_string(), "05:55");
        assert_eq!(t.sunset.unwrap().to_string(), "19:20");
    }

    #[test]
    fn a_unit_banner_totals_down_to_the_next_one_or_the_day_break() {
        let (mut h, board, sub) = board_with(&[1, 2, 4, 8, 16]);
        let unit = h.schedule_mut_for_ids().new_element_id();
        let category = h
            .schedule()
            .header_category(ksched_core::HeaderKey::Unit)
            .unwrap()
            .id;
        h.execute(Command::InsertElement(ksched_core::Element {
            id: unit,
            category,
            name: "2nd Unit".into(),
            ..Default::default()
        }))
        .unwrap();
        let banner = |h: &mut History, index, unit, minutes| {
            let id = h.schedule_mut_for_ids().new_banner_id();
            h.execute(Command::Board(BoardCommand::InsertBanner {
                board,
                sub,
                index,
                banner: ksched_core::Banner {
                    id,
                    unit,
                    duration_minutes: minutes,
                    ..Default::default()
                },
            }))
            .unwrap();
            id
        };
        // 1 | unit A | 2 | lunch | 4 | unit B | 8 | day break | 16
        let a = banner(&mut h, 1, Some(unit), 10);
        banner(&mut h, 3, None, 30);
        let b = banner(&mut h, 5, Some(unit), 0);
        let day = h.schedule_mut_for_ids().new_day_break_id();
        h.execute(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub,
            index: 7,
            day_break: DayBreak {
                id: day,
                label: String::new(),
            },
        }))
        .unwrap();
        let cal = shoot_calendar(h.schedule(), board, sub).unwrap();
        let of = |id| {
            let t = &cal.units[&id].totals;
            (t.strips, t.pages.eighths(), t.minutes)
        };
        assert_eq!(of(a), (2, 6, 40), "2 + 4, its own time and lunch");
        assert_eq!(of(b), (1, 8, 0), "the day break ends it");
        let day = &cal.days[0].totals;
        assert_eq!(
            (day.pages.eighths(), day.minutes),
            (15, 40),
            "the whole day"
        );
    }

    #[test]
    fn an_omitted_scene_counts_for_nothing() {
        let (mut h, board, sub) = board_with(&[8, 16]);
        let id = h.schedule().sheets().next().unwrap().id;
        let cmd = ksched_core::ops::set_omitted(h.schedule(), id, true).unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(
            shoot_calendar(h.schedule(), board, sub)
                .unwrap()
                .unscheduled
                .len(),
            1
        );
        let yard = h.schedule().board(board).unwrap().boneyard().unwrap().id;
        let cal = shoot_calendar(h.schedule(), board, yard).unwrap();
        assert!(cal.unscheduled.is_empty(), "nor in the Boneyard");
    }

    fn day_sizes(h: &History, board: BoardId, sub: SubBoardId) -> Vec<u32> {
        shoot_calendar(h.schedule(), board, sub)
            .unwrap()
            .days
            .iter()
            .map(|d| d.totals.pages.eighths())
            .collect()
    }

    #[test]
    fn auto_day_breaks_respect_the_limit_and_replace_existing_breaks() {
        let (mut h, board, sub) = board_with(&[10, 5, 3, 8, 20, 2, 2]);
        // An old break that must disappear.
        let old = h.schedule_mut_for_ids().new_day_break_id();
        h.execute(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub,
            index: 1,
            day_break: DayBreak {
                id: old,
                label: "old".into(),
            },
        }))
        .unwrap();
        let before = h.schedule().clone();
        let cmd = auto_day_breaks(&mut h, board, sub, DayLimit::PageEighths(16)).unwrap();
        let mut h2 = h;
        h2.execute(cmd).unwrap();
        h2.schedule().check_invariants().unwrap();
        // 10+5 | 3+8 | 20 (alone, over the limit) | 2+2
        assert_eq!(day_sizes(&h2, board, sub), [15, 11, 20, 4]);
        let items = &h2
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items;
        assert!(!items.contains(&Item::DayBreak(old)));
        assert!(
            matches!(items.last(), Some(Item::DayBreak(_))),
            "the last day is closed"
        );
        h2.undo();
        assert_eq!(h2.schedule(), &before);
    }

    #[test]
    fn auto_day_breaks_keep_a_banner_with_the_day_it_introduces() {
        let (mut h, board, sub) = board_with(&[8, 8]);
        let banner = h.schedule_mut_for_ids().new_banner_id();
        h.execute(Command::Board(BoardCommand::InsertBanner {
            board,
            sub,
            index: 1,
            banner: ksched_core::Banner {
                id: banner,
                text: "ACT 2".into(),
                ..Default::default()
            },
        }))
        .unwrap();
        let items = h
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items
            .clone();
        assert_eq!(
            propose_day_breaks(h.schedule(), &items, DayLimit::PageEighths(8)),
            [1, 3]
        );
    }

    #[test]
    fn auto_day_breaks_by_shoot_time_and_screen_time() {
        let (mut h, board, sub) = board_with(&[0, 0, 0]);
        let ids: Vec<_> = h.schedule().sheets().map(|s| s.id).collect();
        for id in ids {
            let mut sh = h.schedule().sheet(id).unwrap().clone();
            sh.shoot_time = "04:00".parse().ok();
            sh.screen_time = "01:00".parse().ok();
            h.execute(Command::UpdateSheet(sh)).unwrap();
        }
        let items = h
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items
            .clone();
        assert_eq!(
            propose_day_breaks(h.schedule(), &items, DayLimit::ShootMinutes(8 * 60)),
            [2, 3]
        );
        assert_eq!(
            propose_day_breaks(h.schedule(), &items, DayLimit::ScreenSeconds(60)),
            [1, 2, 3]
        );
    }
}

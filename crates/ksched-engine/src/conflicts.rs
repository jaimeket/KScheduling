//! Conflicts and red flag hits (program.md §3.8).
//!
//! - A **conflict**: the same element is scheduled on the same shooting date in two or more
//!   Sub-Boards of a Board. Only Sub-Boards with Day Breaks and dates take part. Elements (and
//!   categories) marked "Exclude from Board" are left out, and so are elements that have a red
//!   flag that day (those show up in the Red Flag Report instead). Of the header fields, only a
//!   Set or a Location can conflict: two units may share a time of day or a script day.
//! - A **red flag hit**: an element with a red flag on a date is scheduled that day.

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;
use ksched_core::{BoardId, ElementId, RedFlagId, Schedule, SheetId, SubBoardId};

use crate::shoot_calendar;

/// Where an element is scheduled on a conflicting date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Booking {
    pub sub: SubBoardId,
    pub day_number: u32,
    pub sheets: Vec<SheetId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub date: Date,
    pub element: ElementId,
    /// One booking per Sub-Board, at least two.
    pub bookings: Vec<Booking>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedFlagHit {
    pub flag: RedFlagId,
    pub element: ElementId,
    pub date: Date,
    pub sub: SubBoardId,
    pub day_number: u32,
    pub sheets: Vec<SheetId>,
}

fn counts_for_conflicts(s: &Schedule, element: ElementId) -> bool {
    s.element(element).is_some_and(|e| {
        !e.exclude_from_board
            && s.category(e.category).is_some_and(|c| {
                !c.exclude_from_board && c.header().is_none_or(|h| h.can_conflict())
            })
    })
}

/// The shoot days of every dated Sub-Board of a Board: `(sub, day number, date, strips)`.
fn dated_days(s: &Schedule, board: BoardId) -> Vec<(SubBoardId, u32, Date, Vec<SheetId>)> {
    let Some(b) = s.board(board) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for sub in b.sub_boards.iter().filter(|x| !x.boneyard) {
        let Some(cal) = shoot_calendar(s, board, sub.id) else {
            continue;
        };
        for day in cal.days {
            if let Some(date) = day.date {
                out.push((sub.id, day.number, date, day.strips));
            }
        }
    }
    out
}

/// All conflicts of a Board, by date and then element.
pub fn conflicts(s: &Schedule, board: BoardId) -> Vec<Conflict> {
    let flagged: std::collections::HashSet<(ElementId, Date)> =
        s.red_flags().map(|f| (f.element, f.date)).collect();
    let mut by_key: BTreeMap<(Date, ElementId), Vec<Booking>> = BTreeMap::new();
    for (sub, number, date, strips) in dated_days(s, board) {
        let mut per_element: BTreeMap<ElementId, Vec<SheetId>> = BTreeMap::new();
        for id in strips {
            let Some(sheet) = s.sheet(id) else { continue };
            for e in sheet.all_element_ids() {
                per_element.entry(e).or_default().push(id);
            }
        }
        for (element, sheets) in per_element {
            if counts_for_conflicts(s, element) && !flagged.contains(&(element, date)) {
                by_key.entry((date, element)).or_default().push(Booking {
                    sub,
                    day_number: number,
                    sheets,
                });
            }
        }
    }
    by_key
        .into_iter()
        .filter(|(_, bookings)| bookings.len() >= 2)
        .map(|((date, element), bookings)| Conflict {
            date,
            element,
            bookings,
        })
        .collect()
}

/// The conflicts that touch each strip: `(Sub-Board, sheet)` to the conflicting elements.
pub fn conflicts_by_strip(
    conflicts: &[Conflict],
) -> HashMap<(SubBoardId, SheetId), Vec<ElementId>> {
    let mut map: HashMap<(SubBoardId, SheetId), Vec<ElementId>> = HashMap::new();
    for c in conflicts {
        for b in &c.bookings {
            for sheet in &b.sheets {
                map.entry((b.sub, *sheet)).or_default().push(c.element);
            }
        }
    }
    map
}

/// The red flags that hit the schedule of one Sub-Board: flagged elements that work on a flagged
/// date.
pub fn red_flag_hits(s: &Schedule, board: BoardId, sub: SubBoardId) -> Vec<RedFlagHit> {
    let mut out = Vec::new();
    for (sb, number, date, strips) in dated_days(s, board).into_iter().filter(|d| d.0 == sub) {
        for flag in s.red_flags().filter(|f| f.date == date) {
            let sheets: Vec<SheetId> = strips
                .iter()
                .copied()
                .filter(|id| s.sheet(*id).is_some_and(|sh| sh.has(flag.element)))
                .collect();
            if !sheets.is_empty() {
                out.push(RedFlagHit {
                    flag: flag.id,
                    element: flag.element,
                    date,
                    sub: sb,
                    day_number: number,
                    sheets,
                });
            }
        }
    }
    out
}

/// What to mark on the strips of one Sub-Board.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StripMarks {
    /// The double-booked elements of each strip.
    pub conflicts: HashMap<SheetId, Vec<ElementId>>,
    /// The colour of the first red flag that hits each strip.
    pub flags: HashMap<SheetId, [u8; 3]>,
}

pub fn strip_marks(s: &Schedule, board: BoardId, sub: SubBoardId) -> StripMarks {
    let mut marks = StripMarks::default();
    for ((unit, sheet), elements) in conflicts_by_strip(&conflicts(s, board)) {
        if unit == sub {
            marks.conflicts.insert(sheet, elements);
        }
    }
    for hit in red_flag_hits(s, board, sub) {
        let color = s
            .red_flag(hit.flag)
            .and_then(|f| s.red_flag_type(f.kind))
            .map_or([0xC0, 0x39, 0x2B], |k| k.color);
        for sheet in hit.sheets {
            marks.flags.entry(sheet).or_insert(color);
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use ksched_core::command::Command;
    use ksched_core::{
        BoardCommand, DayBreak, History, RedFlag, Sheet, SubBoard, SubBoardSettings, ops,
    };

    struct World {
        h: History,
        board: BoardId,
        unit1: SubBoardId,
        unit2: SubBoardId,
        ana: ElementId,
        ben: ElementId,
    }

    /// Two units shooting from Mon 2026-10-19. Unit 1: day 1 has ANA, day 2 has BEN. Unit 2: day 1
    /// has ANA and CARLA (ANA is double-booked on Oct 19), day 2 has BEN's stunt double.
    fn world() -> World {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (board, unit1) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let unit2 = h.schedule_mut_for_ids().new_sub_board_id();
        h.execute(Command::Board(BoardCommand::InsertSubBoard {
            board,
            index: 1,
            sub: SubBoard {
                id: unit2,
                name: "Unit 2".into(),
                ..Default::default()
            },
        }))
        .unwrap();
        for sub in [unit1, unit2] {
            h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
                board,
                id: sub,
                settings: SubBoardSettings {
                    start_date: Some(date(2026, 10, 19)),
                    ..Default::default()
                },
            }))
            .unwrap();
        }
        let cast = h.schedule().categories().next().unwrap().id;
        let add = |h: &mut History, name: &str| {
            let e = ops::new_element(h.schedule_mut_for_ids(), cast, name, None).unwrap();
            let id = e.id;
            h.execute(Command::InsertElement(e)).unwrap();
            id
        };
        let (ana, ben, carla, double) = (
            add(&mut h, "ANA"),
            add(&mut h, "BEN"),
            add(&mut h, "CARLA"),
            add(&mut h, "BEN DOUBLE"),
        );
        let day = |h: &mut History, sub: SubBoardId, els: &[ElementId]| {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let last = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .last()
                .copied();
            let cmd = ops::add_sheet(
                h.schedule(),
                Sheet {
                    id,
                    elements: els.iter().map(|e| (*e).into()).collect(),
                    ..Default::default()
                },
                board,
                sub,
                last,
            )
            .unwrap();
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
        };
        day(&mut h, unit1, &[ana]);
        day(&mut h, unit1, &[ben]);
        day(&mut h, unit2, &[ana, carla]);
        day(&mut h, unit2, &[double]);
        World {
            h,
            board,
            unit1,
            unit2,
            ana,
            ben,
        }
    }

    #[test]
    fn the_same_element_on_the_same_date_in_two_units_is_a_conflict() {
        let w = world();
        let found = conflicts(w.h.schedule(), w.board);
        assert_eq!(found.len(), 1, "{found:?}");
        let c = &found[0];
        assert_eq!((c.date, c.element), (date(2026, 10, 19), w.ana));
        let subs: Vec<SubBoardId> = c.bookings.iter().map(|b| b.sub).collect();
        assert_eq!(subs, [w.unit1, w.unit2]);
        assert!(
            c.bookings
                .iter()
                .all(|b| b.day_number == 1 && b.sheets.len() == 1)
        );
        // Both strips know about it.
        let by_strip = conflicts_by_strip(&found);
        assert_eq!(by_strip.len(), 2);
        assert!(by_strip.values().all(|v| v == &[w.ana]));
    }

    #[test]
    fn of_the_header_fields_only_the_set_and_the_location_conflict() {
        let mut w = world();
        for id in w.h.schedule().sheets().map(|s| s.id).collect::<Vec<_>>() {
            let mut sheet = w.h.schedule().sheet(id).unwrap().clone();
            sheet.elements.clear();
            for key in ksched_core::HeaderKey::ALL {
                *sheet.header_text_mut(key) = "SAME".into();
            }
            w.h.execute(Command::UpdateSheet(sheet)).unwrap();
        }
        let s = w.h.schedule();
        let mut found: Vec<_> = conflicts(s, w.board)
            .iter()
            .filter(|c| c.date == date(2026, 10, 19))
            .map(|c| s.header_of(c.element).unwrap())
            .collect();
        found.sort();
        use ksched_core::HeaderKey::{Location, Set};
        assert_eq!(found, [Set, Location]);
    }

    #[test]
    fn moving_a_unit_by_a_day_removes_the_conflict() {
        let mut w = world();
        w.h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
            board: w.board,
            id: w.unit2,
            settings: SubBoardSettings {
                start_date: Some(date(2026, 10, 20)),
                ..Default::default()
            },
        }))
        .unwrap();
        assert!(conflicts(w.h.schedule(), w.board).is_empty());
    }

    #[test]
    fn same_unit_twice_and_undated_or_boneyard_strips_never_conflict() {
        let mut w = world();
        // ANA twice on one day of one unit is not a conflict.
        let id = w.h.schedule_mut_for_ids().new_sheet_id();
        let sheet = Sheet {
            id,
            elements: vec![w.ana.into()],
            ..Default::default()
        };
        let cmd = ops::add_sheet(w.h.schedule(), sheet, w.board, w.unit1, None).unwrap();
        w.h.execute(cmd).unwrap();
        assert_eq!(conflicts(w.h.schedule(), w.board).len(), 1);
        // Without a start date a unit has no dates, so nothing can clash.
        w.h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
            board: w.board,
            id: w.unit2,
            settings: Default::default(),
        }))
        .unwrap();
        assert!(conflicts(w.h.schedule(), w.board).is_empty());
    }

    #[test]
    fn excluded_and_flagged_elements_do_not_conflict() {
        let mut w = world();
        let mut ana = w.h.schedule().element(w.ana).unwrap().clone();
        ana.exclude_from_board = true;
        w.h.execute(Command::UpdateElement(ana.clone())).unwrap();
        assert!(
            conflicts(w.h.schedule(), w.board).is_empty(),
            "excluded from the board"
        );
        ana.exclude_from_board = false;
        w.h.execute(Command::UpdateElement(ana)).unwrap();
        assert_eq!(conflicts(w.h.schedule(), w.board).len(), 1);

        // A red flag on that date moves the problem to the Red Flag Report.
        let kind = w.h.schedule().red_flag_types()[1].id;
        let id = w.h.schedule_mut_for_ids().new_red_flag_id();
        w.h.execute(Command::Board(BoardCommand::InsertRedFlag(RedFlag {
            id,
            element: w.ana,
            date: date(2026, 10, 19),
            kind,
            note: String::new(),
        })))
        .unwrap();
        assert!(conflicts(w.h.schedule(), w.board).is_empty());
        let hits = red_flag_hits(w.h.schedule(), w.board, w.unit1);
        assert_eq!(hits.len(), 1);
        assert_eq!(
            (hits[0].element, hits[0].date, hits[0].day_number),
            (w.ana, date(2026, 10, 19), 1)
        );
        assert_eq!(
            red_flag_hits(w.h.schedule(), w.board, w.unit2).len(),
            1,
            "both units are hit"
        );
    }

    #[test]
    fn a_flag_only_hits_when_the_element_works_that_day() {
        let mut w = world();
        let kind = w.h.schedule().red_flag_types()[2].id;
        for (element, d) in [(w.ben, date(2026, 10, 19)), (w.ben, date(2026, 10, 20))] {
            let id = w.h.schedule_mut_for_ids().new_red_flag_id();
            w.h.execute(Command::Board(BoardCommand::InsertRedFlag(RedFlag {
                id,
                element,
                date: d,
                kind,
                note: String::new(),
            })))
            .unwrap();
        }
        // BEN works in unit 1 on day 2 = Tue 20 only.
        let hits = red_flag_hits(w.h.schedule(), w.board, w.unit1);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].date, date(2026, 10, 20));
    }
}

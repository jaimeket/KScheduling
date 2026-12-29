//! *Midnight Express*: six scenes over three days, small enough to check by hand. The numbers in
//! the tests were worked out from the scene table, not copied from our own output.

use jiff::civil::date;
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, ClockTime, DayBreak, Event, EventKind, History, Item, PageCount,
    Schedule, Sheet, SubBoardId, SubBoardSettings, ops,
};

pub const CAST: [&str; 5] = [
    "DET. MARA VANCE",
    "THE COURIER",
    "CAPT. RAYMOND COLE",
    "OPERATIVE ONE",
    "OPERATIVE TWO",
];

/// INT/EXT, set, time of day, eighths, minutes, cast (by Board ID).
type Scene = (
    &'static str,
    &'static str,
    &'static str,
    u32,
    u16,
    &'static [usize],
);

/// Scenes 1 to 6.
const SCENES: [Scene; 6] = [
    ("INT", "SUBWAY CAR - MOVING", "NIGHT", 12, 210, &[1, 2]),
    (
        "EXT",
        "GRAND CENTRAL PLATFORM",
        "NIGHT",
        18,
        300,
        &[1, 2, 4, 5],
    ),
    ("INT", "MARA'S APARTMENT", "DAY", 14, 210, &[1, 3]),
    ("EXT", "DOCKYARD PIER 9", "DUSK", 10, 150, &[1, 3]),
    ("INT", "DOCKYARD WAREHOUSE", "NIGHT", 24, 390, &[1, 3, 4, 5]),
    (
        "INT",
        "PRECINCT INTERROGATION ROOM",
        "DAY",
        20,
        270,
        &[1, 2, 3],
    ),
];

/// The scenes of each day, in shooting order.
const DAYS: [&[usize]; 3] = [&[3, 6], &[4, 5], &[1, 2]];

/// The schedule, its Board and its Sub-Board. Shooting starts on Monday 2026-10-12.
pub fn midnight_express() -> (History, BoardId, SubBoardId) {
    let mut h = History::new(Schedule::with_builtin_categories("Midnight Express"));
    let board = h.schedule().boards()[0].id;
    let sub = h.schedule().boards()[0].sub_boards[0].id;
    // Our default lets any gap become a drop; a one-day gap in this schedule is a hold.
    let mut cast_members = h
        .schedule()
        .categories()
        .next()
        .expect("Cast Members")
        .clone();
    cast_members.min_days_drop_pickup = 10;
    let category = cast_members.id;
    h.execute(Command::UpdateCategory(cast_members))
        .expect("drop rule");
    let cast = CAST.map(|name| {
        let mut e = ops::new_element(h.schedule_mut_for_ids(), category, name, None).expect("cast");
        e.allow_hold_days = true;
        let id = e.id;
        h.execute(Command::InsertElement(e)).expect("cast");
        id
    });
    let last_item = |h: &History| {
        let s = h.schedule().board(board).and_then(|b| b.sub_board(sub));
        s.and_then(|s| s.items.last().copied())
    };
    for scenes in DAYS {
        for n in scenes {
            let (int_ext, set, time_of_day, eighths, minutes, who) = SCENES[n - 1];
            let sheet = Sheet {
                id: h.schedule_mut_for_ids().new_sheet_id(),
                scene_number: n.to_string(),
                int_ext: int_ext.into(),
                set: set.into(),
                time_of_day: time_of_day.into(),
                pages: PageCount::from_eighths(eighths),
                shoot_time: Some(ClockTime::new(minutes / 60, minutes % 60).expect("a duration")),
                elements: who.iter().map(|c| cast[c - 1]).collect(),
                ..Default::default()
            };
            let after = last_item(&h);
            let cmd = ops::add_sheet(h.schedule(), sheet, board, sub, after).expect("scene");
            h.execute(cmd).expect("scene");
        }
        let id = h.schedule_mut_for_ids().new_day_break_id();
        let items = &h.schedule().boards()[0].sub_boards[0].items;
        let index = items.len();
        debug_assert!(matches!(items.last(), Some(Item::Strip(_))));
        h.execute(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub,
            index,
            day_break: DayBreak {
                id,
                label: String::new(),
            },
        }))
        .expect("day break");
    }
    h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
        board,
        id: sub,
        settings: SubBoardSettings {
            start_date: Some(date(2026, 10, 12)),
            ..Default::default()
        },
    }))
    .expect("start date");
    for (kind, name, who) in [
        (EventKind::Fitting, "Wardrobe fitting", cast[0]),
        (EventKind::Travel, "Travel", cast[2]),
    ] {
        let id = h.schedule_mut_for_ids().new_event_id();
        h.execute(Command::Board(BoardCommand::InsertEvent {
            board,
            sub,
            event: Event {
                id,
                kind,
                name: name.into(),
                start: date(2026, 10, 11),
                end: date(2026, 10, 11),
                color: [0x7C, 0x8F, 0xB8],
                elements: vec![who],
            },
        }))
        .expect("event");
    }
    (h, board, sub)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_engine::{dood, shoot_calendar};

    #[test]
    fn days_pages_and_times_match_the_hand_count() {
        let (h, board, sub) = midnight_express();
        h.schedule().check_invariants().unwrap();
        let cal = shoot_calendar(h.schedule(), board, sub).unwrap();
        let days: Vec<_> = cal
            .days
            .iter()
            .map(|d| (d.date.unwrap(), d.totals.pages.eighths(), d.totals.minutes))
            .collect();
        assert_eq!(
            days,
            [
                (date(2026, 10, 12), 34, 480),
                (date(2026, 10, 13), 34, 540),
                (date(2026, 10, 14), 30, 510),
            ]
        );
        let total: u32 = days.iter().map(|d| d.1).sum();
        assert_eq!(PageCount::from_eighths(total).to_string(), "12 2/8");
    }

    /// Records today's default, which is up for review in M11 (plan §3.2).
    #[test]
    fn with_no_minimum_a_one_day_gap_is_a_drop() {
        let (mut h, board, sub) = midnight_express();
        let mut cast = h.schedule().categories().next().unwrap().clone();
        cast.min_days_drop_pickup = Schedule::with_builtin_categories("T")
            .categories()
            .next()
            .unwrap()
            .min_days_drop_pickup;
        let id = cast.id;
        h.execute(Command::UpdateCategory(cast)).unwrap();
        let grid =
            dood::compute(h.schedule(), board, sub, id, jiff::civil::Weekday::Sunday).unwrap();
        let codes: Vec<String> = grid.rows[1].codes.iter().map(|c| c.text()).collect();
        assert_eq!(codes.concat(), "SWDPWF");
    }

    #[test]
    fn the_day_out_of_days_matches_the_hand_count() {
        let (h, board, sub) = midnight_express();
        let cast = h.schedule().categories().next().unwrap().id;
        let grid =
            dood::compute(h.schedule(), board, sub, cast, jiff::civil::Weekday::Sunday).unwrap();
        let rows: Vec<(String, String)> = grid
            .rows
            .iter()
            .map(|r| {
                let name = h.schedule().element(r.element).unwrap().name.clone();
                let codes: Vec<String> = r.codes.iter().map(|c| c.text()).collect();
                let codes: Vec<&str> = codes
                    .iter()
                    .map(String::as_str)
                    .filter(|c| !c.is_empty())
                    .collect();
                (name, codes.join(" "))
            })
            .collect();
        let expected = [
            (CAST[0], "FT SW W WF"),
            (CAST[1], "SW H WF"),
            (CAST[2], "TR SW WF"),
            (CAST[3], "SW WF"),
            (CAST[4], "SW WF"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(rows, expected);
        let first = grid.dates.iter().position(|d| *d == date(2026, 10, 12));
        assert_eq!(grid.rows[0].codes[first.unwrap()].text(), "SW");
    }
}

#![allow(dead_code, clippy::type_complexity)]
//! A small production for tests: 3 shooting days, a banner, events and Board IDs.

use jiff::civil::{Date, date};
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, DayBreak, Element, ElementId, Event, EventKind, History, Schedule,
    Sheet, SubBoardId, SubBoardSettings, ops,
};

pub struct Fixture {
    pub history: History,
    pub board: BoardId,
    pub sub: SubBoardId,
    pub ana: ElementId,
    pub ben: ElementId,
    pub carla: ElementId,
    pub gun: ElementId,
}

pub fn start() -> Date {
    date(2026, 10, 16) // a Friday
}

/// Day 1 (Fri 16): scenes 1, 2. Day 2 (Mon 19): scene 3 after a banner. Day 3 (Tue 20): scene 4.
/// Scene 5 is below the last day break. ANA works days 1, 2 and 3; BEN day 1; CARLA day 2 (and has a
/// fitting on Thu 15).
pub fn production() -> Fixture {
    let mut h = History::new(Schedule::with_builtin_categories("T"));
    let (board, sub) = {
        let b = &h.schedule().boards()[0];
        (b.id, b.sub_boards[0].id)
    };
    let cats: Vec<_> = h.schedule().categories().map(|c| c.id).collect();
    let (cast, props) = (cats[0], cats[6]);
    let add = |h: &mut History, cat, name: &str| -> ElementId {
        let e: Element = ops::new_element(h.schedule_mut_for_ids(), cat, name, None).unwrap();
        let id = e.id;
        h.execute(Command::InsertElement(e)).unwrap();
        id
    };
    let (ana, ben, carla) = (
        add(&mut h, cast, "ANA"),
        add(&mut h, cast, "BEN"),
        add(&mut h, cast, "CARLA"),
    );
    let gun = add(&mut h, props, "GUN");
    h.execute(Command::SetProduction(ksched_core::ProductionInfo {
        title: "Night Train".into(),
        company: "Ketcom Films".into(),
        ..Default::default()
    }))
    .unwrap();
    h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
        board,
        id: sub,
        settings: SubBoardSettings {
            start_date: Some(start()),
            ..Default::default()
        },
    }))
    .unwrap();

    let scenes: [(&str, &str, &str, &str, &[ElementId], u32); 5] = [
        ("1", "INT", "KITCHEN", "DAY", &[ana, ben], 8),
        ("2", "EXT", "ROOF", "NIGHT", &[ben], 4),
        ("3", "INT", "STATION", "NIGHT", &[ana, carla, gun], 12),
        ("4", "EXT", "PLATFORM", "DAY", &[ana], 6),
        ("5", "INT", "OFFICE", "DAY", &[carla], 2),
    ];
    let mut last = None;
    let push_break = |h: &mut History| {
        let id = h.schedule_mut_for_ids().new_day_break_id();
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
                id,
                label: String::new(),
            },
        }))
        .unwrap();
    };
    for (n, (num, ie, set, tod, els, eighths)) in scenes.into_iter().enumerate() {
        if n == 2 {
            let b = h.schedule_mut_for_ids().new_banner_id();
            let at = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .len();
            h.execute(Command::Board(BoardCommand::InsertBanner {
                board,
                sub,
                index: at,
                banner: ksched_core::Banner {
                    id: b,
                    text: "STATION UNIT".into(),
                    duration_minutes: 30,
                    ..Default::default()
                },
            }))
            .unwrap();
        }
        let id = h.schedule_mut_for_ids().new_sheet_id();
        let sheet = Sheet {
            id,
            scene_number: num.into(),
            int_ext: ie.into(),
            set: set.into(),
            time_of_day: tod.into(),
            pages: ksched_core::PageCount::from_eighths(eighths),
            elements: els.iter().map(|e| (*e).into()).collect(),
            description: format!("Synopsis of scene {num}."),
            shoot_time: "02:00".parse().ok(),
            ..Default::default()
        };
        let items = &h
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items;
        last = items.last().copied().or(last);
        let cmd = ops::add_sheet(h.schedule(), sheet, board, sub, last).unwrap();
        h.execute(cmd).unwrap();
        if matches!(n, 1..=3) {
            push_break(&mut h);
        }
    }
    let ev = h.schedule_mut_for_ids().new_event_id();
    h.execute(Command::Board(BoardCommand::InsertEvent {
        board,
        sub,
        event: Event {
            id: ev,
            kind: EventKind::Fitting,
            name: "Wardrobe".into(),
            start: date(2026, 10, 15),
            end: date(2026, 10, 15),
            color: [0x7C, 0x8F, 0xB8],
            elements: vec![carla],
        },
    }))
    .unwrap();
    Fixture {
        history: h,
        board,
        sub,
        ana,
        ben,
        carla,
        gun,
    }
}

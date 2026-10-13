//! The sample production shipped with the app: "Night Train", a short original script and the
//! schedule built from it. Everything is made by the same code a user would run (import a
//! script, move the scenes onto a Sub-Board, break them into days), so the sample doubles as an
//! end-to-end test.

use jiff::civil::date;
use ksched_core::command::Command;
use ksched_core::{BoardCommand, EventKind, History, Item, ProductionInfo, RedFlag, Schedule, ops};
use ksched_engine::{DayLimit, auto_day_breaks};

/// One scene: heading, page length, who speaks.
type Scene = (&'static str, &'static str, &'static [&'static str]);

const SCENES: [Scene; 18] = [
    ("INT. COMPARTMENT 4 - NIGHT", "1 2/8", &["ANA", "BEN"]),
    ("INT. CORRIDOR - NIGHT", "3/8", &["ANA", "CONDUCTOR"]),
    (
        "INT. DINING CAR - NIGHT",
        "2",
        &["ANA", "BEN", "CARLA", "WAITER"],
    ),
    (
        "EXT. STATION PLATFORM - NIGHT",
        "1",
        &["INSPECTOR", "CONDUCTOR"],
    ),
    ("INT. COMPARTMENT 7 - NIGHT", "1 4/8", &["CARLA", "DIEGO"]),
    ("INT. BAGGAGE CAR - NIGHT", "1 1/8", &["BEN", "DIEGO"]),
    ("EXT. TRAIN ROOF - NIGHT", "2 2/8", &["ANA", "DIEGO"]),
    ("INT. COMPARTMENT 4 - NIGHT", "6/8", &["ANA", "CARLA"]),
    ("INT. DINING CAR - DAWN", "1 3/8", &["BEN", "WAITER"]),
    ("EXT. MOUNTAIN BRIDGE - DAWN", "1", &["ANA", "BEN", "DIEGO"]),
    (
        "INT. CONDUCTOR'S OFFICE - DAY",
        "1 2/8",
        &["CONDUCTOR", "INSPECTOR"],
    ),
    ("INT. COMPARTMENT 7 - DAY", "5/8", &["CARLA"]),
    ("EXT. COUNTRYSIDE - DAY", "2/8", &[]),
    (
        "INT. DINING CAR - DAY",
        "1 6/8",
        &["ANA", "BEN", "CARLA", "INSPECTOR"],
    ),
    ("INT. CORRIDOR - DAY", "4/8", &["BEN", "CONDUCTOR"]),
    ("EXT. TRAIN ROOF - DAY", "2", &["ANA", "DIEGO", "BEN"]),
    ("INT. LAST CARRIAGE - DAY", "1 1/8", &["CARLA", "DIEGO"]),
    (
        "EXT. END OF THE LINE - DAY",
        "1 5/8",
        &["ANA", "BEN", "CARLA", "DIEGO", "INSPECTOR"],
    ),
];

/// The script as Final Draft XML (the format the app imports).
pub fn sample_script_fdx() -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n  <Content>\n",
    );
    for (n, (heading, length, cast)) in SCENES.iter().enumerate() {
        out.push_str(&format!(
            "    <Paragraph Number=\"{}\" Type=\"Scene Heading\">\n      <SceneProperties Length=\"{length}\" Page=\"{}\" Title=\"\"/>\n      <Text>{}</Text>\n    </Paragraph>\n",
            n + 1,
            n * 2 + 1,
            heading.replace('&', "&amp;")
        ));
        out.push_str(
            "    <Paragraph Type=\"Action\"><Text>The night train rattles on.</Text></Paragraph>\n",
        );
        for name in *cast {
            out.push_str(&format!("    <Paragraph Type=\"Character\"><Text>{name}</Text></Paragraph>\n    <Paragraph Type=\"Dialogue\"><Text>...</Text></Paragraph>\n"));
        }
    }
    out.push_str("  </Content>\n</FinalDraft>\n");
    out
}

/// The sample schedule: the script imported, scheduled from Monday 2027-03-01 in days of about
/// four pages, with a fitting and a red flag for the cast.
pub fn sample_production() -> History {
    let mut h = History::new(Schedule::with_builtin_categories("Night Train"));
    let board = h.schedule().boards()[0].id;
    let sub = h.schedule().boards()[0].sub_boards[0].id;
    ksched_io::fdx::import(&sample_script_fdx(), &mut h).expect("the sample script imports");
    h.execute(Command::SetProduction(ProductionInfo {
        title: "Night Train".into(),
        company: "Ketcom Films".into(),
        director: "A. Director".into(),
        first_ad: "B. Assistant".into(),
        producer: "C. Producer".into(),
        prepared_by: "KScheduling sample".into(),
    }))
    .expect("production info");

    // Synopses for the first scenes, as a breakdown would have them.
    let synopsis = [
        "Ana and Ben argue about the stolen ledger.",
        "The conductor warns Ana about the next stop.",
        "A tense dinner: everyone has something to hide.",
    ];
    for (sheet, text) in h
        .schedule()
        .sheets()
        .take(synopsis.len())
        .map(|s| s.id)
        .collect::<Vec<_>>()
        .into_iter()
        .zip(synopsis)
    {
        let mut s = h.schedule().sheet(sheet).expect("sheet").clone();
        s.description = text.into();
        h.execute(Command::UpdateSheet(s)).expect("synopsis");
    }

    // Move every scene from the Boneyard onto Sub-Board 1, in script order, then make days.
    let items: Vec<Item> = h.schedule().sheets().map(|s| Item::Strip(s.id)).collect();
    let cmd = ops::place_before(h.schedule(), board, sub, &items, None).expect("scenes move");
    h.execute(cmd).expect("scenes move");
    h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
        board,
        id: sub,
        settings: ksched_core::SubBoardSettings {
            start_date: Some(date(2027, 3, 1)),
            ..Default::default()
        },
    }))
    .expect("start date");
    let cmd =
        auto_day_breaks(&mut h, board, sub, DayLimit::PageEighths(4 * 8)).expect("day breaks");
    h.execute(cmd).expect("day breaks");

    // A fitting and a red flag, so the Calendar and Day-Out-of-Days have something to show.
    let find = |h: &History, name: &str| {
        h.schedule()
            .elements()
            .find(|e| e.name == name)
            .map(|e| e.id)
            .expect("element")
    };
    let (ana, ben) = (find(&h, "ANA"), find(&h, "BEN"));
    let event = h.schedule_mut_for_ids().new_event_id();
    h.execute(Command::Board(BoardCommand::InsertEvent {
        board,
        sub,
        event: ksched_core::Event {
            id: event,
            kind: EventKind::Fitting,
            name: "Wardrobe fitting".into(),
            start: date(2027, 2, 26),
            end: date(2027, 2, 26),
            color: [0x7C, 0x8F, 0xB8],
            elements: vec![ana],
        },
    }))
    .expect("event");
    let kind = h.schedule().red_flag_types()[1].id;
    let flag = h.schedule_mut_for_ids().new_red_flag_id();
    h.execute(Command::Board(BoardCommand::InsertRedFlag(RedFlag {
        id: flag,
        element: ben,
        date: date(2027, 3, 12),
        kind,
        note: "Unavailable: family wedding".into(),
    })))
    .expect("red flag");
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_engine::dood;

    #[test]
    fn the_script_has_the_scenes_and_the_cast_it_promises() {
        let xml = sample_script_fdx();
        assert_eq!(xml.matches("Type=\"Scene Heading\"").count(), 18);
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let done = ksched_io::fdx::import(&xml, &mut h).unwrap();
        assert_eq!(
            (done.scenes, done.new_elements),
            (18, 7),
            "ANA BEN CARLA DIEGO WAITER CONDUCTOR INSPECTOR"
        );
    }

    #[test]
    fn the_sample_is_a_scheduled_valid_production_with_a_dood() {
        let h = sample_production();
        let s = h.schedule();
        s.check_invariants().unwrap();
        let (board, sub) = (s.boards()[0].id, s.boards()[0].sub_boards[0].id);
        let cal = ksched_engine::shoot_calendar(s, board, sub).unwrap();
        assert!(
            cal.days.len() >= 5 && cal.unscheduled.is_empty(),
            "{} days",
            cal.days.len()
        );
        assert_eq!(cal.days[0].date, Some(date(2027, 3, 1)));
        // The page limit holds: no day is over four pages unless one scene is.
        assert!(
            cal.days
                .iter()
                .all(|d| d.totals.pages.eighths() <= 32 || d.strips.len() == 1)
        );
        let cast = s.categories().next().unwrap().id;
        let grid = dood::compute(s, board, sub, cast, jiff::civil::Weekday::Sunday).unwrap();
        assert_eq!(grid.rows.len(), 7);
        assert_eq!(s.red_flags().count(), 1);
        assert_eq!(s.production().title, "Night Train");
    }

    #[test]
    fn the_sample_file_round_trips() {
        let h = sample_production();
        let bytes = ksched_io::to_bytes(h.schedule()).unwrap();
        assert_eq!(&ksched_io::from_bytes(&bytes).unwrap(), h.schedule());
    }
}

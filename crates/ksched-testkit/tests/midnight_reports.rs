//! The reports of *Midnight Express* against the sample outputs, whose numbers can be checked by hand.
//! `KSCHED_SAMPLE_DIR=<folder>` keeps the PDFs and the workbook, to look at them.

use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use jiff::civil::date;
use ksched_core::command::Command;
use ksched_core::{Banner, BoardCommand, History, ops};
use ksched_report::{
    Document, ReportDef, ReportKind, build_report, build_sheet, paginate, pdf, xlsx,
};
use ksched_testkit::midnight_express::midnight_express;

/// With a banner after the first scene of the first day, a prop and a crowd.
fn production() -> History {
    let (mut h, board, sub) = midnight_express();
    let id = h.schedule_mut_for_ids().new_banner_id();
    let banner = Banner {
        id,
        text: "COMPANY MOVE".into(),
        size: Default::default(),
        duration_minutes: 0,
        unit: None,
        style: Default::default(),
    };
    let insert = BoardCommand::InsertBanner {
        board,
        sub,
        index: 1,
        banner,
    };
    h.execute(Command::Board(insert)).unwrap();
    for (category, name, scene, quantity) in [
        ("props", "BRIEFCASE", "3", None),
        ("background_actors", "COMMUTERS", "2", Some(15)),
    ] {
        let all: Vec<_> = h.schedule().categories().cloned().collect();
        let mut all = all.into_iter();
        let found = all.find(|c| c.builtin.as_deref() == Some(category));
        let category = found.unwrap().id;
        let e = ops::new_element(h.schedule_mut_for_ids(), category, name, None).unwrap();
        let sheets: Vec<_> = h.schedule().sheets().cloned().collect();
        let mut sheets = sheets.into_iter();
        let mut sheet = sheets.find(|x| x.scene_number == scene).unwrap();
        let mut assigned: ksched_core::Assignment = e.id.into();
        assigned.quantity = quantity;
        sheet.elements.push(assigned);
        h.execute(Command::InsertElement(e)).unwrap();
        h.execute(Command::UpdateSheet(sheet)).unwrap();
    }
    h
}

fn keep(name: &str, bytes: &[u8]) {
    if let Some(dir) = std::env::var_os("KSCHED_SAMPLE_DIR") {
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

fn report(h: &History, kind: ReportKind, file: &str) -> Document {
    let mut def = ReportDef::new(kind);
    def.look.cover = kind == ReportKind::ShootingSchedule;
    let doc = build_report(h.schedule(), &def, date(2026, 10, 1)).unwrap();
    keep(file, &pdf::write(&paginate(&doc, &def.page)).unwrap());
    doc
}

/// What starts each row, down to the last End of Day.
fn starts(doc: &Document) -> Vec<String> {
    let first = |r: &ksched_report::doc::Row| r.lines[0][0].text.clone();
    doc.sections[0].rows.iter().map(first).collect()
}

#[test]
fn the_one_line_schedule_has_the_scenes_days_and_totals_of_the_sample() {
    let doc = report(&production(), ReportKind::OneLine, "one-line.pdf");
    let expected = [
        "3",
        "COMPANY MOVE",
        "6",
        "Shoot Day #1",
        "End of Day #1",
        "4",
        "5",
        "Shoot Day #2",
        "End of Day #2",
        "1",
        "2",
        "Shoot Day #3",
        "End of Day #3",
    ];
    assert_eq!(starts(&doc), expected);
    let text = doc.dump();
    for total in [
        "End of Day #1\tMon Oct 12\t2 strips\t4 2/8 pages\tEst. time 8:00",
        "End of Day #2\tTue Oct 13\t2 strips\t4 2/8 pages\tEst. time 9:00",
        "End of Day #3\tWed Oct 14\t2 strips\t3 6/8 pages\tEst. time 8:30",
    ] {
        assert!(text.contains(total), "{total}\n{text}");
    }
    assert!(
        text.contains("5\tINT\tDOCKYARD WAREHOUSE\tNIGHT\t3 | 1, 3, 4, 5"),
        "{text}"
    );
}

#[test]
fn two_units_make_one_schedule_ordered_by_date() {
    let (mut h, board, sub) = midnight_express();
    let main = h.schedule().board(board).unwrap().sub_board(sub).unwrap();
    let mut second = main.clone();
    second.id = h.schedule_mut_for_ids().new_sub_board_id();
    second.name = "Second Unit".into();
    second.items.clear();
    let id = second.id;
    let add = BoardCommand::InsertSubBoard {
        board,
        index: 1,
        sub: second,
    };
    h.execute(Command::Board(add)).unwrap();
    let mut sheet = h.schedule().sheets().next().unwrap().clone();
    sheet.id = h.schedule_mut_for_ids().new_sheet_id();
    sheet.scene_number = "2A".into();
    let add = ops::add_sheet(h.schedule(), sheet, board, id, None).unwrap();
    h.execute(add).unwrap();
    let day_break = ksched_core::DayBreak {
        id: h.schedule_mut_for_ids().new_day_break_id(),
        label: String::new(),
    };
    let add = BoardCommand::InsertDayBreak {
        board,
        sub: id,
        index: 1,
        day_break,
    };
    h.execute(Command::Board(add)).unwrap();
    let mut def = ReportDef::new(ReportKind::OneLine);
    def.subs = vec![sub, id];
    let doc = build_report(h.schedule(), &def, date(2026, 10, 1)).unwrap();
    let pages = paginate(&doc, &def.page);
    keep("two-units.pdf", &pdf::write(&pages).unwrap());
    // The name of the unit is not cut on paper.
    let printed = pages[0].texts();
    assert!(
        printed.contains(&"End of Day #1 Second Unit"),
        "{printed:?}"
    );
    let rows = starts(&doc);
    let at = |text: &str| rows.iter().position(|r| r == text).expect(text);
    assert!(at("End of Day #1 Sub-Board 1") < at("2A"), "{rows:?}");
    assert!(at("2A") < at("End of Day #1 Second Unit"));
    assert!(at("End of Day #1 Second Unit") < at("End of Day #2 Sub-Board 1"));
}

#[test]
fn the_shooting_schedule_lists_who_and_what_each_scene_needs() {
    let doc = report(&production(), ReportKind::ShootingSchedule, "shooting.pdf");
    let text = doc.dump();
    let cast = "\u{2022} 1. DET. MARA VANCE / \u{2022} 3. CAPT. RAYMOND COLE";
    assert!(
        text.contains(&format!("{cast}\t\u{2022} BRIEFCASE")),
        "{text}"
    );
    assert!(text.contains("\u{2022} COMMUTERS (15)"), "{text}");
}

#[test]
fn the_workbook_has_the_codes_and_totals_of_the_sample_with_live_formulas() {
    let h = production();
    report(&h, ReportKind::Dood, "dood.pdf");
    let def = ReportDef::new(ReportKind::Dood);
    let doc = build_sheet(h.schedule(), &def, date(2026, 10, 1)).unwrap();
    let bytes = xlsx::write(&doc).unwrap();
    keep("dood.xlsx", &bytes);
    let mut book: Xlsx<_> = open_workbook_from_rs(std::io::Cursor::new(bytes)).unwrap();
    let cells = book.worksheet_range("Cast Members").unwrap();
    let formulas = book.worksheet_formula("Cast Members").unwrap();
    let rows: Vec<Vec<String>> = cells
        .rows()
        .map(|r| r.iter().map(Data::to_string).collect())
        .collect();
    let row = |name: &str| rows.iter().position(|r| r[1] == name).expect(name);
    // ID, name, seven days from Sunday 11, then worked, held, travel, fitting and total. Worked has
    // the travel and fitting days in it, as the manual counts them; the total is that of the sample.
    let expected = [
        ("DET. MARA VANCE", ["FT", "SW", "W", "WF"], [4, 0, 0, 1, 4]),
        ("THE COURIER", ["", "SW", "H", "WF"], [2, 1, 0, 0, 3]),
        (
            "CAPT. RAYMOND COLE",
            ["TR", "SW", "WF", ""],
            [3, 0, 1, 0, 3],
        ),
        ("OPERATIVE ONE", ["", "", "SW", "WF"], [2, 0, 0, 0, 2]),
        ("OPERATIVE TWO", ["", "", "SW", "WF"], [2, 0, 0, 0, 2]),
    ];
    for (name, codes, totals) in expected {
        let at = row(name);
        assert_eq!(rows[at][2..6], codes, "{name}");
        assert_eq!(rows[at][9..14], totals.map(|n| n.to_string()), "{name}");
        for column in 9..14 {
            let formula = formulas.get_value((at as u32, column)).cloned();
            let formula = formula.unwrap_or_default();
            let here = (at + 1).to_string();
            assert!(formula.contains(&here), "{name} {column}: {formula:?}");
        }
    }
    let total = row("Total");
    assert_eq!(rows[total][9..14], [13, 1, 1, 1, 14].map(|n| n.to_string()));
    let sum = formulas.get_value((total as u32, 13)).unwrap();
    assert!(
        sum.contains(&format!("SUM(N{}:N{})", total - 4, total)),
        "{sum}"
    );
}

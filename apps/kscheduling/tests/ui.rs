//! Smoke test: the real shell, driven through egui_kittest.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ksched_ui::Tab;
use kscheduling::shell::Shell;

#[test]
fn tabs_switch_and_are_translated() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    assert_eq!(h.state().active_tab(), Tab::Breakdown);
    h.get_by_label("Day-Out-of-Days").click();
    h.run();
    assert_eq!(h.state().active_tab(), Tab::Dood);
}

const FDX: &str = r#"<?xml version="1.0"?>
<FinalDraft><Content>
<Paragraph Type="Scene Heading"><SceneProperties Length="1/8"/><Text>INT. KITCHEN - DAY</Text></Paragraph>
<Paragraph Type="Character"><Text>ANA</Text></Paragraph>
</Content></FinalDraft>"#;

#[test]
fn imported_scene_shows_in_the_breakdown_and_undo_removes_it() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h.state_mut().import_fdx_xml(FDX);
    h.run();
    assert_eq!(h.state().status(), "Imported 1 scene.");
    assert_eq!(h.state().history().schedule().sheets().count(), 1);
    h.get_by_label("1  INT KITCHEN - DAY");
    h.get_by_label("1  ANA");
    h.state_mut().history_mut_for_test().undo();
    h.run();
    assert_eq!(h.state().history().schedule().sheets().count(), 0);
}

#[test]
fn a_new_schedule_opens_beside_and_closing_asks_about_unsaved_changes() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    // An empty schedule gives way to the new one.
    h.state_mut().request_new();
    assert!(!h.state().prompting());
    assert_eq!(h.state().open_names().len(), 1);

    h.state_mut().import_fdx_xml(FDX);
    assert!(h.state().is_dirty());
    h.state_mut().request_new();
    h.run();
    assert!(!h.state().prompting(), "nothing is replaced");
    assert_eq!(h.state().history().schedule().sheets().count(), 0);
    let names = ["Untitled Schedule", "Untitled Schedule 2"];
    assert_eq!(h.state().open_names(), names);
    // Closing the clean one goes back to the first; closing that one asks.
    h.state_mut().request_close();
    h.state_mut().request_close();
    h.run();
    assert!(h.state().prompting());
    assert_eq!(
        h.state().history().schedule().sheets().count(),
        1,
        "nothing lost yet"
    );
    h.get_by_label("Unsaved changes");

    h.get_by_label("Cancel").click();
    h.run();
    assert!(!h.state().prompting());
    assert_eq!(h.state().history().schedule().sheets().count(), 1);

    h.state_mut().request_close();
    h.run();
    h.get_by_label("Don't Save").click();
    h.run();
    assert_eq!(h.state().history().schedule().sheets().count(), 0);
}

#[test]
fn elements_tab_shows_imported_cast() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h.state_mut().import_fdx_xml(FDX);
    h.get_by_label("Elements").click();
    h.run();
    h.get_by_label("Cast Members  (1)");
}

#[test]
fn board_tab_opens_with_the_imported_scene_in_the_boneyard() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h.state_mut().import_fdx_xml(FDX);
    h.get_by_label("Board").click();
    h.run_steps(3);
    assert_eq!(h.state().active_tab(), Tab::Board);
    // The Boneyard is in the Sub-Board menu.
    h.get_by_label("Sub-Board 1").click();
    h.run_steps(3);
    h.get_by_label("Boneyard");
    // The imported scene sits in the Boneyard of the only Board.
    let s = h.state().history().schedule();
    assert_eq!(s.boards()[0].boneyard().unwrap().items.len(), 1);
    s.check_invariants().unwrap();
}

#[test]
fn calendar_and_dood_tabs_follow_the_shared_selection() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h.state_mut().import_fdx_xml(FDX);
    h.run();
    let first = h
        .state()
        .selection()
        .expect("a Sub-Board is selected from the start");
    h.get_by_label("Calendar").click();
    h.run_steps(3);
    assert_eq!(h.state().active_tab(), Tab::Calendar);
    // In the bar and in the Calendar's list of Boards.
    assert_eq!(h.get_all_by_label("Sub-Board 1").count(), 2);
    h.get_by_label("Day-Out-of-Days").click();
    h.run_steps(3);
    assert_eq!(h.state().active_tab(), Tab::Dood);
    assert_eq!(h.state().selection(), Some(first));
    // Imported scenes sit in the Boneyard, so nothing is scheduled on Sub-Board 1 yet.
    h.get_by_label("No element of this category works or has an event on this Sub-Board.");
}

#[test]
fn reports_tab_previews_and_board_print_selected_opens_the_one_line_report() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h.state_mut().import_fdx_xml(FDX);
    h.get_by_label("Reports").click();
    h.run_steps(3);
    assert_eq!(h.state().active_tab(), Tab::Reports);
    h.get_by_label("Page 1 of 1");
    h.get_by_label("Export PDF");

    // From the Board, "Print All" jumps to the Reports tab with the One-line Schedule.
    h.get_by_label("Board").click();
    h.run_steps(3);
    h.get_by_label("Print").click();
    h.run_steps(3);
    h.get_by_label("Print All").click();
    h.run_steps(4);
    assert_eq!(h.state().active_tab(), Tab::Reports);
}

/// Two units shoot on the same Monday and share ANA: the deliberate double booking.
fn two_units_with_a_double_booked_actor(
    h: &mut Harness<'_, Shell>,
) -> (
    ksched_core::BoardId,
    ksched_core::SubBoardId,
    ksched_core::SubBoardId,
) {
    use ksched_core::command::Command;
    use ksched_core::{BoardCommand, DayBreak, Sheet, SubBoard, SubBoardSettings, ops};
    let history = h.state_mut().history_mut_for_test();
    let (board, unit1) = {
        let b = &history.schedule().boards()[0];
        (b.id, b.sub_boards[0].id)
    };
    let unit2 = history.schedule_mut_for_ids().new_sub_board_id();
    history
        .execute(Command::Board(BoardCommand::InsertSubBoard {
            board,
            index: 1,
            sub: SubBoard {
                id: unit2,
                name: "Unit 2".into(),
                ..Default::default()
            },
        }))
        .unwrap();
    let cast = history.schedule().categories().next().unwrap().id;
    let e = ops::new_element(history.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
    let ana = e.id;
    history.execute(Command::InsertElement(e)).unwrap();
    for (sub, scene) in [(unit1, "1"), (unit2, "9")] {
        history
            .execute(Command::Board(BoardCommand::SetSubBoardSettings {
                board,
                id: sub,
                settings: SubBoardSettings {
                    start_date: Some(jiff::civil::date(2026, 10, 19)),
                    ..Default::default()
                },
            }))
            .unwrap();
        let id = history.schedule_mut_for_ids().new_sheet_id();
        let sheet = Sheet {
            id,
            scene_number: scene.into(),
            elements: vec![ana.into()],
            ..Default::default()
        };
        let cmd = ops::add_sheet(history.schedule(), sheet, board, sub, None).unwrap();
        history.execute(cmd).unwrap();
        let brk = history.schedule_mut_for_ids().new_day_break_id();
        let at = history
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items
            .len();
        history
            .execute(Command::Board(BoardCommand::InsertDayBreak {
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
    (board, unit1, unit2)
}

#[test]
fn a_double_booked_actor_is_flagged_in_the_flyout_and_it_jumps_to_the_strip() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    let (_, unit1, unit2) = two_units_with_a_double_booked_actor(&mut h);
    h.run_steps(3);
    // One conflict: the button counts it.
    h.get_by_label("Conflicts: 1").click();
    h.run_steps(3);
    assert!(h.state().flyout_open());
    h.get_by_label("Conflicts (1)");
    h.get_by_label("ANA on Mon Oct 19");
    // Clicking Unit 2's booking opens the Board on Unit 2.
    h.get_by_label("Unit 2: Day 1, scene(s) 9").click();
    h.run_steps(4);
    assert_eq!(h.state().active_tab(), Tab::Board);
    assert_eq!(h.state().selection().map(|s| s.1), Some(unit2));
    assert_ne!(Some(unit1), h.state().selection().map(|s| s.1));
}

#[test]
fn the_red_flags_tab_opens_a_report_with_the_flags_of_its_list() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    let sample = ksched_testkit::sample::sample_production();
    h.state_mut()
        .load_schedule_for_test(sample.schedule().clone());
    h.run_steps(3);
    h.get_by_label("Red Flags").click();
    h.run_steps(4);
    h.get_by_label("BEN");
    h.get_by_label("EXPORT / PRINT").click();
    h.run_steps(4);
    assert_eq!(h.state().active_tab(), Tab::Reports);
    h.get_by_label("Page 1 of 1");
}

#[test]
fn the_view_menu_splits_the_screen_and_each_mode_draws_without_clashes() {
    use kscheduling::shell::Split;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h.state_mut().import_fdx_xml(FDX);
    h.get_by_label("Board").click();
    h.run_steps(3);
    assert_eq!(h.state().split(), Split::Off);
    h.get_all_by_label("View").next().unwrap().click();
    h.run_steps(3);
    h.get_by_label("Split with Board").click();
    h.run_steps(4);
    assert_eq!(h.state().split(), Split::Board);
    for mode in [
        Split::Breakdown,
        Split::Calendar,
        Split::FindReplace,
        Split::Off,
    ] {
        h.state_mut().set_split_for_test(mode);
        h.run_steps(4);
        assert_eq!(h.state().split(), mode);
    }
}

#[test]
fn preferences_change_the_week_start_and_the_date_format_everywhere() {
    use ksched_core::{DateFormat, WeekStart};
    use ksched_io::prefs::Preferences;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    assert_eq!(h.state().preferences(), &Preferences::default());
    // Dates in the Board's day totals and in reports follow the chosen format.
    let d = jiff::civil::date(2026, 10, 16);
    assert_eq!(ksched_layout::format_date(d), "Fri Oct 16");
    h.state_mut().set_preferences(Preferences {
        week_start: WeekStart::Monday,
        date_format: DateFormat::Iso,
        ..Default::default()
    });
    assert_eq!(ksched_layout::format_date(d), "2026-10-16");
    assert_eq!(h.state().preferences().week_start, WeekStart::Monday);
    h.run_steps(2);
    // The dialog opens from the File menu and shows the choices.
    h.get_by_label("File").click();
    h.run_steps(3);
    h.get_all_by_label("Preferences")
        .last()
        .expect("in the menu")
        .click();
    h.run_steps(3);
    h.get_by_label("Week starts on");
    h.get_by_label("Monday");
    h.get_by_label("Reload translations");
    h.state_mut().set_preferences(Preferences::default());
    assert_eq!(ksched_layout::format_date(d), "Fri Oct 16");
}

#[test]
fn the_images_pane_shows_the_selected_sheet_and_the_breakdown_offers_pictures() {
    use kscheduling::shell::Split;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h.state_mut().import_fdx_xml(FDX);
    h.run_steps(3);
    // The Breakdown has an Add image button for the scene.
    h.get_by_label("Add image...");
    h.state_mut().set_split_for_test(Split::Images);
    h.run_steps(4);
    // "Images" heads both the Breakdown section and the pane.
    assert_eq!(h.get_all_by_label("Images").count(), 2);
    h.get_by_label("Scene 1");
}

#[test]
fn a_sex_file_imports_scenes_and_the_status_says_tags_were_not_read() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    let tagged = FDX.replace(
        "</FinalDraft>",
        "<TagData><Tags><Tag Number=\"1\"/></Tags></TagData></FinalDraft>",
    );
    h.state_mut().import_script_bytes("sex", tagged.as_bytes());
    assert_eq!(h.state().history().schedule().sheets().count(), 1);
    assert!(
        h.state().status().starts_with("Imported 1 scene."),
        "{}",
        h.state().status()
    );
    assert!(
        h.state().status().contains("tags that could not be read"),
        "{}",
        h.state().status()
    );
    // Movie Magic's own file cannot be read, and the status says what to do.
    h.state_mut().import_script_bytes("mmsx", b"MMS2\x01\x02");
    assert!(
        h.state().status().contains(".sex"),
        "{}",
        h.state().status()
    );
    // A file that is not a script leaves everything alone and says why.
    h.state_mut().import_script_bytes("sex", b"\x00\x01\x02");
    assert!(
        h.state()
            .status()
            .contains("not a script KScheduling can read"),
        "{}",
        h.state().status()
    );
    assert_eq!(h.state().history().schedule().sheets().count(), 1);
}

#[test]
fn a_universal_schedule_goes_out_and_opens_as_a_new_document() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    assert!(h.state().exchange_file(true).is_none(), "no scenes yet");
    assert!(h.state().exchange_file(false).is_none());
    h.state_mut().import_script_bytes("fdx", FDX.as_bytes());
    let (sex, left_out) = h.state().exchange_file(false).unwrap();
    assert!(
        sex.starts_with(b"SSI*") && left_out.is_empty(),
        "{left_out}"
    );
    let (file, left_out) = h.state().exchange_file(true).unwrap();
    assert!(left_out.is_empty(), "{left_out}");

    h.state_mut().open_universal("other.uss", b"{}");
    assert!(
        h.state().status().contains("Universal Schedule"),
        "{}",
        h.state().status()
    );
    assert_eq!(h.state().history().schedule().sheets().count(), 1);
    h.state_mut().open_universal("other.uss", &file);
    h.run_steps(3);
    assert!(h.state().status().contains("other.uss"));
    assert_eq!(h.state().history().schedule().sheets().count(), 1);
    // The menus offer both directions.
    h.get_by_label("File").click();
    h.run_steps(3);
    h.get_by_label("Import Universal Schedule (.uss)...");
}

#[test]
fn cmd_number_keys_switch_tabs() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    for (key, tab) in [
        (egui::Key::Num2, Tab::Board),
        (egui::Key::Num3, Tab::Calendar),
        (egui::Key::Num4, Tab::Dood),
        (egui::Key::Num5, Tab::Elements),
        (egui::Key::Num6, Tab::RedFlags),
        (egui::Key::Num7, Tab::Reports),
        (egui::Key::Num1, Tab::Breakdown),
    ] {
        h.key_press_modifiers(egui::Modifiers::COMMAND, key);
        h.run_steps(2);
        assert_eq!(h.state().active_tab(), tab);
    }
}

fn shell() -> Harness<'static, Shell> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h
}

/// Scenes as number, heading and pages.
fn numbered(scenes: &[(&str, &str, &str)]) -> String {
    let mut body = String::new();
    for (number, heading, length) in scenes {
        body.push_str(&format!(
            "<Paragraph Type=\"Scene Heading\" Number=\"{number}\">\
             <SceneProperties Length=\"{length}\"/><Text>{heading}</Text></Paragraph>"
        ));
    }
    format!("<FinalDraft><Content>{body}</Content></FinalDraft>")
}

#[test]
fn a_revision_is_shown_accepted_in_part_and_undone_in_one_step() {
    let mut h = shell();
    let first = numbered(&[
        ("1", "INT. KITCHEN - DAY", "1"),
        ("2", "EXT. GARDEN - DAY", "1"),
        ("3", "INT. CELLAR - NIGHT", "1"),
    ]);
    h.state_mut().import_script_bytes("fdx", first.as_bytes());
    h.run_steps(3);
    let second = numbered(&[
        ("1", "INT. KITCHEN - NIGHT", "1"),
        ("2", "EXT. GARDEN - DAY", "2 1/8"),
        ("4", "INT. ATTIC - NIGHT", "1"),
    ]);
    h.state_mut()
        .open_revision("two.fdx", "fdx", second.as_bytes());
    h.run_steps(3);
    h.get_by_label("1 added · 2 changed · 1 removed · 0 the same");
    // Everything but the cellar, which stays in the schedule.
    h.get_by_label("3  INT CELLAR - NIGHT").click();
    h.run_steps(3);
    let before = h.state().history().schedule().clone();
    h.get_by_label("Accept Changes").click();
    h.run_steps(3);
    assert_eq!(h.state().status(), "3 changes made: Blue");
    let s = h.state().history().schedule();
    assert_eq!(s.sheets().count(), 4);
    let garden = s.sheets().find(|x| x.scene_number == "2").unwrap();
    assert_eq!(garden.pages.to_string(), "2 1/8");
    let cellar = s.sheets().find(|x| x.scene_number == "3").unwrap();
    assert_eq!(cellar.status, ksched_core::SheetStatus::Active);
    assert_eq!(s.revisions().len(), 1);
    // The Breakdown says which revision the scene is from.
    h.get_by_label("Breakdown").click();
    h.run_steps(3);
    h.state_mut().history_mut_for_test().undo();
    assert_eq!(*h.state().history().schedule(), before);

    // The same script again has nothing to show.
    h.state_mut()
        .open_revision("one.fdx", "fdx", first.as_bytes());
    h.run_steps(3);
    assert_eq!(
        h.state().status(),
        "one.fdx has no changes for this schedule."
    );
    assert!(h.query_by_label("Accept Changes").is_none());
}

#[test]
fn a_table_is_imported_with_its_columns_matched() {
    let mut h = shell();
    let table =
        "Scene;I/E;Set;D/N;Pages;Props\n1;INT;HALL;DAY;1 4/8;lamp, rope\n2;EXT;ROAD;DAY;lots;\n";
    h.state_mut().open_table("t.csv", table.as_bytes());
    h.run_steps(3);
    h.get_by_label("Import 2 scenes").click();
    h.run_steps(3);
    assert_eq!(
        h.state().status(),
        "Imported 2 scenes. 1 cell could not be read and was left empty."
    );
    let s = h.state().history().schedule();
    assert_eq!(s.sheets().count(), 2);
    assert!(s.elements().any(|e| e.name.eq_ignore_ascii_case("rope")));
    h.state_mut().open_table("empty.csv", b"");
    assert_eq!(h.state().status(), "empty.csv has no rows to import.");
}

#[test]
fn a_new_schedule_starts_from_a_template_of_ours() {
    let mut h = shell();
    h.get_by_label("File").click();
    h.run_steps(3);
    h.get_by_label("New from Template...").click();
    h.run_steps(3);
    h.get_by_label("Commercial or Music Video").click();
    h.run_steps(3);
    let s = h.state().history().schedule();
    assert!(matches!(
        s.planning().day_limit,
        Some(ksched_core::DayLimit::ShootMinutes(_))
    ));
    assert!(h.query_by_label("From a file...").is_none());
}

#[test]
fn no_bar_covers_its_own_buttons() {
    use kscheduling::shell::Split;
    let mut h = shell();
    h.state_mut().import_fdx_xml(FDX);
    h.get_by_label("Board").click();
    for width in [1000.0, 1200.0, 1440.0, 1700.0] {
        h.set_size(egui::vec2(width, 900.0));
        h.state_mut().set_split_for_test(Split::FindReplace);
        h.run_steps(6);
        let banner = h.get_by_label("NEW BANNER").rect();
        for name in ["MERGE", "SORT", "Cut", "Paste"] {
            let other = h.get_all_by_label(name).next().expect(name).rect();
            assert!(!banner.intersects(other), "{name} at {width}");
        }
        h.get_by_label("Breakdown").click();
        h.run_steps(6);
        let hide = h.get_by_label("Hide Empty").rect();
        let add = h.get_by_label("+ ADD").rect();
        assert!(!hide.intersects(add), "Hide Empty at {width}");
        h.get_by_label("Board").click();
    }
}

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
fn new_schedule_asks_before_discarding_unsaved_changes() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    // Clean document: New goes straight through.
    h.state_mut().request_new();
    assert!(!h.state().prompting());

    h.state_mut().import_fdx_xml(FDX);
    assert!(h.state().is_dirty());
    h.state_mut().request_new();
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

    h.state_mut().request_new();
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
    h.get_by_label("Boneyard");
    h.get_by_label("+ ADD BOARD");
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
    h.get_by_label("Sub-Board 1");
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
    h.get_by_label("Print All").click();
    h.run_steps(4);
    assert_eq!(h.state().active_tab(), Tab::Reports);
}

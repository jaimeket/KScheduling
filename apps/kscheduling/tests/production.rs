//! One production from script to printed pages in the window, as an assistant director would do it.
//! The file dialogs belong to the system, so reading the script and writing the files go around them.

use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use kscheduling::shell::Shell;

type App = Harness<'static, Shell>;

fn click(h: &mut App, label: &str) {
    h.get_all_by_label(label)
        .next()
        .unwrap_or_else(|| panic!("no {label}"))
        .click();
    h.run_steps(4);
}

fn field<'a>(h: &'a App, label: &str) -> egui_kittest::Node<'a> {
    let mut boxes = h.get_all_by_role(Role::TextInput);
    let found = boxes.find(|n| n.accesskit_node().label().as_deref() == Some(label));
    found.unwrap_or_else(|| panic!("no box {label}"))
}

fn type_in(h: &mut App, label: &str, text: &str) {
    field(h, label).focus();
    h.run_steps(2);
    field(h, label).type_text(text);
    h.run_steps(2);
}

/// The dates of the shoot days of the Sub-Board that shows, and the strips of each.
fn days(h: &App) -> Vec<(Option<jiff::civil::Date>, usize)> {
    let (board, sub) = h.state().selection().unwrap();
    let s = h.state().history().schedule();
    let calendar = ksched_engine::shoot_calendar(s, board, sub).unwrap();
    let days = calendar.days.iter();
    days.map(|d| (d.date, d.strips.len())).collect()
}

#[test]
fn a_production_goes_from_script_to_printed_reports() {
    let dir = tempfile::tempdir().unwrap();
    let mut h: App = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    let script = ksched_testkit::sample::sample_script_fdx();
    h.state_mut().import_script_bytes("fdx", script.as_bytes());
    h.run_steps(4);

    // Break down: a prop for the first scene, by Quick Add.
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run_steps(4);
    type_in(&mut h, "Quick Add", "LEDGER");
    h.key_press(Key::Enter);
    h.run_steps(4);
    let s = h.state().history().schedule();
    let ledger = s.elements().find(|e| e.name == "LEDGER").unwrap().id;
    assert!(s.sheets().next().unwrap().has(ledger));

    // Arrange: all scenes from the Boneyard to the Sub-Board, then days of four pages.
    click(&mut h, "Board");
    click(&mut h, "Sub-Board 1");
    click(&mut h, "Boneyard");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(4);
    click(&mut h, "MOVE TO");
    click(&mut h, "Sub-Board 1");
    click(&mut h, "Boneyard");
    click(&mut h, "Sub-Board 1");
    click(&mut h, "More day break actions");
    click(&mut h, "Insert by page 8ths");
    click(&mut h, "Apply");
    let made = days(&h);
    assert!(made.len() >= 5, "{made:?}");
    assert_eq!(made.iter().map(|d| d.1).sum::<usize>(), 18);

    // Dates: the start date in the Sub-Board's settings.
    click(&mut h, "Not set");
    type_in(&mut h, "Start Date", "2027-03-01");
    click(&mut h, "Apply");
    let first = days(&h)[0].0;
    assert_eq!(first, Some(jiff::civil::date(2027, 3, 1)));

    // Print: what an AD hands out, and the pages exist.
    click(&mut h, "Reports");
    for (name, least) in [
        ("One-line Schedule", 1),
        ("Shooting Schedule", 2),
        ("DOOD Report", 1),
        ("Breakdown Report", 18),
        ("Calendar Report", 1),
    ] {
        click(&mut h, name);
        let file = dir.path().join(format!("{name}.pdf"));
        h.state_mut().export_report_for_test(&file).unwrap();
        let pages = lopdf::Document::load(&file).unwrap().get_pages().len();
        assert!(pages >= least, "{name}: {pages}");
    }

    // Keep it, and everything is there the next time.
    let film = dir.path().join("night train.ksched");
    h.state_mut().save_to_for_test(&film);
    let saved = h.state().history().schedule().clone();
    h.state_mut().request_close();
    h.state_mut().open_file(&film);
    h.run_steps(4);
    assert_eq!(*h.state().history().schedule(), saved);
    assert_eq!(days(&h)[0].0, first);
}

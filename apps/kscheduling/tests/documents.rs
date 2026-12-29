//! Several schedules open at once, through the real shell.

use std::path::Path;

use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ksched_testkit::midnight_express::midnight_express;
use kscheduling::shell::{Shell, Split};

const FDX: &str = r#"<?xml version="1.0"?>
<FinalDraft><Content>
<Paragraph Type="Scene Heading"><Text>INT. KITCHEN - DAY</Text></Paragraph>
<Paragraph Type="Character"><Text>ANA</Text></Paragraph>
</Content></FinalDraft>"#;

fn shell(dir: Option<&Path>) -> Harness<'static, Shell> {
    let dir = dir.map(Path::to_path_buf);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(move |cc| {
            let mut s = Shell::new(&cc.egui_ctx);
            if let Some(dir) = &dir {
                s.start_safety_for_test(dir);
            }
            s
        });
    h.run();
    h
}

fn scenes(h: &Harness<'_, Shell>) -> usize {
    h.state().history().schedule().sheets().count()
}

fn next(h: &mut Harness<'_, Shell>) {
    h.key_press_modifiers(Modifiers::CTRL, Key::Tab);
    h.run_steps(4);
}

/// One with a scene, unsaved, and *Midnight Express* with six.
fn two(h: &mut Harness<'_, Shell>) {
    h.state_mut().import_fdx_xml(FDX);
    let (express, ..) = midnight_express();
    let schedule = express.schedule().clone();
    h.state_mut().load_schedule_for_test(schedule);
    h.run_steps(4);
    assert_eq!((scenes(h), h.state().open_names().len()), (6, 2));
}

#[test]
fn each_schedule_keeps_its_own_history_and_the_switcher_shows_them() {
    let mut h = shell(None);
    two(&mut h);
    assert!(!h.state().is_dirty() && !h.state().history().can_undo());
    let express = h.state().selection();
    h.state_mut().set_split_for_test(Split::Board);
    next(&mut h);
    assert_eq!(scenes(&h), 1);
    assert!(h.state().is_dirty());
    assert_eq!(
        h.state().split(),
        Split::Off,
        "the split is of the other one"
    );
    h.state_mut().history_mut_for_test().undo();
    h.run_steps(2);
    assert_eq!(scenes(&h), 0);
    h.state_mut().history_mut_for_test().redo();

    // By name: the switcher is beside the menus.
    let names = h.state().open_names();
    h.get_by_label(&names[0]).click();
    h.run_steps(4);
    h.get_by_label("Untitled Schedule  ●");
    h.get_by_label(&names[1]).click();
    h.run_steps(4);
    assert_eq!(scenes(&h), 6);
    assert_eq!(h.state().selection(), express);
}

#[test]
fn quitting_asks_about_every_schedule_with_changes() {
    let mut h = shell(None);
    two(&mut h);
    h.state_mut().import_fdx_xml(FDX);
    h.state_mut().request_quit();
    h.run_steps(2);
    h.get_by_label("Don't Save").click();
    h.run_steps(4);
    assert!(h.state().prompting() && !h.state().quitting());
    assert_eq!(scenes(&h), 1, "the question is about the one that shows");
    // Second thoughts: nothing was lost, and the first one is asked about again.
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert!(!h.state().prompting() && !h.state().quitting());
    for left in [1, 0] {
        if left == 1 {
            h.state_mut().request_quit();
        }
        h.run_steps(4);
        assert!(h.state().prompting() && !h.state().quitting());
        h.state_mut().discard_and_continue();
    }
    assert!(h.state().quitting());
}

#[test]
fn a_file_is_open_once_and_no_other_schedule_can_overwrite_it() {
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("film.ksched");
    let (express, ..) = midnight_express();
    ksched_io::save(&film, express.schedule()).unwrap();
    let mut h = shell(Some(dir.path()));
    h.state_mut().import_fdx_xml(FDX);
    h.state_mut().open_file(&film);
    // The same file, written in another way.
    h.state_mut()
        .open_file(&dir.path().join(".").join("film.ksched"));
    h.run_steps(4);
    assert_eq!(h.state().open_names(), ["Untitled Schedule", "film"]);
    assert!(h.state().status().contains("already open"));
    next(&mut h);
    h.state_mut().save_to_for_test(&film);
    assert!(h.state().is_dirty(), "refused: {}", h.state().status());
    assert_eq!(ksched_io::load(&film).unwrap().sheets().count(), 6);
    // Closed, the name is free.
    next(&mut h);
    h.state_mut().request_close();
    h.run_steps(2);
    h.state_mut().save_to_for_test(&film);
    assert!(!h.state().is_dirty());
    h.state_mut().request_close();
    h.run_steps(4);
    h.get_by_label("Recent schedules");
    assert_eq!(scenes(&h), 0);
}

#[test]
fn unsaved_work_in_every_open_schedule_is_recovered() {
    let dir = tempfile::tempdir().unwrap();
    let copies = || {
        let all = std::fs::read_dir(dir.path().join("Recovery")).unwrap();
        let all = all.flatten().map(|e| e.path());
        all.filter(|p| p.extension().is_some_and(|x| x == "ksched"))
            .count()
    };
    let mut h = shell(Some(dir.path()));
    two(&mut h);
    h.state_mut().import_fdx_xml(FDX);
    for _ in 0..500 {
        h.step();
        if copies() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(copies(), 2);
    drop(h);
    let mut h = shell(Some(dir.path()));
    let mut found = Vec::new();
    for _ in 0..2 {
        h.get_all_by_label("Restore").next().unwrap().click();
        h.run_steps(4);
        found.push(scenes(&h));
    }
    found.sort_unstable();
    assert_eq!(found, [1, 7]);
    assert_eq!(h.state().open_names().len(), 2);
}

fn field<'a>(h: &'a Harness<'_, Shell>, value: &str) -> egui_kittest::Node<'a> {
    let mut boxes = h.get_all_by_role(Role::TextInput);
    let found = boxes.find(|n| n.accesskit_node().value().as_deref() == Some(value));
    found.expect("the field")
}

fn type_in(h: &mut Harness<'_, Shell>, value: &str, text: &str) {
    field(h, value).focus();
    h.run_steps(2);
    field(h, value).type_text(text);
    h.run_steps(2);
}

/// A field hands over its text when the cursor leaves it, which a shortcut does not do by itself.
#[test]
fn text_being_typed_goes_into_its_own_schedule_before_a_shortcut_runs() {
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("film.ksched");
    let mut h = shell(Some(dir.path()));
    two(&mut h);
    next(&mut h);
    h.state_mut().save_to_for_test(&film);
    h.get_by_label("Breakdown").click();
    h.run_steps(4);
    let set = |h: &Harness<'_, Shell>| {
        let sheet = h.state().history().schedule().sheets().next().cloned();
        sheet.unwrap().set
    };
    assert_eq!(set(&h), "KITCHEN");
    type_in(&mut h, "KITCHEN", "2");
    next(&mut h);
    assert_eq!(scenes(&h), 6);
    let other = h.state().history().schedule().clone();
    assert_eq!(other, *midnight_express().0.schedule());
    next(&mut h);
    let typed = set(&h);
    assert!(typed != "KITCHEN" && typed.contains("KITCHEN"), "{typed}");
    type_in(&mut h, &typed, "3");
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run_steps(4);
    assert!(!h.state().is_dirty());
    let saved = ksched_io::load(&film).unwrap();
    let saved = &saved.sheets().next().unwrap().set;
    assert!(saved.contains('3'), "{saved}");
}

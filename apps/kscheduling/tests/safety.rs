//! Recovery, backups and recent files, through the real shell.

use std::path::Path;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ksched_testkit::midnight_express::midnight_express;
use kscheduling::shell::Shell;

const FDX: &str = r#"<?xml version="1.0"?>
<FinalDraft><Content>
<Paragraph Type="Scene Heading"><Text>INT. KITCHEN - DAY</Text></Paragraph>
</Content></FinalDraft>"#;

fn shell(dir: &Path) -> Harness<'static, Shell> {
    let dir = dir.to_path_buf();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut s = Shell::new(&cc.egui_ctx);
            s.start_safety_for_test(&dir);
            s
        });
    h.run();
    h
}

fn scenes(h: &Harness<'_, Shell>) -> usize {
    h.state().history().schedule().sheets().count()
}

fn copies(dir: &Path) -> usize {
    std::fs::read_dir(dir.join("Recovery"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "ksched"))
        .count()
}

/// `run` waits for repaints to stop, and a write in the background keeps asking for them.
fn settle(h: &mut Harness<'_, Shell>) {
    h.run_steps(4);
}

/// Steps until the background write has finished.
fn wait_for_copy(h: &mut Harness<'_, Shell>, dir: &Path) {
    for _ in 0..500 {
        h.step();
        if copies(dir) == 1 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no recovery copy was written");
}

#[test]
fn work_from_an_app_that_died_is_offered_and_restored() {
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("film.ksched");
    let mut dead = shell(dir.path());
    dead.state_mut().save_to_for_test(&film);
    dead.state_mut().import_fdx_xml(FDX);
    wait_for_copy(&mut dead, dir.path());
    // Dropped without closing: the lock goes, the copy stays.
    drop(dead);

    let mut h = shell(dir.path());
    h.get_by_label("Unsaved work was found");
    h.get_by_label("film.ksched");
    h.get_by_label("Restore").click();
    settle(&mut h);
    assert_eq!(scenes(&h), 1);
    assert!(h.state().is_dirty(), "it is not in the file yet");
    assert!(h.query_by_label("Unsaved work was found").is_none());
    assert_eq!(copies(dir.path()), 1, "ours; the old one is gone");
    // The file was not touched, and saving goes to it.
    assert_eq!(ksched_io::load(&film).unwrap().sheets().count(), 0);
    h.state_mut().save_to_for_test(&film);
    h.run();
    assert_eq!(ksched_io::load(&film).unwrap().sheets().count(), 1);
    assert_eq!(copies(dir.path()), 0);
}

#[test]
fn deleting_recovered_work_takes_two_clicks_and_later_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut dead = shell(dir.path());
    dead.state_mut().import_fdx_xml(FDX);
    wait_for_copy(&mut dead, dir.path());
    drop(dead);

    let mut h = shell(dir.path());
    h.get_by_label("Decide Later").click();
    settle(&mut h);
    assert!(h.query_by_label("Unsaved work was found").is_none());
    assert_eq!(copies(dir.path()), 1);
    drop(h);

    let mut h = shell(dir.path());
    h.get_by_label("Delete").click();
    h.run();
    assert_eq!(copies(dir.path()), 1, "one click is not enough");
    h.get_by_label("Click again to delete").click();
    h.run();
    assert_eq!(copies(dir.path()), 0);
}

#[test]
fn a_backup_opens_as_an_unsaved_copy_beside_the_schedule() {
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("film.ksched");
    let mut h = shell(dir.path());
    let (express, ..) = midnight_express();
    h.state_mut()
        .load_schedule_for_test(express.schedule().clone());
    h.state_mut().save_to_for_test(&film);
    h.state_mut().import_fdx_xml(FDX);
    assert_eq!(scenes(&h), 7);
    wait_for_copy(&mut h, dir.path());
    h.state_mut().open_backups_for_test();
    settle(&mut h);
    h.get_by_label("Only film.ksched");
    h.get_by_label("Open a Copy").click();
    settle(&mut h);
    assert!(!h.state().prompting(), "nothing is replaced");
    assert_eq!(scenes(&h), 6);
    assert!(h.state().is_dirty());
    // Without saving the copy, the schedule is there as it was.
    h.state_mut().request_close();
    settle(&mut h);
    h.get_by_label("Don't Save").click();
    settle(&mut h);
    assert_eq!(scenes(&h), 7);
    assert!(h.state().is_dirty());
}

#[test]
fn opening_and_saving_fill_the_recent_list_and_templates_start_untitled() {
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("film.ksched");
    let template = dir.path().join("base.kstemplate");
    let (express, ..) = midnight_express();
    ksched_io::save(&film, express.schedule()).unwrap();
    ksched_io::save_template(&template, express.schedule()).unwrap();
    let mut h = shell(dir.path());
    h.state_mut().open_file(&film);
    h.run();
    assert_eq!(scenes(&h), 6);
    assert_eq!(h.state().recent_for_test(), std::slice::from_ref(&film));
    h.state_mut().open_file(&template);
    h.run();
    assert_eq!(scenes(&h), 0);
    assert!(!h.state().is_dirty());
    assert_eq!(
        h.state().recent_for_test(),
        [film],
        "templates are not listed"
    );
}

#[test]
fn a_version_1_file_opens_in_the_app_and_saving_keeps_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("film.ksched");
    let old = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/ksched-io/tests/data/every-field-v1.ksched"
    );
    let original = std::fs::read(old).unwrap();
    std::fs::write(&film, &original).unwrap();
    let mut h = shell(dir.path());
    h.state_mut().open_file(&film);
    h.run();
    assert_eq!(scenes(&h), 18);
    assert!(!h.state().is_dirty(), "opening changes nothing by itself");
    assert_eq!(std::fs::read(&film).unwrap(), original);
    h.state_mut().save_to_for_test(&film);
    h.run();
    let copy = dir.path().join("film (format 1).ksched");
    assert_eq!(std::fs::read(copy).unwrap(), original);
    assert_eq!(
        ksched_io::load(&film).unwrap(),
        *h.state().history().schedule()
    );
}

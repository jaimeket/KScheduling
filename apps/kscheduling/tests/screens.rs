//! Every screen in every theme, both densities. The pictures need a graphics device, so they are
//! only drawn when `KSCHED_SHOTS=<folder>` says where to keep them; the layout always runs.

mod common;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ksched_core::{Assignment, Command, HeaderKey, History, ops};
use ksched_io::prefs::{Preferences, ThemeChoice};
use kscheduling::shell::Shell;

/// Extras with quantities on the first scene, so that the Breakdown shows its boxes.
fn add_extras(h: &mut History) {
    let extras = h.schedule().categories().nth(1).unwrap().id;
    let mut sheet = h.schedule().sheets().next().unwrap().clone();
    sheet.location = "Stage 1".into();
    for (name, quantity, in_daily_qty) in [
        ("PASSENGERS", Some(35), true),
        ("SOLDIERS ON LEAVE WITH KITBAGS", Some(12), false),
        ("PORTER", None, true),
    ] {
        let e = ops::new_element(h.schedule_mut_for_ids(), extras, name, None).unwrap();
        sheet.elements.push(Assignment {
            element: e.id,
            quantity,
            in_daily_qty,
        });
        h.execute(Command::InsertElement(e)).unwrap();
    }
    h.execute(Command::UpdateSheet(sheet)).unwrap();
}

const TABS: [&str; 7] = [
    "Breakdown",
    "Board",
    "Calendar",
    "Day-Out-of-Days",
    "Elements",
    "Red Flags",
    "Reports",
];

fn every_screen(theme: ThemeChoice, scale: u16, compact: bool, prefix: &str) {
    let dir = std::env::var_os("KSCHED_SHOTS").map(std::path::PathBuf::from);
    // The tour opens the sample, which is in the folder of the source.
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    let mut sample = ksched_testkit::sample::sample_production();
    add_extras(&mut sample);
    h.state_mut()
        .load_schedule_for_test(sample.schedule().clone());
    h.state_mut().set_preferences(Preferences {
        theme,
        scale,
        compact,
        ..Default::default()
    });
    let nameless = std::cell::RefCell::new(Vec::new());
    let shot = |h: &mut Harness<'_, Shell>, name: &str| {
        let found = common::nameless(h).into_iter();
        nameless
            .borrow_mut()
            .extend(found.map(|n| format!("{name}: {n}")));
        if let Some(dir) = &dir {
            let image = h.render().expect("drawn");
            image
                .save(dir.join(format!("{prefix}-{name}.png")))
                .expect("saved");
        }
    };
    let mut last = None;
    for name in TABS {
        h.get_all_by_label(name).next().expect("a tab").click();
        h.run_steps(4);
        let tab = h.state().active_tab();
        assert_ne!(last, Some(tab), "{name} did not open");
        last = Some(tab);
        shot(&mut h, name);
        if name == "Board" {
            board_tools(&mut h, &shot);
        }
        dialogs(&mut h, name, &shot);
    }
    find_and_replace(&mut h, &shot);
    imports(&mut h, &shot);
    tour(&mut h, &shot);
    let nameless = nameless.into_inner();
    assert!(nameless.is_empty(), "{nameless:#?}");
}

/// The guided tour, to its end.
fn tour(h: &mut Harness<'_, Shell>, shot: &dyn Fn(&mut Harness<'_, Shell>, &str)) {
    h.get_by_label("Help").click();
    h.run_steps(4);
    h.get_by_label("User Guide");
    h.get_by_label("Guided Tour").click();
    h.run_steps(4);
    shot(h, "Tour-start");
    let mut steps = 1;
    while let Some(next) = h.query_by_label("Next Step") {
        next.click();
        h.run_steps(4);
        steps += 1;
        if steps == 3 {
            shot(h, "Tour-board");
        }
    }
    assert_eq!(steps, 9);
    h.get_by_label("Done").click();
    h.run_steps(4);
    assert!(h.query_by_label("9 of 9").is_none());
}

/// Advanced Find & Replace with a rule, and the list of changes.
fn find_and_replace(h: &mut Harness<'_, Shell>, shot: &dyn Fn(&mut Harness<'_, Shell>, &str)) {
    use egui::accesskit::Role;
    h.get_by_label("Board").click();
    h.state_mut()
        .set_split_for_test(kscheduling::shell::Split::FindReplace);
    h.run_steps(4);
    let texts = h.get_all_by_role(Role::TextInput).count();
    h.get_by_label("+ Rule").click();
    h.run_steps(4);
    let boxes: Vec<_> = h.get_all_by_role(Role::TextInput).collect();
    assert_eq!(boxes.len(), texts + 1);
    let value = boxes[boxes.len() - 2];
    value.focus();
    value.type_text("CAR");
    h.run_steps(2);
    h.get_all_by_role(Role::CheckBox).last().unwrap().click();
    h.run_steps(4);
    h.get_by_label("Replace Selected").click();
    h.run_steps(4);
    shot(h, "Find-preview");
    let cancel = h.get_by_label("Cancel").rect();
    assert!(h.ctx.content_rect().contains_rect(cancel));
    h.get_by_label("Cancel").click();
    h.run_steps(4);
}

/// The templates, a revision of the script and the columns of a table.
fn imports(h: &mut Harness<'_, Shell>, shot: &dyn Fn(&mut Harness<'_, Shell>, &str)) {
    let closes = |h: &mut Harness<'_, Shell>, picture: &str, buttons: &[&str]| {
        h.run_steps(4);
        shot(h, picture);
        for name in buttons {
            let rect = h.get_by_label_contains(name).rect();
            assert!(
                h.ctx.content_rect().contains_rect(rect),
                "{picture}: {name}"
            );
        }
        h.get_by_label("Cancel").click();
        h.run_steps(4);
        assert!(h.query_by_label("Cancel").is_none(), "{picture} closes");
    };
    h.get_by_label("File").click();
    h.run_steps(4);
    shot(h, "File-menu");
    h.get_by_label("Close Schedule").click();
    closes(h, "Unsaved", &["Don't Save", "Cancel"]);
    h.get_by_label("File").click();
    h.run_steps(4);
    h.get_by_label("New from Template...").click();
    closes(h, "Templates", &["Multi-Camera", "From a file", "Cancel"]);

    // Every scene of the schedule but the first two, one with other pages, and new ones.
    let mut body = String::new();
    let mut scene = |number: &str, heading: &str, length: &str, who: &str| {
        body.push_str(&format!(
            "<Paragraph Type=\"Scene Heading\" Number=\"{number}\">\
             <SceneProperties Length=\"{length}\"/><Text>{heading}</Text></Paragraph>\
             <Paragraph Type=\"Character\"><Text>{who}</Text></Paragraph>"
        ));
    };
    let schedule = h.state().history().schedule();
    for (at, sheet) in schedule.sheets().skip(2).enumerate() {
        let part = |key| sheet.header_text(key);
        let heading = format!(
            "{}. {} - {}",
            part(HeaderKey::IntExt),
            part(HeaderKey::Set),
            part(HeaderKey::TimeOfDay)
        );
        let length = if at == 0 { "4 5/8" } else { "1" };
        scene(&sheet.scene_number, &heading, length, "THE STATIONMASTER");
    }
    scene("90A", "EXT. FROZEN LAKE - NIGHT", "2/8", "INSPECTOR");
    scene("91", "INT. SIGNAL BOX - DAWN", "1 2/8", "INSPECTOR");
    let xml = format!("<FinalDraft><Content>{body}</Content></FinalDraft>");
    h.state_mut()
        .open_revision("night-train-blue.fdx", "fdx", xml.as_bytes());
    closes(h, "Revision", &["Accept Changes", "Cancel"]);
    h.state_mut()
        .open_revision("night-train-blue.fdx", "fdx", xml.as_bytes());
    h.run_steps(4);
    h.get_by_label("Accept Changes").click();
    h.run_steps(4);
    h.get_by_label("Breakdown").click();
    h.run_steps(4);
    for _ in 0..2 {
        h.get_by_label("Next sheet").click();
        h.run_steps(4);
    }
    shot(h, "Breakdown-revised");

    let table = "Scene,I/E,Set,D/N,Pages,Cast,Props,Remarks for the office\n\
                 1,INT,STATION HALL,NIGHT,2 3/8,\"ANA, LEO\",lantern,ask for the permit\n\
                 2,EXT,PLATFORM,DAWN,1/8,ANA,suitcase,\n";
    h.state_mut().open_table("scenes.csv", table.as_bytes());
    closes(h, "Table", &["Import 2 scenes", "Cancel"]);
}

/// The dialogs of the Calendar, Day-Out-of-Days and Elements: what to click, the picture, and the
/// button that closes it, which has to be inside the window.
fn dialogs(h: &mut Harness<'_, Shell>, tab: &str, shot: &dyn Fn(&mut Harness<'_, Shell>, &str)) {
    let steps: &[(&[&str], &str)] = match tab {
        "Calendar" => &[(
            &["ACTIONS", "Calendar Strip Designer..."],
            "Calendar-designer",
        )],
        "Day-Out-of-Days" => &[(&["SORT"], "Dood-sort"), (&["CODES"], "Dood-codes")],
        "Elements" => &[
            (&["Edit Category"], "Elements-category"),
            (&["Edit "], "Elements-details"),
            (&["Edit ", "Days & Dates"], "Elements-days"),
        ],
        "Reports" => &[
            (&["Shooting Schedule", "Edit..."], "Reports-header"),
            (&["Filter..."], "Reports-filter"),
            (&["Design..."], "Reports-designer"),
            (&["Print"], "Reports-print"),
            (
                &["DOOD Report", "THIS REPORT", "Save as New Report..."],
                "Reports-name",
            ),
        ],
        _ => &[],
    };
    for (clicks, picture) in steps {
        for name in *clicks {
            // `Edit ` is the pencil of the first element, after that of the category.
            let found = match *name {
                "Edit " => h.get_all_by_label_contains("Edit ").nth(1),
                name => h.get_all_by_label(name).next(),
            };
            // The left side of the Reports scrolls: what is below its edge has to be brought up first.
            let found = found.expect(name);
            if tab == "Reports" {
                found.scroll_to_me();
                h.run_steps(20);
            }
            let found = match *name {
                "Edit " => h.get_all_by_label_contains("Edit ").nth(1),
                name => h.get_all_by_label(name).next(),
            };
            found.expect(name).click();
            h.run_steps(4);
        }
        shot(h, picture);
        let cancel = h.get_by_label("Cancel").rect();
        assert!(h.ctx.content_rect().contains_rect(cancel), "{picture}");
        h.get_by_label("Cancel").click();
        h.run_steps(4);
        assert!(h.query_by_label("Cancel").is_none(), "{picture} closes");
    }
}

/// The banner editor and the Strip Designer, with nothing left open.
fn board_tools(h: &mut Harness<'_, Shell>, shot: &dyn Fn(&mut Harness<'_, Shell>, &str)) {
    use egui::{Key, Modifiers};
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::B);
    h.run_steps(4);
    shot(h, "Board-unit-banner");
    h.key_press(Key::Enter);
    h.run_steps(4);
    h.get_by_label_contains("Default").click();
    h.run_steps(4);
    h.get_by_label("Design").click();
    h.run_steps(4);
    shot(h, "Board-designer");
    h.get_by_label("Shoot Day").click();
    h.run_steps(4);
    shot(h, "Board-designer-shoot-day");
    // The buttons are inside the window, whatever the scale.
    let save = h.get_by_label("Save & Close").rect();
    assert!(h.ctx.content_rect().contains_rect(save), "{save:?}");
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert!(h.query_by_label("Cancel").is_none(), "the designer closes");
}

#[test]
fn every_screen_draws_in_dark() {
    every_screen(ThemeChoice::Dark, 100, false, "dark");
}

#[test]
fn every_screen_draws_in_light_grey() {
    every_screen(ThemeChoice::LightGrey, 100, false, "grey");
}

#[test]
fn every_screen_draws_in_compact() {
    every_screen(ThemeChoice::Dark, 100, true, "dark-compact");
    every_screen(ThemeChoice::LightGrey, 100, true, "grey-compact");
}

#[test]
fn every_screen_draws_at_150_percent() {
    every_screen(ThemeChoice::Dark, 150, false, "dark-150");
    every_screen(ThemeChoice::LightGrey, 150, false, "grey-150");
}

#[test]
fn the_title_bar_fits_in_the_window() {
    for width in [1024.0, 1440.0] {
        let mut h = Harness::builder()
            .with_size(egui::vec2(width, 768.0))
            .build_eframe(|cc| Shell::new(&cc.egui_ctx));
        h.run();
        for name in [
            "File",
            "Help",
            "Undo",
            "Redo",
            "Preferences",
            "Conflicts: 0",
            "Red flags: 0",
        ] {
            let rect = h.get_by_label(name).rect();
            assert!(
                rect.left() >= 0.0 && rect.right() <= width,
                "{name} is at {rect:?} in a window {width} wide"
            );
        }
    }
}

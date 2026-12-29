//! The app in Spanish: no text of `en.toml` is left on the screens. The language is one for the whole
//! program, so this is a file of its own with one test. `KSCHED_SHOTS=<folder>` keeps pictures.

use std::collections::{BTreeMap, BTreeSet};

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ksched_i18n::{Strings, parse, tr};
use ksched_io::prefs::Preferences;
use kscheduling::shell::{Shell, Split};

/// Names kept in the schedule itself, in English in every language, and the script's own words.
const DATA: [&str; 4] = ["Stripboard", "Default", "Unavailable", "NIGHT"];

/// English text on the screen that has a Spanish one.
fn english(h: &Harness<'_, Shell>, en: &Strings, es: &Strings) -> Vec<String> {
    let spanish: BTreeSet<&str> = es.values().map(|s| s.trim()).collect();
    let texts: BTreeMap<&str, &str> = en
        .iter()
        .map(|(key, text)| (text.trim(), key.as_str()))
        .filter(|(text, _)| text.len() > 2 && !spanish.contains(text) && !DATA.contains(text))
        .collect();
    let mut found = BTreeSet::new();
    for node in h.root().children_recursive() {
        let n = node.accesskit_node();
        let said = [n.label(), n.value(), n.placeholder().map(str::to_string)];
        for text in said.into_iter().flatten() {
            if let Some(key) = texts.get(text.trim()) {
                found.insert(format!("{text} ({key})"));
            }
        }
    }
    found.into_iter().collect()
}

#[test]
fn no_english_is_left_in_spanish() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    std::env::set_current_dir(root).unwrap();
    let read = |code: &str| {
        let text = std::fs::read_to_string(format!("locales/{code}.toml")).unwrap();
        parse(&text).unwrap()
    };
    let (en, es) = (read("en"), read("es"));
    let dir = std::env::var_os("KSCHED_SHOTS").map(std::path::PathBuf::from);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    let sample = ksched_testkit::sample::sample_production();
    h.state_mut()
        .load_schedule_for_test(sample.schedule().clone());
    h.state_mut().set_preferences(Preferences {
        language: "es".into(),
        ..Default::default()
    });
    h.run_steps(4);
    assert_eq!(tr("tabs.board"), "Tablero");
    let day = jiff::civil::date(2026, 10, 16);
    assert_eq!(ksched_layout::format_date(day), "Vie 16 Oct");
    assert_eq!(ksched_layout::printed_date(day), "16 Oct 2026");

    let left = std::cell::RefCell::new(Vec::new());
    let look = |h: &mut Harness<'_, Shell>, name: &str| {
        let texts = english(h, &en, &es).into_iter();
        left.borrow_mut()
            .extend(texts.map(|t| format!("{name}: {t}")));
        if let Some(dir) = &dir {
            let image = h.render().expect("drawn");
            image.save(dir.join(format!("es-{name}.png"))).unwrap();
        }
    };
    let click = |h: &mut Harness<'_, Shell>, key: &str| {
        let text = tr(key);
        h.get_all_by_label(&text).next().expect(key).click();
        h.run_steps(4);
    };
    // The tab, what to click there, and the name of the picture.
    let steps: &[(&str, &[&str], &str)] = &[
        ("breakdown", &[], "breakdown"),
        ("board", &[], "board"),
        ("board", &["board_bar.sort"], "board-sort"),
        ("calendar", &[], "calendar"),
        (
            "calendar",
            &["calendar_screen.actions", "calendar_screen.designer"],
            "calendar-designer",
        ),
        ("dood", &[], "dood"),
        ("dood", &["dood_screen.sort"], "dood-sort"),
        ("dood", &["dood_screen.letters"], "dood-codes"),
        ("elements", &[], "elements"),
        ("elements", &["elements_screen.edit_category"], "category"),
        ("red_flags", &[], "flags"),
        ("reports", &[], "reports"),
        ("reports", &["reports_screen.filter"], "reports-filter"),
        ("reports", &["menu.file"], "file-menu"),
    ];
    for (tab, clicks, picture) in steps {
        click(&mut h, &format!("tabs.{tab}"));
        for key in *clicks {
            click(&mut h, key);
        }
        look(&mut h, picture);
        if !clicks.is_empty() {
            let cancel = tr("common.cancel");
            match h.query_by_label(&cancel) {
                Some(button) => {
                    let inside = h.ctx.content_rect().contains_rect(button.rect());
                    assert!(inside, "{picture}");
                    button.click();
                }
                None => h.key_press(egui::Key::Escape),
            }
            h.run_steps(4);
        }
    }
    h.state_mut().set_split_for_test(Split::FindReplace);
    h.run_steps(4);
    click(&mut h, "find_screen.add_rule");
    look(&mut h, "find");
    click(&mut h, "menu.help");
    click(&mut h, "tour.title");
    look(&mut h, "tour");
    let left = left.into_inner();
    assert!(left.is_empty(), "{left:#?}");
}

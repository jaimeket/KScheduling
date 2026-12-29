//! Can the app be used without seeing it or without a mouse? Every control has a name for the
//! screen reader, and the Tab key reaches it.

mod common;

use std::collections::BTreeSet;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ksched_ui::Tab;
use kscheduling::shell::{Shell, Split};

use common::{is_control, nameless};

fn open() -> Harness<'static, Shell> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    let sample = ksched_testkit::sample::sample_production();
    h.state_mut()
        .load_schedule_for_test(sample.schedule().clone());
    h.run_steps(4);
    h
}

const TABS: [(Tab, &str); 7] = [
    (Tab::Breakdown, "Breakdown"),
    (Tab::Board, "Board"),
    (Tab::Calendar, "Calendar"),
    (Tab::Dood, "Day-Out-of-Days"),
    (Tab::Elements, "Elements"),
    (Tab::RedFlags, "Red Flags"),
    (Tab::Reports, "Reports"),
];

#[test]
fn every_control_has_a_name() {
    let mut h = open();
    let mut found = Vec::new();
    for (tab, name) in TABS {
        h.get_all_by_label(name).next().unwrap().click();
        h.run_steps(4);
        assert_eq!(h.state().active_tab(), tab);
        found.extend(nameless(&h).into_iter().map(|n| format!("{name}: {n}")));
    }
    h.get_all_by_label("Board").next().unwrap().click();
    for split in [Split::Images, Split::FindReplace, Split::Calendar] {
        h.state_mut().set_split_for_test(split);
        h.run_steps(4);
        found.extend(nameless(&h).into_iter().map(|n| format!("{split:?}: {n}")));
    }
    assert!(found.is_empty(), "{}\n{}", found.len(), found.join("\n"));
}

/// Tab goes through the controls of a screen and comes back to where it began.
#[test]
fn the_tab_key_reaches_the_controls_of_every_screen() {
    let mut h = open();
    for (_, name) in TABS {
        h.get_all_by_label(name).next().unwrap().click();
        h.run_steps(4);
        let mut reached = BTreeSet::new();
        for _ in 0..400 {
            h.key_press(egui::Key::Tab);
            h.step();
            let focused = h.ctx.memory(|m| m.focused());
            if let Some(id) = focused
                && !reached.insert(id.value())
                && reached.len() > 3
            {
                break;
            }
        }
        let missed: Vec<String> = h
            .root()
            .children_recursive()
            .filter(|n| {
                let a = n.accesskit_node();
                is_control(a.role()) && !a.is_disabled() && !a.is_hidden()
            })
            .filter(|n| !reached.contains(&n.accesskit_node().locate().0.0))
            .map(|n| {
                let a = n.accesskit_node();
                format!("{:?} {:?} {:?}", a.role(), a.label(), n.rect())
            })
            .collect();
        println!("{name}: {} reached, {} missed", reached.len(), missed.len());
        assert!(missed.is_empty(), "{name}:\n{}", missed.join("\n"));
    }
}

//! Frame times of every screen with a 600-scene feature and a 10-episode series open (plan M7).
//! Generous bounds for a debug build; run with `--release --nocapture` to see real numbers.

use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ksched_core::design::{Cell, FieldKind};
use ksched_core::{BoardCommand, Command, Schedule};
use ksched_testkit::{Shape, big_production};
use ksched_ui::Tab;
use kscheduling::shell::Shell;

fn frame_times(shape: Shape, label: &str) {
    let p = big_production(shape);
    frame_times_of(p.history.schedule().clone(), label);
}

fn frame_times_of(schedule: Schedule, label: &str) {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| Shell::new(&cc.egui_ctx));
    h.run();
    h.state_mut().load_schedule_for_test(schedule);
    h.run_steps(2);
    for (tab, name) in [
        (Tab::Breakdown, "Breakdown"),
        (Tab::Board, "Board"),
        (Tab::Calendar, "Calendar"),
        (Tab::Dood, "Day-Out-of-Days"),
        (Tab::Elements, "Elements"),
        (Tab::Reports, "Reports"),
    ] {
        h.get_by_label(name).click();
        h.run_steps(3);
        assert_eq!(h.state().active_tab(), tab);
        let start = Instant::now();
        let frames = 10;
        for _ in 0..frames {
            h.step();
        }
        let per_frame = start.elapsed() / frames;
        println!("{label} / {name}: {per_frame:?} per frame");
        assert!(
            per_frame < Duration::from_millis(250),
            "{label} / {name}: {per_frame:?}"
        );
    }
}

#[test]
fn every_screen_stays_responsive_with_a_600_scene_feature() {
    frame_times(Shape::FEATURE, "feature");
}

#[test]
fn every_screen_stays_responsive_with_a_ten_episode_series() {
    frame_times(Shape::SERIES, "series");
}

/// The largest board of the plan: 1,500 strips of four rows each.
#[test]
fn every_screen_stays_responsive_with_1500_strips_of_four_rows() {
    let shape = Shape {
        scenes: 1500,
        units: 1,
        ..Shape::FEATURE
    };
    let mut p = big_production(shape);
    let mut layout = p.history.schedule().layouts()[0].clone();
    for (left, right) in [
        (FieldKind::Location, FieldKind::ScriptDay),
        (FieldKind::Comments, FieldKind::Sequence),
    ] {
        layout
            .rows
            .push(vec![Cell::new(left, 70), Cell::new(right, 30)]);
    }
    assert_eq!(layout.rows.len(), 4);
    let command = Command::Board(BoardCommand::UpdateLayout(layout));
    p.history.execute(command).unwrap();
    frame_times_of(p.history.schedule().clone(), "1500 strips");
}

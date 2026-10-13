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

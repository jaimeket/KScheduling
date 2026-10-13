//! KScheduling: opens the GUI.

use std::sync::Arc;

use ksched_i18n::t;
use kscheduling::shell::Shell;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(t!("app.name"))
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([960.0, 600.0]);
    if let Some((rgba, width, height)) = ksched_ui::brand::app_icon_rgba() {
        viewport = viewport.with_icon(Arc::new(egui::IconData {
            rgba,
            width,
            height,
        }));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        &t!("app.name"),
        options,
        Box::new(|cc| Ok(Box::new(Shell::with_saved_preferences(&cc.egui_ctx)))),
    )
    .map_err(|e| anyhow::anyhow!("failed to start the GUI: {e}"))
}

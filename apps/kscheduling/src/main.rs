//! KScheduling: opens the GUI.

use std::sync::Arc;

use ksched_i18n::t;
use kscheduling::shell::Shell;

fn main() -> anyhow::Result<()> {
    let files: Vec<std::path::PathBuf> = std::env::args_os()
        .skip(1)
        .map(Into::into)
        .filter(|p: &std::path::PathBuf| p.is_file())
        .collect();
    ksched_macos::listen();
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
        Box::new(move |cc| {
            let mut shell = Shell::with_saved_preferences(&cc.egui_ctx);
            // `kscheduling film.ksched` opens that file.
            for path in &files {
                shell.open_file(path);
            }
            let ctx = cc.egui_ctx.clone();
            ksched_macos::on_arrival(move || ctx.request_repaint());
            Ok(Box::new(shell))
        }),
    )
    .map_err(|e| anyhow::anyhow!("failed to start the GUI: {e}"))
}

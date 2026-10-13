//! The window: header bar, tab bar, the active screen, and About.

use egui::{RichText, vec2};
use ksched_i18n::t;
use ksched_ui::{BrandTextures, Tab, Tokens, fonts, shell};

pub struct Shell {
    tokens: Tokens,
    brand: BrandTextures,
    active: Tab,
    show_about: bool,
}

impl Shell {
    pub fn new(ctx: &egui::Context) -> Self {
        let tokens = Tokens::dark();
        tokens.apply(ctx);
        fonts::install(ctx);
        Shell {
            brand: BrandTextures::load(ctx, tokens.accent),
            tokens,
            active: Tab::default(),
            show_about: false,
        }
    }

    pub fn active_tab(&self) -> Tab {
        self.active
    }

    fn about(&mut self, ctx: &egui::Context) {
        let t = self.tokens;
        let mut open = self.show_about;
        egui::Window::new(t!("about.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new(&self.brand.icon).fit_to_exact_size(vec2(96.0, 96.0)));
                    ui.label(
                        RichText::new(t!("app.name"))
                            .family(fonts::semibold())
                            .size(20.0)
                            .color(t.text_strong),
                    );
                    ui.label(t!("app.tagline"));
                    ui.label(t!("about.version", version = env!("CARGO_PKG_VERSION")));
                    ui.label(t!("about.license"));
                    ui.add_space(12.0);
                    // The Ketcom logo appears here only, never as the app icon.
                    ui.add(
                        egui::Image::new(&self.brand.ketcom).fit_to_exact_size(vec2(40.0, 40.0)),
                    );
                    ui.label(RichText::new(t!("app.about_credit")).color(t.text_dim));
                });
            });
        self.show_about = open;
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let t = self.tokens;
        // Gaps between panels show the app background.
        ui.painter()
            .rect_filled(ui.ctx().content_rect(), 0.0, t.app_bg);

        egui::Panel::top("header")
            .exact_size(t.header_h)
            .frame(egui::Frame::NONE.fill(t.header_bg))
            .show_separator_line(false)
            .show(ui, |ui| {
                let action = shell::header_bar(ui, &t, &self.brand.mark);
                self.show_about |= action.about;
                if action.quit {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        egui::Panel::top("tabs")
            .exact_size(t.tab_h)
            .frame(egui::Frame::NONE.fill(t.tab_bg))
            .show(ui, |ui| {
                if let Some(tab) = shell::tab_bar(ui, &t, self.active) {
                    self.active = tab;
                }
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(t.panel_bg).inner_margin(24.0))
            .show(ui, |ui| {
                ui.heading(self.active.title());
                ui.label(RichText::new(t!("about.placeholder_body")).color(t.text_dim));
            });
        self.about(ui.ctx());
    }
}

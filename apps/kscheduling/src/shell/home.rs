//! The Home screen: start something new, or go on with a recent schedule.

use egui::{Frame, RichText, vec2};
use ksched_i18n::t;
use ksched_ui::{Icon, fonts, icons, widgets};

use super::{Action, Shell, file_name};

impl Shell {
    pub(super) fn home_screen(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let t = self.tokens;
        let mut picked = None;
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(t.app_bg).inner_margin(48.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new(&self.brand.icon).fit_to_exact_size(vec2(56.0, 56.0)));
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(t!("app.name"))
                                .family(fonts::semibold())
                                .size(24.0)
                                .color(t.text_strong),
                        );
                        ui.label(RichText::new(t!("app.tagline")).color(t.text_dim));
                    });
                });
                ui.add_space(28.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        ui.label(RichText::new(t!("home.start")).family(fonts::semibold()));
                        ui.add_space(4.0);
                        if widgets::primary_button(ui, &t, t!("menu.new_schedule")).clicked() {
                            picked = Some(Action::New);
                        }
                        for (label, action) in [
                            (t!("menu.new_from_template"), Action::NewFromTemplate),
                            (t!("menu.open"), Action::Open),
                            (t!("sample.open"), Action::OpenSample),
                            (t!("tour.title"), Action::Tour),
                            (t!("recovery.open_backup"), Action::ShowBackups),
                        ] {
                            if ui.button(label).clicked() {
                                picked = Some(action);
                            }
                        }
                        if self.anything_open() {
                            ui.add_space(16.0);
                            let open = RichText::new(t!("documents.open"));
                            ui.label(open.family(fonts::semibold()));
                            ui.add_space(4.0);
                            if let Some(action) = self.open_documents(ui) {
                                picked = Some(action);
                            }
                        }
                    });
                    ui.add_space(40.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(t!("home.recent")).family(fonts::semibold()));
                        ui.add_space(4.0);
                        if self.safety.recent.0.is_empty() {
                            ui.label(RichText::new(t!("recovery.no_recent")).color(t.text_dim));
                        }
                        for path in &self.safety.recent.0 {
                            let (rect, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width().min(560.0), 42.0),
                                egui::Sense::click(),
                            );
                            let name = file_name(path);
                            let label = name.clone();
                            resp.widget_info(move || {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button,
                                    true,
                                    label.clone(),
                                )
                            });
                            let fill = if resp.hovered() || resp.has_focus() {
                                t.hover
                            } else {
                                t.panel_bg
                            };
                            let p = ui.painter_at(rect);
                            p.rect_filled(rect, t.radius_sm, fill);
                            let icon = egui::Rect::from_center_size(
                                rect.left_center() + vec2(20.0, 0.0),
                                vec2(16.0, 16.0),
                            );
                            icons::paint(&p, icon, Icon::List, t.accent_ink);
                            p.text(
                                rect.left_top() + vec2(40.0, 5.0),
                                egui::Align2::LEFT_TOP,
                                name,
                                egui::FontId::proportional(14.0),
                                t.text_strong,
                            );
                            let folder = path.parent().unwrap_or(path);
                            p.text(
                                rect.left_bottom() + vec2(40.0, -5.0),
                                egui::Align2::LEFT_BOTTOM,
                                folder.display().to_string(),
                                egui::FontId::proportional(11.0),
                                t.text_dim,
                            );
                            if resp.clicked() {
                                picked = Some(Action::OpenRecent(path.clone()));
                            }
                        }
                    });
                });
            });
        picked
    }
}

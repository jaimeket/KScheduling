//! The app shell: header bar with the mark, and the tab bar.

use egui::{RichText, Sense, Stroke, vec2};
use ksched_i18n::t;

use crate::theme::Tokens;

/// The top-level screens, in tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Tab {
    #[default]
    Breakdown,
    Board,
    Calendar,
    Dood,
    Elements,
    Reports,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Breakdown,
        Tab::Board,
        Tab::Calendar,
        Tab::Dood,
        Tab::Elements,
        Tab::Reports,
    ];

    /// Translated tab title.
    pub fn title(self) -> String {
        match self {
            Tab::Breakdown => t!("tabs.breakdown"),
            Tab::Board => t!("tabs.board"),
            Tab::Calendar => t!("tabs.calendar"),
            Tab::Dood => t!("tabs.dood"),
            Tab::Elements => t!("tabs.elements"),
            Tab::Reports => t!("tabs.reports"),
        }
    }
}

/// What the user asked for in the header this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeaderAction {
    pub about: bool,
    pub quit: bool,
}

/// Draws the header contents into `ui` (the caller supplies the panel).
pub fn header_bar(ui: &mut egui::Ui, tokens: &Tokens, mark: &egui::TextureHandle) -> HeaderAction {
    let mut action = HeaderAction::default();
    ui.horizontal_centered(|ui| {
        ui.add_space(12.0);
        // The mark and wordmark open the app menu.
        let resp = ui
            .horizontal(|ui| {
                ui.add(egui::Image::new(mark).fit_to_exact_size(vec2(22.0, 20.0)));
                ui.add_space(2.0);
                ui.label(
                    RichText::new(t!("app.name"))
                        .family(crate::fonts::semibold())
                        .size(15.0)
                        .color(tokens.text_strong),
                );
            })
            .response
            .interact(Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        egui::Popup::menu(&resp).show(|ui| {
            if ui.button(t!("about.title")).clicked() {
                action.about = true;
            }
            ui.separator();
            if ui.button(t!("menu.quit")).clicked() {
                action.quit = true;
            }
        });
    });
    action
}

/// Draws the tab bar. Returns the newly picked tab, if any.
pub fn tab_bar(ui: &mut egui::Ui, tokens: &Tokens, active: Tab) -> Option<Tab> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for tab in Tab::ALL {
            let title = tab.title();
            let width = (title.chars().count() as f32 * 8.0 + 40.0).max(92.0);
            let (rect, response) =
                ui.allocate_exact_size(vec2(width, tokens.tab_h), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    tab == active,
                    &title,
                )
            });
            let painter = ui.painter_at(rect);
            if response.hovered() && tab != active {
                painter.rect_filled(rect.shrink2(vec2(2.0, 4.0)), tokens.radius_sm, tokens.hover);
            }
            let colour = if tab == active {
                tokens.text_strong
            } else {
                tokens.text_dim
            };
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                &title,
                egui::FontId::proportional(14.0),
                colour,
            );
            if tab == active {
                painter.hline(
                    rect.x_range().shrink(14.0),
                    rect.bottom() - 1.5,
                    Stroke::new(3.0, tokens.accent),
                );
            }
            if response.clicked() {
                picked = Some(tab);
            }
        }
    });
    picked
}

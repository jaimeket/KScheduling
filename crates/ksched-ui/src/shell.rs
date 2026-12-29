//! The app shell: the tabs and the tab bar.

use egui::{Sense, Stroke, vec2};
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
    RedFlags,
    Reports,
}

impl Tab {
    pub const ALL: [Tab; 7] = [
        Tab::Breakdown,
        Tab::Board,
        Tab::Calendar,
        Tab::Dood,
        Tab::Elements,
        Tab::RedFlags,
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
            Tab::RedFlags => t!("tabs.red_flags"),
            Tab::Reports => t!("tabs.reports"),
        }
    }
}

/// The title and tab bars are black in both themes, so what is drawn on them needs light text.
pub fn on_bar(ui: &mut egui::Ui, tokens: &Tokens) {
    let v = ui.visuals_mut();
    v.hyperlink_color = tokens.accent_fill;
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.fg_stroke.color = tokens.bar_text;
        w.weak_bg_fill = tokens.bar_hover;
        w.bg_fill = tokens.bar_hover;
        w.bg_stroke = Stroke::NONE;
    }
    v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = egui::Color32::TRANSPARENT;
}

/// Draws the tab bar, with `right` at its right end. Returns the newly picked tab, if any.
pub fn tab_bar(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    active: Tab,
    right: impl FnOnce(&mut egui::Ui),
) -> Option<Tab> {
    on_bar(ui, tokens);
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(6.0);
        for tab in Tab::ALL {
            let title = tab.title();
            let colour = if tab == active {
                tokens.bar_text
            } else {
                tokens.bar_text_dim
            };
            let galley = ui.painter().layout_no_wrap(
                title.to_uppercase(),
                egui::FontId::new(13.0, crate::fonts::semibold()),
                colour,
            );
            let (rect, response) =
                ui.allocate_exact_size(vec2(galley.size().x + 28.0, tokens.tab_h), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    tab == active,
                    &title,
                )
            });
            let painter = ui.painter_at(rect);
            if (response.hovered() || response.has_focus()) && tab != active {
                painter.rect_filled(rect.shrink2(vec2(2.0, 4.0)), 4.0, tokens.bar_hover);
            }
            painter.galley(rect.center() - galley.size() / 2.0, galley, colour);
            if tab == active {
                painter.hline(
                    rect.x_range().shrink(12.0),
                    rect.bottom() - 1.5,
                    Stroke::new(3.0, tokens.accent_fill),
                );
            }
            if response.clicked() {
                picked = Some(tab);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            right(ui);
        });
    });
    picked
}

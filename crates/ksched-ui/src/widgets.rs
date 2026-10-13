//! Small shared widgets.

use egui::{Response, Ui, WidgetInfo, WidgetType};

/// A small button that shows only a symbol, but is named for screen readers and for the tooltip.
/// (egui would otherwise announce a lone "✕" or "▲".)
pub fn icon_button(ui: &mut Ui, glyph: &str, name: &str) -> Response {
    icon_button_enabled(ui, true, glyph, name)
}

pub fn icon_button_enabled(ui: &mut Ui, enabled: bool, glyph: &str, name: &str) -> Response {
    let response = ui.add_enabled(enabled, egui::Button::new(glyph).small());
    let label = name.to_string();
    response.widget_info(move || WidgetInfo::labeled(WidgetType::Button, enabled, label.clone()));
    response.on_hover_text(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn an_icon_button_is_found_by_its_name_not_its_symbol() {
        let mut clicked = false;
        let mut h = Harness::new_ui(|ui| {
            if icon_button(ui, "✕", "Remove thing").clicked() {
                clicked = true;
            }
        });
        h.run();
        h.get_by_label("Remove thing").click();
        h.run();
        drop(h);
        assert!(clicked);
    }
}

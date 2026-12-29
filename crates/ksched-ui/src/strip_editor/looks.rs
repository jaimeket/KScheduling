//! The controls for how text looks, shared by the banner editor and the Strip Designer.

use crate::widgets::Named as _;
use egui::Ui;
use ksched_core::design::{Align, FontSize};
use ksched_i18n::t;

use crate::{Icon, widgets};

pub fn align_name(a: Align) -> String {
    match a {
        Align::Left => t!("designer.align_left"),
        Align::Center => t!("designer.align_center"),
        Align::Right => t!("designer.align_right"),
    }
}

fn size_name(s: FontSize) -> String {
    match s {
        FontSize::ExtraSmall => t!("designer.size_extra_small"),
        FontSize::Small => t!("designer.size_small"),
        FontSize::Default => t!("designer.size_default"),
        FontSize::Medium => t!("designer.size_medium"),
        FontSize::Large => t!("designer.size_large"),
        FontSize::ExtraLarge => t!("designer.size_extra_large"),
    }
}

pub fn size(ui: &mut Ui, id: &str, value: &mut FontSize) {
    egui::ComboBox::from_id_salt(id)
        .width(96.0)
        .selected_text(size_name(*value))
        .show_ui(ui, |ui| {
            for size in FontSize::ALL {
                ui.selectable_value(value, size, size_name(size));
            }
        })
        .response
        .named(t!("designer.font_size"))
        .on_hover_text(t!("designer.font_size"));
}

pub fn font_style(ui: &mut Ui, bold: &mut bool, italic: &mut bool) {
    ui.toggle_value(bold, t!("designer.bold"));
    ui.toggle_value(italic, t!("designer.italic"));
}

/// A colour that is `usual` until the user picks one, and a button that goes back to it.
pub fn color(ui: &mut Ui, value: &mut Option<[u8; 3]>, usual: [u8; 3], name: &str) {
    let mut shown = value.unwrap_or(usual);
    ui.label(name);
    if ui.color_edit_button_srgb(&mut shown).named(name).changed() {
        *value = Some(shown);
    }
    if value.is_some()
        && widgets::icon_button(ui, Icon::Undo, &t!("designer.usual_color")).clicked()
    {
        *value = None;
    }
}

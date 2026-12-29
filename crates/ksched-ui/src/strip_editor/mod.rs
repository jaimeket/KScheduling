//! Where the look of a strip is put together: a list of fields, a table to drag them onto, and the
//! options of the selected cell. The Strip Designer and the Calendar use it.

mod canvas;
pub mod looks;

use crate::widgets::Named as _;
use egui::{RichText, vec2};
use ksched_core::Schedule;
use ksched_core::design::{Align, BarDesign, FieldKind, Lines, MAX_ROWS, VAlign};
use ksched_i18n::t;
use ksched_layout::{category_name, field_name};

use crate::{Icon, Tokens, fonts, widgets};
use canvas::Carried;

/// Shows the editor, and changes the design and the selected cell (row and place).
pub fn show(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    s: &Schedule,
    fields: Vec<FieldKind>,
    design: &mut BarDesign,
    selected: &mut Option<(usize, usize)>,
) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(190.0, 250.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| field_list(ui, tokens, fields, design, selected),
        );
        ui.add_space(8.0);
        ui.vertical(|ui| {
            canvas::show(ui, tokens, s, design, selected);
            ui.horizontal(|ui| {
                let more = egui::Button::new(t!("designer.add_row"));
                if ui.add_enabled(design.rows.len() < MAX_ROWS, more).clicked() {
                    design.rows.push(Vec::new());
                }
                ui.label(RichText::new(t!("designer.canvas_help")).color(tokens.text_dim));
            });
            ui.add_space(4.0);
            cell_options(ui, tokens, s, design, selected);
        });
    });
}

fn lines_name(lines: Lines) -> String {
    match lines {
        Lines::All => t!("common.all"),
        Lines::Vertical => t!("designer.lines_vertical"),
        Lines::Horizontal => t!("designer.lines_horizontal"),
        Lines::None => t!("common.none"),
    }
}

/// Which lines the design has, and whether they are dotted.
pub fn lines(ui: &mut egui::Ui, tokens: &Tokens, design: &mut BarDesign) {
    widgets::caption(ui, tokens, &t!("board.lines"));
    egui::ComboBox::from_id_salt("designer-lines")
        .width(90.0)
        .selected_text(lines_name(design.lines))
        .show_ui(ui, |ui| {
            for lines in Lines::ALL {
                ui.selectable_value(&mut design.lines, lines, lines_name(lines));
            }
        })
        .response
        .named(t!("board.lines"));
    ui.add_enabled_ui(design.lines != Lines::None, |ui| {
        ui.selectable_value(&mut design.dotted, false, t!("board.solid"));
        ui.selectable_value(&mut design.dotted, true, t!("board.dotted"));
    });
}

/// The fields that can be dragged onto the strip. A click adds one after the selected cell.
fn field_list(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    fields: Vec<FieldKind>,
    design: &mut BarDesign,
    selected: &mut Option<(usize, usize)>,
) {
    ui.label(RichText::new(t!("board.available_fields")).family(fonts::semibold()));
    egui::ScrollArea::vertical()
        .id_salt("strip-fields")
        .auto_shrink([false, false])
        .max_height(228.0)
        .show(ui, |ui| {
            for field in fields {
                let name = field_name(&field);
                let button = egui::Button::new(&name)
                    .sense(egui::Sense::click_and_drag())
                    .min_size(vec2(ui.available_width() - 8.0, 22.0));
                let resp = ui.add(button).on_hover_text(t!("designer.field_hint"));
                resp.dnd_set_drag_payload(Carried::New(field.clone()));
                if resp.dragged()
                    && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
                {
                    let layer = egui::LayerId::new(egui::Order::Tooltip, resp.id);
                    let painter = ui.ctx().layer_painter(layer);
                    painter.debug_text(
                        pos + vec2(12.0, 8.0),
                        egui::Align2::LEFT_TOP,
                        tokens.accent_ink,
                        &name,
                    );
                }
                if resp.clicked() {
                    *selected = Some(canvas::add(design, *selected, &field));
                }
            }
        });
}

/// How the selected cell looks.
fn cell_options(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    s: &Schedule,
    design: &mut BarDesign,
    selected: &mut Option<(usize, usize)>,
) {
    let rows = design.rows.len();
    let place = selected.filter(|(r, c)| design.rows.get(*r).is_some_and(|x| *c < x.len()));
    let Some((row, col)) = place else {
        *selected = None;
        ui.label(RichText::new(t!("designer.pick_a_cell")).color(tokens.text_dim));
        return;
    };
    let cell = &mut design.rows[row][col];
    let mut remove = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(field_name(&cell.field)).family(fonts::semibold()));
        if let Some(current) = cell.field.category() {
            egui::ComboBox::from_id_salt("cell-category")
                .width(170.0)
                .selected_text(category_name(s, current))
                .show_ui(ui, |ui| {
                    for c in s.categories() {
                        let name = category_name(s, c.id);
                        if ui.selectable_label(c.id == current, name).clicked() {
                            cell.field = cell.field.with_category(c.id);
                        }
                    }
                })
                .response
                .named(t!("access.category"));
        }
        if let FieldKind::CustomText(text) = &mut cell.field {
            let caption = ui.label(t!("designer.custom_text"));
            ui.add(egui::TextEdit::singleline(text).desired_width(150.0))
                .labelled_by(caption.id);
        }
        remove = widgets::icon_button(ui, Icon::Trash, &t!("designer.remove_cell")).clicked();
    });
    ui.horizontal_wrapped(|ui| {
        looks::size(ui, "cell-size", &mut cell.size);
        looks::font_style(ui, &mut cell.style.bold, &mut cell.style.italic);
        ui.add_space(8.0);
        for a in [Align::Left, Align::Center, Align::Right] {
            ui.selectable_value(&mut cell.align, a, looks::align_name(a));
        }
        ui.add_space(8.0);
        for (v, name) in [
            (VAlign::Top, t!("designer.valign_top")),
            (VAlign::Middle, t!("designer.valign_middle")),
            (VAlign::Bottom, t!("designer.valign_bottom")),
        ] {
            ui.selectable_value(&mut cell.style.valign, v, name);
        }
        ui.add_space(8.0);
        let name = t!("designer.text_color");
        looks::color(ui, &mut cell.style.color, [0x1A, 0x17, 0x1B], &name);
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut cell.style.scale_height,
            t!("board.scale_height_to_content"),
        );
        let below = rows - 1 - row;
        if below > 0 {
            ui.add_space(8.0);
            ui.label(t!("designer.rows_covered"));
            for n in 0..=below as u8 {
                let label = (n + 1).to_string();
                ui.selectable_value(&mut cell.style.merge_down, n, label);
            }
        }
    });
    if remove {
        design.rows[row].remove(col);
        *selected = None;
    }
}

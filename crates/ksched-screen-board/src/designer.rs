//! The Strip Designer: edit the layout of strips (rows and cells) and the strip colours.

use egui::{RichText, vec2};
use ksched_core::command::Command;
use ksched_core::design::{Align, Cell, ColorRule, FieldKind, FontSize, MAX_ROWS, StripLayout};
use ksched_core::{BoardCommand, BoardId, History, LayoutId, Schedule};
use ksched_i18n::t;
use ksched_layout::{available_fields, field_label, resolve_strip};
use ksched_ui::{Tokens, fonts};

use crate::paint;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Layout,
    Colors,
}

pub struct DesignerState {
    board: BoardId,
    layout: StripLayout,
    saved: StripLayout,
    colors: Vec<ColorRule>,
    saved_colors: Vec<ColorRule>,
    tab: Tab,
    /// The result of the last import or export, shown under the buttons.
    message: String,
}

impl DesignerState {
    pub fn new(s: &Schedule, board: BoardId, layout: LayoutId) -> Self {
        let layout = s
            .layout(layout)
            .or_else(|| s.layouts().first())
            .cloned()
            .expect("a schedule has a layout");
        DesignerState {
            board,
            saved: layout.clone(),
            layout,
            colors: s.color_rules().to_vec(),
            saved_colors: s.color_rules().to_vec(),
            tab: Tab::Layout,
            message: String::new(),
        }
    }

    fn dirty(&self) -> bool {
        self.layout != self.saved || self.colors != self.saved_colors
    }

    /// Writes the working copy to the document (one undo step).
    fn apply(&mut self, history: &mut History) {
        let mut commands = Vec::new();
        if self.layout != self.saved {
            commands.push(Command::Board(BoardCommand::UpdateLayout(
                self.layout.clone(),
            )));
        }
        if self.colors != self.saved_colors {
            commands.push(Command::Board(BoardCommand::SetColorRules(
                self.colors.clone(),
            )));
        }
        if !commands.is_empty() && history.execute(Command::Compound(commands)).is_ok() {
            self.saved = self.layout.clone();
            self.saved_colors = self.colors.clone();
        }
    }

    /// Saves the layout being edited as a `.kslayout` file.
    fn export(&mut self, s: &Schedule) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                t!("files_ui.layout_filter"),
                &[ksched_io::portable::LAYOUT_EXT],
            )
            .set_file_name(format!(
                "{}.{}",
                self.layout.name,
                ksched_io::portable::LAYOUT_EXT
            ))
            .save_file();
        let Some(path) = picked else { return };
        self.message = match ksched_io::portable::export_layout(s, &self.layout)
            .map_err(|e| e.to_string())
            .and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
        {
            Ok(()) => t!(
                "files_ui.layout_exported",
                name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
            Err(e) => t!("file_actions.error", message = e),
        };
    }

    /// Adds the layout of a `.kslayout` file to the schedule and opens it here.
    fn import(&mut self, history: &mut History) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                t!("files_ui.layout_filter"),
                &[ksched_io::portable::LAYOUT_EXT],
            )
            .pick_file();
        let Some(path) = picked else { return };
        self.message = match std::fs::read(&path).map_err(|e| e.to_string()) {
            Ok(bytes) => self.add_imported(history, &bytes),
            Err(e) => t!("file_actions.error", message = e),
        };
    }

    /// Inserts a layout from file bytes (used by [`Self::import`]; tested without a dialog).
    fn add_imported(&mut self, history: &mut History, bytes: &[u8]) -> String {
        let id = history.schedule_mut_for_ids().new_layout_id();
        match ksched_io::portable::import_layout(history.schedule(), bytes, id) {
            Ok(imported) => {
                let name = imported.layout.name.clone();
                let index = history.schedule().layouts().len();
                if let Err(e) = history.execute(Command::Board(BoardCommand::InsertLayout {
                    index,
                    layout: imported.layout,
                })) {
                    return t!("file_actions.error", message = e);
                }
                self.load(history.schedule(), id);
                let mut text = t!("files_ui.layout_imported", name = name);
                if !imported.missing.is_empty() {
                    text.push(' ');
                    text.push_str(&t!(
                        "files_ui.missing_categories",
                        names = imported.missing.join(", ")
                    ));
                }
                text
            }
            Err(e) => t!("file_actions.error", message = e),
        }
    }

    fn load(&mut self, s: &Schedule, id: LayoutId) {
        if let Some(l) = s.layout(id) {
            self.layout = l.clone();
            self.saved = l.clone();
        }
    }
}

fn align_name(a: Align) -> String {
    match a {
        Align::Left => t!("designer.align_left"),
        Align::Center => t!("designer.align_center"),
        Align::Right => t!("designer.align_right"),
    }
}

fn size_name(s: FontSize) -> String {
    match s {
        FontSize::Small => t!("designer.size_small"),
        FontSize::Default => t!("designer.size_default"),
        FontSize::Large => t!("designer.size_large"),
        FontSize::ExtraLarge => t!("designer.size_extra_large"),
    }
}

/// Shows the designer. Returns `false` when it should close.
pub fn show(
    state: &mut DesignerState,
    ctx: &egui::Context,
    tokens: &Tokens,
    history: &mut History,
) -> bool {
    let mut close = false;
    egui::Window::new(t!("designer.title"))
        .collapsible(false)
        .default_width(760.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            top(state, ui, history);
            ui.separator();
            ui.horizontal(|ui| {
                ui.selectable_value(&mut state.tab, Tab::Layout, t!("designer.tab_layout"));
                ui.selectable_value(&mut state.tab, Tab::Colors, t!("designer.tab_colors"));
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| match state.tab {
                    Tab::Layout => layout_tab(state, ui, history.schedule()),
                    Tab::Colors => colors_tab(state, ui, tokens),
                });
            ui.separator();
            if !state.message.is_empty() {
                ui.label(RichText::new(&state.message).color(tokens.text_dim));
            }
            preview(state, ui, tokens, history.schedule());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(state.dirty(), egui::Button::new(t!("board_screen.apply")))
                    .clicked()
                {
                    state.apply(history);
                }
                if ui.button(t!("common.close")).clicked() {
                    state.saved = state.layout.clone();
                    state.saved_colors = state.colors.clone();
                    close = true;
                }
            });
        });
    !close
}

fn top(state: &mut DesignerState, ui: &mut egui::Ui, history: &mut History) {
    let layouts: Vec<(LayoutId, String)> = history
        .schedule()
        .layouts()
        .iter()
        .map(|l| (l.id, l.name.clone()))
        .collect();
    let in_use_by_board = history
        .schedule()
        .board(state.board)
        .is_some_and(|b| b.layout == state.layout.id);
    ui.horizontal_wrapped(|ui| {
        ui.label(t!("board.layout"));
        egui::ComboBox::from_id_salt("designer-layout")
            .selected_text(state.saved.name.clone())
            .show_ui(ui, |ui| {
                for (id, name) in &layouts {
                    if ui.selectable_label(*id == state.layout.id, name).clicked()
                        && *id != state.layout.id
                    {
                        state.apply(history);
                        state.load(history.schedule(), *id);
                    }
                }
            });
        ui.add(
            egui::TextEdit::singleline(&mut state.layout.name)
                .desired_width(160.0)
                .hint_text(t!("designer.layout_name")),
        );
        if ui
            .add_enabled(
                !in_use_by_board,
                egui::Button::new(t!("designer.use_for_board")),
            )
            .clicked()
        {
            state.apply(history);
            let _ = history.execute(Command::Board(BoardCommand::SetBoardLayout {
                board: state.board,
                layout: state.layout.id,
            }));
        }
        if ui.button(t!("designer.duplicate")).clicked() {
            state.apply(history);
            let mut copy = state.layout.clone();
            copy.id = history.schedule_mut_for_ids().new_layout_id();
            copy.name = t!("board_screen.copy_of", name = state.layout.name);
            let (id, index) = (copy.id, history.schedule().layouts().len());
            if history
                .execute(Command::Board(BoardCommand::InsertLayout {
                    index,
                    layout: copy,
                }))
                .is_ok()
            {
                state.load(history.schedule(), id);
            }
        }
        if ui.button(t!("files_ui.export_layout")).clicked() {
            state.export(history.schedule());
        }
        if ui.button(t!("files_ui.import_layout")).clicked() {
            state.import(history);
        }
        let deletable = layouts.len() > 1
            && !history
                .schedule()
                .boards()
                .iter()
                .any(|b| b.layout == state.layout.id);
        if ui
            .add_enabled(deletable, egui::Button::new(t!("designer.delete")))
            .clicked()
        {
            let id = state.layout.id;
            if history
                .execute(Command::Board(BoardCommand::RemoveLayout(id)))
                .is_ok()
                && let Some(first) = history.schedule().layouts().first().map(|l| l.id)
            {
                state.load(history.schedule(), first);
            }
        }
    });
}

fn layout_tab(state: &mut DesignerState, ui: &mut egui::Ui, s: &Schedule) {
    ui.checkbox(
        &mut state.layout.show_conflicts,
        t!("designer_flags.show_conflicts"),
    );
    ui.checkbox(
        &mut state.layout.show_red_flags,
        t!("designer_flags.show_red_flags"),
    );
    ui.add_space(6.0);
    let fields = available_fields(s);
    let mut remove_row = None;
    for (r, row) in state.layout.rows.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    t!("designer.add_row").trim_start_matches("+ "),
                    r + 1
                ))
                .family(fonts::semibold()),
            );
            if ui.small_button(t!("designer.remove_row")).clicked() {
                remove_row = Some(r);
            }
            if ui.small_button(t!("designer.add_field")).clicked() {
                row.push(Cell::new(FieldKind::Space, 10));
            }
        });
        let (mut left, mut right, mut remove) = (None, None, None);
        let count = row.len();
        for (c, cell) in row.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                let selected = field_label(&cell.field, s);
                egui::ComboBox::from_id_salt(("cell-field", r, c))
                    .width(190.0)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for f in &fields {
                            let same = std::mem::discriminant(f)
                                == std::mem::discriminant(&cell.field)
                                && category_of(f) == category_of(&cell.field);
                            if ui.selectable_label(same, field_label(f, s)).clicked() {
                                cell.field = f.clone();
                            }
                        }
                    });
                if let FieldKind::CustomText(text) = &mut cell.field {
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .desired_width(110.0)
                            .hint_text(t!("designer.custom_text")),
                    );
                }
                ui.label(t!("designer.weight"));
                ui.add(egui::DragValue::new(&mut cell.weight).range(1..=100));
                egui::ComboBox::from_id_salt(("cell-align", r, c))
                    .width(70.0)
                    .selected_text(align_name(cell.align))
                    .show_ui(ui, |ui| {
                        for a in [Align::Left, Align::Center, Align::Right] {
                            ui.selectable_value(&mut cell.align, a, align_name(a));
                        }
                    });
                egui::ComboBox::from_id_salt(("cell-size", r, c))
                    .width(90.0)
                    .selected_text(size_name(cell.size))
                    .show_ui(ui, |ui| {
                        for z in [
                            FontSize::Small,
                            FontSize::Default,
                            FontSize::Large,
                            FontSize::ExtraLarge,
                        ] {
                            ui.selectable_value(&mut cell.size, z, size_name(z));
                        }
                    });
                if ksched_ui::widgets::icon_button_enabled(
                    ui,
                    c > 0,
                    ksched_ui::Icon::Previous,
                    &t!("board_screen.move_left"),
                )
                .clicked()
                {
                    left = Some(c);
                }
                if ksched_ui::widgets::icon_button_enabled(
                    ui,
                    c + 1 < count,
                    ksched_ui::Icon::Next,
                    &t!("board_screen.move_right"),
                )
                .clicked()
                {
                    right = Some(c);
                }
                if ksched_ui::widgets::icon_button(ui, ksched_ui::Icon::Close, &t!("common.remove"))
                    .clicked()
                {
                    remove = Some(c);
                }
            });
        }
        if let Some(c) = left {
            row.swap(c, c - 1);
        }
        if let Some(c) = right {
            row.swap(c, c + 1);
        }
        if let Some(c) = remove {
            row.remove(c);
        }
        ui.add_space(6.0);
    }
    if let Some(r) = remove_row {
        state.layout.rows.remove(r);
    }
    if state.layout.rows.len() < MAX_ROWS && ui.button(t!("designer.add_row")).clicked() {
        state
            .layout
            .rows
            .push(vec![Cell::new(FieldKind::Space, 10)]);
    }
}

/// The category a field is about, so two "Element" cells of different categories differ.
fn category_of(f: &FieldKind) -> Option<ksched_core::CategoryId> {
    match f {
        FieldKind::Element(c) | FieldKind::IdList(c) | FieldKind::ElementQuantity(c) => Some(*c),
        _ => None,
    }
}

fn colors_tab(state: &mut DesignerState, ui: &mut egui::Ui, tokens: &Tokens) {
    ui.label(RichText::new(t!("designer.colors_help")).color(tokens.text_dim));
    let (mut up, mut down, mut remove) = (None, None, None);
    let count = state.colors.len();
    for (i, rule) in state.colors.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(t!("designer.rule_ie"));
            optional_text(ui, &mut rule.int_ext);
            ui.label(t!("designer.rule_tod"));
            optional_text(ui, &mut rule.time_of_day);
            ui.color_edit_button_srgb(&mut rule.fill);
            if ksched_ui::widgets::icon_button_enabled(
                ui,
                i > 0,
                ksched_ui::Icon::Up,
                &t!("common.move_up"),
            )
            .clicked()
            {
                up = Some(i);
            }
            if ksched_ui::widgets::icon_button_enabled(
                ui,
                i + 1 < count,
                ksched_ui::Icon::Down,
                &t!("common.move_down"),
            )
            .clicked()
            {
                down = Some(i);
            }
            if ksched_ui::widgets::icon_button(ui, ksched_ui::Icon::Close, &t!("common.remove"))
                .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = up {
        state.colors.swap(i, i - 1);
    }
    if let Some(i) = down {
        state.colors.swap(i, i + 1);
    }
    if let Some(i) = remove {
        state.colors.remove(i);
    }
    if ui.button(t!("designer.add_rule")).clicked() {
        state.colors.push(ColorRule {
            int_ext: None,
            time_of_day: None,
            fill: [0xD9, 0xD9, 0xD9],
        });
    }
}

/// A text box where empty means "any" (`None`).
fn optional_text(ui: &mut egui::Ui, value: &mut Option<String>) {
    let mut text = value.clone().unwrap_or_default();
    let resp = ui.add(
        egui::TextEdit::singleline(&mut text)
            .desired_width(70.0)
            .hint_text(t!("designer.any")),
    );
    if resp.changed() {
        *value = if text.trim().is_empty() {
            None
        } else {
            Some(text.trim().to_uppercase())
        };
    }
}

fn preview(state: &DesignerState, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
    ui.label(RichText::new(t!("designer.preview")).color(tokens.text_dim));
    let mut sheet = s.sheets().next().cloned().unwrap_or_default();
    if s.sheets().next().is_none() {
        sheet.scene_number = "12A".into();
        sheet.int_ext = "EXT".into();
        sheet.set = "ROOFTOP".into();
        sheet.time_of_day = "NIGHT".into();
        sheet.pages = ksched_core::PageCount::new(1, 3);
        sheet.description = "Ana confronts Ben.".into();
    }
    let mut resolved = resolve_strip(&state.layout, &sheet, s, None);
    resolved.fill =
        ksched_core::design::strip_color(&state.colors, &sheet.int_ext, &sheet.time_of_day);
    let height: f32 = resolved
        .rows
        .iter()
        .map(|r| paint::row_height(r))
        .sum::<f32>()
        .max(26.0);
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    paint::strip(&ui.painter_at(rect), rect, &resolved);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::design::default_layout;
    use ksched_core::{Category, Schedule};

    #[test]
    fn importing_a_layout_adds_it_selects_it_and_reports_missing_categories() {
        // A layout written by a schedule that has a "Drones" category.
        let mut a = History::new(Schedule::with_builtin_categories("A"));
        let drones = a.schedule_mut_for_ids().new_category_id();
        a.execute(Command::InsertCategory(Category {
            id: drones,
            name: "Drones".into(),
            ..Default::default()
        }))
        .unwrap();
        let mut layout = default_layout(LayoutId(1), "Drone strip", None);
        layout.rows[0].push(Cell::new(FieldKind::Element(drones), 20));
        let bytes = ksched_io::portable::export_layout(a.schedule(), &layout).unwrap();

        let mut b = History::new(Schedule::with_builtin_categories("B"));
        let first = b.schedule().layouts()[0].id;
        let mut state = DesignerState::new(b.schedule(), b.schedule().boards()[0].id, first);
        let message = state.add_imported(&mut b, &bytes);
        assert!(
            message.contains("Imported layout Drone strip") && message.contains("Drones"),
            "{message}"
        );
        assert_eq!(b.schedule().layouts().len(), 2);
        assert_eq!(state.layout.name, "Drone strip");
        assert_eq!(state.layout.rows[0].last().unwrap().field, FieldKind::Space);
        assert!(b.undo(), "one undo step");
        assert_eq!(b.schedule().layouts().len(), 1);

        let bad = state.add_imported(&mut b, b"junk");
        assert!(bad.starts_with("Error"), "{bad}");
    }
}

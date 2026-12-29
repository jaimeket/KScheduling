//! The dialog of a category: its name, what new elements start with, and its properties.

use egui::{Align2, RichText, TextEdit, vec2};
use ksched_core::command::Command;
use ksched_core::{Category, CategoryId, History, ops};
use ksched_i18n::t;
use ksched_layout::category_name;
use ksched_ui::widgets::Named as _;
use ksched_ui::{Icon, Tokens, fonts, widgets};

pub struct CategoryDialog {
    draft: Category,
    new_property: String,
}

pub enum Answer {
    Open,
    Close,
    /// A copy was made.
    Created(CategoryId),
    Delete(CategoryId),
}

impl CategoryDialog {
    pub fn new(category: Category) -> Self {
        CategoryDialog {
            draft: category,
            new_property: String::new(),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &mut History) -> Answer {
        let id = self.draft.id;
        let Some(saved) = history.schedule().category(id).cloned() else {
            return Answer::Close;
        };
        let shown = category_name(history.schedule(), id);
        let taken = ops::category_name_taken(history.schedule(), &self.draft.name, Some(id));
        let named = saved.builtin.is_some() || (!taken && !self.draft.name.trim().is_empty());
        let mut out = Answer::Open;
        let mut answer = None;
        egui::Window::new(t!("elements_screen.edit_category"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_width(440.0);
                if saved.builtin.is_some() {
                    ui.label(RichText::new(&shown).family(fonts::semibold()).size(16.0));
                    let note = t!("elements_screen.built_in_note");
                    ui.label(RichText::new(note).color(tokens.text_dim));
                } else {
                    ui.horizontal(|ui| {
                        let name = ui.label(t!("common.name"));
                        ui.add(TextEdit::singleline(&mut self.draft.name).desired_width(240.0))
                            .labelled_by(name.id);
                    });
                    if taken {
                        ui.colored_label(tokens.danger, t!("elements_screen.category_taken"));
                    }
                }
                ui.add_space(8.0);
                let title = RichText::new(t!("elements_screen.new_defaults"));
                ui.label(title.family(fonts::semibold()));
                self.defaults(ui);
                ui.add_space(8.0);
                let title = RichText::new(t!("elements.element_properties"));
                ui.label(title.family(fonts::semibold()));
                self.properties(ui);
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    // A sheet has one Location: there cannot be two of these.
                    let own = saved.header().is_none();
                    let copy = egui::Button::new(t!("elements_screen.duplicate_category"));
                    if ui.add_enabled(own, copy).clicked() {
                        let name = free_name(history, &shown);
                        let s = history.schedule_mut_for_ids();
                        if let Ok(copy) = ops::duplicate_category(s, id, &name) {
                            let id = copy.id;
                            if history.execute(Command::InsertCategory(copy)).is_ok() {
                                out = Answer::Created(id);
                            }
                        }
                    }
                    let delete = egui::Button::new(t!("elements.delete_category"));
                    if ui.add_enabled(saved.builtin.is_none(), delete).clicked() {
                        out = Answer::Delete(id);
                    }
                });
                answer = widgets::dialog_buttons(ui, named, &t!("common.save_and_close"));
            });
        match answer {
            Some(true) => {
                self.draft.name = self.draft.name.trim().to_string();
                // The order may have changed under the dialog.
                let new = Category {
                    sort: saved.sort,
                    order: saved.order,
                    ..self.draft.clone()
                };
                if new != saved {
                    let _ = history.execute(Command::UpdateCategory(new));
                }
                Answer::Close
            }
            Some(false) => Answer::Close,
            None => out,
        }
    }

    fn defaults(&mut self, ui: &mut egui::Ui) {
        let c = &mut self.draft;
        // A sheet has one of each header element, with no quantity.
        if c.header().is_none() {
            let name = t!("elements.use_in_daily_quantity");
            ui.checkbox(&mut c.use_in_daily_quantity, name);
        }
        ui.checkbox(&mut c.auto_board_id, t!("elements.automatic_board_id"));
        ui.checkbox(&mut c.exclude_from_board, t!("elements.exclude_from_board"));
        ui.checkbox(&mut c.allow_drop_pickup, t!("elements.allow_drop_pickup"));
        ui.horizontal(|ui| {
            ui.label(t!("elements.min_days_between_drop_pickup"));
            ui.add(egui::DragValue::new(&mut c.min_days_drop_pickup).range(0..=365))
                .named(t!("elements.min_days_between_drop_pickup"));
        });
    }

    fn properties(&mut self, ui: &mut egui::Ui) {
        let list = &mut self.draft.property_schema;
        let last = list.len().saturating_sub(1);
        let (mut remove, mut swap) = (None, None);
        for (i, name) in list.iter().enumerate() {
            ui.horizontal(|ui| {
                let up = t!("common.move_up");
                if widgets::icon_button_enabled(ui, i > 0, Icon::Up, &up).clicked() {
                    swap = Some(i - 1);
                }
                let down = t!("common.move_down");
                if widgets::icon_button_enabled(ui, i < last, Icon::Down, &down).clicked() {
                    swap = Some(i);
                }
                if widgets::icon_button(ui, Icon::Close, &t!("common.remove")).clicked() {
                    remove = Some(i);
                }
                ui.label(name);
            });
        }
        if let Some(i) = swap {
            list.swap(i, i + 1);
        }
        if let Some(i) = remove {
            list.remove(i);
        }
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.new_property)
                    .hint_text(t!("elements_screen.new_property_hint"))
                    .desired_width(180.0),
            )
            .named(t!("elements_screen.new_property_hint"));
            let name = self.new_property.trim().to_string();
            let new = !name.is_empty() && !list.contains(&name);
            let button = egui::Button::new(t!("common.add"));
            if ui.add_enabled(new, button).clicked() {
                list.push(name);
                self.new_property.clear();
            }
        });
    }
}

/// `Copy of Props`, or the first of `Copy of Props 2`, `3`... that nothing has.
fn free_name(history: &History, name: &str) -> String {
    let copy = t!("board_screen.copy_of", name = name);
    let mut all = (1..).map(|n| match n {
        1 => copy.clone(),
        n => format!("{copy} {n}"),
    });
    all.find(|n| !ops::category_name_taken(history.schedule(), n, None))
        .unwrap_or_default()
}

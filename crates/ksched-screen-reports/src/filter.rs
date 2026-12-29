//! Which elements a scene must have one of to be in the report.

use ksched_ui::widgets::Named as _;
use std::collections::BTreeSet;

use egui::{Align2, RichText, vec2};
use ksched_core::{ElementId, Schedule, ops};
use ksched_i18n::t;
use ksched_ui::{Tokens, widgets};

use crate::category_name;

pub struct FilterDialog {
    chosen: BTreeSet<ElementId>,
    search: String,
}

impl FilterDialog {
    pub fn new(chosen: &[ElementId]) -> Self {
        FilterDialog {
            chosen: chosen.iter().copied().collect(),
            search: String::new(),
        }
    }

    pub fn chosen(&self) -> Vec<ElementId> {
        self.chosen.iter().copied().collect()
    }

    pub fn show(&mut self, ctx: &egui::Context, tokens: &Tokens, s: &Schedule) -> Option<bool> {
        let mut answer = None;
        egui::Window::new(t!("filter.title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(RichText::new(t!("filter.help")).color(tokens.text_dim));
                ui.horizontal(|ui| {
                    let edit = egui::TextEdit::singleline(&mut self.search);
                    ui.add(edit.desired_width(230.0).hint_text(t!("filter.search")))
                        .named(t!("filter.search"));
                    let none = egui::Button::new(t!("filter.none"));
                    if ui.add_enabled(!self.chosen.is_empty(), none).clicked() {
                        self.chosen.clear();
                    }
                    ui.label(t!("filter.count", count = self.chosen.len()));
                });
                ui.separator();
                let height = (ctx.content_rect().height() - 260.0).clamp(120.0, 420.0);
                egui::ScrollArea::vertical()
                    .id_salt("element-filter")
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.categories(ui, s));
                answer = widgets::dialog_buttons(ui, true, &t!("board_screen.apply"));
            });
        answer
    }

    fn categories(&mut self, ui: &mut egui::Ui, s: &Schedule) {
        let needle = self.search.trim().to_lowercase();
        for category in s.all_categories() {
            let all = ops::elements_in_order(s, category.id);
            let ids: Vec<ElementId> = all.iter().map(|e| e.id).collect();
            let found = all.into_iter();
            let found: Vec<_> = found
                .filter(|e| needle.is_empty() || e.name.to_lowercase().contains(&needle))
                .collect();
            if found.is_empty() {
                continue;
            }
            let on = ids.iter().filter(|e| self.chosen.contains(e)).count();
            let id = ui.make_persistent_id(("filter-category", category.id));
            let state = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                false,
            );
            let mut state = state;
            if !needle.is_empty() {
                state.set_open(true);
            }
            let header = state.show_header(ui, |ui| {
                let mut every = on == ids.len();
                let text = format!("{} ({on}/{})", category_name(category), ids.len());
                let some = on > 0 && !every;
                let tick = egui::Checkbox::new(&mut every, text).indeterminate(some);
                if ui.add(tick).changed() {
                    match every {
                        true => self.chosen.extend(&ids),
                        false => self.chosen.retain(|e| !ids.contains(e)),
                    }
                }
            });
            header.body(|ui| {
                for e in found {
                    let mut on = self.chosen.contains(&e.id);
                    if ui.checkbox(&mut on, &e.name).changed() {
                        match on {
                            true => self.chosen.insert(e.id),
                            false => self.chosen.remove(&e.id),
                        };
                    }
                }
            });
        }
    }
}

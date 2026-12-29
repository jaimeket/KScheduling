//! Which elements the Calendar is about: everything, one category, or some of its elements.

use ksched_ui::widgets::Named as _;
use std::collections::BTreeSet;

use egui::RichText;
use ksched_core::{CategoryId, ElementId, Schedule, Sheet, ops};
use ksched_i18n::t;
use ksched_layout::category_name;
use ksched_ui::{Tokens, widgets};

#[derive(Default)]
pub struct Filter {
    category: Option<CategoryId>,
    /// Empty: all of the category.
    elements: BTreeSet<ElementId>,
}

impl Filter {
    #[cfg(test)]
    pub fn set<const N: usize>(&mut self, category: Option<CategoryId>, elements: [ElementId; N]) {
        self.category = category;
        self.elements = elements.into();
    }

    /// Forgets what no longer exists.
    pub fn tidy(&mut self, s: &Schedule) {
        self.category = self.category.filter(|c| s.category(*c).is_some());
        let category = self.category;
        self.elements
            .retain(|e| s.element(*e).is_some_and(|e| Some(e.category) == category));
    }

    pub fn has(&self, s: &Schedule, element: ElementId) -> bool {
        match self.category {
            None => true,
            Some(_) if !self.elements.is_empty() => self.elements.contains(&element),
            Some(c) => s.element(element).is_some_and(|e| e.category == c),
        }
    }

    pub fn has_sheet(&self, s: &Schedule, sheet: &Sheet) -> bool {
        self.category.is_none() || sheet.all_element_ids().any(|e| self.has(s, e))
    }

    pub fn has_any(&self, s: &Schedule, elements: &[ElementId]) -> bool {
        self.category.is_none() || elements.iter().any(|e| self.has(s, *e))
    }

    pub fn is_on(&self) -> bool {
        self.category.is_some()
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        self.tidy(s);
        widgets::caption(ui, tokens, &t!("calendar_screen.filter"));
        let before = self.category;
        let everything = t!("calendar_screen.all_categories");
        let current = before.map(|c| category_name(s, c));
        egui::ComboBox::from_id_salt("calendar-filter")
            .width(ui.available_width() - 8.0)
            .selected_text(current.unwrap_or_else(|| everything.clone()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.category, None, everything);
                for c in s.all_categories() {
                    let name = category_name(s, c.id);
                    ui.selectable_value(&mut self.category, Some(c.id), name);
                }
            })
            .response
            .named(t!("calendar_screen.filter"));
        if self.category != before {
            self.elements.clear();
        }
        let Some(category) = self.category else {
            return;
        };
        if ui.button(t!("calendar_screen.clear_filter")).clicked() {
            *self = Filter::default();
            return;
        }
        let list = ops::elements_in_order(s, category);
        if list.is_empty() {
            let text = RichText::new(t!("elements_screen.no_elements")).color(tokens.text_dim);
            ui.label(text);
        }
        egui::ScrollArea::vertical()
            .id_salt("calendar-filter-elements")
            .show(ui, |ui| {
                for e in list {
                    let mut on = self.elements.contains(&e.id);
                    if ui.checkbox(&mut on, &e.name).changed() {
                        if on {
                            self.elements.insert(e.id);
                        } else {
                            self.elements.remove(&e.id);
                        }
                    }
                }
            });
    }
}

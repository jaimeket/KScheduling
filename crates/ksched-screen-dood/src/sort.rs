//! The Sort dialog: up to four rules, each on another field.

use egui::{Align2, vec2};
use ksched_engine::dood::{MAX_SORT, SortField, SortRule};
use ksched_i18n::t;
use ksched_ui::widgets::Named as _;

pub struct SortDialog {
    pub rules: Vec<SortRule>,
}

pub enum Answer {
    Open,
    Cancel,
    Sort(Vec<SortRule>),
}

fn field_name(f: SortField) -> String {
    match f {
        SortField::BoardId => t!("dood_screen.sort_board_id"),
        SortField::Name => t!("dood_screen.sort_name"),
        SortField::FirstDay => t!("dood.first_working_day"),
        SortField::LastDay => t!("dood.last_working_day"),
        SortField::WorkedDays => t!("dood_screen.sort_worked"),
        SortField::HeldDays => t!("dood_screen.sort_held"),
    }
}

/// Which way, in the words of the field.
fn order_name(rule: SortRule) -> String {
    let (from, to) = match rule.field {
        SortField::BoardId | SortField::WorkedDays | SortField::HeldDays => {
            ("1".to_string(), "9".to_string())
        }
        SortField::Name => ("A".to_string(), "Z".to_string()),
        SortField::FirstDay | SortField::LastDay => {
            (t!("dood_screen.earliest"), t!("dood_screen.latest"))
        }
    };
    if rule.descending {
        format!("{to} - {from}")
    } else {
        format!("{from} - {to}")
    }
}

impl SortDialog {
    pub fn new(rules: &[SortRule]) -> Self {
        SortDialog {
            rules: rules.to_vec(),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Answer {
        let mut clear = false;
        let mut answer = None;
        egui::Window::new(t!("dood_screen.sort_title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                for i in 0..(self.rules.len() + 1).min(MAX_SORT) {
                    ui.horizontal(|ui| self.rule(ui, i));
                }
                if self.rules.is_empty() {
                    ui.label(t!("dood_screen.scene_order"));
                }
                clear = ui
                    .add_enabled(
                        !self.rules.is_empty(),
                        egui::Button::new(t!("common.clear")),
                    )
                    .clicked();
                answer = ksched_ui::widgets::dialog_buttons(ui, true, &t!("common.sort"));
            });
        if clear {
            self.rules.clear();
        }
        match answer {
            None => Answer::Open,
            Some(false) => Answer::Cancel,
            Some(true) => Answer::Sort(std::mem::take(&mut self.rules)),
        }
    }

    /// One rule, or the empty one after the last.
    fn rule(&mut self, ui: &mut egui::Ui, i: usize) {
        let label = match i {
            0 => t!("dood_screen.sort_first_by"),
            _ => t!("dood_screen.sort_then_by"),
        };
        ui.label(label.as_str());
        let current = self.rules.get(i).copied();
        // The fields of the rules above are taken.
        let above: Vec<SortField> = self.rules.iter().take(i).map(|r| r.field).collect();
        let mut field = current.map(|r| r.field);
        egui::ComboBox::from_id_salt(("dood-sort", i))
            .width(150.0)
            .selected_text(field.map_or_else(|| "-".to_string(), field_name))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut field, None, "-");
                for f in SortField::ALL.into_iter().filter(|f| !above.contains(f)) {
                    ui.selectable_value(&mut field, Some(f), field_name(f));
                }
            })
            .response
            .named(label.as_str());
        match (field, current) {
            (None, Some(_)) => {
                self.rules.remove(i);
            }
            (Some(f), None) => self.rules.push(SortRule::up(f)),
            (Some(f), Some(r)) if f != r.field => {
                self.rules[i] = SortRule::up(f);
                let below = self.rules.split_off(i + 1);
                self.rules
                    .extend(below.into_iter().filter(|r| r.field != f));
            }
            _ => {}
        }
        if let Some(rule) = self.rules.get_mut(i).filter(|_| field.is_some()) {
            egui::ComboBox::from_id_salt(("dood-order", i))
                .width(140.0)
                .selected_text(order_name(*rule))
                .show_ui(ui, |ui| {
                    for option in [SortRule::up(rule.field), SortRule::down(rule.field)] {
                        ui.selectable_value(rule, option, order_name(option));
                    }
                })
                .response
                .named(t!("access.sort_order"));
        }
    }
}

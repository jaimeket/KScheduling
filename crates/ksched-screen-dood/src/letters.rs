//! The letters of the codes, for those who are used to others.

use std::collections::BTreeMap;

use egui::{Align2, RichText, vec2};
use ksched_core::command::Command;
use ksched_core::{BoardCommand, History, Labels, Schedule};
use ksched_engine::dood::Code;
use ksched_i18n::t;
use ksched_ui::{Tokens, widgets};

/// More would not fit in a day.
const MAX_LETTERS: usize = 3;

pub struct LettersDialog {
    letters: BTreeMap<String, String>,
}

fn meaning(code: &str) -> String {
    match code {
        "W" => t!("dood.meaning_work"),
        "S" => t!("dood.meaning_start"),
        "F" => t!("dood.meaning_finish"),
        "H" => t!("dood.meaning_hold"),
        "D" => t!("dood.meaning_drop"),
        "P" => t!("dood.meaning_pickup"),
        "TR" => t!("dood.meaning_travel"),
        "FT" => t!("dood.meaning_fitting"),
        "R" => t!("dood.meaning_rehearsal"),
        "U" => t!("dood_screen.legend_unavailable"),
        "/" => t!("dood.meaning_holiday"),
        _ => t!("dood.meaning_company_travel"),
    }
}

impl LettersDialog {
    pub fn new(s: &Schedule) -> Self {
        let own = |code: &str| s.labels().dood_code(code).to_string();
        let letters = Code::LETTERS.map(|code| (code.to_string(), own(code)));
        LettersDialog {
            letters: letters.into(),
        }
    }

    #[cfg(test)]
    pub fn set_for_test(&mut self, code: &str, text: &str) {
        self.letters.insert(code.into(), text.into());
    }

    /// Shows the dialog. Returns `false` when it should close.
    pub fn show(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &mut History) -> bool {
        let mut answer = None;
        egui::Window::new(t!("dood_screen.letters_title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(RichText::new(t!("dood_screen.letters_help")).color(tokens.text_dim));
                ui.add_space(6.0);
                egui::Grid::new("dood-letters")
                    .num_columns(4)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        for (i, code) in Code::LETTERS.into_iter().enumerate() {
                            let name = ui.label(meaning(code));
                            let text = self.letters.entry(code.to_string()).or_default();
                            ui.add(
                                egui::TextEdit::singleline(text)
                                    .char_limit(MAX_LETTERS)
                                    .hint_text(code)
                                    .desired_width(44.0),
                            )
                            .labelled_by(name.id);
                            if i % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                if ui.button(t!("dood_screen.usual_letters")).clicked() {
                    self.letters.clear();
                }
                answer = widgets::dialog_buttons(ui, true, &t!("common.save_and_close"));
            });
        if answer == Some(true) {
            let own = self.letters.iter().map(|(k, v)| (k.clone(), v.trim()));
            let own = own.filter(|(k, v)| !v.is_empty() && k != v);
            let labels = Labels {
                dood: own.map(|(k, v)| (k, v.to_string())).collect(),
                ..history.schedule().labels().clone()
            };
            if &labels != history.schedule().labels() {
                let _ = history.execute(Command::Board(BoardCommand::SetLabels(labels)));
            }
        }
        answer.is_none()
    }
}

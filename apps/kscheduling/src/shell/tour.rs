//! The guided tour through the sample schedule, and the guides that open in the browser.

use egui::{RichText, vec2};
use ksched_i18n::{t, tr};
use ksched_ui::{Tab, fonts, widgets};

use super::{Action, Shell, Split};

/// Each step has a title, a text and something to try, by this name; and the screen it is about.
const STEPS: [(&str, Option<Tab>); 9] = [
    ("welcome", None),
    ("breakdown", Some(Tab::Breakdown)),
    ("board", Some(Tab::Board)),
    ("days", Some(Tab::Board)),
    ("calendar", Some(Tab::Calendar)),
    ("dood", Some(Tab::Dood)),
    ("elements", Some(Tab::Elements)),
    ("reports", Some(Tab::Reports)),
    ("next", None),
];

impl Shell {
    pub(super) fn start_tour(&mut self) {
        if ksched_io::prefs::sample_schedule_path().is_none() {
            // The tour is about the sample, not about the user's own film.
            self.status = t!("sample.not_found");
            return;
        }
        self.perform(Action::OpenSample);
        self.set_split(Split::Off);
        self.tour = Some(0);
    }

    pub(super) fn tour_window(&mut self, ctx: &egui::Context) {
        let Some(at) = self.tour else { return };
        let (name, _) = STEPS[at];
        let t = self.tokens;
        let mut open = true;
        let mut go = None;
        let height = ctx.content_rect().height();
        egui::Window::new(t!("tour.title"))
            .open(&mut open)
            .collapsible(true)
            .resizable(false)
            // Beside the work, not over the middle of it. It can be dragged away.
            .default_pos(egui::pos2(24.0, height - 300.0))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                let title = RichText::new(tr(&format!("tour.{name}_title")));
                ui.label(title.family(fonts::semibold()).size(16.0));
                ui.add_space(4.0);
                ui.label(tr(&format!("tour.{name}_text")));
                ui.add_space(6.0);
                ui.label(RichText::new(tr(&format!("tour.{name}_try"))).color(t.accent_ink));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let step = t!("tour.step", number = at + 1, total = STEPS.len());
                    ui.label(RichText::new(step).color(t.text_dim));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let last = at + 1 == STEPS.len();
                        let next = if last {
                            t!("tour.done")
                        } else {
                            t!("tour.forward")
                        };
                        if widgets::primary_button(ui, &t, next).clicked() {
                            go = Some(at + 1);
                        }
                        let back = egui::Button::new(t!("tour.back")).min_size(vec2(60.0, 0.0));
                        if ui.add_enabled(at > 0, back).clicked() {
                            go = Some(at.saturating_sub(1));
                        }
                    });
                });
            });
        if let Some(to) = go {
            self.tour = (to < STEPS.len()).then_some(to);
            if let Some((_, Some(tab))) = self.tour.map(|n| STEPS[n]) {
                self.perform(Action::SwitchTab(tab));
            }
        }
        if !open {
            self.tour = None;
        }
    }

    pub(super) fn open_guide(&mut self, name: &str) {
        match ksched_io::prefs::guide_path(name) {
            Some(path) => {
                let url = ksched_io::prefs::file_url(&path);
                self.ctx.open_url(egui::OpenUrl::new_tab(url));
            }
            None => self.status = t!("help.not_found"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_its_words() {
        for (name, _) in STEPS {
            for part in ["title", "text", "try"] {
                let key = format!("tour.{name}_{part}");
                assert_ne!(tr(&key), key);
            }
        }
    }
}

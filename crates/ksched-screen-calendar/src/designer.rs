//! The Calendar Strip Designer: what a strip shows on the days of the Calendar.

use egui::{RichText, vec2};
use ksched_core::command::Command;
use ksched_core::design::{BarDesign, StripKind};
use ksched_core::{BoardCommand, History, Schedule};
use ksched_i18n::t;
use ksched_layout::{available_fields, default_calendar_strip, draw, resolve_calendar_strip};
use ksched_ui::strip_editor::{self, looks};
use ksched_ui::{Tokens, widgets};

use crate::month::strip_colors;

pub struct StripDesigner {
    design: BarDesign,
    cell: Option<(usize, usize)>,
}

impl StripDesigner {
    pub fn new(s: &Schedule) -> Self {
        let own = s.calendar_strip().cloned();
        StripDesigner {
            design: own.unwrap_or_else(|| default_calendar_strip(s)),
            cell: None,
        }
    }

    /// Shows the window. Returns `false` when it should close.
    pub fn show(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &mut History) -> bool {
        let mut open = true;
        let s = history.schedule();
        let usual = default_calendar_strip(s);
        let mut save = false;
        let screen = ctx.content_rect().size();
        egui::Window::new(t!("calendar_screen.designer_title"))
            .collapsible(false)
            .resizable(false)
            .fixed_size(vec2(
                (screen.x - 60.0).clamp(420.0, 860.0),
                (screen.y - 90.0).clamp(200.0, 560.0),
            ))
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let buttons = ui.spacing().interact_size.y + 16.0;
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .max_height((ui.available_height() - buttons).max(100.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            strip_editor::lines(ui, tokens, &mut self.design);
                            ui.add_space(10.0);
                            let (fill, _) = strip_colors(tokens);
                            let name = t!("designer.background");
                            looks::color(ui, &mut self.design.fill, fill, &name);
                            let button = egui::Button::new(t!("designer.usual_look"));
                            if ui.add_enabled(self.design != usual, button).clicked() {
                                self.design = usual.clone();
                                self.cell = None;
                            }
                        });
                        ui.add_space(6.0);
                        let fields = available_fields(StripKind::Strip, s);
                        strip_editor::show(ui, tokens, s, fields, &mut self.design, &mut self.cell);
                        ui.separator();
                        self.preview(ui, tokens, s);
                    });
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::primary_button(ui, tokens, t!("common.save_and_close")).clicked() {
                        (save, open) = (true, false);
                    }
                    if ui.button(t!("common.cancel")).clicked() {
                        open = false;
                    }
                });
            });
        if save {
            // The usual look is not kept as a design, so that it can get better with time.
            let new = (self.design != usual).then(|| self.design.clone());
            if history.schedule().calendar_strip() != new.as_ref() {
                let _ = history.execute(Command::Board(BoardCommand::SetCalendarStrip(new)));
            }
        }
        open
    }

    /// The first strips, as wide as a day usually is.
    fn preview(&self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        ui.label(RichText::new(t!("calendar_screen.preview")).color(tokens.text_dim));
        let mut ops = Vec::new();
        let (width, mut y) = (180.0, 0.0);
        for sheet in s.sheets().filter(|x| !x.is_omitted()).take(4) {
            let colors = strip_colors(tokens);
            let strip = resolve_calendar_strip(&self.design, sheet, s, None, colors);
            y += draw::strip(&mut ops, &strip, (0.0, y), width, 1.0);
        }
        let (rect, _) = ui.allocate_exact_size(vec2(width, y), egui::Sense::hover());
        ksched_ui::draw::paint(ui.painter(), rect.min, 1.0, &ops, None);
    }
}

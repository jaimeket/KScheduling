//! The Red Flags tab: every flag of the schedule in one table, with a filter.

use egui::{Frame, RichText};
use ksched_core::command::Command;
use ksched_core::{BoardCommand, BoardId, History, RedFlagId, RedFlagTypeId, SheetId, SubBoardId};
use ksched_engine::conflicts::red_flag_hits;
use ksched_i18n::t;
use ksched_ui::{Icon, Tokens, fonts, widgets};

use crate::{FlagsUi, FlyoutEvent, rgb};

#[derive(Default)]
pub struct RedFlagsScreen {
    dialogs: FlagsUi,
    find: String,
    kind: Option<RedFlagTypeId>,
    only_hits: bool,
}

impl RedFlagsScreen {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        current: Option<(BoardId, SubBoardId)>,
    ) -> Option<FlyoutEvent> {
        let mut event = None;
        egui::Panel::top(ui.id().with("flags-bar"))
            .frame(
                Frame::NONE
                    .fill(tokens.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 5)),
            )
            .show(ui, |ui| self.bar(ui, tokens, history));
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(12.0))
            .show(ui, |ui| event = self.table(ui, tokens, history, current));
        self.dialogs.show(ui.ctx(), history);
        event
    }

    fn bar(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &History) {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.find)
                    .hint_text(t!("flags_ui.filter_hint"))
                    .desired_width(220.0),
            );
            let types = history.schedule().red_flag_types();
            let label = self
                .kind
                .and_then(|k| types.iter().find(|x| x.id == k))
                .map_or_else(|| t!("flags_ui.all_types"), |k| k.name.clone());
            egui::ComboBox::from_id_salt("flag-type-filter")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.kind, None, t!("flags_ui.all_types"));
                    for k in types {
                        ui.selectable_value(&mut self.kind, Some(k.id), &k.name);
                    }
                });
            ui.checkbox(&mut self.only_hits, t!("flags_ui.only_hits"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::primary_button(ui, tokens, t!("flags_ui.new_flag")).clicked() {
                    self.dialogs.open_add(None, None);
                }
                if ui.button(t!("flags_ui.types_button")).clicked() {
                    self.dialogs.open_types();
                }
            });
        });
    }

    fn table(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        current: Option<(BoardId, SubBoardId)>,
    ) -> Option<FlyoutEvent> {
        let s = history.schedule();
        // Where each flag falls on a day its element works, on this Sub-Board.
        let hits: std::collections::HashMap<RedFlagId, (u32, SubBoardId, Option<SheetId>)> =
            current
                .map(|(board, sub)| {
                    red_flag_hits(s, board, sub)
                        .into_iter()
                        .map(|h| (h.flag, (h.day_number, h.sub, h.sheets.first().copied())))
                        .collect()
                })
                .unwrap_or_default();
        let needle = self.find.trim().to_lowercase();
        let mut flags: Vec<_> = s
            .red_flags()
            .filter(|f| self.kind.is_none_or(|k| k == f.kind))
            .filter(|f| !self.only_hits || hits.contains_key(&f.id))
            .filter(|f| {
                needle.is_empty()
                    || f.note.to_lowercase().contains(&needle)
                    || s.element(f.element)
                        .is_some_and(|e| e.name.to_lowercase().contains(&needle))
            })
            .cloned()
            .collect();
        flags.sort_by_key(|f| (f.date, f.element));
        if flags.is_empty() {
            ui.label(RichText::new(t!("flags_ui.no_flags")).color(tokens.text_dim));
            return None;
        }
        let mut event = None;
        let mut remove = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("red-flags")
                    .num_columns(6)
                    .striped(true)
                    .min_col_width(90.0)
                    .spacing([20.0, 7.0])
                    .show(ui, |ui| {
                        for head in [
                            t!("flags_ui.col_date"),
                            t!("flags_ui.col_element"),
                            t!("flags_ui.col_type"),
                            t!("flags_ui.col_note"),
                            t!("flags_ui.col_scheduled"),
                            String::new(),
                        ] {
                            ui.label(
                                RichText::new(head)
                                    .family(fonts::semibold())
                                    .color(tokens.text_dim),
                            );
                        }
                        ui.end_row();
                        for f in &flags {
                            ui.label(ksched_layout::format_date(f.date));
                            ui.label(s.element(f.element).map_or("", |e| e.name.as_str()));
                            let kind = s.red_flag_type(f.kind);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("●")
                                        .color(kind.map_or(tokens.text_dim, |k| rgb(k.color))),
                                );
                                ui.label(kind.map_or("", |k| k.name.as_str()));
                            });
                            ui.label(&f.note);
                            match hits.get(&f.id) {
                                Some((day, sub, Some(sheet))) => {
                                    let text = t!("flags_ui.works_that_day", number = day);
                                    if widgets::link_button(ui, tokens, true, &text)
                                        .on_hover_text(t!("flags_ui.show_strip"))
                                        .clicked()
                                    {
                                        event = Some(FlyoutEvent::Reveal {
                                            sub: *sub,
                                            sheet: *sheet,
                                        });
                                    }
                                }
                                _ => {
                                    ui.label(
                                        RichText::new(t!("flags_ui.not_working"))
                                            .color(tokens.text_dim),
                                    );
                                }
                            }
                            if widgets::icon_button(ui, Icon::Trash, &t!("common.remove")).clicked()
                            {
                                remove = Some(f.id);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(id) = remove {
            let _ = history.execute(Command::Board(BoardCommand::RemoveRedFlag(id)));
        }
        event
    }
}

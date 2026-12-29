//! The dialog to add, edit or delete an event.

use egui::{RichText, vec2};
use jiff::civil::Date;
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, ElementId, Event, EventId, EventKind, History, SubBoardId,
};
use ksched_i18n::t;
use ksched_ui::widgets::Named as _;

use crate::event_kind_name;

pub struct EventDialog {
    event: Event,
    is_new: bool,
    start: String,
    end: String,
    error: bool,
    search: String,
}

impl EventDialog {
    pub fn new(id: EventId, day: Date) -> Self {
        let event = Event {
            id,
            kind: EventKind::Travel,
            start: day,
            end: day,
            color: [0x7C, 0x8F, 0xB8],
            ..Default::default()
        };
        EventDialog {
            start: day.to_string(),
            end: day.to_string(),
            event,
            is_new: true,
            error: false,
            search: String::new(),
        }
    }

    /// The event is about this element.
    pub fn with_element(mut self, element: ElementId) -> Self {
        self.event.elements.push(element);
        self
    }

    pub fn editing(event: Event) -> Self {
        EventDialog {
            start: event.start.to_string(),
            end: event.end.to_string(),
            event,
            is_new: false,
            error: false,
            search: String::new(),
        }
    }

    #[cfg(test)]
    pub fn set_dates_for_test(&mut self, start: &str, end: &str) {
        self.start = start.into();
        self.end = end.into();
    }

    /// Shows the dialog. Returns `false` when it should close.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        history: &mut History,
        board: BoardId,
        sub: SubBoardId,
    ) -> bool {
        let mut done = None;
        egui::Window::new(t!("calendar_screen.edit_event"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(t!("calendar_screen.event_kind"));
                    for kind in EventKind::ALL {
                        ui.selectable_value(&mut self.event.kind, kind, event_kind_name(kind));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(t!("calendar_screen.event_name"));
                    ui.add(egui::TextEdit::singleline(&mut self.event.name).desired_width(220.0))
                        .named(t!("calendar_screen.event_name"));
                });
                ui.horizontal(|ui| {
                    ui.label(t!("calendar_screen.event_start"));
                    ui.add(egui::TextEdit::singleline(&mut self.start).desired_width(100.0))
                        .named(t!("calendar_screen.event_start"));
                    ui.label(t!("calendar_screen.event_end"));
                    ui.add(egui::TextEdit::singleline(&mut self.end).desired_width(100.0))
                        .named(t!("calendar_screen.event_end"));
                    ui.label(t!("calendar_screen.event_color"));
                    ui.color_edit_button_srgb(&mut self.event.color)
                        .named(t!("calendar_screen.event_color"));
                });
                if self.error {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        t!("calendar_screen.invalid_date"),
                    );
                }
                ui.separator();
                ui.label(t!("calendar_screen.event_elements"));
                self.elements(ui, history);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(t!("menu.save")).clicked() {
                        done = Some(true);
                    }
                    if !self.is_new && ui.button(t!("common.delete")).clicked() {
                        done = Some(false);
                    }
                    if ui.button(t!("common.cancel")).clicked() {
                        done = Some(false);
                        self.error = false;
                        self.is_new = true;
                        self.event.id = EventId::default();
                    }
                });
            });
        match done {
            None => true,
            Some(true) => !self.save(history, board, sub),
            Some(false) => {
                if self.event.id != EventId::default() && !self.is_new {
                    let id = self.event.id;
                    let _ = history.execute(Command::Board(BoardCommand::RemoveEvent {
                        board,
                        sub,
                        id,
                    }));
                }
                false
            }
        }
    }

    /// Returns true when saved (the dialog can close).
    fn save(&mut self, history: &mut History, board: BoardId, sub: SubBoardId) -> bool {
        let (Ok(start), Ok(end)) = (
            self.start.trim().parse::<Date>(),
            self.end.trim().parse::<Date>(),
        ) else {
            self.error = true;
            return false;
        };
        if end < start {
            self.error = true;
            return false;
        }
        let event = Event {
            start,
            end,
            ..self.event.clone()
        };
        let cmd = if self.is_new {
            BoardCommand::InsertEvent { board, sub, event }
        } else {
            BoardCommand::UpdateEvent { board, sub, event }
        };
        history.execute(Command::Board(cmd)).is_ok()
    }

    fn elements(&mut self, ui: &mut egui::Ui, history: &History) {
        let s = history.schedule();
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            for id in &self.event.elements {
                if let Some(e) = s.element(*id)
                    && ui.small_button(format!("{}  ×", e.name)).clicked()
                {
                    remove = Some(*id);
                }
            }
        });
        if let Some(id) = remove {
            self.event.elements.retain(|e| *e != id);
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text(t!("calendar_screen.event_search"))
                .desired_width(220.0),
        )
        .named(t!("calendar_screen.event_search"));
        let needle = self.search.trim().to_lowercase();
        let matches: Vec<(ElementId, String)> = s
            .bookable_elements()
            .filter(|e| {
                !self.event.elements.contains(&e.id)
                    && (needle.is_empty() || e.name.to_lowercase().contains(&needle))
            })
            .take(8)
            .map(|e| (e.id, e.name.clone()))
            .collect();
        if s.bookable_elements().next().is_none() {
            ui.label(RichText::new(t!("calendar_screen.event_no_elements")).weak());
        }
        for (id, name) in matches {
            if ui.add(egui::Button::new(name).frame(false)).clicked() {
                self.event.elements.push(id);
            }
        }
    }
}

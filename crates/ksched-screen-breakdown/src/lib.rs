//! The Breakdown screen (plan M2): a scene list on the left, the selected sheet on the right
//! with its 17 header fields (drag to reorder), Quick Add, and one panel per category.
//!
//! The screen never mutates the schedule directly: every edit is a [`Command`] run through the
//! [`History`].

mod fields;

use std::collections::{HashMap, HashSet};

use egui::{Frame, Id, RichText, TextEdit, vec2};
use ksched_core::command::Command;
use ksched_core::{
    BoardId, Category, CategoryId, ElementId, History, Item, Sheet, SheetId, SubBoardId, ops,
};
use ksched_i18n::{t, tr};
use ksched_screen_images::ImagesUi;
use ksched_ui::{Tokens, fonts};

pub use fields::{HeaderField, move_item};

/// Drag payloads, distinct so a header field cannot be dropped on a category panel.
struct HeaderDrag(usize);
struct PanelDrag(usize);

/// UI state of the screen. The document lives in the [`History`].
pub struct Breakdown {
    selected: Option<SheetId>,
    shown: Option<SheetId>,
    /// Edit buffers by field name; text is committed (one undo step) when a field loses focus.
    buffers: HashMap<&'static str, String>,
    /// Fields whose last committed text was rejected: they keep the text and show in red.
    invalid: HashSet<&'static str>,
    quick_add: String,
    quick_add_category: Option<CategoryId>,
    new_category: String,
    hide_empty: bool,
    header_order: Vec<HeaderField>,
    panel_order: Vec<CategoryId>,
    images: ImagesUi,
}

impl Default for Breakdown {
    fn default() -> Self {
        Breakdown {
            selected: None,
            shown: None,
            buffers: HashMap::new(),
            invalid: HashSet::new(),
            quick_add: String::new(),
            quick_add_category: None,
            new_category: String::new(),
            hide_empty: false,
            header_order: HeaderField::ALL.to_vec(),
            panel_order: Vec::new(),
            images: ImagesUi::default(),
        }
    }
}

/// The display name of a category: the translation for built-ins, the stored name otherwise.
pub fn category_name(c: &Category) -> String {
    match &c.builtin {
        Some(key) => tr(&format!("categories.{key}")),
        None => c.name.clone(),
    }
}

impl Breakdown {
    pub fn selected(&self) -> Option<SheetId> {
        self.selected
    }

    pub fn select(&mut self, id: Option<SheetId>) {
        self.selected = id;
    }

    pub fn header_order(&self) -> &[HeaderField] {
        &self.header_order
    }

    /// `placement`: the Board and Sub-Board a new sheet goes into (after the selected strip).
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        placement: Option<(BoardId, SubBoardId)>,
    ) {
        // Keep the selection valid after undo, delete or open.
        if self
            .selected
            .is_some_and(|id| history.schedule().sheet(id).is_none())
        {
            self.selected = None;
        }
        if self.selected.is_none() {
            self.selected = history.schedule().sheets().next().map(|s| s.id);
        }
        self.sync_panels(history);
        egui::Panel::left(ui.id().with("breakdown-scenes"))
            .default_size(280.0)
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(8.0))
            .show(ui, |ui| self.scene_list(ui, tokens, history, placement));
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(16.0))
            .show(ui, |ui| match self.selected {
                Some(id) => {
                    egui::ScrollArea::vertical()
                        .show(ui, |ui| self.sheet(ui, tokens, history, id, placement));
                }
                None => {
                    ui.label(
                        RichText::new(t!("breakdown_screen.no_selection")).color(tokens.text_dim),
                    );
                }
            });
    }

    /// Keeps `panel_order` equal to the schedule's categories: new ones go last.
    fn sync_panels(&mut self, history: &History) {
        let all: Vec<CategoryId> = history.schedule().categories().map(|c| c.id).collect();
        self.panel_order.retain(|id| all.contains(id));
        for id in all {
            if !self.panel_order.contains(&id) {
                self.panel_order.push(id);
            }
        }
    }

    fn scene_list(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        placement: Option<(BoardId, SubBoardId)>,
    ) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(t!("breakdown_screen.scene_list")).family(fonts::semibold()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t!("breakdown.new_sheet")).clicked() {
                    self.new_sheet(history, placement);
                }
            });
        });
        ui.separator();
        let rows: Vec<(SheetId, String)> = history
            .schedule()
            .sheets()
            .map(|s| (s.id, scene_label(s)))
            .collect();
        if rows.is_empty() {
            ui.label(RichText::new(t!("breakdown_screen.no_scenes")).color(tokens.text_dim));
            return;
        }
        egui::ScrollArea::vertical().show_rows(ui, 24.0, rows.len(), |ui, range| {
            for (id, label) in &rows[range] {
                let selected = self.selected == Some(*id);
                let resp = ui.add_sized(
                    vec2(ui.available_width(), 22.0),
                    egui::Button::selectable(selected, label),
                );
                if resp.clicked() {
                    self.selected = Some(*id);
                }
            }
        });
    }

    fn new_sheet(&mut self, history: &mut History, placement: Option<(BoardId, SubBoardId)>) {
        let number = history.schedule().sheets().count() + 1;
        let id = history.schedule_mut_for_ids().new_sheet_id();
        let sheet = Sheet {
            id,
            scene_number: number.to_string(),
            ..Default::default()
        };
        let command = self.placed(history.schedule(), sheet, placement, self.selected);
        if history.execute(command).is_ok() {
            self.selected = Some(id);
        }
    }

    /// Adds `sheet` after the strip of `after` in the active Sub-Board, or at the end of the
    /// Boneyards if there is no active one.
    fn placed(
        &self,
        s: &ksched_core::Schedule,
        sheet: Sheet,
        placement: Option<(BoardId, SubBoardId)>,
        after: Option<SheetId>,
    ) -> Command {
        if let Some((board, sub)) = placement
            && let Some(sb) = s.board(board).and_then(|b| b.sub_board(sub))
        {
            let anchor = after
                .map(Item::Strip)
                .filter(|i| sb.items.contains(i))
                .or(sb.items.last().copied());
            if let Ok(cmd) = ops::add_sheet(s, sheet.clone(), board, sub, anchor) {
                return cmd;
            }
        }
        Command::InsertSheet(sheet)
    }

    fn sheet(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        id: SheetId,
        placement: Option<(BoardId, SubBoardId)>,
    ) {
        let Some(sheet) = history.schedule().sheet(id).cloned() else {
            return;
        };
        if self.shown != Some(id) {
            self.shown = Some(id);
            self.invalid.clear();
        }
        let mut commands = Vec::new();

        self.toolbar(ui, history, id, &sheet, placement, &mut commands);
        ui.add_space(8.0);
        ui.label(
            RichText::new(t!("breakdown.scene_header"))
                .family(fonts::semibold())
                .size(16.0),
        );
        ui.add_space(4.0);
        self.header_fields(ui, tokens, &sheet, &mut commands);

        ui.add_space(12.0);
        self.quick_add_row(ui, tokens, history, id, &mut commands);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.hide_empty, t!("breakdown.hide_empty"));
            ui.add_space(16.0);
            ui.add(
                TextEdit::singleline(&mut self.new_category)
                    .hint_text(t!("breakdown_nav.new_category_hint"))
                    .desired_width(160.0),
            );
            if ui.button(t!("elements.add_category")).clicked()
                && !self.new_category.trim().is_empty()
            {
                let cat = Category {
                    id: history.schedule_mut_for_ids().new_category_id(),
                    name: self.new_category.trim().to_string(),
                    ..Default::default()
                };
                commands.push(Command::InsertCategory(cat));
                self.new_category.clear();
            }
        });
        ui.separator();
        self.category_panels(ui, tokens, history, &sheet, &mut commands);

        // One command is one undo step; several from the same frame group together.
        match commands.len() {
            0 => {}
            1 => {
                let _ = history.execute(commands.remove(0));
            }
            _ => {
                let _ = history.execute(Command::Compound(commands));
            }
        }

        // Pictures of the scene. They are added after the edits above, so a stale copy of the
        // sheet can never overwrite them.
        if history.schedule().sheet(id).is_some() {
            ui.add_space(12.0);
            ui.separator();
            ui.label(
                RichText::new(t!("images_ui.images"))
                    .family(fonts::semibold())
                    .color(tokens.accent),
            );
            self.images.gallery(
                ui,
                tokens,
                history,
                ksched_core::ops::ImageOwner::Sheet(id),
                90.0,
            );
        }
    }

    /// First/previous/next/last, merge, duplicate, delete.
    fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        history: &mut History,
        id: SheetId,
        sheet: &Sheet,
        placement: Option<(BoardId, SubBoardId)>,
        commands: &mut Vec<Command>,
    ) {
        let ids: Vec<SheetId> = history.schedule().sheets().map(|s| s.id).collect();
        let pos = ids.iter().position(|s| *s == id).unwrap_or(0);
        let last = ids.len().saturating_sub(1);
        ui.horizontal(|ui| {
            for (label, hint, target, enabled) in [
                (
                    t!("breakdown_nav.first"),
                    t!("breakdown.first_sheet"),
                    0,
                    pos > 0,
                ),
                (
                    t!("breakdown_nav.previous"),
                    t!("breakdown.previous_sheet"),
                    pos.saturating_sub(1),
                    pos > 0,
                ),
                (
                    t!("breakdown_nav.next"),
                    t!("breakdown.next_sheet"),
                    pos + 1,
                    pos < last,
                ),
                (
                    t!("breakdown_nav.last"),
                    t!("breakdown.last_sheet"),
                    last,
                    pos < last,
                ),
            ] {
                if ui
                    .add_enabled(enabled, egui::Button::new(label))
                    .on_hover_text(hint)
                    .clicked()
                {
                    self.selected = ids.get(target).copied();
                }
            }
            ui.add_space(16.0);
            let next = ids.get(pos + 1).copied();
            if ui
                .add_enabled(next.is_some(), egui::Button::new(t!("common.merge")))
                .on_hover_text(t!("breakdown_nav.merge_next"))
                .clicked()
                && let Some(next) = next
                && let Ok(cmd) = ops::merge_sheets(history.schedule(), id, next)
            {
                commands.push(cmd);
            }
            if ui.button(t!("breakdown_screen.duplicate_sheet")).clicked() {
                let mut copy = sheet.clone();
                copy.id = history.schedule_mut_for_ids().new_sheet_id();
                copy.scene_number = format!("{}A", sheet.scene_number);
                self.selected = Some(copy.id);
                commands.push(self.placed(history.schedule(), copy, placement, Some(id)));
            }
            if ui.button(t!("breakdown_screen.delete_sheet")).clicked() {
                self.selected = ids
                    .get(pos + 1)
                    .or(pos.checked_sub(1).and_then(|p| ids.get(p)))
                    .copied();
                commands.push(Command::RemoveSheet(id));
            }
        });
    }

    /// The header fields in the user's order; a handle on each row drags it.
    fn header_fields(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        sheet: &Sheet,
        commands: &mut Vec<Command>,
    ) {
        let order = self.header_order.clone();
        let mut moved = None;
        let mut updated = sheet.clone();
        let mut changed = false;
        for (i, field) in order.iter().copied().enumerate() {
            let (_, dropped) = ui.dnd_drop_zone::<HeaderDrag, _>(Frame::NONE, |ui| {
                ui.horizontal(|ui| {
                    ui.dnd_drag_source(
                        Id::new(("header-drag", field.key())),
                        HeaderDrag(i),
                        |ui| {
                            ui.label(RichText::new("≡").color(tokens.text_faint))
                                .on_hover_text(t!("breakdown_nav.drag_to_reorder"));
                        },
                    );
                    ui.add_sized(vec2(110.0, 20.0), egui::Label::new(field.label()));
                    if let Some(text) = self.field_editor(ui, tokens, field, &field.get(sheet)) {
                        match field.set(&mut updated, &text) {
                            Ok(()) => {
                                self.invalid.remove(field.key());
                                changed = true;
                            }
                            Err(_) => {
                                self.invalid.insert(field.key());
                            }
                        }
                    }
                    if self.invalid.contains(field.key()) {
                        ui.label(
                            RichText::new(t!("breakdown_nav.invalid_value")).color(tokens.danger),
                        );
                    }
                });
            });
            if let Some(from) = dropped {
                moved = Some((from.0, i));
            }
        }
        if let Some((from, to)) = moved {
            move_item(&mut self.header_order, from, to);
        }
        if changed {
            commands.push(Command::UpdateSheet(updated));
        }
    }

    /// A text box over a buffer. Returns the text when it was edited and the box lost focus.
    fn field_editor(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        field: HeaderField,
        current: &str,
    ) -> Option<String> {
        let key = field.key();
        let id = ui.make_persistent_id(("header-field", key));
        let focused = ui.memory(|m| m.has_focus(id));
        let rejected = self.invalid.contains(key);
        let buf = self.buffers.entry(key).or_default();
        if !focused && !rejected {
            *buf = current.to_string();
        }
        let color = if rejected { tokens.danger } else { tokens.text };
        let edit = if field.multiline() {
            TextEdit::multiline(buf)
                .desired_rows(2)
                .desired_width(360.0)
        } else {
            TextEdit::singleline(buf).desired_width(220.0)
        };
        let resp = ui.add(edit.id(id).text_color(color));
        (resp.lost_focus() && buf.trim() != current).then(|| buf.clone())
    }

    fn category_panels(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &History,
        sheet: &Sheet,
        commands: &mut Vec<Command>,
    ) {
        let order = self.panel_order.clone();
        let mut moved = None;
        for (i, cat_id) in order.iter().enumerate() {
            let Some(category) = history.schedule().category(*cat_id) else {
                continue;
            };
            let members: Vec<(ElementId, String)> = sheet
                .elements
                .iter()
                .filter_map(|e| history.schedule().element(*e))
                .filter(|e| e.category == category.id)
                .map(|e| {
                    let label = if e.board_id.is_empty() {
                        e.name.clone()
                    } else {
                        format!("{}  {}", e.board_id, e.name)
                    };
                    (e.id, label)
                })
                .collect();
            if members.is_empty() && self.hide_empty {
                continue;
            }
            let (_, dropped) = ui.dnd_drop_zone::<PanelDrag, _>(Frame::NONE, |ui| {
                ui.horizontal(|ui| {
                    ui.dnd_drag_source(
                        Id::new(("panel-drag", category.id.0)),
                        PanelDrag(i),
                        |ui| {
                            ui.label(RichText::new("≡").color(tokens.text_faint))
                                .on_hover_text(t!("breakdown_nav.drag_to_reorder"));
                        },
                    );
                    ui.label(RichText::new(category_name(category)).color(tokens.accent));
                });
                if members.is_empty() {
                    ui.label(
                        RichText::new(t!("breakdown_screen.empty_category"))
                            .color(tokens.text_faint),
                    );
                }
                for (element, label) in &members {
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        ui.label(label);
                        if ui
                            .small_button("✕")
                            .on_hover_text(t!("breakdown_screen.remove"))
                            .clicked()
                        {
                            commands.push(Command::DetachElement {
                                sheet: sheet.id,
                                element: *element,
                            });
                        }
                    });
                }
                ui.add_space(4.0);
            });
            if let Some(from) = dropped {
                moved = Some((from.0, i));
            }
        }
        if let Some((from, to)) = moved {
            move_item(&mut self.panel_order, from, to);
        }
    }

    fn quick_add_row(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        sheet: SheetId,
        commands: &mut Vec<Command>,
    ) {
        let schedule = history.schedule();
        let on_sheet: Vec<ElementId> = schedule
            .sheet(sheet)
            .map(|s| s.elements.clone())
            .unwrap_or_default();
        let categories: Vec<_> = schedule.categories().cloned().collect();
        if self
            .quick_add_category
            .is_none_or(|c| schedule.category(c).is_none())
        {
            self.quick_add_category = categories
                .iter()
                .find(|c| c.builtin.as_deref() == Some("cast_members"))
                .or(categories.first())
                .map(|c| c.id);
        }
        let current_name = self
            .quick_add_category
            .and_then(|c| schedule.category(c))
            .map(category_name)
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(t!("breakdown.quick_add"));
            let resp = ui.add(
                TextEdit::singleline(&mut self.quick_add)
                    .hint_text(t!("breakdown_screen.quick_add_hint"))
                    .desired_width(220.0),
            );
            ui.label(t!("breakdown_screen.in_category"));
            egui::ComboBox::from_id_salt("quick-add-category")
                .selected_text(current_name)
                .show_ui(ui, |ui| {
                    for c in &categories {
                        ui.selectable_value(
                            &mut self.quick_add_category,
                            Some(c.id),
                            category_name(c),
                        );
                    }
                });
            let go = ui.button(t!("breakdown.quick_add_new_element")).clicked()
                || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if go {
                let name = self.quick_add.trim().to_uppercase();
                if !name.is_empty() {
                    quick_add(
                        history,
                        sheet,
                        &on_sheet,
                        self.quick_add_category,
                        &name,
                        commands,
                    );
                    self.quick_add.clear();
                    resp.request_focus();
                }
            }
        });
        // Type-ahead: existing elements that match and are not on this sheet yet.
        let needle = self.quick_add.trim().to_lowercase();
        if !needle.is_empty() {
            let suggestions: Vec<_> = history
                .schedule()
                .elements()
                .filter(|e| !on_sheet.contains(&e.id) && e.name.to_lowercase().contains(&needle))
                .take(6)
                .map(|e| (e.id, e.name.clone()))
                .collect();
            for (element, name) in suggestions {
                if ui
                    .add(egui::Button::new(RichText::new(&name).color(tokens.text)).frame(false))
                    .clicked()
                {
                    if let Ok(cmd) = ops::attach_element(history.schedule(), sheet, element) {
                        commands.push(cmd);
                    }
                    self.quick_add.clear();
                }
            }
        }
    }
}

fn scene_label(s: &Sheet) -> String {
    let heading = [s.int_ext.as_str(), s.set.as_str()]
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let tod = if s.time_of_day.is_empty() {
        String::new()
    } else {
        format!(" - {}", s.time_of_day)
    };
    format!("{}  {heading}{tod}", s.scene_number)
}

/// Quick Add: reuse an existing element with this name (any category) or create one.
fn quick_add(
    history: &mut History,
    sheet: SheetId,
    on_sheet: &[ElementId],
    category: Option<CategoryId>,
    name: &str,
    commands: &mut Vec<Command>,
) {
    let existing = history
        .schedule()
        .elements()
        .find(|e| e.name.to_lowercase() == name.to_lowercase())
        .map(|e| e.id);
    let element = match (existing, category) {
        (Some(id), _) => {
            // An existing element brings the elements linked to it.
            if !on_sheet.contains(&id)
                && let Ok(cmd) = ops::attach_element(history.schedule(), sheet, id)
            {
                commands.push(cmd);
            }
            return;
        }
        (None, Some(category)) => {
            let Ok(element) =
                ops::new_element(history.schedule_mut_for_ids(), category, name, None)
            else {
                return;
            };
            let id = element.id;
            commands.push(Command::InsertElement(element));
            id
        }
        (None, None) => return,
    };
    if !on_sheet.contains(&element) {
        commands.push(Command::AttachElement {
            sheet,
            element,
            index: usize::MAX,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use ksched_core::Schedule;

    type State = (Breakdown, History, bool);

    fn harness(history: History) -> Harness<'static, State> {
        let tokens = Tokens::dark();
        let mut h = Harness::builder()
            .with_size(vec2(1400.0, 1000.0))
            .build_ui_state(
                move |ui, (screen, history, fonts_ready): &mut State| {
                    // Fonts take effect on the next frame, so draw nothing on the first.
                    if !*fonts_ready {
                        fonts::install(ui.ctx());
                        *fonts_ready = true;
                        return;
                    }
                    screen.ui(ui, &tokens, history, None)
                },
                (Breakdown::default(), history, false),
            );
        h.run();
        h
    }

    fn with_sheets(n: usize) -> History {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        for i in 0..n {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                scene_number: (i + 1).to_string(),
                set: format!("SET{}", i + 1),
                ..Default::default()
            }))
            .unwrap();
        }
        h
    }

    #[test]
    fn quick_add_creates_with_a_board_id_then_reuses() {
        let mut h = with_sheets(1);
        let sheet = h.schedule().sheets().next().unwrap().id;
        let cast = h.schedule().categories().next().map(|c| c.id);

        let mut cmds = Vec::new();
        quick_add(&mut h, sheet, &[], cast, "ANA", &mut cmds);
        assert_eq!(cmds.len(), 2, "create + attach");
        h.execute(Command::Compound(cmds)).unwrap();
        assert_eq!(h.schedule().elements().next().unwrap().board_id, "1");

        let on_sheet = h.schedule().sheet(sheet).unwrap().elements.clone();
        let mut again = Vec::new();
        quick_add(&mut h, sheet, &on_sheet, cast, "ana", &mut again);
        assert!(again.is_empty(), "already on the sheet: nothing to do");
        assert_eq!(h.schedule().elements().count(), 1);
    }

    #[test]
    fn quick_adding_an_element_brings_its_linked_elements() {
        let mut h = with_sheets(1);
        let sheet = h.schedule().sheets().next().unwrap().id;
        let cast = h.schedule().categories().next().map(|c| c.id);
        let mut first = Vec::new();
        quick_add(&mut h, sheet, &[], cast, "HERO", &mut first);
        quick_add(&mut h, sheet, &[], cast, "DOUBLE", &mut first);
        h.execute(Command::Compound(first)).unwrap();
        let (hero, double) = {
            let mut els = h.schedule().elements();
            (els.next().unwrap().id, els.next().unwrap().id)
        };
        h.execute(
            ops::add_link(
                h.schedule(),
                hero,
                ksched_core::ElementLink {
                    target: double,
                    scope: Default::default(),
                },
                false,
            )
            .unwrap(),
        )
        .unwrap();
        let other = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id: other,
            ..Default::default()
        }))
        .unwrap();
        let mut cmds = Vec::new();
        quick_add(&mut h, other, &[], cast, "hero", &mut cmds);
        h.execute(Command::Compound(cmds)).unwrap();
        assert_eq!(h.schedule().sheet(other).unwrap().elements, [hero, double]);
    }

    #[test]
    fn new_sheet_button_adds_and_selects_a_sheet() {
        let mut h = harness(History::new(Schedule::with_builtin_categories("T")));
        h.get_by_label("New Sheet").click();
        h.run();
        let (screen, history, _) = h.state();
        assert_eq!(history.schedule().sheets().count(), 1);
        assert!(screen.selected().is_some());
    }

    #[test]
    fn navigation_buttons_move_through_sheets() {
        let mut h = harness(with_sheets(3));
        let ids: Vec<_> = h.state().1.schedule().sheets().map(|s| s.id).collect();
        assert_eq!(h.state().0.selected(), Some(ids[0]));
        h.get_by_label(">|").click();
        h.run();
        assert_eq!(h.state().0.selected(), Some(ids[2]));
        h.get_by_label("<").click();
        h.run();
        assert_eq!(h.state().0.selected(), Some(ids[1]));
        h.get_by_label("|<").click();
        h.run();
        assert_eq!(h.state().0.selected(), Some(ids[0]));
    }

    #[test]
    fn merge_and_delete_buttons_edit_the_document() {
        let mut h = harness(with_sheets(3));
        h.get_by_label("Merge").click();
        h.run();
        assert_eq!(h.state().1.schedule().sheets().count(), 2);
        h.get_by_label("Delete Sheet").click();
        h.run();
        assert_eq!(h.state().1.schedule().sheets().count(), 1);
        assert!(
            h.state().0.selected().is_some(),
            "selection moved to a remaining sheet"
        );
        assert!(h.state_mut().1.undo());
        h.run();
        assert_eq!(h.state().1.schedule().sheets().count(), 2);
    }

    #[test]
    fn all_seventeen_header_fields_are_shown() {
        let mut h = harness(with_sheets(1));
        h.run();
        for field in HeaderField::ALL {
            h.get_by_label(&field.label());
        }
    }
}

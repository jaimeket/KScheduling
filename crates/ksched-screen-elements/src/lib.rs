//! The Elements screen: every category and element of the schedule in one place.
//!
//! The table changes names and Board IDs in place, and acts on the elements that are ticked. The rest
//! of an element, and a category, are edited in a dialog. Edits are commands run through the
//! [`History`]. Text boxes commit when they lose focus, so typing a name is one undo step.

mod category;
mod dialog;
mod table;

use ksched_ui::widgets::Named as _;
use std::collections::{BTreeSet, HashMap};

use egui::{Align2, DragAndDrop, Frame, Id, RichText, Sense, Stroke, TextEdit, vec2};
use ksched_core::command::{Command, CommandError};
use ksched_core::{BoardId, Category, CategoryId, ElementId, History, SubBoardId, ops};
use ksched_i18n::t;
use ksched_layout::category_name;
use ksched_screen_calendar::EventDialog;
use ksched_screen_flags::FlagsUi;
use ksched_screen_images::ImagesUi;
use ksched_ui::{Icon, Tokens, fonts, widgets};

use category::CategoryDialog;
use dialog::{ElementDialog, Tab};
use table::{Column, Figures};

/// The Board and Sub-Board the dates are about.
type Current = Option<(BoardId, SubBoardId)>;

/// Something to answer before it is done.
enum Question {
    /// Which of these to keep.
    Merge(Vec<ElementId>, ElementId),
    /// The values of their properties go.
    Move(Vec<ElementId>, CategoryId),
    DeleteElements(Vec<ElementId>),
    DeleteCategory(CategoryId),
}

pub struct Elements {
    category: Option<CategoryId>,
    /// The ticked elements.
    chosen: BTreeSet<ElementId>,
    /// A column other than the kept order, and whether from the greatest.
    sort: Option<(Column, bool)>,
    figures: Figures,
    renumber_start: u64,
    new_element: String,
    new_category: String,
    buffers: HashMap<Id, String>,
    flags_ui: FlagsUi,
    images: ImagesUi,
    dialog: Option<ElementDialog>,
    category_dialog: Option<CategoryDialog>,
    event: Option<EventDialog>,
    question: Option<Question>,
    /// The element to open after the table is drawn, and where.
    clicked: Option<(ElementId, Tab)>,
    /// The last change was refused, and why.
    refused: Option<CommandError>,
}

impl Default for Elements {
    fn default() -> Self {
        Elements {
            category: None,
            chosen: BTreeSet::new(),
            sort: None,
            figures: Figures::default(),
            renumber_start: 1,
            new_element: String::new(),
            new_category: String::new(),
            buffers: HashMap::new(),
            flags_ui: FlagsUi::default(),
            images: ImagesUi::default(),
            dialog: None,
            category_dialog: None,
            event: None,
            question: None,
            clicked: None,
            refused: None,
        }
    }
}

/// Why a change was refused, in words.
fn refusal(e: &CommandError) -> String {
    match e {
        CommandError::Duplicate => t!("elements_screen.name_taken"),
        other => other.to_string(),
    }
}

impl Elements {
    pub fn selected_category(&self) -> Option<CategoryId> {
        self.category
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        current: Current,
    ) {
        let s = history.schedule();
        if self.category.is_none_or(|c| s.category(c).is_none()) {
            self.category = s.categories().next().map(|c| c.id);
        }
        let category = self.category;
        let here = |e: &ElementId| s.element(*e).is_some_and(|e| Some(e.category) == category);
        self.chosen.retain(here);
        self.figures.refresh(history, current);
        let mut commands = Vec::new();
        egui::Panel::left("elements-categories")
            .default_size(240.0)
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(8.0))
            .show(ui, |ui| {
                self.category_list(ui, tokens, history, &mut commands);
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(12.0))
            .show(ui, |ui| {
                let category = self.category.and_then(|c| history.schedule().category(c));
                if let Some(category) = category.cloned() {
                    self.category_panel(ui, tokens, history, &category, &mut commands);
                }
            });
        match commands.len() {
            0 => {}
            1 => self.run(history, commands.remove(0)),
            _ => self.run(history, Command::Compound(commands)),
        }
        self.dialogs(ui.ctx(), tokens, history, current);
    }

    fn run(&mut self, history: &mut History, command: Command) {
        self.refused = history.execute(command).err();
    }

    fn select(&mut self, category: CategoryId) {
        self.category = Some(category);
        self.chosen.clear();
        self.sort = None;
        self.refused = None;
    }

    fn category_list(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        commands: &mut Vec<Command>,
    ) {
        widgets::caption(ui, tokens, &t!("elements_screen.categories"));
        let s = history.schedule();
        let mut counts: HashMap<CategoryId, usize> = HashMap::new();
        for e in s.elements() {
            *counts.entry(e.category).or_default() += 1;
        }
        let mut dropped = None;
        egui::ScrollArea::vertical()
            .id_salt("element-categories")
            .max_height(ui.available_height() - 62.0)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for c in s.all_categories() {
                    let count = counts.get(&c.id).unwrap_or(&0);
                    let label = format!("{}  ({count})", category_name(s, c.id));
                    let mut row =
                        widgets::list_row(ui, tokens, self.category == Some(c.id), &label);
                    if c.builtin.is_none() {
                        // The user's own can be put in another order.
                        row = row.interact(Sense::drag());
                        row.dnd_set_drag_payload(c.id);
                        dropped = drop_between(ui, tokens, row.rect, c.id).or(dropped);
                    }
                    if row.double_clicked() {
                        self.category_dialog = Some(CategoryDialog::new(c.clone()));
                    } else if row.clicked() {
                        self.select(c.id);
                    }
                }
            });
        if let Some((moved, target, after)) = dropped {
            let mut own = s.categories().filter(|c| c.builtin.is_none());
            let before = if after {
                own.by_ref().find(|c| c.id == target);
                own.next().map(|c| c.id)
            } else {
                Some(target)
            };
            if before != Some(moved)
                && let Ok(command) = ops::move_category(s, moved, before)
            {
                commands.push(command);
            }
        }
        ui.separator();
        let taken = ops::category_name_taken(s, &self.new_category, None);
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.new_category).desired_width(120.0))
                .named(t!("access.new_category"));
            if ui.button(t!("elements.add_category")).clicked()
                && let Ok(new) =
                    ops::new_category(history.schedule_mut_for_ids(), &self.new_category)
            {
                self.select(new.id);
                commands.push(Command::InsertCategory(new));
                self.new_category.clear();
            }
        });
        if taken {
            ui.colored_label(tokens.danger, t!("elements_screen.category_taken"));
        }
    }

    fn category_panel(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        cat: &Category,
        commands: &mut Vec<Command>,
    ) {
        let name = category_name(history.schedule(), cat.id);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t!("elements_screen.elements_in", category = name))
                    .family(fonts::semibold())
                    .size(18.0),
            );
            let name = t!("elements_screen.edit_category");
            if widgets::icon_button(ui, Icon::Edit, &name).clicked() {
                self.category_dialog = Some(CategoryDialog::new(cat.clone()));
            }
        });
        ui.add_space(4.0);
        let order = self.order(history.schedule(), cat);
        self.toolbar(ui, tokens, history, cat, &order, commands);
        if let Some(e) = &self.refused {
            ui.colored_label(tokens.danger, refusal(e));
        }
        ui.add_space(6.0);
        if order.is_empty() {
            ui.label(RichText::new(t!("elements_screen.no_elements")).color(tokens.text_dim));
            return;
        }
        self.table(ui, tokens, history, cat, &order, commands);
    }

    /// New elements, and what to do with the ticked ones.
    fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        cat: &Category,
        order: &[ElementId],
        commands: &mut Vec<Command>,
    ) {
        ui.horizontal_wrapped(|ui| {
            let entry = ui
                .add(
                    TextEdit::singleline(&mut self.new_element)
                        .hint_text(t!("elements_screen.new_element_hint"))
                        .desired_width(200.0),
                )
                .named(t!("elements_screen.new_element_hint"));
            let enter = entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(t!("common.add")).clicked() || enter)
                && !self.new_element.trim().is_empty()
            {
                let name = self.new_element.trim().to_uppercase();
                let s = history.schedule_mut_for_ids();
                if let Ok(element) = ops::new_element(s, cat.id, &name, None) {
                    commands.push(Command::InsertElement(element));
                    self.new_element.clear();
                }
            }
            ui.separator();
            let s = history.schedule();
            let chosen: Vec<ElementId> = order
                .iter()
                .copied()
                .filter(|e| self.chosen.contains(e))
                .collect();
            let any = !chosen.is_empty();
            if widgets::link_button(ui, tokens, any, &t!("elements_screen.lock")).clicked() {
                commands.push(ops::lock_elements(s, &chosen, true));
            }
            if widgets::link_button(ui, tokens, any, &t!("elements_screen.unlock")).clicked() {
                commands.push(ops::lock_elements(s, &chosen, false));
            }
            let two = chosen.len() > 1;
            if widgets::link_button(ui, tokens, two, &t!("elements_screen.merge")).clicked() {
                self.question = Some(Question::Merge(chosen.clone(), chosen[0]));
            }
            // A Location stays a Location.
            let movable = any && cat.header().is_none();
            widgets::link_menu(ui, tokens, movable, &t!("board_bar.move_to"), |ui| {
                if !movable {
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for c in s.categories().filter(|c| c.id != cat.id) {
                            if ui.button(category_name(s, c.id)).clicked() {
                                let has_values = |e: &ElementId| {
                                    s.element(*e).is_some_and(|e| !e.properties.is_empty())
                                };
                                if chosen.iter().any(has_values) {
                                    self.question = Some(Question::Move(chosen.clone(), c.id));
                                } else if let Ok(command) = ops::move_elements(s, &chosen, c.id) {
                                    commands.push(command);
                                }
                                ui.close();
                            }
                        }
                    });
            });
            if widgets::link_button(ui, tokens, any, &t!("elements_screen.delete")).clicked() {
                self.question = Some(Question::DeleteElements(chosen.clone()));
            }
            ui.separator();
            ui.add(egui::DragValue::new(&mut self.renumber_start).range(0..=100_000))
                .named(t!("elements_screen.renumber_from"))
                .on_hover_text(t!("elements_screen.renumber_from"));
            if widgets::link_button(ui, tokens, true, &t!("elements_screen.renumber"))
                .on_hover_text(t!("elements_screen.renumber_hint"))
                .clicked()
                && let Ok(command) = ops::renumber(s, cat.id, order, self.renumber_start)
            {
                commands.push(command);
            }
            ui.separator();
            self.sort_choice(ui, tokens, s, cat, order, commands);
        });
    }

    fn dialogs(
        &mut self,
        ctx: &egui::Context,
        tokens: &Tokens,
        history: &mut History,
        current: Current,
    ) {
        if let Some(mut dialog) = self.dialog.take() {
            let mut parts = dialog::Parts {
                tokens,
                current,
                images: &mut self.images,
                flags: &mut self.flags_ui,
                usage: self.figures.usage(dialog.element()),
            };
            match dialog.show(ctx, history, &mut parts) {
                dialog::Answer::Open => self.dialog = Some(dialog),
                dialog::Answer::Close => {}
                dialog::Answer::Delete => {
                    self.question = Some(Question::DeleteElements(vec![dialog.element()]));
                    self.dialog = Some(dialog);
                }
                dialog::Answer::AddEvent(day) => {
                    let id = history.schedule_mut_for_ids().new_event_id();
                    self.event = Some(EventDialog::new(id, day).with_element(dialog.element()));
                    self.dialog = Some(dialog);
                }
                dialog::Answer::EditEvent(event) => {
                    self.event = Some(EventDialog::editing(event));
                    self.dialog = Some(dialog);
                }
            }
        }
        if let Some(mut dialog) = self.category_dialog.take() {
            match dialog.show(ctx, tokens, history) {
                category::Answer::Open => self.category_dialog = Some(dialog),
                category::Answer::Close => {}
                category::Answer::Created(id) => self.select(id),
                category::Answer::Delete(id) => {
                    self.question = Some(Question::DeleteCategory(id));
                    self.category_dialog = Some(dialog);
                }
            }
        }
        if let (Some(mut event), Some((board, sub))) = (self.event.take(), current)
            && event.show(ctx, history, board, sub)
        {
            self.event = Some(event);
        }
        self.flags_ui.show(ctx, history);
        self.ask(ctx, tokens, history);
    }

    /// Asks the open question, and does it when the answer is yes.
    fn ask(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &mut History) {
        let Some(mut question) = self.question.take() else {
            return;
        };
        let s = history.schedule();
        let name = |e: &ElementId| s.element(*e).map_or("", |e| e.name.as_str()).to_string();
        let list = |ids: &[ElementId]| {
            let mut names: Vec<String> = ids.iter().take(8).map(name).collect();
            if ids.len() > names.len() {
                let more = ids.len() - names.len();
                names.push(t!("calendar.more_events", count = more));
            }
            names.join(", ")
        };
        let (title, main) = match &question {
            Question::Merge(..) => (t!("elements_screen.merge_title"), t!("common.merge")),
            Question::Move(..) => (t!("common.move_to"), t!("elements_screen.move_anyway")),
            Question::DeleteElements(_) => (t!("elements.delete_element"), t!("common.delete")),
            Question::DeleteCategory(_) => (t!("elements.delete_category"), t!("common.delete")),
        };
        let mut answer = None;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                match &mut question {
                    Question::Merge(ids, keep) => {
                        ui.label(t!("elements_screen.merge_keep"));
                        egui::ScrollArea::vertical()
                            .max_height(260.0)
                            .show(ui, |ui| {
                                for id in ids.iter() {
                                    ui.radio_value(keep, *id, name(id));
                                }
                            });
                        let text = RichText::new(t!("elements_screen.merge_help"));
                        ui.label(text.color(tokens.text_dim));
                    }
                    Question::Move(ids, to) => {
                        ui.label(list(ids));
                        let to = category_name(s, *to);
                        let text = t!("elements_screen.move_warning", category = to);
                        ui.colored_label(tokens.warning, text);
                    }
                    Question::DeleteElements(ids) => {
                        ui.label(list(ids));
                        let ids: &Vec<ElementId> = ids;
                        let on = |x: &&ksched_core::Sheet| ids.iter().any(|e| x.has(*e));
                        let scenes = s.sheets().filter(on).count();
                        let text = t!("elements_screen.delete_warning", count = scenes);
                        ui.colored_label(tokens.warning, text);
                    }
                    Question::DeleteCategory(id) => {
                        ui.label(category_name(s, *id));
                        let count = s.elements().filter(|e| e.category == *id).count();
                        let text = t!("elements_screen.delete_category_warning", count = count);
                        ui.colored_label(tokens.warning, text);
                    }
                }
                answer = widgets::dialog_buttons(ui, true, &main);
            });
        let command = match (answer, &question) {
            (None, _) => {
                self.question = Some(question);
                return;
            }
            (Some(false), _) => return,
            (_, Question::Merge(ids, keep)) => ops::merge_all(s, *keep, ids),
            (_, Question::Move(ids, to)) => ops::move_elements(s, ids, *to),
            (_, Question::DeleteElements(ids)) => {
                let remove = ids.iter().map(|id| Command::RemoveElement(*id));
                Ok(Command::Compound(remove.collect()))
            }
            (_, Question::DeleteCategory(id)) => ops::delete_category(s, *id),
        };
        match command {
            Ok(command) => self.run(history, command),
            Err(e) => self.refused = Some(e),
        }
        if matches!(question, Question::DeleteCategory(_)) {
            self.category_dialog = None;
        }
    }

    fn open(&mut self, history: &History, element: ElementId, tab: Tab, current: Current) {
        self.dialog = ElementDialog::new(history.schedule(), element, tab, current);
    }

    /// A text box over a buffer. Returns the text when it was edited and the box lost focus.
    fn text(
        &mut self,
        ui: &mut egui::Ui,
        id: Id,
        name: String,
        current: &str,
        width: f32,
    ) -> Option<String> {
        let focused = ui.memory(|m| m.has_focus(id));
        let buf = self.buffers.entry(id).or_default();
        if !focused {
            *buf = current.to_string();
        }
        // In a table a text box is otherwise squeezed to what the column had last frame.
        let resp = ui
            .add_sized(
                vec2(width, 20.0),
                TextEdit::singleline(buf).id(id).desired_width(width),
            )
            .named(name);
        (resp.lost_focus() && buf.trim() != current).then(|| buf.clone())
    }
}

/// Follows something dragged over this row of a list. Returns what was dropped, the row, and whether
/// it goes after it.
fn drop_between<T: Copy + PartialEq + Send + Sync + 'static>(
    ui: &egui::Ui,
    tokens: &Tokens,
    row: egui::Rect,
    id: T,
) -> Option<(T, T, bool)> {
    let moved = *DragAndDrop::payload::<T>(ui.ctx())?;
    let pointer = ui.input(|i| i.pointer.interact_pos())?;
    if !row.contains(pointer) || !ui.clip_rect().contains(pointer) {
        return None;
    }
    let after = pointer.y > row.center().y;
    let y = if after { row.bottom() } else { row.top() };
    ui.painter()
        .hline(row.x_range(), y, Stroke::new(3.0, tokens.accent_ink));
    let released = ui.input(|i| i.pointer.any_released());
    (released && moved != id).then_some((moved, id, after))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use ksched_core::{Element, Schedule};

    type State = (Elements, History, bool);

    fn harness(history: History) -> Harness<'static, State> {
        let tokens = Tokens::dark();
        let mut h = Harness::builder()
            .with_size(vec2(1400.0, 1000.0))
            .build_ui_state(
                move |ui, (screen, history, ready): &mut State| {
                    if !*ready {
                        fonts::install(ui.ctx());
                        *ready = true;
                        return;
                    }
                    let b = &history.schedule().boards()[0];
                    let current = Some((b.id, b.sub_boards[0].id));
                    screen.ui(ui, &tokens, history, current)
                },
                (Elements::default(), history, false),
            );
        h.run();
        h
    }

    fn with_cast(names: &[&str]) -> History {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let cast = h.schedule().categories().next().unwrap().id;
        for n in names {
            let e = ops::new_element(h.schedule_mut_for_ids(), cast, n, None).unwrap();
            h.execute(Command::InsertElement(e)).unwrap();
        }
        h
    }

    #[test]
    fn lists_the_first_category_and_its_elements() {
        let h = harness(with_cast(&["ANA", "BEN"]));
        h.get_by_label("Cast Members  (2)");
        assert!(h.state().0.selected_category().is_some());
        h.get_by_label("Elements in Cast Members");
    }

    #[test]
    fn renumber_follows_the_sort_order_and_is_one_undo_step() {
        let mut h = harness(with_cast(&["ZED", "ANA", "MIA"]));
        h.get_by_label("Name").click();
        h.run();
        h.get_by_label("RENUMBER").click();
        h.run();
        let ids: Vec<(String, String)> = {
            let mut v: Vec<_> = h
                .state()
                .1
                .schedule()
                .elements()
                .map(|e| (e.name.clone(), e.board_id.clone()))
                .collect();
            v.sort();
            v
        };
        assert_eq!(
            ids,
            [
                ("ANA".into(), "1".into()),
                ("MIA".into(), "2".into()),
                ("ZED".into(), "3".into())
            ]
        );
        assert!(h.state_mut().1.undo());
        let before: Vec<_> = h
            .state()
            .1
            .schedule()
            .elements()
            .map(|e| e.board_id.clone())
            .collect();
        assert_eq!(
            before,
            ["1", "2", "3"],
            "undo restored the creation order IDs (Z=1 A=2 M=3 by id)"
        );
    }

    #[test]
    fn locations_are_listed_and_a_name_already_taken_is_refused_with_a_reason() {
        let mut history = with_cast(&[]);
        for location in ["Stage 1", "Stage 2", "Stage 1"] {
            let id = history.schedule_mut_for_ids().new_sheet_id();
            history
                .execute(Command::InsertSheet(ksched_core::Sheet {
                    id,
                    location: location.into(),
                    ..Default::default()
                }))
                .unwrap();
        }
        let s = history.schedule();
        let category = s
            .header_category(ksched_core::HeaderKey::Location)
            .unwrap()
            .id;
        let first = s.elements().find(|e| e.name == "Stage 1").unwrap().id;
        let mut h = harness(history);
        h.state_mut().0.category = Some(category);
        h.run();
        h.get_by_label("Location  (2)");
        h.get_by_label("Elements in Location");

        let rename = |h: &mut Harness<State>, from: &str, to: &str| {
            let mut e = h.state().1.schedule().element(first).unwrap().clone();
            assert_eq!(e.name, from);
            e.name = to.into();
            let id = Id::new(("el-name", first.0));
            h.ctx.memory_mut(|m| m.request_focus(id));
            h.run();
            h.state_mut().0.buffers.insert(id, to.into());
            h.key_press(egui::Key::Enter);
            h.run();
        };
        rename(&mut h, "Stage 1", "stage 2");
        h.get_by_label_contains("already in use");
        // The dialog stays open and says so too.
        open(&mut h, first, Tab::Details);
        let dialog = |h: &mut Harness<State>, name: &str| {
            h.state_mut()
                .0
                .dialog
                .as_mut()
                .unwrap()
                .rename_for_test(name);
            h.run_steps(2);
        };
        dialog(&mut h, "STAGE 2");
        click(&mut h, "Save & Close");
        assert!(h.state().0.dialog.is_some());
        click(&mut h, "Cancel");
        rename(&mut h, "Stage 1", "Studio");
        assert!(h.query_by_label_contains("already in use").is_none());
        let sheets = h.state().1.schedule().sheets();
        let names: Vec<&str> = sheets.map(|s| s.location.as_str()).collect();
        assert_eq!(names, ["Studio", "Stage 2", "Studio"], "on every sheet");
    }

    #[test]
    fn adding_and_deleting_a_user_category() {
        let mut h = harness(with_cast(&[]));
        h.state_mut().0.new_category = "Drones".into();
        h.run();
        h.get_by_label("+ Category").click();
        h.run();
        assert_eq!(h.state().1.schedule().categories().count(), 25);
        h.get_by_label("Edit Category").click();
        h.run_steps(3);
        h.get_by_label("Duplicate Category").click();
        h.run_steps(3);
        let names = |h: &Harness<'_, State>| {
            let all = h.state().1.schedule().categories().skip(24);
            all.map(|c| c.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(&h), ["Drones", "Drones copy"]);
        h.get_by_label("Edit Category").click();
        h.run_steps(3);
        h.get_by_label("Delete Category").click();
        h.run_steps(3);
        assert_eq!(names(&h).len(), 2, "asked first");
        h.get_by_label("Delete").click();
        h.run_steps(3);
        assert_eq!(names(&h), ["Drones"]);
        // A name that is taken is not added.
        h.state_mut().0.new_category = "drones".into();
        h.run_steps(2);
        h.get_by_label("There is already a category with this name.");
        h.get_by_label("+ Category").click();
        h.run_steps(3);
        assert_eq!(names(&h), ["Drones"]);
    }

    #[test]
    fn linking_an_element_adds_it_to_the_sheets_that_have_the_main_one() {
        let mut history = with_cast(&["HERO", "DOUBLE"]);
        let ids: Vec<ElementId> = history.schedule().elements().map(|e| e.id).collect();
        let sheet = history.schedule_mut_for_ids().new_sheet_id();
        history
            .execute(Command::InsertSheet(ksched_core::Sheet {
                id: sheet,
                elements: vec![ids[0].into()],
                ..Default::default()
            }))
            .unwrap();
        let mut h = harness(history);
        open(&mut h, ids[0], Tab::Links);
        h.state_mut().0.dialog.as_mut().unwrap().link_target = Some(ids[1]);
        h.run_steps(3);
        h.get_by_label("Add link").click();
        h.run_steps(3);
        assert_eq!(
            h.state().1.schedule().element(ids[0]).unwrap().links.len(),
            1
        );
        assert_eq!(
            h.state().1.schedule().sheet(sheet).unwrap().elements,
            [ids[0].into(), ids[1].into()]
        );
        h.get_by_label("DOUBLE  (all episodes)");
        assert!(h.state_mut().1.undo(), "one step");
        assert!(
            h.state()
                .1
                .schedule()
                .element(ids[0])
                .unwrap()
                .links
                .is_empty()
        );
        assert_eq!(
            h.state().1.schedule().sheet(sheet).unwrap().elements,
            [ids[0].into()]
        );
    }

    #[test]
    fn the_element_editor_lists_red_flags() {
        let mut history = with_cast(&["ANA"]);
        let ana = history.schedule().elements().next().unwrap().id;
        let kind = history.schedule().red_flag_types()[1].id;
        let id = history.schedule_mut_for_ids().new_red_flag_id();
        history
            .execute(Command::Board(ksched_core::BoardCommand::InsertRedFlag(
                ksched_core::RedFlag {
                    id,
                    element: ana,
                    date: jiff::civil::date(2026, 11, 2),
                    kind,
                    note: "wedding".into(),
                },
            )))
            .unwrap();
        let mut h = harness(history);
        open(&mut h, ana, Tab::Flags);
        h.get_by_label("2026-11-02");
        h.get_by_label("Add red flag...").click();
        h.run_steps(3);
        assert!(h.state().0.flags_ui.is_open());
    }

    fn open(h: &mut Harness<'_, State>, element: ElementId, tab: Tab) {
        let (screen, history, _) = h.state_mut();
        let b = &history.schedule().boards()[0];
        let current = Some((b.id, b.sub_boards[0].id));
        screen.open(history, element, tab, current);
        h.run_steps(3);
    }

    fn click(h: &mut Harness<'_, State>, label: &str) {
        h.get_by_label(label).click();
        h.run_steps(3);
    }

    fn elements(h: &Harness<'_, State>) -> Vec<Element> {
        h.state().1.schedule().elements().cloned().collect()
    }

    #[test]
    fn ticked_elements_are_locked_merged_moved_and_deleted_together() {
        let mut h = harness(with_cast(&["ANA", "ANNA", "BEN"]));
        click(&mut h, "ANA");
        click(&mut h, "ANNA");
        click(&mut h, "LOCK IDS");
        let locked: Vec<bool> = elements(&h).iter().map(|e| e.id_locked).collect();
        assert_eq!(locked, [true, true, false]);
        click(&mut h, "MERGE");
        h.get_by_label("Which one stays?");
        click(&mut h, "Merge");
        let names: Vec<String> = elements(&h).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["ANA", "BEN"]);
        assert!(h.state_mut().1.undo(), "one step");
        assert_eq!(elements(&h).len(), 3);
        // Moving asks only when something would be lost.
        let mut ben = elements(&h)[2].clone();
        ben.properties.insert("Agent".into(), "X".into());
        let (id, cast) = (ben.id, ben.category);
        h.state_mut()
            .1
            .execute(Command::UpdateElement(ben))
            .unwrap();
        h.state_mut().0.chosen = [id].into();
        h.run_steps(2);
        click(&mut h, "MOVE TO");
        h.get_all_by_label("Props").last().unwrap().click();
        h.run_steps(3);
        assert_eq!(h.state().1.schedule().element(id).unwrap().category, cast);
        click(&mut h, "Move anyway");
        assert_ne!(h.state().1.schedule().element(id).unwrap().category, cast);
        click(&mut h, "ANA");
        click(&mut h, "DELETE");
        assert_eq!(elements(&h).len(), 3);
        click(&mut h, "Delete");
        assert_eq!(elements(&h).len(), 2);
    }

    #[test]
    fn a_custom_order_starts_from_what_is_shown_and_is_dragged() {
        let mut h = harness(with_cast(&["ZED", "ANA", "MIA"]));
        click(&mut h, "Name");
        click(&mut h, "Custom");
        let order = |h: &Harness<'_, State>| {
            let s = h.state().1.schedule();
            let cast = s.categories().next().unwrap().id;
            let list = ops::elements_in_order(s, cast);
            list.iter().map(|e| e.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(order(&h), ["ANA", "MIA", "ZED"]);
        let row = |h: &Harness<'_, State>, name: &str| h.get_by_label(name).rect().center();
        let to = row(&h, "ANA");
        let grips = h.get_all_by_label("Drag to move");
        let from = grips.last().unwrap().rect().center();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        h.event(egui::Event::PointerMoved(from));
        h.run_steps(2);
        h.event(button(from, true));
        h.run_steps(2);
        let to = to - vec2(0.0, 4.0);
        for at in [from + (to - from) * 0.5, to] {
            h.event(egui::Event::PointerMoved(at));
            h.run_steps(2);
        }
        h.event(button(to, false));
        h.run_steps(3);
        assert_eq!(order(&h), ["ZED", "ANA", "MIA"]);
    }

    #[test]
    fn the_dialog_saves_its_own_fields_and_keeps_what_changed_meanwhile() {
        let mut h = harness(with_cast(&["ANA", "BEN"]));
        let ana = elements(&h)[0].clone();
        open(&mut h, ana.id, Tab::Details);
        let mut noted = ana.clone();
        noted.image_notes.insert("x".into(), "kept".into());
        h.state_mut()
            .1
            .execute(Command::UpdateElement(noted))
            .unwrap();
        h.state_mut()
            .0
            .dialog
            .as_mut()
            .unwrap()
            .rename_for_test("ANABEL");
        h.run_steps(2);
        click(&mut h, "Save & Close");
        assert!(h.state().0.dialog.is_none());
        let now = h.state().1.schedule().element(ana.id).unwrap();
        assert_eq!((now.name.as_str(), now.image_notes.len()), ("ANABEL", 1));
    }

    #[test]
    fn an_event_is_made_from_an_element() {
        let mut h = harness(with_cast(&["ANA"]));
        let ana = elements(&h)[0].id;
        open(&mut h, ana, Tab::Days);
        click(&mut h, "ADD EVENT");
        click(&mut h, "Save");
        let sub = &h.state().1.schedule().boards()[0].sub_boards[0];
        let events: Vec<_> = sub.events.values().map(|e| e.elements.clone()).collect();
        assert_eq!(events, [vec![ana]]);
    }

    #[test]
    fn sorting_puts_numeric_ids_before_others() {
        let mut h = with_cast(&["A", "B", "C"]);
        let cast = h.schedule().categories().next().unwrap().id;
        let ids: Vec<_> = h.schedule().elements().map(|e| e.id).collect();
        let mut b = h.schedule().element(ids[0]).unwrap().clone();
        b.board_id = "1A".into();
        h.execute(Command::UpdateElement(b)).unwrap();
        let order: Vec<_> = ops::elements_in_order(h.schedule(), cast)
            .iter()
            .map(|e| e.board_id.clone())
            .collect();
        assert_eq!(order, ["2", "3", "1A"]);
    }
}

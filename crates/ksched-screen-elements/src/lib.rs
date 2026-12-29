//! The Elements screen (plan M2): every category and element of the schedule in one place.
//!
//! Edits are commands run through the [`History`]. Text boxes commit when they lose focus, so
//! typing a name is one undo step.

use std::collections::HashMap;

use egui::{Frame, Id, RichText, TextEdit, vec2};
use ksched_core::command::{Command, CommandError};
use ksched_core::{
    Category, CategoryId, Element, ElementId, ElementLink, ElementSort, EpisodeScope, History, ops,
};
use ksched_i18n::{t, tr};
use ksched_screen_flags::FlagsUi;
use ksched_screen_images::ImagesUi;
use ksched_ui::{Tokens, fonts};

pub struct Elements {
    category: Option<CategoryId>,
    element: Option<ElementId>,
    renumber_start: u64,
    new_element: String,
    new_category: String,
    new_property: String,
    buffers: HashMap<Id, String>,
    flags_ui: FlagsUi,
    images: ImagesUi,
    link_target: Option<ElementId>,
    link_scope: String,
    link_retroactive: bool,
    /// The last change was refused, and why.
    refused: Option<CommandError>,
}

impl Default for Elements {
    fn default() -> Self {
        Elements {
            category: None,
            element: None,
            renumber_start: 1,
            new_element: String::new(),
            new_category: String::new(),
            new_property: String::new(),
            buffers: HashMap::new(),
            flags_ui: FlagsUi::default(),
            images: ImagesUi::default(),
            link_target: None,
            link_scope: String::new(),
            link_retroactive: true,
            refused: None,
        }
    }
}

fn category_name(c: &Category) -> String {
    match &c.builtin {
        Some(key) => tr(&format!("categories.{key}")),
        None => c.name.clone(),
    }
}

impl Elements {
    pub fn selected_category(&self) -> Option<CategoryId> {
        self.category
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        let valid =
            |id: Option<CategoryId>| id.is_some_and(|c| history.schedule().category(c).is_some());
        if !valid(self.category) {
            self.category = history.schedule().categories().next().map(|c| c.id);
        }
        let mut commands = Vec::new();
        egui::Panel::left("elements-categories")
            .default_size(240.0)
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(8.0))
            .show(ui, |ui| {
                self.category_list(ui, tokens, history, &mut commands)
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(16.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(cat) = self
                        .category
                        .and_then(|c| history.schedule().category(c))
                        .cloned()
                    {
                        self.category_panel(ui, tokens, history, &cat, &mut commands);
                    }
                });
            });
        self.flags_ui.show(ui.ctx(), history);
        let command = match commands.len() {
            0 => return,
            1 => commands.remove(0),
            _ => Command::Compound(commands),
        };
        self.refused = history.execute(command).err();
    }

    fn category_list(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        commands: &mut Vec<Command>,
    ) {
        ksched_ui::widgets::caption(ui, tokens, &t!("elements_screen.categories"));
        let mut counts: HashMap<CategoryId, usize> = HashMap::new();
        for e in history.schedule().elements() {
            *counts.entry(e.category).or_default() += 1;
        }
        let rows: Vec<(CategoryId, String)> = history
            .schedule()
            .all_categories()
            .map(|c| {
                (
                    c.id,
                    format!(
                        "{}  ({})",
                        category_name(c),
                        counts.get(&c.id).unwrap_or(&0)
                    ),
                )
            })
            .collect();
        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 40.0)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (id, label) in rows {
                    let selected = self.category == Some(id);
                    if ksched_ui::widgets::list_row(ui, tokens, selected, &label).clicked() {
                        self.category = Some(id);
                        self.element = None;
                        self.refused = None;
                    }
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.new_category).desired_width(120.0));
            if ui.button(t!("elements.add_category")).clicked()
                && !self.new_category.trim().is_empty()
            {
                let id = history.schedule_mut_for_ids().new_category_id();
                commands.push(Command::InsertCategory(Category {
                    id,
                    name: self.new_category.trim().to_string(),
                    ..Default::default()
                }));
                self.category = Some(id);
                self.new_category.clear();
            }
        });
    }

    fn category_panel(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        cat: &Category,
        commands: &mut Vec<Command>,
    ) {
        ui.label(
            RichText::new(category_name(cat))
                .family(fonts::semibold())
                .size(18.0),
        );
        let mut updated = cat.clone();
        if cat.builtin.is_some() {
            ui.label(RichText::new(t!("elements_screen.built_in_note")).color(tokens.text_dim));
        } else {
            ui.horizontal(|ui| {
                if let Some(name) = self.text(ui, Id::new(("cat-name", cat.id.0)), &cat.name, 200.0)
                    && !name.trim().is_empty()
                {
                    updated.name = name.trim().to_string();
                }
                if ui.button(t!("elements.delete_category")).clicked()
                    && let Ok(cmd) = ops::delete_category(history.schedule(), cat.id)
                {
                    commands.push(cmd);
                }
            });
        }

        ui.add_space(6.0);
        // A sheet has one of each header element, with no quantity.
        let header = cat.header().is_some();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            if !header {
                ui.checkbox(
                    &mut updated.use_in_daily_quantity,
                    t!("elements.use_in_daily_quantity"),
                );
            }
            for (value, name) in [
                (
                    &mut updated.auto_board_id,
                    t!("elements.automatic_board_id"),
                ),
                (
                    &mut updated.exclude_from_board,
                    t!("elements.exclude_from_board"),
                ),
                (
                    &mut updated.allow_drop_pickup,
                    t!("elements.allow_drop_pickup"),
                ),
            ] {
                ui.checkbox(value, name);
            }
        });
        ui.horizontal(|ui| {
            ui.label(t!("elements.min_days_between_drop_pickup"));
            ui.add(egui::DragValue::new(&mut updated.min_days_drop_pickup).range(0..=365));
            ui.add_space(12.0);
            if ui.button(t!("flags_ui.types_button")).clicked() {
                self.flags_ui.open_types();
            }
        });

        ui.add_space(8.0);
        ui.label(RichText::new(t!("elements.element_properties")).family(fonts::semibold()));
        let mut remove = None;
        for (i, name) in cat.property_schema.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(name);
                if ksched_ui::widgets::icon_button(ui, ksched_ui::Icon::Close, &t!("common.remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            updated.property_schema.remove(i);
        }
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.new_property)
                    .hint_text(t!("elements_screen.new_property_hint"))
                    .desired_width(180.0),
            );
            let name = self.new_property.trim().to_string();
            if ui.button(t!("common.add")).clicked()
                && !name.is_empty()
                && !updated.property_schema.contains(&name)
            {
                updated.property_schema.push(name);
                self.new_property.clear();
            }
        });
        if &updated != cat {
            commands.push(Command::UpdateCategory(updated));
        }

        ui.add_space(12.0);
        ui.separator();
        self.element_table(ui, tokens, history, cat, commands);
    }

    fn element_table(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        cat: &Category,
        commands: &mut Vec<Command>,
    ) {
        ui.label(
            RichText::new(t!(
                "elements_screen.elements_in",
                category = category_name(cat)
            ))
            .family(fonts::semibold())
            .size(16.0),
        );
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.new_element)
                    .hint_text(t!("elements_screen.new_element_hint"))
                    .desired_width(200.0),
            );
            if ui.button(t!("common.add")).clicked() && !self.new_element.trim().is_empty() {
                let name = self.new_element.trim().to_uppercase();
                if let Ok(element) =
                    ops::new_element(history.schedule_mut_for_ids(), cat.id, &name, None)
                {
                    self.element = Some(element.id);
                    commands.push(Command::InsertElement(element));
                    self.new_element.clear();
                }
            }
            ui.add_space(16.0);
            let mut sort = cat.sort;
            let (id, name) = (
                t!("elements_screen.sort_by_id"),
                t!("elements_screen.sort_by_name"),
            );
            ui.selectable_value(&mut sort, ElementSort::BoardId, id);
            ui.selectable_value(&mut sort, ElementSort::Name, name);
            if sort != cat.sort {
                commands.push(Command::UpdateCategory(Category {
                    sort,
                    ..cat.clone()
                }));
            }
        });
        if let Some(e) = &self.refused {
            let text = match e {
                CommandError::Duplicate => t!("elements_screen.name_taken"),
                other => other.to_string(),
            };
            ui.colored_label(tokens.danger, text);
        }
        ui.horizontal(|ui| {
            ui.label(t!("elements_screen.renumber_from"));
            ui.add(egui::DragValue::new(&mut self.renumber_start).range(0..=100_000));
            if ui.button(t!("elements.renumber_id")).clicked() {
                let order: Vec<ElementId> = ops::elements_in_order(history.schedule(), cat.id)
                    .iter()
                    .map(|e| e.id)
                    .collect();
                if let Ok(cmd) =
                    ops::renumber(history.schedule(), cat.id, &order, self.renumber_start)
                {
                    commands.push(cmd);
                }
            }
        });
        ui.add_space(6.0);

        let list: Vec<Element> = ops::elements_in_order(history.schedule(), cat.id)
            .into_iter()
            .cloned()
            .collect();
        if list.is_empty() {
            ui.label(RichText::new(t!("elements_screen.no_elements")).color(tokens.text_dim));
            return;
        }
        let mut used: HashMap<ElementId, usize> = HashMap::new();
        for sheet in history.schedule().sheets() {
            for e in sheet.all_element_ids() {
                *used.entry(e).or_default() += 1;
            }
        }
        let others: Vec<Category> = history
            .schedule()
            .categories()
            .filter(|c| c.id != cat.id)
            .cloned()
            .collect();
        // A Location stays a Location.
        let can_move = cat.header().is_none();

        egui::Grid::new("element-table")
            .striped(true)
            .num_columns(7)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                for head in [
                    t!("elements.board_id"),
                    t!("elements.lock_ids"),
                    t!("common.name"),
                    t!("elements_screen.used_in_scenes"),
                    t!("common.move_to"),
                    t!("elements_screen.merge_into"),
                    String::new(),
                ] {
                    ui.label(RichText::new(head).color(tokens.text_dim));
                }
                ui.end_row();
                for e in &list {
                    let mut updated = e.clone();
                    if let Some(v) = self.text(ui, Id::new(("el-id", e.id.0)), &e.board_id, 60.0) {
                        updated.board_id = v.trim().to_string();
                    }
                    ui.checkbox(&mut updated.id_locked, "");
                    let name_resp = self.text(ui, Id::new(("el-name", e.id.0)), &e.name, 220.0);
                    if let Some(v) = name_resp
                        && !v.trim().is_empty()
                    {
                        updated.name = v.trim().to_string();
                    }
                    if ui
                        .selectable_label(
                            self.element == Some(e.id),
                            used.get(&e.id).unwrap_or(&0).to_string(),
                        )
                        .on_hover_text(t!("elements_screen.edit_element"))
                        .clicked()
                    {
                        self.element = if self.element == Some(e.id) {
                            None
                        } else {
                            Some(e.id)
                        };
                    }
                    ui.add_enabled_ui(can_move, |ui| {
                        egui::ComboBox::from_id_salt(("move", e.id.0))
                            .selected_text(t!("common.move_to"))
                            .show_ui(ui, |ui| {
                                for c in &others {
                                    if ui.selectable_label(false, category_name(c)).clicked() {
                                        updated.category = c.id;
                                    }
                                }
                            });
                    });
                    egui::ComboBox::from_id_salt(("merge", e.id.0))
                        .selected_text(t!("common.merge"))
                        .show_ui(ui, |ui| {
                            for keep in list.iter().filter(|k| k.id != e.id) {
                                if ui.selectable_label(false, &keep.name).clicked()
                                    && let Ok(cmd) =
                                        ops::merge_elements(history.schedule(), keep.id, e.id)
                                {
                                    commands.push(cmd);
                                }
                            }
                        });
                    if ksched_ui::widgets::icon_button(
                        ui,
                        ksched_ui::Icon::Trash,
                        &t!("elements.delete_element"),
                    )
                    .clicked()
                    {
                        commands.push(Command::RemoveElement(e.id));
                    }
                    ui.end_row();
                    if &updated != e {
                        commands.push(Command::UpdateElement(updated));
                    }
                }
            });

        if let Some(e) = self
            .element
            .and_then(|id| history.schedule().element(id))
            .cloned()
            && e.category == cat.id
        {
            self.element_editor(ui, tokens, history, cat, &e, commands);
        }
    }

    /// Per-element settings and the values of the category's properties.
    fn element_editor(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        cat: &Category,
        e: &Element,
        commands: &mut Vec<Command>,
    ) {
        ui.add_space(12.0);
        ui.separator();
        ui.label(
            RichText::new(format!(
                "{}: {}",
                t!("elements_screen.edit_element"),
                e.name
            ))
            .color(tokens.accent_ink),
        );
        let mut updated = e.clone();
        ui.checkbox(
            &mut updated.exclude_from_board,
            t!("elements.exclude_from_board"),
        );
        ui.checkbox(&mut updated.allow_hold_days, t!("elements.allow_hold_days"));
        if !cat.property_schema.is_empty() {
            ui.label(t!("elements_screen.properties_values"));
        }
        for name in &cat.property_schema {
            ui.horizontal(|ui| {
                ui.add_sized(vec2(140.0, 20.0), egui::Label::new(name));
                let current = e.properties.get(name).cloned().unwrap_or_default();
                if let Some(v) = self.text(ui, Id::new(("el-prop", e.id.0, name)), &current, 240.0)
                {
                    if v.trim().is_empty() {
                        updated.properties.remove(name);
                    } else {
                        updated
                            .properties
                            .insert(name.clone(), v.trim().to_string());
                    }
                }
            });
        }
        if &updated != e {
            commands.push(Command::UpdateElement(updated));
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new(t!("images_ui.images"))
                .family(fonts::semibold())
                .color(tokens.accent_ink),
        );
        self.images.gallery(
            ui,
            tokens,
            history,
            ksched_core::ops::ImageOwner::Element(e.id),
            72.0,
        );
        if cat.header().is_none() {
            self.links_section(ui, tokens, history, e, commands);
        }
        ui.add_space(8.0);
        if ksched_screen_flags::element_flags(ui, tokens, history, e.id) {
            self.flags_ui.open_add(Some(e.id), None);
        }
    }

    /// Elements added automatically with this one (Element Linking).
    fn links_section(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &History,
        e: &Element,
        commands: &mut Vec<Command>,
    ) {
        let s = history.schedule();
        ui.add_space(8.0);
        ui.label(
            RichText::new(t!("elements_links.links"))
                .family(fonts::semibold())
                .color(tokens.accent_ink),
        );
        for link in &e.links {
            let name = s
                .element(link.target)
                .map(|t| t.name.clone())
                .unwrap_or_default();
            let scope = match &link.scope {
                EpisodeScope::All => t!("elements_links.link_all"),
                EpisodeScope::Only(list) => list.join(", "),
            };
            ui.horizontal(|ui| {
                ui.label(format!("{name}  ({scope})"));
                if ksched_ui::widgets::icon_button(ui, ksched_ui::Icon::Close, &t!("common.remove"))
                    .clicked()
                    && let Ok(cmd) = ops::remove_link(s, e.id, link.target)
                {
                    commands.push(cmd);
                }
            });
        }
        ui.horizontal(|ui| {
            let current = self
                .link_target
                .and_then(|t| s.element(t))
                .map_or_else(|| t!("elements_links.link_pick"), |t| t.name.clone());
            egui::ComboBox::from_id_salt(("link-target", e.id.0))
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for other in s
                        .panel_elements()
                        .filter(|o| o.id != e.id && !e.links.iter().any(|l| l.target == o.id))
                        .take(300)
                    {
                        ui.selectable_value(&mut self.link_target, Some(other.id), &other.name);
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut self.link_scope)
                    .hint_text(t!("elements_links.link_episodes_hint"))
                    .desired_width(150.0),
            );
            ui.checkbox(&mut self.link_retroactive, t!("elements.retroactive"));
            if ui
                .add_enabled(
                    self.link_target.is_some(),
                    egui::Button::new(t!("elements_links.link_add")),
                )
                .clicked()
                && let Some(target) = self.link_target.take()
            {
                let episodes: Vec<String> = self
                    .link_scope
                    .split(',')
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect();
                let scope = if episodes.is_empty() {
                    EpisodeScope::All
                } else {
                    EpisodeScope::Only(episodes)
                };
                if let Ok(cmd) = ops::add_link(
                    s,
                    e.id,
                    ElementLink { target, scope },
                    self.link_retroactive,
                ) {
                    commands.push(cmd);
                }
                self.link_scope.clear();
            }
        });
    }

    /// A text box over a buffer. Returns the text when it was edited and the box lost focus.
    fn text(&mut self, ui: &mut egui::Ui, id: Id, current: &str, width: f32) -> Option<String> {
        let focused = ui.memory(|m| m.has_focus(id));
        let buf = self.buffers.entry(id).or_default();
        if !focused {
            *buf = current.to_string();
        }
        // In a table a text box is otherwise squeezed to what the column had last frame.
        let resp = ui.add_sized(
            vec2(width, 20.0),
            TextEdit::singleline(buf).id(id).desired_width(width),
        );
        (resp.lost_focus() && buf.trim() != current).then(|| buf.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use ksched_core::Schedule;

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
                    screen.ui(ui, &tokens, history)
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
        h.get_by_label("Sort by name").click();
        h.run();
        h.get_all_by_label("Renumber ID").last().unwrap().click();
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
        h.get_by_label("Delete Category").click();
        h.run();
        assert_eq!(h.state().1.schedule().categories().count(), 24);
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
        h.state_mut().0.element = Some(ids[0]);
        h.state_mut().0.link_target = Some(ids[1]);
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
        h.state_mut().0.element = Some(ana);
        h.run_steps(3);
        h.get_by_label("2026-11-02");
        h.get_by_label("Add red flag...").click();
        h.run_steps(3);
        assert!(h.state().0.flags_ui.is_open());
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

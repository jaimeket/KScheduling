//! The table of the elements of a category: how much each is used, and in what order.

use ksched_ui::widgets::Named as _;
use std::collections::HashMap;

use egui::{Id, RichText, Sense, vec2};
use jiff::civil::Date;
use ksched_core::command::Command;
use ksched_core::{Category, Element, ElementId, ElementSort, History, Schedule, ops};
use ksched_engine::conflicts::conflicts;
use ksched_engine::dood::{self, Usage};
use ksched_i18n::t;
use ksched_ui::{Icon, Tokens, fonts, icons, widgets};

use crate::dialog::Tab;
use crate::{Current, Elements, drop_between};

/// What the figures of the table are for: the revision of the document and the Sub-Board.
type Key = (u64, Current);

#[derive(Default)]
pub struct Figures {
    key: Option<Key>,
    used: HashMap<ElementId, Usage>,
    conflicts: HashMap<ElementId, usize>,
    flags: HashMap<ElementId, usize>,
}

impl Figures {
    pub fn refresh(&mut self, history: &History, current: Current) {
        let key = (history.revision(), current);
        if self.key == Some(key) {
            return;
        }
        let s = history.schedule();
        *self = Figures {
            key: Some(key),
            used: dood::usage(s, current),
            ..Default::default()
        };
        for c in current
            .into_iter()
            .flat_map(|(board, _)| conflicts(s, board))
        {
            *self.conflicts.entry(c.element).or_default() += 1;
        }
        for f in s.red_flags() {
            *self.flags.entry(f.element).or_default() += 1;
        }
    }

    pub fn usage(&self, e: ElementId) -> Usage {
        self.used.get(&e).cloned().unwrap_or_default()
    }

    fn marks(&self, e: ElementId) -> (usize, usize) {
        let of = |map: &HashMap<ElementId, usize>| map.get(&e).copied().unwrap_or(0);
        (of(&self.conflicts), of(&self.flags))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    BoardId,
    Name,
    Scenes,
    Pages,
    Days,
    Start,
    Finish,
    Events,
    Marks,
}

impl Column {
    const ALL: [Column; 9] = [
        Column::BoardId,
        Column::Name,
        Column::Scenes,
        Column::Pages,
        Column::Days,
        Column::Start,
        Column::Finish,
        Column::Events,
        Column::Marks,
    ];

    fn name(self) -> String {
        match self {
            Column::BoardId => t!("elements.board_id"),
            Column::Name => t!("common.name"),
            Column::Scenes => t!("elements_screen.used_in_scenes"),
            Column::Pages => t!("scene_header.pages"),
            Column::Days => t!("elements_screen.days"),
            Column::Start => t!("elements_screen.start"),
            Column::Finish => t!("elements_screen.finish"),
            Column::Events => t!("calendar.events"),
            Column::Marks => t!("elements_screen.marks"),
        }
    }

    /// The order that is kept with the category.
    fn kept(self) -> Option<ElementSort> {
        match self {
            Column::BoardId => Some(ElementSort::BoardId),
            Column::Name => Some(ElementSort::Name),
            _ => None,
        }
    }
}

/// An element being dragged to another place in the table.
#[derive(Clone, Copy, PartialEq)]
struct Dragged(ElementId);

impl Elements {
    /// The elements as the table lists them.
    pub(crate) fn order(&self, s: &Schedule, cat: &Category) -> Vec<ElementId> {
        let list = ops::elements_in_order(s, cat.id);
        let mut list: Vec<ElementId> = list.iter().map(|e| e.id).collect();
        let Some((column, down)) = self.sort else {
            return list;
        };
        if column.kept().is_some() {
            // Only turned round: the kept order is this one.
            list.reverse();
            return list;
        }
        let key = |id: &ElementId| {
            let u = self.figures.usage(*id);
            let day = |d: Option<Date>| d.map(|d| (d - Date::ZERO).get_days().into());
            let value: Option<i64> = match column {
                Column::Scenes => Some(u.scenes as i64),
                Column::Pages => Some(u.pages.eighths().into()),
                Column::Days => Some(u.days.len() as i64),
                Column::Start => day(u.start()),
                Column::Finish => day(u.finish()),
                Column::Events => Some(u.events as i64),
                Column::Marks => {
                    let (conflicts, flags) = self.figures.marks(*id);
                    Some((conflicts + flags) as i64)
                }
                Column::BoardId | Column::Name => None,
            };
            // Those without a date go last both ways.
            (value.is_none(), value.map(|v| if down { -v } else { v }))
        };
        list.sort_by_cached_key(key);
        list
    }

    /// `By column` or `Custom`, where rows are dragged.
    pub(crate) fn sort_choice(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        cat: &Category,
        order: &[ElementId],
        commands: &mut Vec<Command>,
    ) {
        widgets::caption(ui, tokens, &t!("common.sort"));
        let custom = cat.sort == ElementSort::Custom && self.sort.is_none();
        let by = t!("elements_screen.sort_by_column");
        if ui.selectable_label(!custom, by).clicked() && custom {
            commands.push(sorted(cat, ElementSort::BoardId));
        }
        let own = ui.selectable_label(custom, t!("elements_screen.sort_custom"));
        let own = own.on_hover_text(t!("elements_screen.sort_custom_hint"));
        if own.clicked() && !custom {
            self.sort = None;
            // The first time it starts from what is on screen; later it comes back as it was.
            let mut elements = order.iter().filter_map(|e| s.element(*e));
            if elements.any(|e| e.order > 0) {
                commands.push(sorted(cat, ElementSort::Custom));
            } else if let Ok(command) = ops::reorder_elements(s, cat.id, order) {
                commands.push(command);
            }
        }
    }

    pub(crate) fn table(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &History,
        cat: &Category,
        order: &[ElementId],
        commands: &mut Vec<Command>,
    ) {
        let s = history.schedule();
        let custom = cat.sort == ElementSort::Custom && self.sort.is_none();
        let current = self.figures.key.and_then(|k| k.1);
        let mut dropped = None;
        egui::ScrollArea::both()
            .id_salt("element-rows")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("element-table")
                    .striped(true)
                    .num_columns(13)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        self.heads(ui, tokens, cat, order, commands);
                        for e in order.iter().filter_map(|id| s.element(*id)) {
                            let top = ui.cursor().top();
                            let mut updated = e.clone();
                            self.row(ui, tokens, e, &mut updated, custom);
                            ui.end_row();
                            if custom {
                                let mut rect = ui.clip_rect();
                                rect.set_top(top);
                                rect.set_bottom(ui.cursor().top());
                                let to = drop_between(ui, tokens, rect, Dragged(e.id));
                                dropped = to.or(dropped);
                            }
                            if &updated != e {
                                commands.push(Command::UpdateElement(updated));
                            }
                        }
                    });
            });
        if let Some((moved, target, after)) = dropped {
            let mut list: Vec<ElementId> = order.to_vec();
            list.retain(|e| *e != moved.0);
            let at = list.iter().position(|e| *e == target.0).unwrap_or(0);
            list.insert(at + usize::from(after), moved.0);
            if let Ok(command) = ops::reorder_elements(s, cat.id, &list) {
                commands.push(command);
            }
        }
        if let Some((element, tab)) = self.clicked.take() {
            self.open(history, element, tab, current);
        }
    }

    fn heads(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        cat: &Category,
        order: &[ElementId],
        commands: &mut Vec<Command>,
    ) {
        let mut all = order.iter().all(|e| self.chosen.contains(e));
        let tick = ui.checkbox(&mut all, "").named(t!("common.select_all"));
        if tick.on_hover_text(t!("common.select_all")).changed() {
            self.chosen.clear();
            if all {
                self.chosen.extend(order);
            }
        }
        // Under these: the grip and the pencil.
        ui.label("");
        for column in Column::ALL {
            let sorted_by = match self.sort {
                Some((c, down)) => (c == column).then_some(down),
                None => (column.kept() == Some(cat.sort)).then_some(false),
            };
            let name = column.name();
            let color = match sorted_by {
                Some(_) => tokens.accent_ink,
                None => tokens.text_dim,
            };
            let text = RichText::new(&name).family(fonts::semibold()).color(color);
            ui.horizontal(|ui| {
                let label = egui::Label::new(text)
                    .selectable(false)
                    .sense(Sense::click());
                let resp = ui.add(label);
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name.clone())
                });
                if let Some(down) = sorted_by {
                    let (rect, _) = ui.allocate_exact_size(vec2(11.0, 11.0), Sense::hover());
                    let icon = if down { Icon::Down } else { Icon::Up };
                    icons::paint(ui.painter(), rect, icon, color);
                }
                if resp
                    .on_hover_text(t!("elements_screen.sort_hint"))
                    .clicked()
                {
                    self.sort = match (sorted_by, column.kept()) {
                        (None, Some(kept)) => {
                            commands.push(sorted(cat, kept));
                            None
                        }
                        (Some(true), Some(_)) => None,
                        (down, _) => Some((column, down == Some(false))),
                    };
                }
            });
            if column == Column::BoardId {
                let text = RichText::new(t!("elements_screen.locked"));
                ui.label(text.family(fonts::semibold()).color(tokens.text_dim));
            }
        }
        ui.end_row();
    }

    fn row(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        e: &Element,
        updated: &mut Element,
        custom: bool,
    ) {
        let mut on = self.chosen.contains(&e.id);
        let tick = ui.checkbox(&mut on, "").named(e.name.as_str());
        if tick.changed() {
            if on {
                self.chosen.insert(e.id);
            } else {
                self.chosen.remove(&e.id);
            }
        }
        ui.horizontal(|ui| {
            if custom {
                let grip = widgets::grip(ui, &t!("elements_screen.drag_hint"));
                let grip = grip
                    .interact(Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::Grab);
                grip.dnd_set_drag_payload(Dragged(e.id));
            }
            let name = t!("elements_screen.edit_named", element = e.name);
            if widgets::icon_button(ui, Icon::Edit, &name).clicked() {
                self.clicked = Some((e.id, Tab::Details));
            }
        });
        if let Some(v) = self.text(
            ui,
            Id::new(("el-id", e.id.0)),
            t!("access.board_id_of", name = e.name),
            &e.board_id,
            56.0,
        ) {
            updated.board_id = v.trim().to_string();
        }
        ui.checkbox(&mut updated.id_locked, "")
            .named(t!("access.lock_id_of", name = e.name));
        if let Some(v) = self.text(
            ui,
            Id::new(("el-name", e.id.0)),
            t!("access.name_of", name = e.name),
            &e.name,
            220.0,
        ) && !v.trim().is_empty()
        {
            updated.name = v.trim().to_string();
        }
        let u = self.figures.usage(e.id);
        let mut link = |ui: &mut egui::Ui, text: String, tab: Tab| {
            let label = egui::Label::new(text)
                .selectable(false)
                .sense(Sense::click());
            if ui.add(label).clicked() {
                self.clicked = Some((e.id, tab));
            }
        };
        let day = |d: Option<Date>| d.map(ksched_layout::format_date).unwrap_or_default();
        link(ui, u.scenes.to_string(), Tab::Scenes);
        link(ui, u.pages.to_string(), Tab::Scenes);
        link(ui, u.days.len().to_string(), Tab::Days);
        link(ui, day(u.start()), Tab::Days);
        link(ui, day(u.finish()), Tab::Days);
        link(ui, u.events.to_string(), Tab::Days);
        let (conflicts, flags) = self.figures.marks(e.id);
        ui.horizontal(|ui| {
            for (count, icon, color, tab) in [
                (conflicts, Icon::Conflict, tokens.warning, Tab::Days),
                (flags, Icon::Flag, tokens.danger, Tab::Flags),
            ] {
                if count > 0 {
                    let (rect, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::click());
                    icons::paint(ui.painter(), rect, icon, color);
                    if ui.label(count.to_string()).clicked() || resp.clicked() {
                        self.clicked = Some((e.id, tab));
                    }
                }
            }
        });
    }
}

fn sorted(cat: &Category, sort: ElementSort) -> Command {
    Command::UpdateCategory(Category {
        sort,
        ..cat.clone()
    })
}

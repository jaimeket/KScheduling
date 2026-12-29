//! The Breakdown screen (plan M2): a scene list on the left, the selected sheet on the right
//! with its 17 header fields (drag to reorder), Quick Add, and one panel per category.
//!
//! The screen never mutates the schedule directly: every edit is a [`Command`] run through the
//! [`History`].

mod fields;

use ksched_ui::widgets::Named as _;
use std::collections::{HashMap, HashSet};

use egui::{Frame, Id, Rect, RichText, Stroke, TextEdit, vec2};
use ksched_core::command::Command;
use ksched_core::{
    Assignment, BoardId, Category, CategoryId, ElementId, History, Item, Sheet, SheetId,
    SubBoardId, ops,
};
use ksched_i18n::{t, tr};
use ksched_screen_images::ImagesUi;
use ksched_ui::{Icon, Tokens, fonts, widgets};

pub use fields::{HeaderField, move_item};

/// Drag payloads, distinct so a header field cannot be dropped on a category panel.
struct HeaderDrag(usize);
struct PanelDrag(usize);

/// What the Breakdown asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakdownEvent {
    /// Show this sheet's strip on the Board.
    Reveal(SheetId),
}

/// A panel: its place in the user's order, its category and the elements on the sheet.
type PanelRow = (usize, Category, Vec<(Assignment, String)>);

/// The narrowest a category panel may be.
const PANEL_W: f32 = 215.0;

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
    focus_quick_add: bool,
    /// The scene list at the left.
    show_list: bool,
    /// What is typed in each category panel.
    panel_text: HashMap<CategoryId, String>,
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
            focus_quick_add: false,
            show_list: false,
            panel_text: HashMap::new(),
            new_category: String::new(),
            hide_empty: false,
            header_order: HeaderField::DEFAULT_ORDER.to_vec(),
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

    /// Puts the cursor in the Quick Add box.
    pub fn focus_quick_add(&mut self) {
        self.focus_quick_add = true;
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
    ) -> Option<BreakdownEvent> {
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
        let mut commands = Vec::new();
        egui::Panel::top(ui.id().with("breakdown-bar"))
            .frame(
                Frame::NONE
                    .fill(tokens.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                self.toolbar(ui, tokens, history, placement, &mut commands)
            });
        if self.show_list {
            egui::Panel::left(ui.id().with("breakdown-scenes"))
                .default_size(250.0)
                .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(6.0))
                .show(ui, |ui| self.scene_list(ui, tokens, history));
        }
        let mut event = None;
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.panel_bg))
            .show(ui, |ui| match self.selected {
                Some(id) => {
                    event = self.sheet(ui, tokens, history, id, placement, &mut commands);
                }
                None => {
                    ui.add_space(24.0);
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        ui.label(
                            RichText::new(t!("breakdown_screen.no_selection"))
                                .color(tokens.text_dim),
                        );
                    });
                }
            });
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
        event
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

    fn scene_list(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &History) {
        let rows: Vec<(SheetId, String)> = history
            .schedule()
            .sheets()
            .map(|s| (s.id, scene_label(s)))
            .collect();
        if rows.is_empty() {
            ui.label(RichText::new(t!("breakdown_screen.no_scenes")).color(tokens.text_dim));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let list = egui::ScrollArea::vertical().id_salt("breakdown-scenes");
        list.show_rows(ui, tokens.row_h, rows.len(), |ui, range| {
            for (id, label) in &rows[range] {
                if widgets::list_row(ui, tokens, self.selected == Some(*id), label).clicked() {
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
        commands: &mut Vec<Command>,
    ) -> Option<BreakdownEvent> {
        let sheet = history.schedule().sheet(id).cloned()?;
        if self.shown != Some(id) {
            self.shown = Some(id);
            self.invalid.clear();
        }
        let mut event = None;
        egui::Panel::top(ui.id().with("breakdown-header"))
            .frame(Frame::NONE.fill(tokens.band_bg))
            .show(ui, |ui| {
                let day = placement.and_then(|(board, sub)| {
                    ksched_engine::shoot_calendar(history.schedule(), board, sub)?
                        .days
                        .into_iter()
                        .find(|d| d.strips.contains(&id))
                });
                event = self.header_band(ui, tokens, history, &sheet, day.as_ref(), commands);
            });
        egui::Panel::top(ui.id().with("breakdown-quick-add"))
            .frame(
                Frame::NONE
                    .fill(tokens.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 5)),
            )
            .show(ui, |ui| {
                self.quick_add_row(ui, tokens, history, id, commands)
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(10.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("breakdown-categories")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.category_panels(ui, tokens, history, &sheet, commands);
                        ui.add_space(12.0);
                        ui.label(RichText::new(t!("images_ui.images")).family(fonts::semibold()));
                        self.images.gallery(
                            ui,
                            tokens,
                            history,
                            ksched_core::ops::ImageOwner::Sheet(id),
                            90.0,
                        );
                    });
            });
        event
    }

    /// Sheet arrows and a list to jump from at the left; merge, duplicate, delete, new at the right.
    fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        placement: Option<(BoardId, SubBoardId)>,
        commands: &mut Vec<Command>,
    ) {
        let ids: Vec<SheetId> = history.schedule().sheets().map(|s| s.id).collect();
        let pos = self
            .selected
            .and_then(|id| ids.iter().position(|s| *s == id));
        let at = pos.unwrap_or(0);
        let last = ids.len().saturating_sub(1);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if widgets::icon_button(ui, Icon::List, &t!("breakdown_screen.scene_list")).clicked() {
                self.show_list = !self.show_list;
            }
            ui.separator();
            let arrow = |ui: &mut egui::Ui, icon, name: String, enabled: bool| {
                widgets::icon_button_enabled(ui, enabled, icon, &name).clicked()
            };
            if arrow(ui, Icon::First, t!("breakdown.first_sheet"), at > 0) {
                self.selected = ids.first().copied();
            }
            if arrow(ui, Icon::Previous, t!("breakdown.previous_sheet"), at > 0) {
                self.selected = ids.get(at.saturating_sub(1)).copied();
            }
            if arrow(ui, Icon::Next, t!("breakdown.next_sheet"), at < last) {
                self.selected = ids.get(at + 1).copied();
            }
            if arrow(ui, Icon::Last, t!("breakdown.last_sheet"), at < last) {
                self.selected = ids.last().copied();
            }
            let current = self
                .selected
                .and_then(|id| history.schedule().sheet(id))
                .cloned();
            if let Some(sheet) = &current {
                let label = scene_label(sheet);
                widgets::link_menu(ui, tokens, true, &label, |ui| {
                    ui.set_min_width(300.0);
                    ui.set_max_height(420.0);
                    let before = self.selected;
                    self.scene_list(ui, tokens, history);
                    if self.selected != before {
                        ui.close();
                    }
                });
                ui.label(
                    RichText::new(t!(
                        "board_screen.find_count",
                        index = at + 1,
                        total = ids.len()
                    ))
                    .color(tokens.text_dim),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::primary_button(ui, tokens, t!("breakdown_bar.new_sheet")).clicked() {
                    self.new_sheet(history, placement);
                }
                let Some(sheet) = current else { return };
                let id = sheet.id;
                if widgets::icon_button(ui, Icon::Trash, &t!("breakdown_screen.delete_sheet"))
                    .clicked()
                {
                    self.selected = ids
                        .get(at + 1)
                        .or(at.checked_sub(1).and_then(|p| ids.get(p)))
                        .copied();
                    commands.push(Command::RemoveSheet(id));
                }
                if widgets::icon_button(ui, Icon::Copy, &t!("breakdown_screen.duplicate_sheet"))
                    .clicked()
                {
                    let mut copy = sheet.clone();
                    copy.id = history.schedule_mut_for_ids().new_sheet_id();
                    copy.scene_number = format!("{}A", sheet.scene_number);
                    self.selected = Some(copy.id);
                    commands.push(self.placed(history.schedule(), copy, placement, Some(id)));
                }
                let next = ids.get(at + 1).copied();
                if widgets::link_button(ui, tokens, next.is_some(), &t!("board_bar.merge"))
                    .on_hover_text(t!("breakdown_nav.merge_next"))
                    .clicked()
                    && let Some(next) = next
                    && let Ok(cmd) = ops::merge_sheets(history.schedule(), id, next)
                {
                    commands.push(cmd);
                }
            });
        });
    }

    /// The header fields, flowing in rows, and at the right a block in the strip's colour that
    /// says when the scene is shot.
    fn header_band(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &History,
        sheet: &Sheet,
        day: Option<&ksched_engine::DayInfo>,
        commands: &mut Vec<Command>,
    ) -> Option<BreakdownEvent> {
        const BLOCK_W: f32 = 132.0;
        let full = ui.available_rect_before_wrap();
        let width = (full.width() - BLOCK_W - 20.0).max(320.0);
        let inner = ui
            .allocate_ui_with_layout(
                vec2(width + 20.0, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    Frame::NONE
                        .inner_margin(egui::Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width(width);
                            self.header_fields(ui, tokens, sheet, commands);
                        });
                },
            )
            .response
            .rect;
        let block = Rect::from_min_max(
            egui::pos2(full.right() - BLOCK_W, inner.top()),
            egui::pos2(full.right(), inner.bottom()),
        );
        let fill = ksched_core::design::strip_color(
            history.schedule().color_rules(),
            &sheet.int_ext,
            &sheet.time_of_day,
        );
        let ink = ksched_layout::text_color_for(fill);
        let rgb = |c: [u8; 3]| egui::Color32::from_rgb(c[0], c[1], c[2]);
        ui.painter().rect_filled(block, 0.0, rgb(fill));
        let mut lines = match day {
            Some(d) => vec![
                d.date.map(ksched_layout::format_date).unwrap_or_default(),
                t!("board.shoot_day_label", number = d.number),
            ],
            None => vec![t!("breakdown_bar.not_scheduled")],
        };
        let revision = ksched_layout::revision_of(history.schedule(), sheet);
        lines.extend(revision.map(|r| t!("breakdown_bar.revision", name = r.name)));
        let mut y = block.center().y - 9.0 * (lines.len() as f32 - 1.0);
        for line in lines {
            let font = egui::FontId::new(13.0, fonts::semibold());
            let mut job = egui::text::LayoutJob::simple_singleline(line, font, rgb(ink));
            job.wrap = egui::text::TextWrapping::truncate_at_width(BLOCK_W - 12.0);
            let galley = ui.painter().layout_job(job);
            let at = egui::pos2(block.center().x, y) - galley.size() / 2.0;
            ui.painter().galley(at, galley, rgb(ink));
            y += 18.0;
        }
        let resp = ui
            .interact(block, ui.id().with("strip-block"), egui::Sense::click())
            .on_hover_text(t!("breakdown_bar.go_to_strip"));
        resp.double_clicked()
            .then_some(BreakdownEvent::Reveal(sheet.id))
    }

    /// The header fields in the user's order, as many to a row as fit. A field is dragged by its
    /// label.
    fn header_fields(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        sheet: &Sheet,
        commands: &mut Vec<Command>,
    ) {
        const GAP: f32 = 12.0;
        const LABEL_GAP: f32 = 5.0;
        let order = self.header_order.clone();
        let room = ui.available_width();
        let label_w = |ui: &egui::Ui, f: HeaderField| {
            ui.painter()
                .layout_no_wrap(f.label(), egui::FontId::proportional(12.0), tokens.text)
                .size()
                .x
                .ceil()
                + LABEL_GAP
        };
        // Fill rows with the narrowest sizes, then share out what is left of each.
        let mut rows: Vec<Vec<(usize, HeaderField, f32)>> = vec![Vec::new()];
        let mut used = 0.0;
        for (i, f) in order.iter().copied().enumerate() {
            let label = label_w(ui, f);
            let need = label + f.width().0 + GAP;
            if used + need > room + GAP && used > 0.0 {
                rows.push(Vec::new());
                used = 0.0;
            }
            used += need;
            rows.last_mut().expect("a row").push((i, f, label));
        }
        let mut moved = None;
        let mut updated = sheet.clone();
        let mut changed = false;
        ui.spacing_mut().item_spacing = vec2(0.0, 5.0);
        for row in rows {
            let least: f32 = row
                .iter()
                .map(|(_, f, l)| l + f.width().0 + GAP)
                .sum::<f32>()
                - GAP;
            let shares: f32 = row.iter().map(|(_, f, _)| f.width().1).sum();
            let spare = (room - least).max(0.0);
            ui.horizontal(|ui| {
                for (i, field, label) in row {
                    let (min, share) = field.width();
                    let width = min
                        + if shares > 0.0 {
                            spare * share / shares
                        } else {
                            0.0
                        };
                    let start = ui.cursor().min;
                    ui.dnd_drag_source(
                        Id::new(("header-drag", field.key())),
                        HeaderDrag(i),
                        |ui| {
                            ui.allocate_ui_with_layout(
                                vec2(label, 20.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_width(label);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(field.label())
                                                .size(12.0)
                                                .color(tokens.text),
                                        )
                                        .selectable(false)
                                        .extend(),
                                    );
                                },
                            );
                        },
                    )
                    .response
                    .on_hover_text(t!("breakdown_nav.drag_to_reorder"));
                    if let Some(text) =
                        self.field_editor(ui, tokens, field, &field.get(sheet), width)
                    {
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
                    let area = Rect::from_min_size(start, vec2(label + width, 22.0));
                    if let Some(from) = dropped_on::<HeaderDrag>(ui, tokens, area) {
                        moved = Some((from.0, i));
                    }
                    ui.add_space(GAP);
                }
            });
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
        width: f32,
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
        let resp = ui
            .add(
                TextEdit::singleline(buf)
                    .id(id)
                    .text_color(color)
                    .margin(egui::Margin::symmetric(4, 2))
                    .desired_width(width - 10.0),
            )
            .named(field.label());
        if rejected {
            ui.painter().rect_stroke(
                resp.rect,
                2.0,
                Stroke::new(1.5, tokens.danger),
                egui::StrokeKind::Outside,
            );
        }
        let resp = if rejected {
            resp.on_hover_text(t!("breakdown_nav.invalid_value"))
        } else if buf.chars().count() as f32 * 6.5 > width {
            // Long text does not fit in the box.
            resp.on_hover_text(buf.as_str())
        } else {
            resp
        };
        (resp.lost_focus() && buf.trim() != current).then(|| buf.clone())
    }

    /// One panel per category, in columns that fill from top to bottom.
    fn category_panels(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        sheet: &Sheet,
        commands: &mut Vec<Command>,
    ) {
        const GAP: f32 = 12.0;
        let color_of: HashMap<CategoryId, usize> = history
            .schedule()
            .categories()
            .enumerate()
            .map(|(i, c)| (c.id, i))
            .collect();
        let panels: Vec<PanelRow> = self
            .panel_order
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let category = history.schedule().category(*id)?.clone();
                let members: Vec<(Assignment, String)> = sheet
                    .elements
                    .iter()
                    .filter_map(|a| Some((*a, history.schedule().element(a.element)?)))
                    .filter(|(_, e)| e.category == *id)
                    .map(|(a, e)| (a, element_label(e)))
                    .collect();
                (!members.is_empty() || !self.hide_empty).then_some((i, category, members))
            })
            .collect();
        let columns = (((ui.available_width() + GAP) / (PANEL_W + GAP)).floor() as usize).max(1);
        let width = (ui.available_width() + GAP) / columns as f32 - GAP;
        let height = |members: usize| 74.0 + 20.0 * members as f32;
        let total: f32 = panels.iter().map(|p| height(p.2.len())).sum();
        let mut moved = None;
        ui.spacing_mut().item_spacing.x = GAP;
        ui.horizontal_top(|ui| {
            let mut rest = panels.into_iter().peekable();
            for column in 0..columns {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                    let mut filled = 0.0;
                    // The last column takes what is left.
                    while let Some((_, _, members)) = rest.peek() {
                        if filled >= total / columns as f32 && column + 1 < columns {
                            break;
                        }
                        filled += height(members.len());
                        let Some((i, category, members)) = rest.next() else {
                            break;
                        };
                        let color = category.color.map_or_else(
                            || category_color(color_of[&category.id]),
                            |[r, g, b]| egui::Color32::from_rgb(r, g, b),
                        );
                        let rect = self.panel(
                            ui, tokens, history, sheet, i, &category, &members, color, commands,
                        );
                        if let Some(from) = dropped_on::<PanelDrag>(ui, tokens, rect) {
                            moved = Some((from.0, i));
                        }
                        ui.add_space(6.0);
                    }
                });
            }
        });
        if let Some((from, to)) = moved {
            move_item(&mut self.panel_order, from, to);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn panel(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        sheet: &Sheet,
        index: usize,
        category: &Category,
        members: &[(Assignment, String)],
        color: egui::Color32,
        commands: &mut Vec<Command>,
    ) -> Rect {
        let name = category_name(category);
        let rect = Frame::NONE
            .fill(tokens.panel_bg)
            .stroke(Stroke::new(1.0, tokens.separator))
            .inner_margin(egui::Margin {
                left: 12,
                right: 8,
                top: 5,
                bottom: 7,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{name} ({})", members.len()))
                            .family(fonts::semibold())
                            .size(13.0)
                            .color(tokens.text_strong),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.dnd_drag_source(
                            Id::new(("panel-drag", category.id.0)),
                            PanelDrag(index),
                            |ui| widgets::grip(ui, &t!("breakdown_nav.drag_to_reorder")),
                        );
                    });
                });
                let free: Vec<(ElementId, String)> =
                    ops::elements_in_order(history.schedule(), category.id)
                        .into_iter()
                        .filter(|e| !sheet.has(e.id))
                        .map(|e| (e.id, element_label(e)))
                        .collect();
                let labels: Vec<String> = free.iter().map(|f| f.1.clone()).collect();
                let text = self.panel_text.entry(category.id).or_default();
                let got = widgets::picker(
                    ui,
                    Id::new(("panel-add", category.id.0)),
                    text,
                    "",
                    ui.available_width(),
                    &labels,
                );
                let hint = t!("breakdown_bar.add_to", category = name);
                got.response
                    .clone()
                    .named(hint.as_str())
                    .on_hover_text(hint);
                if let Some(i) = got.option {
                    if let Ok(cmd) = ops::attach_element(history.schedule(), sheet.id, free[i].0) {
                        commands.push(cmd);
                    }
                    text.clear();
                } else if got.entered && !text.trim().is_empty() {
                    let typed = text.trim().to_uppercase();
                    text.clear();
                    add_to_category(history, sheet, category.id, &typed, commands);
                    got.response.request_focus();
                }
                for (assignment, label) in members {
                    let element = &assignment.element;
                    let row = ui.horizontal(|ui| {
                        ui.spacing_mut().interact_size.y = 18.0;
                        ui.set_height(18.0);
                        if !category.use_in_daily_quantity {
                            ui.add(egui::Label::new(RichText::new(label).size(13.0)).truncate());
                            return;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            // The cross that removes the element shows here.
                            ui.add_space(20.0);
                            if let Some(new) =
                                self.quantity(ui, tokens, sheet.id, *assignment, label)
                            {
                                let mut sheet = sheet.clone();
                                if let Some(a) =
                                    sheet.elements.iter_mut().find(|a| a.element == new.element)
                                {
                                    *a = new;
                                }
                                commands.push(Command::UpdateSheet(sheet));
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(RichText::new(label).size(13.0))
                                            .truncate(),
                                    );
                                },
                            );
                        });
                    });
                    let area = row.response.rect.with_max_x(ui.max_rect().right());
                    if ui.rect_contains_pointer(area) {
                        let at = Rect::from_center_size(
                            area.right_center() - vec2(8.0, 0.0),
                            vec2(16.0, 16.0),
                        );
                        let name = t!("breakdown_bar.remove", name = label);
                        let resp = ui
                            .interact(
                                at,
                                Id::new(("detach", sheet.id.0, element.0)),
                                egui::Sense::click(),
                            )
                            .on_hover_text(name);
                        ui.painter().rect_filled(at, 2.0, tokens.hover);
                        ksched_ui::icons::paint(
                            ui.painter(),
                            at.shrink(2.0),
                            Icon::Close,
                            tokens.text,
                        );
                        if resp.clicked() {
                            commands.push(Command::DetachElement {
                                sheet: sheet.id,
                                element: *element,
                            });
                        }
                    }
                }
            })
            .response
            .rect;
        let mut bar = rect;
        bar.set_width(4.0);
        ui.painter().rect_filled(bar, 0.0, color);
        rect
    }

    /// The number needed in this scene, and whether it counts for the day. `Some` when changed.
    fn quantity(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        sheet: SheetId,
        current: Assignment,
        label: &str,
    ) -> Option<Assignment> {
        let mut new = current;
        let id = Id::new(("quantity", sheet.0, current.element.0));
        let text = current.quantity.map(|n| n.to_string()).unwrap_or_default();
        // The text being typed lives with the box, and only while it has the focus.
        let mut typed = ui
            .data(|d| d.get_temp::<String>(id))
            .filter(|_| ui.memory(|m| m.has_focus(id)))
            .unwrap_or_else(|| text.clone());
        let name = t!("breakdown_bar.quantity", name = label);
        let resp = ui
            .add_sized(
                vec2(36.0, 18.0),
                TextEdit::singleline(&mut typed)
                    .id(id)
                    .font(egui::FontId::proportional(13.0))
                    .margin(egui::Margin::symmetric(3, 1))
                    .horizontal_align(egui::Align::RIGHT),
            )
            .on_hover_text(&name);
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_label(name));
        typed.retain(|c| c.is_ascii_digit());
        typed.truncate(6);
        ui.data_mut(|d| d.insert_temp(id, typed.clone()));
        if resp.lost_focus() && typed != text {
            new.quantity = typed.parse().ok();
        }
        let tick = ui.add(egui::Checkbox::without_text(&mut new.in_daily_qty));
        let name = t!("breakdown_bar.use_in_daily", name = label);
        tick.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, new.in_daily_qty, &name)
        });
        tick.on_hover_ui(|ui| {
            ui.label(&name);
            ui.label(RichText::new(t!("breakdown_bar.use_in_daily_hint")).color(tokens.text_dim));
        });
        (new != current).then_some(new)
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
            .map(|s| s.element_ids().collect())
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
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(t!("breakdown.quick_add")).family(fonts::semibold()));
            let resp = ui
                .add(
                    TextEdit::singleline(&mut self.quick_add)
                        .hint_text(t!("breakdown_screen.quick_add_hint"))
                        .desired_width(220.0),
                )
                .named(t!("breakdown.quick_add"));
            if std::mem::take(&mut self.focus_quick_add) {
                resp.request_focus();
            }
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
                })
                .response
                .named(t!("breakdown_screen.in_category"));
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
            widgets::bar_end(ui, |ui| {
                widgets::link_menu(ui, tokens, true, &t!("breakdown_bar.new_category"), |ui| {
                    let entry = ui
                        .add(
                            TextEdit::singleline(&mut self.new_category)
                                .hint_text(t!("breakdown_nav.new_category_hint"))
                                .desired_width(180.0),
                        )
                        .named(t!("breakdown_bar.new_category"));
                    let enter = entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ops::category_name_taken(history.schedule(), &self.new_category, None) {
                        ui.colored_label(tokens.danger, t!("elements_screen.category_taken"));
                    }
                    if (ui.button(t!("elements.add_category")).clicked() || enter)
                        && let Ok(category) =
                            ops::new_category(history.schedule_mut_for_ids(), &self.new_category)
                    {
                        commands.push(Command::InsertCategory(category));
                        self.new_category.clear();
                        ui.close();
                    }
                })
                // Typing in the box must not close it.
                .on_hover_text(t!("elements.add_category"));
                ui.checkbox(&mut self.hide_empty, t!("breakdown.hide_empty"));
            });
        });
        // Type-ahead: existing elements that match and are not on this sheet yet.
        let needle = self.quick_add.trim().to_lowercase();
        if !needle.is_empty() {
            let suggestions: Vec<_> = history
                .schedule()
                .panel_elements()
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

/// `1  ANA`, or just the name.
fn element_label(e: &ksched_core::Element) -> String {
    if e.board_id.is_empty() {
        e.name.clone()
    } else {
        format!("{}  {}", e.board_id, e.name)
    }
}

/// The bar at the left of each panel: spread around the colour wheel, so neighbours differ.
fn category_color(index: usize) -> egui::Color32 {
    let hue = (index as f32 * 0.381_966 + 0.09).fract();
    egui::ecolor::Hsva::new(hue, 0.62, 0.78, 1.0).into()
}

/// Something of type `P` dropped on `area` this frame; `area` is marked while it hovers.
fn dropped_on<P: Send + Sync + 'static>(
    ui: &egui::Ui,
    tokens: &Tokens,
    area: Rect,
) -> Option<std::sync::Arc<P>> {
    if !egui::DragAndDrop::has_payload_of_type::<P>(ui.ctx()) || !ui.rect_contains_pointer(area) {
        return None;
    }
    ui.painter().rect_stroke(
        area.expand(1.0),
        2.0,
        Stroke::new(2.0, tokens.accent_ink),
        egui::StrokeKind::Outside,
    );
    ui.input(|i| i.pointer.any_released())
        .then(|| egui::DragAndDrop::take_payload::<P>(ui.ctx()))
        .flatten()
}

/// Adds the element of this category with this name, creating it if it is new.
fn add_to_category(
    history: &mut History,
    sheet: &Sheet,
    category: CategoryId,
    name: &str,
    commands: &mut Vec<Command>,
) {
    let existing = history
        .schedule()
        .elements()
        .find(|e| e.category == category && e.name.eq_ignore_ascii_case(name))
        .map(|e| e.id);
    if let Some(id) = existing {
        if !sheet.has(id)
            && let Ok(cmd) = ops::attach_element(history.schedule(), sheet.id, id)
        {
            commands.push(cmd);
        }
    } else if let Ok(element) =
        ops::new_element(history.schedule_mut_for_ids(), category, name, None)
    {
        let id = element.id;
        commands.push(Command::InsertElement(element));
        commands.push(Command::AttachElement {
            sheet: sheet.id,
            element: id.into(),
            index: usize::MAX,
        });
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
        .panel_elements()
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
            element: element.into(),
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
                    screen.ui(ui, &tokens, history, None);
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
        assert_eq!(h.schedule().panel_elements().next().unwrap().board_id, "1");

        let on_sheet: Vec<_> = h.schedule().sheet(sheet).unwrap().element_ids().collect();
        let mut again = Vec::new();
        quick_add(&mut h, sheet, &on_sheet, cast, "ana", &mut again);
        assert!(again.is_empty(), "already on the sheet: nothing to do");
        assert_eq!(h.schedule().panel_elements().count(), 1);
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
            let mut els = h.schedule().panel_elements();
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
        assert_eq!(
            h.schedule().sheet(other).unwrap().elements,
            [hero.into(), double.into()]
        );
    }

    /// One scene with an extra (whose category counts in the day) and a cast member (it does not).
    fn with_quantities() -> (History, SheetId) {
        let mut h = with_sheets(1);
        let sheet = h.schedule().sheets().next().unwrap().id;
        for (category, name) in [(0, "ANA"), (1, "PASSENGERS")] {
            let category = h.schedule().categories().nth(category).unwrap().id;
            let e = ops::new_element(h.schedule_mut_for_ids(), category, name, None).unwrap();
            let id = e.id;
            h.execute(Command::InsertElement(e)).unwrap();
            let cmd = ops::attach_element(h.schedule(), sheet, id).unwrap();
            h.execute(cmd).unwrap();
        }
        (h, sheet)
    }

    #[test]
    fn a_quantity_is_typed_beside_the_element_and_undone_in_one_step() {
        let (history, sheet) = with_quantities();
        let mut h = harness(history);
        assert!(
            h.query_by_label("Quantity: 1  ANA").is_none(),
            "Cast Members do not count in the day, so they have no boxes"
        );
        h.get_by_label("Quantity: PASSENGERS").focus();
        h.run();
        h.get_by_label("Quantity: PASSENGERS").type_text("3x5");
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        let passengers =
            |h: &Harness<State>| h.state().1.schedule().sheet(sheet).unwrap().elements[1];
        assert_eq!(passengers(&h).quantity, Some(35), "digits only");

        h.get_by_label("Use in Daily Qty: PASSENGERS").click();
        h.run();
        assert!(!passengers(&h).in_daily_qty);
        assert_eq!(passengers(&h).quantity, Some(35));
        assert!(h.state_mut().1.undo());
        assert!(passengers(&h).in_daily_qty);
        assert!(h.state_mut().1.undo());
        assert_eq!(passengers(&h).quantity, None);
    }

    #[test]
    fn new_sheet_button_adds_and_selects_a_sheet() {
        let mut h = harness(History::new(Schedule::with_builtin_categories("T")));
        h.get_by_label("NEW SHEET").click();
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
        h.get_by_label("Last sheet").click();
        h.run();
        assert_eq!(h.state().0.selected(), Some(ids[2]));
        h.get_by_label("Previous sheet").click();
        h.run();
        assert_eq!(h.state().0.selected(), Some(ids[1]));
        h.get_by_label("First sheet").click();
        h.run();
        assert_eq!(h.state().0.selected(), Some(ids[0]));
    }

    #[test]
    fn merge_and_delete_buttons_edit_the_document() {
        let mut h = harness(with_sheets(3));
        h.get_by_label("MERGE").click();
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
            // The words, and the box that they name.
            let found = h.query_all_by_label(&field.label()).count();
            assert!(found >= 2, "{}: {found}", field.label());
        }
    }
}

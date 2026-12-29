//! The Strip Designer: how strips, day bars and banners look, and the strip colours.

use egui::{RichText, vec2};
use ksched_core::board::{BANNER_COLOR, UNIT_BANNER_COLOR};
use ksched_core::command::Command;
use ksched_core::design::{
    Align, BarDesign, ColorRule, FieldKind, Lines, MAX_ROWS, StripKind, StripLayout, VAlign,
    strip_colors,
};
use ksched_core::{Banner, BoardCommand, BoardId, History, Item, LayoutId, Schedule};
use ksched_engine::{DayInfo, Segment, shoot_calendar};
use ksched_i18n::t;
use ksched_layout::draw;
use ksched_layout::{
    Bar, ResolvedStrip, available_fields, category_name, default_design, field_name, resolve_bar,
    resolve_strip, text_color_for,
};
use ksched_ui::{Icon, Tokens, fonts, widgets};

use crate::canvas::{self, Carried};
use crate::looks;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Layout,
    Colors,
}

pub struct DesignerState {
    board: BoardId,
    layout: StripLayout,
    saved: StripLayout,
    colors: Vec<ColorRule>,
    saved_colors: Vec<ColorRule>,
    tab: Tab,
    /// The kind of strip being designed.
    kind: StripKind,
    /// The selected cell: row and place.
    cell: Option<(usize, usize)>,
    /// Which strip, day or banner the preview shows.
    shown: usize,
    /// The result of the last import or export, shown under the buttons.
    message: String,
}

impl DesignerState {
    pub fn new(s: &Schedule, board: BoardId, layout: LayoutId) -> Self {
        let layout = s
            .layout(layout)
            .or_else(|| s.layouts().first())
            .cloned()
            .expect("a schedule has a layout");
        DesignerState {
            board,
            saved: layout.clone(),
            layout,
            colors: s.color_rules().to_vec(),
            saved_colors: s.color_rules().to_vec(),
            tab: Tab::Layout,
            kind: StripKind::Strip,
            cell: None,
            shown: 0,
            message: String::new(),
        }
    }

    fn dirty(&self) -> bool {
        self.layout != self.saved || self.colors != self.saved_colors
    }

    /// Writes the working copy to the document (one undo step).
    fn apply(&mut self, history: &mut History) {
        let mut commands = Vec::new();
        if self.layout != self.saved {
            commands.push(Command::Board(BoardCommand::UpdateLayout(
                self.layout.clone(),
            )));
        }
        if self.colors != self.saved_colors {
            commands.push(Command::Board(BoardCommand::SetColorRules(
                self.colors.clone(),
            )));
        }
        if !commands.is_empty() && history.execute(Command::Compound(commands)).is_ok() {
            self.saved = self.layout.clone();
            self.saved_colors = self.colors.clone();
        }
    }

    /// Saves the layout being edited as a `.kslayout` file.
    fn export(&mut self, s: &Schedule) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                t!("files_ui.layout_filter"),
                &[ksched_io::portable::LAYOUT_EXT],
            )
            .set_file_name(format!(
                "{}.{}",
                self.layout.name,
                ksched_io::portable::LAYOUT_EXT
            ))
            .save_file();
        let Some(path) = picked else { return };
        self.message = match ksched_io::portable::export_layout(s, &self.layout)
            .map_err(|e| e.to_string())
            .and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
        {
            Ok(()) => t!(
                "files_ui.layout_exported",
                name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
            Err(e) => t!("file_actions.error", message = e),
        };
    }

    /// Adds the layout of a `.kslayout` file to the schedule and opens it here.
    fn import(&mut self, history: &mut History) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                t!("files_ui.layout_filter"),
                &[ksched_io::portable::LAYOUT_EXT],
            )
            .pick_file();
        let Some(path) = picked else { return };
        self.message = match std::fs::read(&path).map_err(|e| e.to_string()) {
            Ok(bytes) => self.add_imported(history, &bytes),
            Err(e) => t!("file_actions.error", message = e),
        };
    }

    /// Inserts a layout from file bytes (used by [`Self::import`]; tested without a dialog).
    fn add_imported(&mut self, history: &mut History, bytes: &[u8]) -> String {
        let id = history.schedule_mut_for_ids().new_layout_id();
        match ksched_io::portable::import_layout(history.schedule(), bytes, id) {
            Ok(imported) => {
                let name = imported.layout.name.clone();
                let index = history.schedule().layouts().len();
                if let Err(e) = history.execute(Command::Board(BoardCommand::InsertLayout {
                    index,
                    layout: imported.layout,
                })) {
                    return t!("file_actions.error", message = e);
                }
                self.load(history.schedule(), id);
                let mut text = t!("files_ui.layout_imported", name = name);
                if !imported.missing.is_empty() {
                    text.push(' ');
                    text.push_str(&t!(
                        "files_ui.missing_categories",
                        names = imported.missing.join(", ")
                    ));
                }
                text
            }
            Err(e) => t!("file_actions.error", message = e),
        }
    }

    fn load(&mut self, s: &Schedule, id: LayoutId) {
        if let Some(l) = s.layout(id) {
            self.layout = l.clone();
            self.saved = l.clone();
            self.cell = None;
        }
    }
}

fn kind_name(kind: StripKind) -> String {
    match kind {
        StripKind::Strip => t!("board.strip"),
        StripKind::DayBreak => t!("board.day_break"),
        StripKind::ShootDay => t!("board.shoot_day"),
        StripKind::Banner => t!("board.banner"),
        StripKind::UnitBanner => t!("board_banner.unit_banner"),
    }
}

fn lines_name(lines: Lines) -> String {
    match lines {
        Lines::All => t!("common.all"),
        Lines::Vertical => t!("designer.lines_vertical"),
        Lines::Horizontal => t!("designer.lines_horizontal"),
        Lines::None => t!("common.none"),
    }
}

/// Shows the designer. Returns `false` when it should close.
pub fn show(
    state: &mut DesignerState,
    ctx: &egui::Context,
    tokens: &Tokens,
    history: &mut History,
) -> bool {
    let mut close = false;
    let screen = ctx.content_rect().size();
    let width = (screen.x - 60.0).clamp(420.0, 1080.0);
    egui::Window::new(t!("designer.title"))
        .collapsible(false)
        .resizable(false)
        .fixed_size(vec2(width, (screen.y - 90.0).max(200.0)))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            // The buttons stay in view at the bottom, however tall the strip is.
            let buttons = ui.spacing().interact_size.y + 16.0;
            egui::ScrollArea::vertical()
                .id_salt("designer")
                .auto_shrink(false)
                .max_height((ui.available_height() - buttons).max(100.0))
                .show(ui, |ui| {
                    top(state, ui, history);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut state.tab, Tab::Layout, t!("designer.tab_layout"));
                        ui.selectable_value(&mut state.tab, Tab::Colors, t!("designer.tab_colors"));
                    });
                    ui.add_space(6.0);
                    match state.tab {
                        Tab::Layout => layout_tab(state, ui, tokens, history.schedule()),
                        Tab::Colors => {
                            egui::ScrollArea::vertical()
                                .max_height((screen.y - 420.0).max(120.0))
                                .show(ui, |ui| colors_tab(state, ui, tokens));
                        }
                    }
                    ui.separator();
                    if !state.message.is_empty() {
                        ui.label(RichText::new(&state.message).color(tokens.text_dim));
                    }
                    preview(state, ui, tokens, history.schedule());
                });
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::primary_button(ui, tokens, t!("common.save_and_close")).clicked() {
                    state.apply(history);
                    close = true;
                }
                if ui
                    .add_enabled(state.dirty(), egui::Button::new(t!("board_screen.apply")))
                    .clicked()
                {
                    state.apply(history);
                }
                if ui.button(t!("common.cancel")).clicked() {
                    close = true;
                }
            });
        });
    !close
}

fn top(state: &mut DesignerState, ui: &mut egui::Ui, history: &mut History) {
    let layouts: Vec<(LayoutId, String)> = history
        .schedule()
        .layouts()
        .iter()
        .map(|l| (l.id, l.name.clone()))
        .collect();
    let in_use_by_board = history
        .schedule()
        .board(state.board)
        .is_some_and(|b| b.layout == state.layout.id);
    ui.horizontal_wrapped(|ui| {
        ui.label(t!("board.layout"));
        egui::ComboBox::from_id_salt("designer-layout")
            .selected_text(state.saved.name.clone())
            .show_ui(ui, |ui| {
                for (id, name) in &layouts {
                    if ui.selectable_label(*id == state.layout.id, name).clicked()
                        && *id != state.layout.id
                    {
                        state.apply(history);
                        state.load(history.schedule(), *id);
                    }
                }
            });
        ui.add(
            egui::TextEdit::singleline(&mut state.layout.name)
                .desired_width(160.0)
                .hint_text(t!("designer.layout_name")),
        );
        if ui
            .add_enabled(
                !in_use_by_board,
                egui::Button::new(t!("designer.use_for_board")),
            )
            .clicked()
        {
            state.apply(history);
            let _ = history.execute(Command::Board(BoardCommand::SetBoardLayout {
                board: state.board,
                layout: state.layout.id,
            }));
        }
        if ui.button(t!("designer.duplicate")).clicked() {
            state.apply(history);
            let mut copy = state.layout.clone();
            copy.id = history.schedule_mut_for_ids().new_layout_id();
            copy.name = t!("board_screen.copy_of", name = state.layout.name);
            let (id, index) = (copy.id, history.schedule().layouts().len());
            if history
                .execute(Command::Board(BoardCommand::InsertLayout {
                    index,
                    layout: copy,
                }))
                .is_ok()
            {
                state.load(history.schedule(), id);
            }
        }
        if ui.button(t!("files_ui.export_layout")).clicked() {
            state.export(history.schedule());
        }
        if ui.button(t!("files_ui.import_layout")).clicked() {
            state.import(history);
        }
        let deletable = layouts.len() > 1
            && !history
                .schedule()
                .boards()
                .iter()
                .any(|b| b.layout == state.layout.id);
        if ui
            .add_enabled(deletable, egui::Button::new(t!("designer.delete")))
            .clicked()
        {
            let id = state.layout.id;
            if history
                .execute(Command::Board(BoardCommand::RemoveLayout(id)))
                .is_ok()
                && let Some(first) = history.schedule().layouts().first().map(|l| l.id)
            {
                state.load(history.schedule(), first);
            }
        }
    });
}

fn layout_tab(state: &mut DesignerState, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
    ui.horizontal_wrapped(|ui| {
        widgets::caption(ui, tokens, &t!("designer.type"));
        for kind in StripKind::ALL {
            if ui
                .selectable_label(state.kind == kind, kind_name(kind))
                .clicked()
            {
                (state.kind, state.cell, state.shown) = (kind, None, 0);
            }
        }
    });
    let kind = state.kind;
    let own = state.layout.design(kind);
    let usual = own.is_none();
    let before = own.unwrap_or_else(|| default_design(kind, s));
    let mut design = before.clone();
    let mut reset = false;
    ui.horizontal_wrapped(|ui| {
        widgets::caption(ui, tokens, &t!("board.lines"));
        egui::ComboBox::from_id_salt("designer-lines")
            .width(90.0)
            .selected_text(lines_name(design.lines))
            .show_ui(ui, |ui| {
                for lines in Lines::ALL {
                    ui.selectable_value(&mut design.lines, lines, lines_name(lines));
                }
            });
        ui.add_enabled_ui(design.lines != Lines::None, |ui| {
            ui.selectable_value(&mut design.dotted, false, t!("board.solid"));
            ui.selectable_value(&mut design.dotted, true, t!("board.dotted"));
        });
        ui.add_space(10.0);
        let fill = match kind {
            StripKind::Strip => None,
            StripKind::DayBreak | StripKind::ShootDay => Some(sample(kind, state, s).fill),
            StripKind::Banner => Some(BANNER_COLOR),
            StripKind::UnitBanner => Some(UNIT_BANNER_COLOR),
        };
        if let Some(fill) = fill {
            looks::color(ui, &mut design.fill, fill, &t!("designer.background"));
            let button = egui::Button::new(t!("designer.usual_look"));
            reset = ui.add_enabled(!usual, button).clicked();
        } else {
            ui.checkbox(
                &mut state.layout.show_conflicts,
                t!("designer_flags.show_conflicts"),
            );
            ui.checkbox(
                &mut state.layout.show_red_flags,
                t!("designer_flags.show_red_flags"),
            );
        }
    });
    ui.add_space(6.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(190.0, 250.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| field_list(ui, tokens, s, kind, &mut design, &mut state.cell),
        );
        ui.add_space(8.0);
        ui.vertical(|ui| {
            canvas::show(ui, tokens, s, &mut design, &mut state.cell);
            ui.horizontal(|ui| {
                let more = egui::Button::new(t!("designer.add_row"));
                if ui.add_enabled(design.rows.len() < MAX_ROWS, more).clicked() {
                    design.rows.push(Vec::new());
                }
                ui.label(RichText::new(t!("designer.canvas_help")).color(tokens.text_dim));
            });
            ui.add_space(4.0);
            cell_options(ui, tokens, s, &mut design, &mut state.cell);
        });
    });
    if reset {
        state.layout.set_design(kind, None);
        state.cell = None;
    } else if design != before {
        state.layout.set_design(kind, Some(design));
    }
}

/// The fields that can be dragged onto the strip. A click adds one after the selected cell.
fn field_list(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    s: &Schedule,
    kind: StripKind,
    design: &mut BarDesign,
    selected: &mut Option<(usize, usize)>,
) {
    ui.label(RichText::new(t!("board.available_fields")).family(fonts::semibold()));
    egui::ScrollArea::vertical()
        .id_salt(("fields", kind))
        .auto_shrink([false, false])
        .max_height(228.0)
        .show(ui, |ui| {
            for field in available_fields(kind, s) {
                let name = field_name(&field);
                let button = egui::Button::new(&name)
                    .sense(egui::Sense::click_and_drag())
                    .min_size(vec2(ui.available_width() - 8.0, 22.0));
                let resp = ui.add(button).on_hover_text(t!("designer.field_hint"));
                resp.dnd_set_drag_payload(Carried::New(field.clone()));
                if resp.dragged()
                    && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
                {
                    let layer = egui::LayerId::new(egui::Order::Tooltip, resp.id);
                    let painter = ui.ctx().layer_painter(layer);
                    painter.debug_text(
                        pos + vec2(12.0, 8.0),
                        egui::Align2::LEFT_TOP,
                        tokens.accent_ink,
                        &name,
                    );
                }
                if resp.clicked() {
                    *selected = Some(canvas::add(design, *selected, &field));
                }
            }
        });
}

/// How the selected cell looks.
fn cell_options(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    s: &Schedule,
    design: &mut BarDesign,
    selected: &mut Option<(usize, usize)>,
) {
    let rows = design.rows.len();
    let place = selected.filter(|(r, c)| design.rows.get(*r).is_some_and(|x| *c < x.len()));
    let Some((row, col)) = place else {
        *selected = None;
        ui.label(RichText::new(t!("designer.pick_a_cell")).color(tokens.text_dim));
        return;
    };
    let cell = &mut design.rows[row][col];
    let mut remove = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(field_name(&cell.field)).family(fonts::semibold()));
        if let Some(current) = cell.field.category() {
            egui::ComboBox::from_id_salt("cell-category")
                .width(170.0)
                .selected_text(category_name(s, current))
                .show_ui(ui, |ui| {
                    for c in s.categories() {
                        let name = category_name(s, c.id);
                        if ui.selectable_label(c.id == current, name).clicked() {
                            cell.field = cell.field.with_category(c.id);
                        }
                    }
                });
        }
        if let FieldKind::CustomText(text) = &mut cell.field {
            let caption = ui.label(t!("designer.custom_text"));
            ui.add(egui::TextEdit::singleline(text).desired_width(150.0))
                .labelled_by(caption.id);
        }
        remove = widgets::icon_button(ui, Icon::Trash, &t!("designer.remove_cell")).clicked();
    });
    ui.horizontal_wrapped(|ui| {
        looks::size(ui, "cell-size", &mut cell.size);
        looks::font_style(ui, &mut cell.style.bold, &mut cell.style.italic);
        ui.add_space(8.0);
        for a in [Align::Left, Align::Center, Align::Right] {
            ui.selectable_value(&mut cell.align, a, looks::align_name(a));
        }
        ui.add_space(8.0);
        for (v, name) in [
            (VAlign::Top, t!("designer.valign_top")),
            (VAlign::Middle, t!("designer.valign_middle")),
            (VAlign::Bottom, t!("designer.valign_bottom")),
        ] {
            ui.selectable_value(&mut cell.style.valign, v, name);
        }
        ui.add_space(8.0);
        let name = t!("designer.text_color");
        looks::color(ui, &mut cell.style.color, [0x1A, 0x17, 0x1B], &name);
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut cell.style.scale_height,
            t!("board.scale_height_to_content"),
        );
        let below = rows - 1 - row;
        if below > 0 {
            ui.add_space(8.0);
            ui.label(t!("designer.rows_covered"));
            for n in 0..=below as u8 {
                let label = (n + 1).to_string();
                ui.selectable_value(&mut cell.style.merge_down, n, label);
            }
        }
    });
    if remove {
        design.rows[row].remove(col);
        *selected = None;
    }
}

fn colors_tab(state: &mut DesignerState, ui: &mut egui::Ui, tokens: &Tokens) {
    ui.label(RichText::new(t!("designer.colors_help")).color(tokens.text_dim));
    let (mut up, mut down, mut remove) = (None, None, None);
    let count = state.colors.len();
    for (i, rule) in state.colors.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(t!("designer.rule_ie"));
            optional_text(ui, &mut rule.int_ext);
            ui.label(t!("designer.rule_tod"));
            optional_text(ui, &mut rule.time_of_day);
            ui.label(t!("designer.background"));
            ui.color_edit_button_srgb(&mut rule.fill);
            let usual = text_color_for(rule.fill);
            looks::color(ui, &mut rule.text, usual, &t!("designer.text_color"));
            if ksched_ui::widgets::icon_button_enabled(
                ui,
                i > 0,
                ksched_ui::Icon::Up,
                &t!("common.move_up"),
            )
            .clicked()
            {
                up = Some(i);
            }
            if ksched_ui::widgets::icon_button_enabled(
                ui,
                i + 1 < count,
                ksched_ui::Icon::Down,
                &t!("common.move_down"),
            )
            .clicked()
            {
                down = Some(i);
            }
            if ksched_ui::widgets::icon_button(ui, ksched_ui::Icon::Close, &t!("common.remove"))
                .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = up {
        state.colors.swap(i, i - 1);
    }
    if let Some(i) = down {
        state.colors.swap(i, i + 1);
    }
    if let Some(i) = remove {
        state.colors.remove(i);
    }
    if ui.button(t!("designer.add_rule")).clicked() {
        state.colors.push(ColorRule {
            int_ext: None,
            time_of_day: None,
            fill: [0xD9, 0xD9, 0xD9],
            text: None,
        });
    }
}

/// A text box where empty means "any" (`None`).
fn optional_text(ui: &mut egui::Ui, value: &mut Option<String>) {
    let mut text = value.clone().unwrap_or_default();
    let resp = ui.add(
        egui::TextEdit::singleline(&mut text)
            .desired_width(70.0)
            .hint_text(t!("designer.any")),
    );
    if resp.changed() {
        *value = if text.trim().is_empty() {
            None
        } else {
            Some(text.trim().to_uppercase())
        };
    }
}

/// How many strips, days or banners there are to look at.
fn preview_count(kind: StripKind, state: &DesignerState, s: &Schedule) -> usize {
    match kind {
        StripKind::Strip => s.sheets().count(),
        StripKind::DayBreak | StripKind::ShootDay => days(state, s).len(),
        _ => banners(kind, state, s).len(),
    }
}

fn days(state: &DesignerState, s: &Schedule) -> Vec<DayInfo> {
    let board = s.board(state.board);
    let subs = board.map(|b| b.sub_boards.as_slice()).unwrap_or_default();
    subs.iter()
        .filter_map(|sub| shoot_calendar(s, state.board, sub.id))
        .flat_map(|c| c.days)
        .collect()
}

fn banners(kind: StripKind, state: &DesignerState, s: &Schedule) -> Vec<(Banner, Segment)> {
    let Some(board) = s.board(state.board) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for sub in &board.sub_boards {
        let calendar = shoot_calendar(s, board.id, sub.id).unwrap_or_default();
        for item in &sub.items {
            if let Item::Banner(id) = item
                && let Some(b) = board.banner(*id)
                && b.is_unit() == (kind == StripKind::UnitBanner)
            {
                let segment = calendar.units.get(id).cloned().unwrap_or_default();
                out.push((b.clone(), segment));
            }
        }
    }
    out
}

/// What the preview shows: one of the schedule's own, or an example if there is none yet.
fn sample(kind: StripKind, state: &DesignerState, s: &Schedule) -> ResolvedStrip {
    match kind {
        StripKind::Strip => {
            let sheet =
                s.sheets()
                    .nth(state.shown)
                    .cloned()
                    .unwrap_or_else(|| ksched_core::Sheet {
                        scene_number: "12A".into(),
                        int_ext: "EXT".into(),
                        set: "ROOFTOP".into(),
                        time_of_day: "NIGHT".into(),
                        pages: ksched_core::PageCount::new(1, 3),
                        description: "Ana confronts Ben.".into(),
                        ..Default::default()
                    });
            let all = days(state, s);
            let day = all.iter().find(|d| d.strips.contains(&sheet.id));
            let mut strip = resolve_strip(&state.layout, &sheet, s, day);
            if !sheet.is_omitted() {
                let (ie, tod) = (&sheet.int_ext, &sheet.time_of_day);
                let (fill, text) = strip_colors(&state.colors, ie, tod);
                strip.fill = fill;
                strip.ink = text.unwrap_or_else(|| text_color_for(fill));
            }
            strip
        }
        StripKind::DayBreak | StripKind::ShootDay => {
            let day = days(state, s).into_iter().nth(state.shown);
            let day = &day.unwrap_or(DayInfo {
                day_break: Default::default(),
                number: 1,
                date: None,
                strips: Vec::new(),
                totals: Default::default(),
            });
            let board = s.board(state.board);
            let found = board.and_then(|b| b.day_break(day.day_break));
            let label = found.map_or("", |d| d.label.as_str());
            let bar = match kind {
                StripKind::ShootDay => Bar::ShootDay { day, label },
                _ => Bar::DayBreak { day, label },
            };
            resolve_bar(&state.layout, &bar, s)
        }
        StripKind::Banner | StripKind::UnitBanner => {
            let found = banners(kind, state, s).into_iter().nth(state.shown);
            let (banner, segment) = found.unwrap_or_else(|| {
                let example = Banner {
                    text: t!("board.banner"),
                    duration_minutes: 30,
                    // No such element: only what makes it a Unit Banner.
                    unit: (kind == StripKind::UnitBanner).then(Default::default),
                    ..Default::default()
                };
                (example, Segment::default())
            });
            let bar = Bar::Banner {
                banner: &banner,
                segment: Some(&segment),
            };
            resolve_bar(&state.layout, &bar, s)
        }
    }
}

fn preview(state: &mut DesignerState, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
    let kind = match state.tab {
        Tab::Layout => state.kind,
        Tab::Colors => StripKind::Strip,
    };
    let count = preview_count(kind, state, s);
    state.shown = state.shown.min(count.saturating_sub(1));
    ui.horizontal(|ui| {
        ui.label(RichText::new(t!("designer.preview")).color(tokens.text_dim));
        let shown = state.shown;
        let previous = t!("board_screen.previous");
        if widgets::icon_button_enabled(ui, shown > 0, Icon::Previous, &previous).clicked() {
            state.shown -= 1;
        }
        let next = t!("board_screen.next");
        if widgets::icon_button_enabled(ui, shown + 1 < count, Icon::Next, &next).clicked() {
            state.shown += 1;
        }
    });
    let strip = sample(kind, state, s);
    let width = ui.available_width();
    let height = draw::strip_height(&strip, width, 1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    let mut ops = Vec::new();
    draw::strip(&mut ops, &strip, (0.0, 0.0), width, 1.0);
    ksched_ui::draw::paint(&ui.painter_at(rect.expand(1.0)), rect.min, 1.0, &ops, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::design::{Cell, default_layout};
    use ksched_core::{Category, Schedule};

    #[test]
    fn importing_a_layout_adds_it_selects_it_and_reports_missing_categories() {
        // A layout written by a schedule that has a "Drones" category.
        let mut a = History::new(Schedule::with_builtin_categories("A"));
        let drones = a.schedule_mut_for_ids().new_category_id();
        a.execute(Command::InsertCategory(Category {
            id: drones,
            name: "Drones".into(),
            ..Default::default()
        }))
        .unwrap();
        let mut layout = default_layout(LayoutId(1), "Drone strip", None);
        layout.rows[0].push(Cell::new(FieldKind::Element(drones), 20));
        let bytes = ksched_io::portable::export_layout(a.schedule(), &layout).unwrap();

        let mut b = History::new(Schedule::with_builtin_categories("B"));
        let first = b.schedule().layouts()[0].id;
        let mut state = DesignerState::new(b.schedule(), b.schedule().boards()[0].id, first);
        let message = state.add_imported(&mut b, &bytes);
        assert!(
            message.contains("Imported layout Drone strip") && message.contains("Drones"),
            "{message}"
        );
        assert_eq!(b.schedule().layouts().len(), 2);
        assert_eq!(state.layout.name, "Drone strip");
        assert_eq!(state.layout.rows[0].last().unwrap().field, FieldKind::Space);
        assert!(b.undo(), "one undo step");
        assert_eq!(b.schedule().layouts().len(), 1);

        let bad = state.add_imported(&mut b, b"junk");
        assert!(bad.starts_with("Error"), "{bad}");
    }
}

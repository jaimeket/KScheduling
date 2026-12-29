//! Red flags in the UI: the type manager, the add-flag dialog, a per-element list, and the global
//! "Conflicts & Red Flags" flyout.

mod screen;

pub use screen::{FlagsEvent, RedFlagsScreen};

use egui::{Align2, Color32, RichText, vec2};
use jiff::civil::Date;
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, ElementId, History, RedFlag, RedFlagId, RedFlagType, RedFlagTypeId,
    Schedule, SheetId, SubBoardId, ops,
};
use ksched_engine::conflicts::{conflicts, red_flag_hits};
use ksched_i18n::t;
use ksched_ui::widgets::Named as _;
use ksched_ui::{Tokens, fonts};

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Colours offered for red flag types.
pub const SWATCHES: [[u8; 3]; 8] = [
    [0xC0, 0x39, 0x2B],
    [0xE8, 0x66, 0x4F],
    [0xF0, 0xA9, 0x3B],
    [0xE8, 0xD0, 0x4A],
    [0x2D, 0x9D, 0x78],
    [0x4F, 0x8F, 0xD6],
    [0x8E, 0x6F, 0xD0],
    [0xB0, 0xB0, 0xB0],
];

/// Dialogs shared by the screens that handle red flags. Each screen owns one.
#[derive(Default)]
pub struct FlagsUi {
    types_open: bool,
    new_type: String,
    new_color: usize,
    add: Option<AddFlag>,
    edit: Option<EditFlag>,
}

struct EditFlag {
    flag: RedFlag,
    date: String,
    error: bool,
}

struct AddFlag {
    element: Option<ElementId>,
    kind: Option<RedFlagTypeId>,
    from: String,
    to: String,
    note: String,
    search: String,
    error: bool,
}

impl FlagsUi {
    pub fn open_types(&mut self) {
        self.types_open = true;
    }

    /// Opens the add dialog, optionally for an element and a first date.
    pub fn open_add(&mut self, element: Option<ElementId>, date: Option<Date>) {
        let day = date.map(|d| d.to_string()).unwrap_or_default();
        self.add = Some(AddFlag {
            element,
            kind: None,
            from: day.clone(),
            to: day,
            note: String::new(),
            search: String::new(),
            error: false,
        });
    }

    pub fn is_open(&self) -> bool {
        self.types_open || self.add.is_some() || self.edit.is_some()
    }

    pub fn show(&mut self, ctx: &egui::Context, history: &mut History) {
        if self.types_open {
            self.types_dialog(ctx, history);
        }
        if self.add.is_some() {
            self.add_dialog(ctx, history);
        }
        if self.edit.is_some() {
            self.edit_dialog(ctx, history);
        }
    }

    pub fn open_edit(&mut self, flag: RedFlag) {
        self.edit = Some(EditFlag {
            date: flag.date.to_string(),
            flag,
            error: false,
        });
    }

    #[cfg(test)]
    fn edit_for_test(&mut self, date: &str, note: &str) {
        let edit = self.edit.as_mut().unwrap();
        edit.date = date.into();
        edit.flag.note = note.into();
    }

    fn edit_dialog(&mut self, ctx: &egui::Context, history: &mut History) {
        let Some(edit) = self.edit.as_mut() else {
            return;
        };
        let mut answer = None;
        egui::Window::new(t!("flags_ui.edit_flag"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let s = history.schedule();
                let name = s.element(edit.flag.element).map_or("", |e| e.name.as_str());
                ui.label(RichText::new(name).family(fonts::semibold()));
                ui.horizontal_wrapped(|ui| {
                    for kind in s.red_flag_types() {
                        let text = RichText::new(format!("● {}", kind.name)).color(rgb(kind.color));
                        ui.selectable_value(&mut edit.flag.kind, kind.id, text);
                    }
                });
                for (name, text, width) in [
                    (t!("flags_ui.col_date"), &mut edit.date, 90.0),
                    (t!("flags_ui.flag_note"), &mut edit.flag.note, 240.0),
                ] {
                    ui.horizontal(|ui| {
                        let name = ui.label(name);
                        ui.add(egui::TextEdit::singleline(text).desired_width(width))
                            .labelled_by(name.id);
                    });
                }
                if edit.error {
                    let text = t!("flags_ui.flag_dates");
                    ui.colored_label(ui.visuals().error_fg_color, text);
                }
                let main = t!("common.save_and_close");
                answer = ksched_ui::widgets::dialog_buttons(ui, true, &main);
            });
        match answer {
            Some(true) => match edit.date.trim().parse::<Date>() {
                Ok(date) => {
                    let mut flag = edit.flag.clone();
                    flag.date = date;
                    if history.schedule().red_flag(flag.id) != Some(&flag) {
                        let _ = history.execute(Command::Board(BoardCommand::UpdateRedFlag(flag)));
                    }
                    self.edit = None;
                }
                Err(_) => edit.error = true,
            },
            Some(false) => self.edit = None,
            None => {}
        }
    }

    fn types_dialog(&mut self, ctx: &egui::Context, history: &mut History) {
        let types: Vec<RedFlagType> = history.schedule().red_flag_types().to_vec();
        let mut close = false;
        egui::Window::new(t!("flags_ui.types_title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let mut commands = Vec::new();
                for (i, kind) in types.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let mut edited = kind.clone();
                        ui.label(RichText::new("●").color(rgb(kind.color)).size(16.0));
                        if kind.builtin {
                            ui.label(RichText::new(&kind.name).strong());
                            ui.label(RichText::new(t!("flags_ui.builtin_type")).weak());
                        } else {
                            let resp = ui
                                .add(
                                    egui::TextEdit::singleline(&mut edited.name)
                                        .desired_width(140.0),
                                )
                                .named(t!("flags_ui.type_name"));
                            if resp.lost_focus()
                                && edited.name != kind.name
                                && !edited.name.trim().is_empty()
                            {
                                commands.push(Command::Board(BoardCommand::UpdateRedFlagType(
                                    edited.clone(),
                                )));
                            }
                        }
                        for swatch in SWATCHES {
                            let selected = kind.color == swatch;
                            let button = egui::Button::new("")
                                .fill(rgb(swatch))
                                .min_size(vec2(14.0, 14.0))
                                .stroke(if selected {
                                    egui::Stroke::new(2.0, ui.visuals().strong_text_color())
                                } else {
                                    egui::Stroke::NONE
                                });
                            if ui.add(button).clicked() && !selected {
                                let mut changed = kind.clone();
                                changed.color = swatch;
                                commands
                                    .push(Command::Board(BoardCommand::UpdateRedFlagType(changed)));
                            }
                        }
                        if ksched_ui::widgets::icon_button_enabled(
                            ui,
                            i > 1,
                            ksched_ui::Icon::Up,
                            &t!("common.move_up"),
                        )
                        .clicked()
                        {
                            commands.push(Command::Board(BoardCommand::MoveRedFlagType {
                                id: kind.id,
                                to: i - 1,
                            }));
                        }
                        if ksched_ui::widgets::icon_button_enabled(
                            ui,
                            i > 0 && i + 1 < types.len(),
                            ksched_ui::Icon::Down,
                            &t!("common.move_down"),
                        )
                        .clicked()
                        {
                            commands.push(Command::Board(BoardCommand::MoveRedFlagType {
                                id: kind.id,
                                to: i + 1,
                            }));
                        }
                        if ksched_ui::widgets::icon_button_enabled(
                            ui,
                            !kind.builtin,
                            ksched_ui::Icon::Close,
                            &t!("common.remove"),
                        )
                        .clicked()
                            && let Ok(cmd) = ops::remove_red_flag_type(history.schedule(), kind.id)
                        {
                            commands.push(cmd);
                        }
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_type)
                            .hint_text(t!("flags_ui.type_name"))
                            .desired_width(140.0),
                    )
                    .named(t!("flags_ui.type_name"));
                    for (i, swatch) in SWATCHES.iter().enumerate() {
                        let button = egui::Button::new("")
                            .fill(rgb(*swatch))
                            .min_size(vec2(14.0, 14.0))
                            .stroke(if self.new_color == i {
                                egui::Stroke::new(2.0, ui.visuals().strong_text_color())
                            } else {
                                egui::Stroke::NONE
                            });
                        if ui.add(button).clicked() {
                            self.new_color = i;
                        }
                    }
                    if ui.button(t!("flags_ui.add_type")).clicked()
                        && !self.new_type.trim().is_empty()
                    {
                        let id = history.schedule_mut_for_ids().new_red_flag_type_id();
                        let kind = RedFlagType {
                            id,
                            name: self.new_type.trim().to_string(),
                            color: SWATCHES[self.new_color],
                            builtin: false,
                        };
                        commands.push(Command::Board(BoardCommand::InsertRedFlagType {
                            index: usize::MAX,
                            kind,
                        }));
                        self.new_type.clear();
                    }
                });
                ui.add_space(6.0);
                if ui.button(t!("common.close")).clicked() {
                    close = true;
                }
                for c in commands {
                    let _ = history.execute(c);
                }
            });
        if close {
            self.types_open = false;
        }
    }

    fn add_dialog(&mut self, ctx: &egui::Context, history: &mut History) {
        let Some(dialog) = self.add.as_mut() else {
            return;
        };
        let types: Vec<RedFlagType> = history.schedule().red_flag_types().to_vec();
        if dialog.kind.is_none() {
            dialog.kind = types.get(1).or(types.first()).map(|t| t.id);
        }
        let mut answer = None;
        egui::Window::new(t!("flags_ui.add_flag_title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let s = history.schedule();
                ui.label(t!("flags_ui.flag_element"));
                match dialog.element.and_then(|e| s.element(e)) {
                    Some(e) => {
                        if ui
                            .button(&e.name)
                            .on_hover_text(t!("common.remove"))
                            .clicked()
                        {
                            dialog.element = None;
                        }
                    }
                    None => {
                        ui.add(
                            egui::TextEdit::singleline(&mut dialog.search)
                                .hint_text(t!("flags_ui.flag_search"))
                                .desired_width(220.0),
                        )
                        .named(t!("flags_ui.flag_search"));
                        let needle = dialog.search.trim().to_lowercase();
                        for e in s
                            .bookable_elements()
                            .filter(|e| {
                                needle.is_empty() || e.name.to_lowercase().contains(&needle)
                            })
                            .take(6)
                        {
                            if ui.add(egui::Button::new(&e.name).frame(false)).clicked() {
                                dialog.element = Some(e.id);
                            }
                        }
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(t!("flags_ui.flag_type"));
                    for kind in &types {
                        let selected = dialog.kind == Some(kind.id);
                        let text = RichText::new(format!("● {}", kind.name)).color(rgb(kind.color));
                        if ui.selectable_label(selected, text).clicked() {
                            dialog.kind = Some(kind.id);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(t!("flags_ui.flag_from"));
                    ui.add(egui::TextEdit::singleline(&mut dialog.from).desired_width(90.0))
                        .named(t!("flags_ui.flag_from"));
                    ui.label(t!("flags_ui.flag_to"));
                    ui.add(egui::TextEdit::singleline(&mut dialog.to).desired_width(90.0))
                        .named(t!("flags_ui.flag_to"));
                });
                ui.horizontal(|ui| {
                    ui.label(t!("flags_ui.flag_note"));
                    ui.add(egui::TextEdit::singleline(&mut dialog.note).desired_width(220.0))
                        .named(t!("flags_ui.flag_note"));
                });
                if dialog.error {
                    ui.colored_label(ui.visuals().error_fg_color, t!("flags_ui.flag_dates"));
                }
                answer = ksched_ui::widgets::dialog_buttons(
                    ui,
                    dialog.element.is_some() && dialog.kind.is_some(),
                    &t!("flags_ui.add_flag"),
                );
            });
        match answer {
            Some(true) => {
                let (Some(element), Some(kind)) = (dialog.element, dialog.kind) else {
                    return;
                };
                let (from, to) = (
                    dialog.from.trim().parse::<Date>(),
                    dialog.to.trim().parse::<Date>(),
                );
                let to = if dialog.to.trim().is_empty() {
                    from.clone()
                } else {
                    to
                };
                match (from, to) {
                    (Ok(f), Ok(t)) if t >= f => {
                        let note = dialog.note.clone();
                        match ops::add_red_flags(
                            history.schedule_mut_for_ids(),
                            element,
                            kind,
                            f,
                            t,
                            &note,
                        ) {
                            Ok(cmd) => {
                                let _ = history.execute(cmd);
                                self.add = None;
                            }
                            Err(_) => dialog.error = true,
                        }
                    }
                    _ => dialog.error = true,
                }
            }
            Some(false) => self.add = None,
            None => {}
        }
    }
}

/// The red flags of one element, each with a delete button. Returns true if "add" was clicked.
pub fn element_flags(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    history: &mut History,
    element: ElementId,
) -> bool {
    let s = history.schedule();
    let mut flags: Vec<_> = s
        .red_flags()
        .filter(|f| f.element == element)
        .cloned()
        .collect();
    flags.sort_by_key(|f| f.date);
    ui.label(
        RichText::new(t!("flags_ui.element_flags"))
            .family(fonts::semibold())
            .color(tokens.accent_ink),
    );
    if flags.is_empty() {
        ui.label(RichText::new(t!("flags_ui.no_flags_for_element")).color(tokens.text_faint));
    }
    let mut remove: Option<RedFlagId> = None;
    for f in &flags {
        let kind = s.red_flag_type(f.kind);
        ui.horizontal(|ui| {
            ui.label(RichText::new("●").color(kind.map_or(tokens.text_dim, |k| rgb(k.color))));
            ui.label(f.date.to_string());
            ui.label(kind.map(|k| k.name.clone()).unwrap_or_default());
            ui.label(RichText::new(&f.note).color(tokens.text_dim));
            if ksched_ui::widgets::icon_button(ui, ksched_ui::Icon::Close, &t!("common.remove"))
                .clicked()
            {
                remove = Some(f.id);
            }
        });
    }
    if let Some(id) = remove {
        let _ = history.execute(Command::Board(BoardCommand::RemoveRedFlag(id)));
    }
    ui.button(t!("flags_ui.add_flag")).clicked()
}

/// What the flyout asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutEvent {
    /// Show this strip on the Board.
    Reveal { sub: SubBoardId, sheet: SheetId },
}

/// The global "Conflicts & Red Flags" window for a Board and the active Sub-Board.
pub fn flyout(
    ctx: &egui::Context,
    tokens: &Tokens,
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    open: &mut bool,
) -> Option<FlyoutEvent> {
    let mut event = None;
    egui::Window::new(t!("flags_ui.title"))
        .open(open)
        .collapsible(true)
        .default_width(380.0)
        .anchor(Align2::RIGHT_TOP, vec2(-12.0, 90.0))
        .show(ctx, |ui| {
            let found = conflicts(s, board);
            ui.label(
                RichText::new(format!("{} ({})", t!("flags_ui.conflicts"), found.len()))
                    .family(fonts::semibold())
                    .color(tokens.warning),
            );
            if found.is_empty() {
                ui.label(RichText::new(t!("flags_ui.no_conflicts")).color(tokens.text_faint));
            }
            let unit = |id: SubBoardId| {
                s.board(board)
                    .and_then(|b| b.sub_board(id))
                    .map(|x| x.name.clone())
                    .unwrap_or_default()
            };
            for c in &found {
                let name = s
                    .element(c.element)
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                ui.label(
                    RichText::new(t!(
                        "flags_ui.conflict_line",
                        element = name,
                        date = ksched_layout::format_date(c.date)
                    ))
                    .strong(),
                );
                for b in &c.bookings {
                    let scenes: Vec<String> = b
                        .sheets
                        .iter()
                        .filter_map(|id| s.sheet(*id))
                        .map(|sh| sh.scene_number.clone())
                        .collect();
                    let text = t!(
                        "flags_ui.in_unit",
                        unit = unit(b.sub),
                        day = b.day_number,
                        scenes = scenes.join(", ")
                    );
                    ui.horizontal(|ui| {
                        ui.add_space(14.0);
                        if ui.add(egui::Button::new(text).frame(false)).clicked()
                            && let Some(first) = b.sheets.first()
                        {
                            event = Some(FlyoutEvent::Reveal {
                                sub: b.sub,
                                sheet: *first,
                            });
                        }
                    });
                }
            }
            ui.add_space(8.0);
            let hits = red_flag_hits(s, board, sub);
            ui.label(
                RichText::new(format!("{} ({})", t!("flags_ui.red_flags"), hits.len()))
                    .family(fonts::semibold())
                    .color(tokens.danger),
            );
            if hits.is_empty() {
                ui.label(RichText::new(t!("flags_ui.no_red_flags")).color(tokens.text_faint));
            }
            for h in &hits {
                let name = s
                    .element(h.element)
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                let kind = s
                    .red_flag(h.flag)
                    .and_then(|f| s.red_flag_type(f.kind))
                    .map(|k| k.name.clone())
                    .unwrap_or_default();
                let text = t!(
                    "flags_ui.hit_line",
                    element = name,
                    kind = kind,
                    date = ksched_layout::format_date(h.date),
                    day = h.day_number
                );
                if ui.add(egui::Button::new(text).frame(false)).clicked()
                    && let Some(first) = h.sheets.first()
                {
                    event = Some(FlyoutEvent::Reveal {
                        sub: h.sub,
                        sheet: *first,
                    });
                }
            }
        });
    event
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use ksched_core::Schedule;

    type State = (FlagsUi, History, bool);

    fn harness(history: History) -> Harness<'static, State> {
        let mut h = Harness::builder()
            .with_size(vec2(1000.0, 700.0))
            .build_ui_state(
                |ui, (flags, history, ready): &mut State| {
                    if !*ready {
                        fonts::install(ui.ctx());
                        *ready = true;
                        return;
                    }
                    flags.show(ui.ctx(), history);
                },
                (FlagsUi::default(), history, false),
            );
        h.run();
        h
    }

    fn with_element() -> (History, ElementId) {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let cast = h.schedule().categories().next().unwrap().id;
        let e = ops::new_element(h.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
        let id = e.id;
        h.execute(Command::InsertElement(e)).unwrap();
        (h, id)
    }

    #[test]
    fn the_add_dialog_creates_one_flag_per_day_and_one_undo_removes_them() {
        let (history, ana) = with_element();
        let mut h = harness(history);
        h.state_mut()
            .0
            .open_add(Some(ana), Some(jiff::civil::date(2026, 10, 20)));
        h.run_steps(3);
        h.state_mut().0.add.as_mut().unwrap().to = "2026-10-22".into();
        h.run_steps(2);
        h.get_by_label("Add red flag...").click();
        h.run_steps(3);
        let dates: Vec<String> = h
            .state()
            .1
            .schedule()
            .red_flags()
            .map(|f| f.date.to_string())
            .collect();
        assert_eq!(dates, ["2026-10-20", "2026-10-21", "2026-10-22"]);
        assert!(!h.state().0.is_open());
        assert!(h.state_mut().1.undo());
        assert_eq!(h.state().1.schedule().red_flags().count(), 0);
    }

    #[test]
    fn bad_dates_keep_the_dialog_open() {
        let (history, ana) = with_element();
        let mut h = harness(history);
        h.state_mut().0.open_add(Some(ana), None);
        h.run_steps(3);
        h.state_mut().0.add.as_mut().unwrap().from = "nope".into();
        h.run_steps(2);
        h.get_by_label("Add red flag...").click();
        h.run_steps(3);
        assert!(h.state().0.is_open());
        h.get_by_label("Dates must look like 2026-10-16, and the end cannot be before the start.");
        assert_eq!(h.state().1.schedule().red_flags().count(), 0);
    }

    #[test]
    fn types_can_be_added_recoloured_and_the_built_in_one_is_protected() {
        let (history, _) = with_element();
        let mut h = harness(history);
        h.state_mut().0.open_types();
        h.run_steps(3);
        h.get_by_label("Built in");
        h.state_mut().0.new_type = "PTO".into();
        h.run_steps(2);
        h.get_by_label("Add type").click();
        h.run_steps(3);
        let types = h.state().1.schedule().red_flag_types().to_vec();
        assert_eq!(types.len(), 5);
        assert_eq!(types.last().unwrap().name, "PTO");
        assert!(types[0].builtin);
        assert!(h.state_mut().1.undo());
        assert_eq!(h.state().1.schedule().red_flag_types().len(), 4);
    }
}

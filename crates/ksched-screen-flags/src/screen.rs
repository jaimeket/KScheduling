//! The Red Flags tab: elements, dates and a type to flag, and every flag of the schedule in a table.

use ksched_ui::widgets::Named as _;
use std::collections::BTreeSet;

use egui::{Frame, RichText, vec2};
use jiff::civil::Weekday;
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, CategoryId, ElementId, History, RedFlag, RedFlagId, RedFlagTypeId,
    Schedule, SheetId, SubBoardId, ops,
};
use ksched_engine::conflicts::red_flag_hits;
use ksched_i18n::t;
use ksched_layout::category_name;
use ksched_ui::month::DatePicker;
use ksched_ui::{Icon, Tokens, fonts, widgets};

use crate::{FlagsUi, rgb};

/// What the tab asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlagsEvent {
    /// Show this strip on the Board.
    Reveal { sub: SubBoardId, sheet: SheetId },
    /// Open the Red Flag Report with these flags.
    Print(Vec<RedFlagId>),
}

/// The flags to add: every chosen element on every chosen date.
#[derive(Default)]
struct NewFlags {
    category: Option<CategoryId>,
    elements: BTreeSet<ElementId>,
    find: String,
    dates: DatePicker,
    kind: Option<RedFlagTypeId>,
    note: String,
}

pub struct RedFlagsScreen {
    dialogs: FlagsUi,
    new: NewFlags,
    find: String,
    kind: Option<RedFlagTypeId>,
    only_hits: bool,
    /// Only the flags of the elements chosen above.
    only_chosen: bool,
    selected: BTreeSet<RedFlagId>,
    week_start: Weekday,
}

impl Default for RedFlagsScreen {
    fn default() -> Self {
        RedFlagsScreen {
            dialogs: FlagsUi::default(),
            new: NewFlags::default(),
            find: String::new(),
            kind: None,
            only_hits: false,
            only_chosen: false,
            selected: BTreeSet::new(),
            week_start: Weekday::Sunday,
        }
    }
}

impl RedFlagsScreen {
    pub fn set_week_start(&mut self, day: Weekday) {
        self.week_start = day;
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        current: Option<(BoardId, SubBoardId)>,
    ) -> Option<FlagsEvent> {
        let mut event = None;
        let bar = Frame::NONE
            .fill(tokens.panel_bg)
            .inner_margin(egui::Margin::symmetric(10, 5));
        egui::Panel::top(ui.id().with("flags-new"))
            .frame(bar)
            .show(ui, |ui| self.form(ui, tokens, history, current));
        let s = history.schedule();
        self.selected.retain(|id| s.red_flag(*id).is_some());
        let hits = hits(s, current);
        let shown = self.shown(s, &hits);
        egui::Panel::top(ui.id().with("flags-bar"))
            .frame(bar)
            .show(ui, |ui| event = self.bar(ui, tokens, history, &shown));
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(12.0))
            .show(ui, |ui| {
                let clicked = self.table(ui, tokens, history, &shown, &hits);
                event = event.take().or(clicked);
            });
        self.dialogs.show(ui.ctx(), history);
        event
    }

    fn form(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        current: Option<(BoardId, SubBoardId)>,
    ) {
        let s = history.schedule();
        let new = &mut self.new;
        let bookable: BTreeSet<CategoryId> = s.bookable_elements().map(|e| e.category).collect();
        let types = s.red_flag_types();
        if new.category.is_none_or(|c| s.category(c).is_none()) {
            new.category = s.categories().next().map(|c| c.id);
        }
        if new.kind.is_none_or(|k| s.red_flag_type(k).is_none()) {
            new.kind = types.get(1).or(types.first()).map(|k| k.id);
        }
        new.elements.retain(|e| s.element(*e).is_some());
        let mut add = false;
        let title = RichText::new(t!("flags_ui.add_flag_title")).family(fonts::semibold());
        egui::CollapsingHeader::new(title)
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    let column = egui::Layout::top_down(egui::Align::Min);
                    ui.allocate_ui_with_layout(vec2(250.0, 214.0), column, |ui| {
                        new.pick_elements(ui, tokens, s, &bookable);
                    });
                    ui.vertical(|ui| {
                        let start = current
                            .and_then(|(b, sub)| s.board(b)?.sub_board(sub))
                            .and_then(|x| x.settings.start_date);
                        let usual = start.unwrap_or_else(|| jiff::Zoned::now().date());
                        let of = &new.elements;
                        let mark = |date| {
                            let mut flags = s.red_flags();
                            let flag = flags.find(|f| f.date == date && of.contains(&f.element))?;
                            Some(s.red_flag_type(flag.kind)?.color)
                        };
                        new.dates.show(ui, tokens, self.week_start, usual, &mark);
                    });
                    ui.vertical(|ui| {
                        ui.set_max_width(300.0);
                        widgets::caption(ui, tokens, &t!("flags_ui.flag_type"));
                        let kind = new.kind.and_then(|k| s.red_flag_type(k));
                        egui::ComboBox::from_id_salt("new-flag-type")
                            .width(180.0)
                            .selected_text(kind.map_or("", |k| k.name.as_str()))
                            .show_ui(ui, |ui| {
                                for k in types {
                                    let text = RichText::new(format!("● {}", k.name));
                                    let text = text.color(rgb(k.color));
                                    ui.selectable_value(&mut new.kind, Some(k.id), text);
                                }
                            })
                            .response
                            .named(t!("flags_ui.flag_type"));
                        if ui.button(t!("flags_ui.types_button")).clicked() {
                            self.dialogs.open_types();
                        }
                        ui.add_space(4.0);
                        let name = widgets::caption(ui, tokens, &t!("flags_ui.flag_note"));
                        let width = ui.available_width().min(280.0);
                        ui.add(egui::TextEdit::singleline(&mut new.note).desired_width(width))
                            .labelled_by(name.id);
                        ui.add_space(4.0);
                        let (who, days) = (new.elements.len(), new.dates.picked.len());
                        let text = match (who, days) {
                            (0, _) => t!("flags_ui.pick_elements"),
                            (_, 0) => t!("flags_ui.pick_dates"),
                            _ => t!("flags_ui.picked", elements = who, dates = days),
                        };
                        ui.label(RichText::new(text).color(tokens.text_dim));
                        let ready = who > 0 && days > 0 && new.kind.is_some();
                        let name = t!("flags_ui.new_flag");
                        ui.horizontal(|ui| {
                            let button = widgets::primary_button_enabled(ui, tokens, ready, name);
                            add = button.clicked();
                            if ui.button(t!("common.clear")).clicked() {
                                new.elements.clear();
                                new.dates.picked.clear();
                                new.note.clear();
                            }
                        });
                    });
                });
            });
        if add && let Some(kind) = self.new.kind {
            let new = &mut self.new;
            let who: Vec<ElementId> = new.elements.iter().copied().collect();
            let s = history.schedule_mut_for_ids();
            if let Ok(cmd) = ops::flag_dates(s, &who, kind, &new.dates.picked, &new.note)
                && history.execute(cmd).is_ok()
            {
                // The elements stay: the next flag is often theirs too.
                new.dates.picked.clear();
                new.note.clear();
            }
        }
    }

    /// The flags in the table, by date.
    fn shown(&self, s: &Schedule, hits: &Hits) -> Vec<RedFlag> {
        let needle = self.find.trim().to_lowercase();
        let named = |f: &RedFlag| {
            needle.is_empty()
                || f.note.to_lowercase().contains(&needle)
                || s.element(f.element)
                    .is_some_and(|e| e.name.to_lowercase().contains(&needle))
        };
        let flags = s
            .red_flags()
            .filter(|f| self.kind.is_none_or(|k| k == f.kind))
            .filter(|f| !self.only_hits || hits.contains_key(&f.id))
            .filter(|f| !self.only_chosen || self.new.elements.contains(&f.element))
            .filter(|f| named(f));
        let mut flags: Vec<RedFlag> = flags.cloned().collect();
        flags.sort_by_key(|f| (f.date, f.element));
        flags
    }

    fn bar(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        shown: &[RedFlag],
    ) -> Option<FlagsEvent> {
        let mut event = None;
        let mut delete = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.find)
                    .hint_text(t!("flags_ui.filter_hint"))
                    .desired_width(200.0),
            )
            .named(t!("flags_ui.filter_hint"));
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
                })
                .response
                .named(t!("flags_ui.flag_type"));
            ui.checkbox(&mut self.only_chosen, t!("flags_ui.only_chosen"));
            ui.checkbox(&mut self.only_hits, t!("flags_ui.only_hits"));
            ui.add_space(10.0);
            let any = !self.selected.is_empty();
            let name = t!("flags_ui.delete_selected");
            delete = widgets::link_button(ui, tokens, any, &name).clicked();
            let name = t!("flags_ui.export");
            if widgets::link_button(ui, tokens, !shown.is_empty(), &name)
                .on_hover_text(t!("flags_ui.export_hint"))
                .clicked()
            {
                event = Some(FlagsEvent::Print(shown.iter().map(|f| f.id).collect()));
            }
        });
        if delete {
            let ids = std::mem::take(&mut self.selected).into_iter();
            let remove = ids.map(|id| Command::Board(BoardCommand::RemoveRedFlag(id)));
            let _ = history.execute(Command::Compound(remove.collect()));
        }
        event
    }

    fn table(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        flags: &[RedFlag],
        hits: &Hits,
    ) -> Option<FlagsEvent> {
        let s = history.schedule();
        if flags.is_empty() {
            ui.label(RichText::new(t!("flags_ui.no_flags")).color(tokens.text_dim));
            return None;
        }
        let mut event = None;
        let (mut remove, mut edit) = (None, None);
        egui::ScrollArea::both()
            .id_salt("flag-rows")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("red-flags")
                    .num_columns(7)
                    .striped(true)
                    .spacing([20.0, 7.0])
                    .show(ui, |ui| {
                        let mut all = flags.iter().all(|f| self.selected.contains(&f.id));
                        if ui
                            .checkbox(&mut all, "")
                            .named(t!("common.select_all"))
                            .on_hover_text(t!("common.select_all"))
                            .changed()
                        {
                            self.selected.clear();
                            if all {
                                self.selected.extend(flags.iter().map(|f| f.id));
                            }
                        }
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
                        for f in flags {
                            let mut on = self.selected.contains(&f.id);
                            let who = s.element(f.element).map_or("", |e| e.name.as_str());
                            let date = ksched_layout::format_date(f.date);
                            if ui
                                .checkbox(&mut on, "")
                                .named(format!("{who}, {date}"))
                                .changed()
                            {
                                if on {
                                    self.selected.insert(f.id);
                                } else {
                                    self.selected.remove(&f.id);
                                }
                            }
                            ui.label(ksched_layout::format_date(f.date));
                            ui.label(s.element(f.element).map_or("", |e| e.name.as_str()));
                            let kind = s.red_flag_type(f.kind);
                            ui.horizontal(|ui| {
                                let color = kind.map_or(tokens.text_dim, |k| rgb(k.color));
                                ui.label(RichText::new("●").color(color));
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
                                        event = Some(FlagsEvent::Reveal {
                                            sub: *sub,
                                            sheet: *sheet,
                                        });
                                    }
                                }
                                _ => {
                                    let text = RichText::new(t!("flags_ui.not_working"));
                                    ui.label(text.color(tokens.text_dim));
                                }
                            }
                            ui.horizontal(|ui| {
                                let name = t!("common.edit");
                                if widgets::icon_button(ui, Icon::Edit, &name).clicked() {
                                    edit = Some(f.clone());
                                }
                                let name = t!("common.remove");
                                if widgets::icon_button(ui, Icon::Trash, &name).clicked() {
                                    remove = Some(f.id);
                                }
                            });
                            ui.end_row();
                        }
                    });
            });
        if let Some(flag) = edit {
            self.dialogs.open_edit(flag);
        }
        if let Some(id) = remove {
            let _ = history.execute(Command::Board(BoardCommand::RemoveRedFlag(id)));
        }
        event
    }
}

/// The flags that fall on a day their element works: the day, and a strip of it.
type Hits = std::collections::HashMap<RedFlagId, (u32, SubBoardId, Option<SheetId>)>;

fn hits(s: &Schedule, current: Option<(BoardId, SubBoardId)>) -> Hits {
    let found = current.map(|(board, sub)| red_flag_hits(s, board, sub));
    let found = found.into_iter().flatten();
    found
        .map(|h| (h.flag, (h.day_number, h.sub, h.sheets.first().copied())))
        .collect()
}

impl NewFlags {
    /// A category, and a tick for each of its elements.
    fn pick_elements(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        bookable: &BTreeSet<CategoryId>,
    ) {
        let name = self.category.map(|c| category_name(s, c));
        egui::ComboBox::from_id_salt("new-flag-category")
            .width(236.0)
            .selected_text(name.unwrap_or_default())
            .show_ui(ui, |ui| {
                for c in s.all_categories().filter(|c| bookable.contains(&c.id)) {
                    let name = category_name(s, c.id);
                    ui.selectable_value(&mut self.category, Some(c.id), name);
                }
            })
            .response
            .named(t!("access.category"));
        ui.add(
            egui::TextEdit::singleline(&mut self.find)
                .hint_text(t!("flags_ui.flag_search"))
                .desired_width(228.0),
        )
        .named(t!("flags_ui.flag_search"));
        let needle = self.find.trim().to_lowercase();
        let list = self.category.map(|c| ops::elements_in_order(s, c));
        let list = list.into_iter().flatten();
        let list: Vec<_> = list
            .filter(|e| e.name.to_lowercase().contains(&needle))
            .collect();
        if list.is_empty() {
            let text = RichText::new(t!("elements_screen.no_elements"));
            ui.label(text.color(tokens.text_dim));
        }
        egui::ScrollArea::vertical()
            .id_salt("new-flag-elements")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for e in list {
                    let mut on = self.elements.contains(&e.id);
                    let name = match e.board_id.as_str() {
                        "" => e.name.clone(),
                        id => format!("{id}  {}", e.name),
                    };
                    if ui.checkbox(&mut on, name).changed() {
                        if on {
                            self.elements.insert(e.id);
                        } else {
                            self.elements.remove(&e.id);
                        }
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use jiff::civil::date;

    type State = (RedFlagsScreen, History, Option<FlagsEvent>, bool);

    fn harness() -> Harness<'static, State> {
        let mut history = History::new(Schedule::with_builtin_categories("T"));
        let cast = history.schedule().categories().next().unwrap().id;
        for name in ["ANA", "BEN"] {
            let s = history.schedule_mut_for_ids();
            let e = ops::new_element(s, cast, name, None).unwrap();
            history.execute(Command::InsertElement(e)).unwrap();
        }
        let mut screen = RedFlagsScreen::default();
        screen.new.dates.month = Some(date(2026, 10, 1));
        let tokens = Tokens::dark();
        let mut h = Harness::builder()
            .with_size(vec2(1300.0, 800.0))
            .build_ui_state(
                move |ui, (screen, history, event, ready): &mut State| {
                    if !*ready {
                        fonts::install(ui.ctx());
                        *ready = true;
                        return;
                    }
                    let new = screen.ui(ui, &tokens, history, None);
                    *event = event.take().or(new);
                },
                (screen, history, None, false),
            );
        h.run();
        h
    }

    fn click(h: &mut Harness<'_, State>, label: &str) {
        h.get_by_label(label).click();
        h.run_steps(3);
    }

    fn flags(h: &Harness<'_, State>) -> usize {
        h.state().1.schedule().red_flags().count()
    }

    #[test]
    fn several_elements_are_flagged_on_several_dates_in_one_step() {
        let mut h = harness();
        for label in ["1  ANA", "2  BEN", "2026-10-06", "2026-10-09"] {
            click(&mut h, label);
        }
        h.get_by_label("2 elements, 2 dates");
        click(&mut h, "NEW RED FLAG");
        assert_eq!(flags(&h), 4);
        assert!(h.state().0.new.dates.picked.is_empty());
        assert!(h.state_mut().1.undo());
        assert_eq!(flags(&h), 0);
    }

    #[test]
    fn the_table_is_filtered_printed_edited_and_deleted_from() {
        let mut h = harness();
        for label in ["1  ANA", "2  BEN", "2026-10-06", "NEW RED FLAG"] {
            click(&mut h, label);
        }
        click(&mut h, "2  BEN");
        click(&mut h, "Only the chosen elements");
        click(&mut h, "EXPORT / PRINT");
        let Some(FlagsEvent::Print(ids)) = h.state_mut().2.take() else {
            panic!("nothing to print")
        };
        let s = h.state().1.schedule();
        let names: Vec<_> = ids
            .iter()
            .map(|id| s.element(s.red_flag(*id).unwrap().element).unwrap())
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(names, ["ANA"]);
        click(&mut h, "Edit");
        h.state_mut()
            .0
            .dialogs
            .edit_for_test("2026-10-08", "school");
        h.run_steps(2);
        click(&mut h, "Save & Close");
        let flag = h.state().1.schedule().red_flag(ids[0]).unwrap().clone();
        assert_eq!(
            (flag.date, flag.note.as_str()),
            (date(2026, 10, 8), "school")
        );
        h.state_mut().0.selected.extend(&ids);
        h.run_steps(2);
        click(&mut h, "DELETE SELECTED");
        assert_eq!(flags(&h), 1, "only BEN's is left");
    }
}

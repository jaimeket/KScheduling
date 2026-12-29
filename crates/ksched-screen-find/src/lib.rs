//! Advanced Find & Replace (plan M6). Matching sheets are highlighted on the Board; the panel
//! lists them and replaces in them, as one undo step.

use egui::{Align2, Color32, Frame, RichText, vec2};
use ksched_core::find::{self, FindField, FindOp, FindQuery, FindRule, Join, ReplaceWarning};
use ksched_core::{Category, History, Schedule, SheetId};
use ksched_i18n::{t, tr};
use ksched_ui::{Tokens, fonts};

/// What the panel asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindEvent {
    Reveal(SheetId),
}

struct RuleRow {
    rule: FindRule,
    replace: bool,
}

pub struct FindScreen {
    rows: Vec<RuleRow>,
    join: Join,
    case_sensitive: bool,
    replacement: String,
    matches: Vec<SheetId>,
    seen: Option<(u64, FindQuery)>,
    confirm: Option<Vec<ReplaceWarning>>,
    status: String,
}

impl Default for FindScreen {
    fn default() -> Self {
        FindScreen {
            rows: Vec::new(),
            join: Join::And,
            case_sensitive: false,
            replacement: String::new(),
            matches: Vec::new(),
            seen: None,
            confirm: None,
            status: String::new(),
        }
    }
}

fn category_name(c: &Category) -> String {
    match &c.builtin {
        Some(key) => tr(&format!("categories.{key}")),
        None => c.name.clone(),
    }
}

fn op_name(op: FindOp) -> String {
    match op {
        FindOp::Equals => t!("find_screen.op_equals"),
        FindOp::NotEquals => t!("find_screen.op_not_equals"),
        FindOp::StartsWith => t!("find_screen.op_starts_with"),
        FindOp::Contains => t!("find_screen.op_contains"),
    }
}

fn field_name(s: &Schedule, f: FindField) -> String {
    match f {
        FindField::Category(c) => s.category(c).map(category_name).unwrap_or_default(),
        FindField::Synopsis => t!("find_screen.field_synopsis"),
        FindField::Set => t!("scene_header.set"),
        FindField::Location => t!("scene_header.location"),
        FindField::DayNight => t!("strip_fields.day_night"),
        FindField::Episode => t!("scene_header.episode"),
        FindField::Unit => t!("scene_header.unit"),
    }
}

impl FindScreen {
    /// The sheets matching the current rules (highlighted on the Board).
    pub fn highlighted(&self) -> &[SheetId] {
        &self.matches
    }

    pub fn query(&self) -> FindQuery {
        FindQuery {
            rules: self.rows.iter().map(|r| r.rule.clone()).collect(),
            join: self.join,
            case_sensitive: self.case_sensitive,
        }
    }

    #[doc(hidden)]
    pub fn add_rule_for_test(&mut self, field: FindField, op: FindOp, value: &str, replace: bool) {
        self.rows.push(RuleRow {
            rule: FindRule {
                field,
                op,
                value: value.into(),
            },
            replace,
        });
    }

    #[doc(hidden)]
    pub fn set_replacement_for_test(&mut self, text: &str) {
        self.replacement = text.into();
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    fn refresh(&mut self, history: &History) {
        let q = self.query();
        let key = (history.revision(), q.clone());
        if self.seen.as_ref() != Some(&key) {
            self.matches = find::find_sheets(history.schedule(), &q);
            self.seen = Some(key);
        }
    }

    fn chosen(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.replace)
            .map(|(i, _)| i)
            .collect()
    }

    fn replace_now(&mut self, history: &mut History) {
        let q = self.query();
        let count = self.matches.len();
        if let Ok(cmd) = find::replace(
            history.schedule_mut_for_ids(),
            &q,
            &self.chosen(),
            &self.replacement,
        ) && history.execute(cmd).is_ok()
        {
            self.status = t!("find_screen.replaced", count = count);
        }
        self.confirm = None;
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
    ) -> Option<FindEvent> {
        self.refresh(history);
        let mut event = None;
        Frame::NONE
            .fill(tokens.panel_bg)
            .inner_margin(10.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(
                        RichText::new(t!("find_screen.title"))
                            .family(fonts::semibold())
                            .size(16.0),
                    );
                    ui.add_space(6.0);
                    self.rules_ui(ui, tokens, history.schedule());
                    ui.add_space(8.0);
                    let count = self.matches.len();
                    if self.rows.is_empty() {
                        ui.label(RichText::new(t!("find_screen.no_rules")).color(tokens.text_dim));
                    } else {
                        ui.label(
                            RichText::new(t!("find_screen.matches", count = count)).color(
                                if count > 0 {
                                    tokens.danger
                                } else {
                                    tokens.text_dim
                                },
                            ),
                        );
                    }
                    ui.separator();
                    ui.label(t!("find_screen.replace_with"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.replacement)
                            .hint_text(t!("find_screen.replace_hint"))
                            .desired_width(260.0),
                    );
                    let can_replace = !self.chosen().is_empty() && count > 0;
                    if ui
                        .add_enabled(
                            can_replace,
                            egui::Button::new(t!("common.replace_selected")),
                        )
                        .clicked()
                    {
                        let warnings =
                            find::warnings(&self.query(), &self.chosen(), &self.replacement);
                        if warnings.is_empty() {
                            self.replace_now(history);
                        } else {
                            self.confirm = Some(warnings);
                        }
                    }
                    if !self.status.is_empty() {
                        ui.label(RichText::new(&self.status).color(tokens.text_dim));
                    }
                    ui.separator();
                    let s = history.schedule();
                    for id in self.matches.iter().take(60) {
                        let Some(sheet) = s.sheet(*id) else { continue };
                        let text =
                            format!("{}  {} {}", sheet.scene_number, sheet.int_ext, sheet.set);
                        if ui.add(egui::Button::new(text).frame(false)).clicked() {
                            event = Some(FindEvent::Reveal(*id));
                        }
                    }
                });
            });
        self.confirm_dialog(ui.ctx(), history);
        event
    }

    fn rules_ui(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.join, Join::And, t!("find_screen.match_all"));
            ui.selectable_value(&mut self.join, Join::Or, t!("find_screen.match_any"));
        });
        ui.checkbox(&mut self.case_sensitive, t!("find_screen.case_sensitive"));
        let mut fields: Vec<FindField> =
            s.categories().map(|c| FindField::Category(c.id)).collect();
        fields.extend([
            FindField::Synopsis,
            FindField::Set,
            FindField::Location,
            FindField::DayNight,
            FindField::Episode,
            FindField::Unit,
        ]);
        let mut remove = None;
        for (i, row) in self.rows.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(("find-field", i))
                    .width(130.0)
                    .selected_text(field_name(s, row.rule.field))
                    .show_ui(ui, |ui| {
                        for f in &fields {
                            ui.selectable_value(&mut row.rule.field, *f, field_name(s, *f));
                        }
                    });
                egui::ComboBox::from_id_salt(("find-op", i))
                    .width(110.0)
                    .selected_text(op_name(row.rule.op))
                    .show_ui(ui, |ui| {
                        for op in [
                            FindOp::Equals,
                            FindOp::NotEquals,
                            FindOp::StartsWith,
                            FindOp::Contains,
                        ] {
                            ui.selectable_value(&mut row.rule.op, op, op_name(op));
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut row.rule.value)
                        .hint_text(t!("find_screen.value_hint"))
                        .desired_width(130.0),
                );
                ui.checkbox(&mut row.replace, "")
                    .on_hover_text(t!("find_screen.replace_this"));
                if ksched_ui::widgets::icon_button(ui, ksched_ui::Icon::Close, &t!("common.remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.rows.remove(i);
        }
        if ui.button(t!("find_screen.add_rule")).clicked() {
            let field = s
                .categories()
                .next()
                .map_or(FindField::Set, |c| FindField::Category(c.id));
            self.rows.push(RuleRow {
                rule: FindRule {
                    field,
                    op: FindOp::Contains,
                    value: String::new(),
                },
                replace: false,
            });
        }
        let _ = tokens;
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context, history: &mut History) {
        let Some(warnings) = self.confirm.clone() else {
            return;
        };
        let mut answer = None;
        egui::Window::new(t!("common.replace"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                for w in &warnings {
                    ui.label(match w {
                        ReplaceWarning::BlankUnlinksElements => t!("find_screen.warn_unlink"),
                        ReplaceWarning::BlankClearsText => t!("find_screen.warn_clear"),
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button(t!("find_screen.confirm")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(t!("common.cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
        match answer {
            Some(true) => self.replace_now(history),
            Some(false) => self.confirm = None,
            None => {}
        }
    }
}

/// The colour used to mark matching strips.
pub const HIGHLIGHT: Color32 = Color32::from_rgb(0xE8, 0x3A, 0x3A);

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use ksched_core::command::Command;
    use ksched_core::{Sheet, ops};

    type State = (FindScreen, History, bool);

    fn world() -> History {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        for (set, ep) in [
            ("KITCHEN", "EP1"),
            ("KITCHEN GARDEN", "EP2"),
            ("ROOF", "EP1"),
        ] {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                set: set.into(),
                episode: ep.into(),
                ..Default::default()
            }))
            .unwrap();
        }
        let _ = ops::natural_cmp("", "");
        h
    }

    fn harness(history: History) -> Harness<'static, State> {
        let tokens = Tokens::dark();
        let mut h = Harness::builder()
            .with_size(vec2(700.0, 800.0))
            .build_ui_state(
                move |ui, (screen, history, ready): &mut State| {
                    if !*ready {
                        fonts::install(ui.ctx());
                        *ready = true;
                        return;
                    }
                    screen.ui(ui, &tokens, history);
                },
                (FindScreen::default(), history, false),
            );
        h.run();
        h
    }

    #[test]
    fn rules_find_sheets_and_the_count_follows_the_document() {
        let mut h = harness(world());
        h.get_by_label("Add a rule to start searching.");
        h.state_mut()
            .0
            .add_rule_for_test(FindField::Set, FindOp::StartsWith, "kitchen", true);
        h.run_steps(3);
        h.get_by_label("2 sheets match");
        assert_eq!(h.state().0.highlighted().len(), 2);
        let id = h.state().0.highlighted()[0];
        h.state_mut().1.execute(Command::RemoveSheet(id)).unwrap();
        h.run_steps(3);
        h.get_by_label("1 sheet matches");
    }

    #[test]
    fn replace_selected_changes_matches_in_one_undo_step() {
        let mut h = harness(world());
        h.state_mut()
            .0
            .add_rule_for_test(FindField::Set, FindOp::Contains, "kitchen", true);
        h.state_mut().0.set_replacement_for_test("PANTRY");
        h.run_steps(3);
        h.get_by_label("Replace Selected").click();
        h.run_steps(3);
        let sets: Vec<String> = h
            .state()
            .1
            .schedule()
            .sheets()
            .map(|s| s.set.clone())
            .collect();
        assert_eq!(sets, ["PANTRY", "PANTRY GARDEN", "ROOF"]);
        assert!(h.state_mut().1.undo());
        let sets: Vec<String> = h
            .state()
            .1
            .schedule()
            .sheets()
            .map(|s| s.set.clone())
            .collect();
        assert_eq!(sets, ["KITCHEN", "KITCHEN GARDEN", "ROOF"]);
    }

    #[test]
    fn a_blank_replacement_asks_before_blanking() {
        let mut h = harness(world());
        h.state_mut()
            .0
            .add_rule_for_test(FindField::Episode, FindOp::Equals, "EP1", true);
        h.run_steps(3);
        h.get_by_label("Replace Selected").click();
        h.run_steps(3);
        h.get_by_label("A blank replacement blanks the found text fields on the matching sheets.");
        assert!(
            h.state()
                .1
                .schedule()
                .sheets()
                .all(|s| !s.episode.is_empty()),
            "nothing changed yet"
        );
        h.get_by_label("Cancel").click();
        h.run_steps(3);
        assert!(
            h.state()
                .1
                .schedule()
                .sheets()
                .all(|s| !s.episode.is_empty())
        );
        h.get_by_label("Replace Selected").click();
        h.run_steps(3);
        h.get_by_label("Replace anyway").click();
        h.run_steps(3);
        let eps: Vec<String> = h
            .state()
            .1
            .schedule()
            .sheets()
            .map(|s| s.episode.clone())
            .collect();
        assert_eq!(eps, ["", "EP2", ""]);
    }
}

//! The left side of the Reports tab: the list of reports and the settings of the one shown.

use egui::{RichText, Sense, Stroke};
use jiff::civil::Date;
use ksched_core::{History, Schedule, SubBoardId};
use ksched_i18n::t;
use ksched_report::page::{LineMode, Paper};
use ksched_report::{GroupBy, PageBreak, QuantityMode, ReportFont, ReportKind};
use ksched_screen_board::designer::DesignerState;
use ksched_ui::widgets::Named as _;
use ksched_ui::{Tokens, widgets};

use crate::filter::FilterDialog;
use crate::headers::HeaderDialog;
use crate::saved::{self, Which};
use crate::{NameDialog, ProductionDialog, ReportsScreen, category_name, toggle};

impl ReportsScreen {
    /// The reports, in the user's order: drag one to another place.
    fn report_list(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        widgets::caption(ui, tokens, &t!("reports_screen.choose"));
        let mut chosen = None;
        let mut moved = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (which, _) in saved::list(history.schedule()) {
                let on = which == self.which;
                let row = widgets::list_row(ui, tokens, on, &which.title());
                let row = row.interact(Sense::drag());
                row.dnd_set_drag_payload(which.clone());
                if row.dnd_hover_payload::<Which>().is_some() {
                    let line = Stroke::new(2.0, tokens.accent_ink);
                    let rect = row.rect;
                    ui.painter().hline(rect.x_range(), rect.top() + 1.0, line);
                }
                if let Some(from) = row.dnd_release_payload::<Which>() {
                    moved = Some((from, which.clone()));
                }
                if row.clicked() {
                    chosen = Some(which);
                }
            }
        });
        if let Some(which) = chosen {
            self.select(history.schedule(), which);
        }
        if let Some((from, to)) = moved.filter(|(a, b)| **a != *b) {
            let done = saved::reorder(history, &from, &to);
            self.report_done(done, None);
        }
    }

    fn report_done(&mut self, done: Result<(), String>, status: Option<String>) {
        match done {
            Ok(()) => self.status = status.unwrap_or_default(),
            Err(e) => self.status = t!("file_actions.error", message = e),
        }
    }

    /// Save, and everything else that can be done with the report.
    fn report_menu(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        let changed = self.changed(history.schedule());
        let own = matches!(self.which, Which::Own(_));
        let is_saved = saved::stored(history.schedule(), &self.which).is_some();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let save = widgets::link_button(ui, tokens, changed, &t!("reports_screen.save"));
            if save.on_hover_text(t!("reports_screen.save_hint")).clicked() {
                let done = saved::save(history, &self.which, &self.def, None);
                let text = t!("reports_screen.saved", name = self.which.title());
                self.report_done(done, Some(text));
            }
            widgets::link_menu(ui, tokens, true, &t!("reports_screen.more"), |ui| {
                if ui.button(t!("reports_screen.save_as_menu")).clicked() {
                    let name = saved::free_name(history.schedule(), &self.which.title());
                    self.naming = Some(NameDialog {
                        renames: None,
                        name,
                    });
                }
                if let Which::Own(name) = &self.which
                    && ui.button(t!("reports_screen.rename_menu")).clicked()
                {
                    self.naming = Some(NameDialog {
                        renames: Some(name.clone()),
                        name: name.clone(),
                    });
                }
                if ui
                    .add_enabled(changed, egui::Button::new(t!("reports_screen.revert")))
                    .clicked()
                {
                    self.def = self.fresh(history.schedule(), &self.which);
                    self.arrive();
                }
                let remove = match own {
                    true => t!("reports_screen.delete"),
                    false => t!("reports_screen.reset"),
                };
                if ui
                    .add_enabled(is_saved, egui::Button::new(remove))
                    .clicked()
                {
                    let kind = self.def.kind;
                    let done = saved::remove(history, &self.which);
                    self.report_done(done, None);
                    self.which = Which::BuiltIn(kind);
                    self.drafts.retain(|(w, _)| *w != self.which);
                    self.def = self.fresh(history.schedule(), &self.which);
                    self.arrive();
                }
                ui.separator();
                if ui.button(t!("files_ui.save_settings")).clicked() {
                    self.do_save_settings(history.schedule());
                }
                if ui.button(t!("files_ui.load_settings")).clicked() {
                    self.do_load_settings(history);
                }
            });
        });
        // Print Selected, and the flags of the Red Flags tab.
        if self.def.only_items.is_some() || self.def.only_flags.is_some() {
            ui.horizontal(|ui| {
                ui.colored_label(tokens.warning, t!("reports_screen.only_selected"));
                if ui.small_button(t!("reports_screen.show_all")).clicked() {
                    self.def.only_items = None;
                    self.def.only_flags = None;
                }
            });
        }
    }

    /// The layout of the strips, and which scenes.
    fn strip_options(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        ui.add_space(4.0);
        if self.def.kind != ReportKind::OneLineVertical {
            ui.horizontal(|ui| {
                ui.label(t!("board.layout"));
                let shown = self.strip_layout(s).map(|l| (l.id, l.name.clone()));
                let board = self.selection.and_then(|(b, _)| Some(s.board(b)?.layout));
                egui::ComboBox::from_id_salt("report-layout")
                    .width(130.0)
                    .selected_text(shown.as_ref().map(|l| l.1.clone()).unwrap_or_default())
                    .show_ui(ui, |ui| {
                        for l in s.layouts() {
                            let on = shown.as_ref().is_some_and(|x| x.0 == l.id);
                            if ui.selectable_label(on, &l.name).clicked() {
                                // The Board's own follows the Board.
                                self.def.layout = Some(l.id).filter(|id| Some(*id) != board);
                            }
                        }
                    })
                    .response
                    .named(t!("board.layout"));
                if ui.button(t!("reports_screen.design")).clicked()
                    && let (Some((layout, _)), Some((board, _))) = (shown, self.selection)
                {
                    self.designer = Some(DesignerState::new(s, board, layout));
                }
            });
        }
        ui.horizontal(|ui| {
            let known = self
                .def
                .elements
                .iter()
                .filter(|e| s.element(**e).is_some());
            let text = match known.count() {
                0 => t!("reports_screen.every_scene"),
                n => t!("reports_screen.scenes_with", count = n),
            };
            ui.label(RichText::new(text).color(tokens.text_dim));
            if ui.button(t!("reports_screen.filter")).clicked() {
                self.filter = Some(FilterDialog::new(&self.def.elements));
            }
        });
    }

    /// The title, the header and the cover.
    fn page_options(&mut self, ui: &mut egui::Ui, s: &Schedule) {
        ui.horizontal(|ui| {
            let label = ui.label(t!("reports_screen.report_title"));
            let usual = ksched_report::kind_title(self.def.kind);
            let edit = egui::TextEdit::singleline(&mut self.def.look.title).hint_text(usual);
            ui.add(edit.desired_width(190.0)).labelled_by(label.id);
        });
        let names: Vec<String> = s.header_layouts().iter().map(|l| l.name.clone()).collect();
        let now = &mut self.def.look.header_layout;
        let known = names.contains(now);
        ui.horizontal(|ui| {
            ui.label(t!("reports_screen.header"));
            let usual = t!("reports_screen.usual_header");
            let shown = if known { now.clone() } else { usual.clone() };
            egui::ComboBox::from_id_salt("report-header")
                .width(130.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(!known, usual).clicked() {
                        now.clear();
                    }
                    for name in &names {
                        ui.selectable_value(now, name.clone(), name);
                    }
                })
                .response
                .named(t!("reports_screen.header"));
            if ui.button(t!("reports_screen.edit_headers")).clicked() {
                self.headers = Some(HeaderDialog::new(s, now));
            }
        });
        if !known {
            let header = &mut self.def.header;
            ui.checkbox(&mut header.production, t!("reports_screen.show_production"));
            ui.checkbox(&mut header.date, t!("reports_screen.show_date"));
            ui.checkbox(
                &mut header.page_numbers,
                t!("reports_screen.show_page_numbers"),
            );
        }
        ui.checkbox(&mut self.def.look.cover, t!("reports_screen.cover"));
        if ui.button(t!("reports_screen.production_info")).clicked() {
            self.dialog = Some(ProductionDialog {
                info: s.production().clone(),
            });
        }
    }

    pub(crate) fn options(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        self.report_list(ui, tokens, history);
        self.report_menu(ui, tokens, history);
        let s = history.schedule();
        ui.separator();
        let kind = self.def.kind;
        let uses_categories = !matches!(kind, ReportKind::OneLine | ReportKind::Calendar);
        let has_dates = !matches!(kind, ReportKind::ElementList);

        // Sub-Boards (One-line Schedule prints several in one document).
        if let Some((board_id, current)) = self.selection
            && let Some(board) = s.board(board_id)
        {
            ui.label(
                RichText::new(format!("{}: {}", t!("reports_screen.board"), board.name))
                    .color(tokens.text_dim),
            );
            if kind.shows_strips() {
                ui.horizontal(|ui| {
                    ui.label(t!("reports_screen.sub_boards"));
                    // Several print as one schedule, merged by date.
                    let all = board.sub_boards.iter().filter(|x| !x.boneyard);
                    let all: Vec<SubBoardId> = all.map(|x| x.id).collect();
                    if all.len() > 1
                        && ui
                            .small_button(t!("reports_screen.all_sub_boards"))
                            .clicked()
                    {
                        self.chosen_subs = all;
                    }
                });
                for sub in board.sub_boards.iter().filter(|x| !x.boneyard) {
                    let mut on = if self.chosen_subs.is_empty() {
                        sub.id == current
                    } else {
                        self.chosen_subs.contains(&sub.id)
                    };
                    if ui.checkbox(&mut on, &sub.name).changed() {
                        if self.chosen_subs.is_empty() {
                            self.chosen_subs.push(current);
                        }
                        if on {
                            self.chosen_subs.push(sub.id);
                        } else {
                            self.chosen_subs.retain(|x| *x != sub.id);
                        }
                        // In the order of the Board, and never none.
                        let subs = board.sub_boards.iter().map(|x| x.id);
                        let chosen = std::mem::take(&mut self.chosen_subs);
                        self.chosen_subs = subs.filter(|x| chosen.contains(x)).collect();
                    }
                }
            }
        }
        if has_dates {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(t!("reports_screen.from"));
                let a = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.from_text)
                            .desired_width(86.0)
                            .hint_text(t!("reports_screen.dates_hint")),
                    )
                    .named(t!("reports_screen.from"));
                ui.label(t!("reports_screen.to"));
                let b = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.to_text)
                            .desired_width(86.0)
                            .hint_text(t!("reports_screen.dates_hint")),
                    )
                    .named(t!("reports_screen.to"));
                if a.lost_focus() || b.lost_focus() {
                    let parse = |text: &str| -> Result<Option<Date>, ()> {
                        if text.trim().is_empty() {
                            Ok(None)
                        } else {
                            text.trim().parse::<Date>().map(Some).map_err(|_| ())
                        }
                    };
                    match (parse(&self.from_text), parse(&self.to_text)) {
                        (Ok(f), Ok(t)) => {
                            self.def.from = f;
                            self.def.to = t;
                            self.date_error = false;
                        }
                        _ => self.date_error = true,
                    }
                }
            });
            if self.date_error {
                ui.colored_label(tokens.danger, t!("reports_screen.invalid_date"));
            }
        }
        if kind.shows_strips() {
            self.strip_options(ui, tokens, s);
        }
        if uses_categories {
            ui.add_space(4.0);
            ui.label(t!("reports_screen.categories"));
            let all = self.def.categories.is_empty();
            if ui
                .selectable_label(all, t!("reports_screen.all_categories"))
                .clicked()
            {
                self.def.categories.clear();
            }
            egui::CollapsingHeader::new(t!("reports_screen.categories"))
                .id_salt("report-cats")
                .show(ui, |ui| {
                    for c in s.all_categories() {
                        let mut on = self.def.categories.contains(&c.id);
                        if ui.checkbox(&mut on, category_name(c)).changed() {
                            toggle(&mut self.def.categories, c.id, on);
                        }
                    }
                });
        }
        if matches!(kind, ReportKind::ElementDetail | ReportKind::ElementList) {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(t!("reports_screen.element"));
                let current = self
                    .def
                    .element
                    .and_then(|e| s.element(e))
                    .map_or_else(|| t!("reports_screen.all_elements"), |e| e.name.clone());
                egui::ComboBox::from_id_salt("report-element")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.def.element,
                            None,
                            t!("reports_screen.all_elements"),
                        );
                        let chosen = &self.def.categories;
                        let listed = |e: &&ksched_core::Element| {
                            if chosen.is_empty() {
                                s.header_of(e.id).is_none()
                            } else {
                                chosen.contains(&e.category)
                            }
                        };
                        for e in s.elements().filter(listed).take(500) {
                            ui.selectable_value(&mut self.def.element, Some(e.id), &e.name);
                        }
                    })
                    .response
                    .named(t!("access.element"));
            });
        }
        if kind == ReportKind::Breakdown {
            ui.horizontal(|ui| {
                ui.label(t!("reports_screen.group_by"));
                ui.selectable_value(
                    &mut self.def.group_by,
                    GroupBy::Strip,
                    t!("reports_screen.group_strip"),
                );
                ui.selectable_value(
                    &mut self.def.group_by,
                    GroupBy::Day,
                    t!("reports_screen.group_day"),
                );
            });
        }
        if kind == ReportKind::DailyCategoryTotal {
            ui.horizontal(|ui| {
                ui.label(t!("reports_screen.quantity"));
                ui.selectable_value(
                    &mut self.def.quantity,
                    QuantityMode::Daily,
                    t!("reports_screen.quantity_daily"),
                );
                ui.selectable_value(
                    &mut self.def.quantity,
                    QuantityMode::Full,
                    t!("reports_screen.quantity_full"),
                );
            });
        }
        if matches!(
            kind,
            ReportKind::OneLine | ReportKind::ShootingSchedule | ReportKind::ElementDetail
        ) {
            ui.horizontal(|ui| {
                ui.label(t!("reports_screen.page_break"));
                ui.selectable_value(
                    &mut self.def.page_break,
                    PageBreak::Continuous,
                    t!("reports_screen.break_continuous"),
                );
                ui.selectable_value(
                    &mut self.def.page_break,
                    PageBreak::PerDay,
                    t!("reports_screen.break_per_day"),
                );
            });
        }
        if matches!(kind, ReportKind::OneLine | ReportKind::ShootingSchedule) {
            ui.checkbox(&mut self.def.show_banners, t!("board.banners"));
            ui.checkbox(&mut self.def.show_shoot_days, t!("board_screen.shoot_days"));
            ui.checkbox(
                &mut self.def.look.strip_colors,
                t!("reports_screen.strip_colors"),
            );
            let skip = &mut self.def.look.skip_empty_days;
            ui.checkbox(skip, t!("reports_screen.skip_empty_days"));
        }
        if kind == ReportKind::ShootingSchedule {
            let look = &mut self.def.look;
            ui.checkbox(&mut look.one_column, t!("reports_screen.one_column"));
            ui.checkbox(
                &mut look.category_frame,
                t!("reports_screen.category_frame"),
            );
        }
        if kind == ReportKind::Dood {
            let look = &mut self.def.look;
            ui.checkbox(&mut look.summary, t!("reports_screen.with_summary"));
            ui.checkbox(&mut look.per_episode, t!("reports_screen.per_episode"));
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(t!("reports_screen.font_size"));
            ui.selectable_value(
                &mut self.def.font,
                ReportFont::Small,
                t!("reports_screen.font_small"),
            );
            ui.selectable_value(
                &mut self.def.font,
                ReportFont::Default,
                t!("reports_screen.font_default"),
            );
            ui.selectable_value(
                &mut self.def.font,
                ReportFont::Large,
                t!("reports_screen.font_large"),
            );
        });
        ui.horizontal(|ui| {
            ui.label(t!("reports_screen.lines"));
            ui.selectable_value(
                &mut self.def.page.lines,
                LineMode::None,
                t!("reports_screen.lines_none"),
            );
            ui.selectable_value(
                &mut self.def.page.lines,
                LineMode::Rows,
                t!("reports_screen.lines_rows"),
            );
            ui.selectable_value(
                &mut self.def.page.lines,
                LineMode::Grid,
                t!("reports_screen.lines_grid"),
            );
        });
        ui.checkbox(&mut self.def.page.dotted, t!("reports_screen.dotted"));
        ui.horizontal(|ui| {
            ui.label(t!("reports_screen.paper"));
            ui.selectable_value(&mut self.def.page.paper, Paper::Letter, "Letter");
            ui.selectable_value(&mut self.def.page.paper, Paper::A4, "A4");
        });
        ui.separator();
        self.page_options(ui, s);
    }
}

//! The Reports screen (plan M5): pick a report, set its options, see the pages as they will
//! print, and export them to PDF or Excel or print them.
//!
//! The preview draws the same pages the PDF is made from.

use std::path::{Path, PathBuf};

use egui::{Align2, Color32, FontId, Frame, Rect, RichText, Sense, Stroke, vec2};
use jiff::civil::Date;
use ksched_core::command::Command;
use ksched_core::{
    BoardId, CategoryId, History, Item, ProductionInfo, Schedule, SubBoardId, WeekStart,
};
use ksched_i18n::{t, tr};
use ksched_report::page::{LineMode, Op, Page, Paper};
use ksched_report::{
    Document, GroupBy, PageBreak, QuantityMode, ReportDef, ReportError, ReportFont, ReportKind,
    ReportSettings, build_report, kind_title, paginate, pdf, xlsx,
};
use ksched_ui::{ImageCache, Tokens, fonts};

type Built = Result<(Document, Vec<Page>), ReportError>;

struct Cache {
    revision: u64,
    def: ReportDef,
    built: Built,
}

struct ProductionDialog {
    info: ProductionInfo,
}

pub struct ReportsScreen {
    def: ReportDef,
    chosen_subs: Vec<SubBoardId>,
    selection: Option<(BoardId, SubBoardId)>,
    from_text: String,
    to_text: String,
    date_error: bool,
    cache: Option<Cache>,
    page: usize,
    status: String,
    dialog: Option<ProductionDialog>,
    today: Option<Date>,
    week_start: WeekStart,
    pictures: ImageCache,
}

impl Default for ReportsScreen {
    fn default() -> Self {
        ReportsScreen {
            def: ReportDef::new(ReportKind::OneLine),
            chosen_subs: Vec::new(),
            selection: None,
            from_text: String::new(),
            to_text: String::new(),
            date_error: false,
            cache: None,
            page: 0,
            status: String::new(),
            dialog: None,
            today: None,
            week_start: WeekStart::Sunday,
            pictures: ImageCache::default(),
        }
    }
}

fn category_name(c: &ksched_core::Category) -> String {
    match &c.builtin {
        Some(key) => tr(&format!("categories.{key}")),
        None => c.name.clone(),
    }
}

/// Opens a file with the system's default application (a PDF viewer, which can print).
pub fn open_with_system(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    };
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(path).spawn().map(|_| ())
}

impl ReportsScreen {
    pub fn set_current(&mut self, current: Option<(BoardId, SubBoardId)>) {
        if self.selection.map(|c| c.0) != current.map(|c| c.0) {
            self.chosen_subs.clear();
        }
        self.selection = current;
    }

    pub fn set_week_start(&mut self, week_start: WeekStart) {
        self.week_start = week_start;
    }

    pub fn set_today(&mut self, today: Date) {
        self.today = Some(today);
    }

    pub fn kind(&self) -> ReportKind {
        self.def.kind
    }

    pub fn definition(&self) -> &ReportDef {
        &self.def
    }

    /// Switches to the One-line Schedule for the Board's "Print All" and "Print Selected".
    pub fn open_one_line(&mut self, current: (BoardId, SubBoardId), only: Option<Vec<Item>>) {
        self.def = ReportDef::new(ReportKind::OneLine);
        self.def.only_items = only;
        self.chosen_subs.clear();
        self.selection = Some(current);
        self.from_text.clear();
        self.to_text.clear();
        self.page = 0;
    }

    pub fn page(&self) -> usize {
        self.page
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    fn today(&self) -> Date {
        self.today.unwrap_or_else(|| jiff::Zoned::now().date())
    }

    /// The definition with the app-wide Board and Sub-Board filled in.
    fn effective(&self, s: &Schedule) -> ReportDef {
        let mut def = self.def.clone();
        def.week_start = self.week_start;
        if let Some((board, sub)) = self.selection {
            def.board = Some(board);
            let valid: Vec<SubBoardId> = self
                .chosen_subs
                .iter()
                .copied()
                .filter(|id| s.board(board).is_some_and(|b| b.sub_board(*id).is_some()))
                .collect();
            def.subs = if valid.is_empty() { vec![sub] } else { valid };
        }
        def
    }

    /// The report as it would print now: the document and its pages, or why there is none.
    pub fn built(&mut self, history: &History) -> &Built {
        let def = self.effective(history.schedule());
        let fresh = self
            .cache
            .as_ref()
            .is_some_and(|c| c.revision == history.revision() && c.def == def);
        if !fresh {
            let built = build_report(history.schedule(), &def, self.today()).map(|doc| {
                let pages = paginate(&doc, &def.page);
                (doc, pages)
            });
            self.cache = Some(Cache {
                revision: history.revision(),
                def,
                built,
            });
        }
        &self.cache.as_ref().expect("just built").built
    }

    pub fn export_pdf_to(&mut self, history: &History, path: &Path) -> Result<(), String> {
        let pages = match self.built(history) {
            Ok((_, pages)) => pages.clone(),
            Err(e) => return Err(e.message()),
        };
        let bytes = pdf::write(&pages).map_err(|e| e.to_string())?;
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }

    pub fn export_excel_to(&mut self, history: &History, path: &Path) -> Result<(), String> {
        let doc = match self.built(history) {
            Ok((doc, _)) => doc.clone(),
            Err(e) => return Err(e.message()),
        };
        let bytes = xlsx::write(&doc).map_err(|e| e.to_string())?;
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }

    /// Writes this report's settings (no Board or element IDs) to a `.ksreport` file.
    pub fn save_settings_to(&self, s: &Schedule, path: &Path) -> Result<(), String> {
        let settings = ReportSettings::of(&self.def);
        let bytes = ksched_io::portable::export_report_settings(s, &settings, &self.def.categories)
            .map_err(|e| e.to_string())?;
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }

    /// Loads settings from a `.ksreport` file. Returns the names of categories this schedule lacks.
    pub fn load_settings_from(&mut self, s: &Schedule, path: &Path) -> Result<Vec<String>, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let imported = ksched_io::portable::import_report_settings::<ReportSettings>(s, &bytes)
            .map_err(|e| e.to_string())?;
        imported.settings.apply(&mut self.def);
        self.def.categories = imported.categories;
        self.from_text = self.def.from.map(|d| d.to_string()).unwrap_or_default();
        self.to_text = self.def.to.map(|d| d.to_string()).unwrap_or_default();
        self.page = 0;
        Ok(imported.missing)
    }

    fn do_save_settings(&mut self, s: &Schedule) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                t!("files_ui.settings_filter"),
                &[ksched_io::portable::REPORT_EXT],
            )
            .set_file_name(format!(
                "{}.{}",
                kind_title(self.def.kind),
                ksched_io::portable::REPORT_EXT
            ))
            .save_file();
        if let Some(path) = picked {
            self.status = match self.save_settings_to(s, &path) {
                Ok(()) => t!("files_ui.settings_saved", name = file_name(&path)),
                Err(e) => t!("file_actions.error", message = e),
            };
        }
    }

    fn do_load_settings(&mut self, s: &Schedule) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                t!("files_ui.settings_filter"),
                &[ksched_io::portable::REPORT_EXT],
            )
            .pick_file();
        if let Some(path) = picked {
            self.status = match self.load_settings_from(s, &path) {
                Ok(missing) if missing.is_empty() => {
                    t!("files_ui.settings_loaded", name = file_name(&path))
                }
                Ok(missing) => t!("files_ui.missing_categories", names = missing.join(", ")),
                Err(e) => t!("file_actions.error", message = e),
            };
        }
    }

    fn file_stem(&self, history: &History) -> String {
        let name = history.schedule().production().title.trim().to_string();
        let name = if name.is_empty() {
            history.schedule().name().to_string()
        } else {
            name
        };
        format!("{name} - {}", kind_title(self.def.kind)).replace(['/', '\\', ':'], "-")
    }

    fn do_export_pdf(&mut self, history: &History) {
        let picked = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(format!("{}.pdf", self.file_stem(history)))
            .save_file();
        if let Some(path) = picked {
            self.status = match self.export_pdf_to(history, &path) {
                Ok(()) => t!("reports_screen.exported", name = file_name(&path)),
                Err(e) => t!("file_actions.error", message = e),
            };
        }
    }

    fn do_export_excel(&mut self, history: &History) {
        let picked = rfd::FileDialog::new()
            .add_filter("Excel", &["xlsx"])
            .set_file_name(format!("{}.xlsx", self.file_stem(history)))
            .save_file();
        if let Some(path) = picked {
            self.status = match self.export_excel_to(history, &path) {
                Ok(()) => t!("reports_screen.exported", name = file_name(&path)),
                Err(e) => t!("file_actions.error", message = e),
            };
        }
    }

    pub fn print(&mut self, history: &History) {
        if self.built(history).is_ok() {
            self.do_print(history);
        }
    }

    /// Writes the PDF to a temporary file and opens it in the system viewer, which prints.
    fn do_print(&mut self, history: &History) {
        let path: PathBuf = std::env::temp_dir().join(format!("{}.pdf", self.file_stem(history)));
        self.status = match self
            .export_pdf_to(history, &path)
            .and_then(|()| open_with_system(&path).map_err(|e| e.to_string()))
        {
            Ok(()) => t!("reports_screen.print_started", name = file_name(&path)),
            Err(e) => t!("file_actions.error", message = e),
        };
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        egui::Panel::left("reports-options")
            .default_size(300.0)
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(10.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .show(ui, |ui| self.options(ui, tokens, history.schedule()));
            });
        egui::Panel::top("reports-bar")
            .frame(
                Frame::NONE
                    .fill(tokens.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ui, |ui| self.bar(ui, tokens, history));
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(tokens.app_bg))
            .show(ui, |ui| {
                self.preview(ui, tokens, history);
            });
        self.production_dialog(ui.ctx(), history);
    }

    fn bar(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        let (pages, error) = match self.built(history) {
            Ok((_, pages)) => (pages.len(), None),
            Err(e) => (0, Some(e.message())),
        };
        self.page = self.page.min(pages.saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            let ready = error.is_none();
            let pdf = t!("reports_screen.export_pdf");
            if ksched_ui::widgets::primary_button_enabled(ui, tokens, ready, pdf).clicked() {
                self.do_export_pdf(history);
            }
            let excel = ready && self.def.kind.exports_excel();
            if ui
                .add_enabled(excel, egui::Button::new(t!("reports_screen.export_excel")))
                .on_disabled_hover_text(t!("reports_screen.no_excel"))
                .clicked()
            {
                self.do_export_excel(history);
            }
            if ui
                .add_enabled(ready, egui::Button::new(t!("reports_screen.print")))
                .clicked()
            {
                self.do_print(history);
            }
            ui.separator();
            if ksched_ui::widgets::icon_button_enabled(
                ui,
                self.page > 0,
                ksched_ui::Icon::Previous,
                &t!("board_screen.previous"),
            )
            .clicked()
            {
                self.page -= 1;
            }
            ui.label(t!(
                "reports_screen.page_of",
                page = self.page + 1,
                total = pages.max(1)
            ));
            if ksched_ui::widgets::icon_button_enabled(
                ui,
                self.page + 1 < pages,
                ksched_ui::Icon::Next,
                &t!("board_screen.next"),
            )
            .clicked()
            {
                self.page += 1;
            }
            if !self.status.is_empty() {
                ui.separator();
                ui.label(RichText::new(&self.status).color(tokens.text_dim));
            }
        });
    }

    fn options(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        ksched_ui::widgets::caption(ui, tokens, &t!("reports_screen.choose"));
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for kind in ReportKind::ALL {
                let selected = self.def.kind == kind;
                if ksched_ui::widgets::list_row(ui, tokens, selected, &kind_title(kind)).clicked()
                    && self.def.kind != kind
                {
                    let keep = self.def.clone();
                    self.def = ReportDef { kind, ..keep };
                    self.page = 0;
                }
            }
        });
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
            if kind == ReportKind::OneLine {
                ui.label(t!("reports_screen.sub_boards"));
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
                        self.chosen_subs.dedup();
                    }
                }
            }
        }
        if has_dates {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(t!("reports_screen.from"));
                let a = ui.add(
                    egui::TextEdit::singleline(&mut self.from_text)
                        .desired_width(86.0)
                        .hint_text(t!("reports_screen.dates_hint")),
                );
                ui.label(t!("reports_screen.to"));
                let b = ui.add(
                    egui::TextEdit::singleline(&mut self.to_text)
                        .desired_width(86.0)
                        .hint_text(t!("reports_screen.dates_hint")),
                );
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
                    });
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
        ui.label(t!("reports_screen.header"));
        ui.checkbox(
            &mut self.def.header.production,
            t!("reports_screen.show_production"),
        );
        ui.checkbox(&mut self.def.header.date, t!("reports_screen.show_date"));
        ui.checkbox(
            &mut self.def.header.page_numbers,
            t!("reports_screen.show_page_numbers"),
        );
        ui.horizontal(|ui| {
            if ui.button(t!("files_ui.save_settings")).clicked() {
                self.do_save_settings(s);
            }
            if ui.button(t!("files_ui.load_settings")).clicked() {
                self.do_load_settings(s);
            }
        });
        if ui.button(t!("reports_screen.production_info")).clicked() {
            self.dialog = Some(ProductionDialog {
                info: s.production().clone(),
            });
        }
    }

    fn preview(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &History) {
        let page = self.page;
        let result = self.built(history);
        let pages = match result {
            Ok((_, pages)) => pages.clone(),
            Err(e) => {
                ui.add_space(24.0);
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.label(RichText::new(e.message()).color(tokens.warning));
                });
                return;
            }
        };
        let Some(p) = pages.get(page).cloned() else {
            return;
        };
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail = ui.available_width() - 40.0;
                let scale = (avail / p.width).clamp(0.4, 1.6);
                let size = vec2(p.width * scale, p.height * scale);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - size.x) / 2.0).max(12.0));
                    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                    paint_page(&ui.painter_at(rect), rect, &p, scale, &mut self.pictures);
                });
                ui.add_space(12.0);
            });
    }

    fn production_dialog(&mut self, ctx: &egui::Context, history: &mut History) {
        let Some(dialog) = self.dialog.as_mut() else {
            return;
        };
        let mut answer = None;
        egui::Window::new(t!("reports_screen.production_info"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let i = &mut dialog.info;
                egui::Grid::new("production-grid")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (label, value) in [
                            (t!("reports_screen.production_title"), &mut i.title),
                            (t!("reports_screen.production_company"), &mut i.company),
                            (t!("reports_screen.production_producer"), &mut i.producer),
                            (t!("reports_screen.production_director"), &mut i.director),
                            (t!("reports_screen.production_first_ad"), &mut i.first_ad),
                            (
                                t!("reports_screen.production_prepared_by"),
                                &mut i.prepared_by,
                            ),
                        ] {
                            ui.label(label);
                            ui.add(egui::TextEdit::singleline(value).desired_width(240.0));
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(t!("board_screen.apply")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(t!("common.cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
        match answer {
            Some(true) => {
                let info = dialog.info.clone();
                if info != *history.schedule().production() {
                    let _ = history.execute(Command::SetProduction(info));
                }
                self.dialog = None;
            }
            Some(false) => self.dialog = None,
            None => {}
        }
    }
}

fn toggle(list: &mut Vec<CategoryId>, id: CategoryId, on: bool) {
    if on {
        if !list.contains(&id) {
            list.push(id);
        }
    } else {
        list.retain(|c| *c != id);
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn paint_page(
    painter: &egui::Painter,
    rect: Rect,
    page: &Page,
    scale: f32,
    pictures: &mut ImageCache,
) {
    painter.rect_filled(rect, 0.0, Color32::WHITE);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, Color32::from_gray(150)),
        egui::StrokeKind::Outside,
    );
    let to = |x: f32, y: f32| rect.min + vec2(x * scale, y * scale);
    let col = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
    for op in &page.ops {
        match op {
            Op::Rect { x, y, w, h, fill } => {
                painter.rect_filled(
                    Rect::from_min_size(to(*x, *y), vec2(w * scale, h * scale)),
                    0.0,
                    col(*fill),
                );
            }
            Op::Line {
                x1,
                y1,
                x2,
                y2,
                color,
                width,
                dotted,
            } => {
                let stroke = Stroke::new((width * scale).max(0.5), col(*color));
                if *dotted {
                    let shapes =
                        egui::Shape::dashed_line(&[to(*x1, *y1), to(*x2, *y2)], stroke, 2.0, 2.0);
                    painter.extend(shapes);
                } else {
                    painter.line_segment([to(*x1, *y1), to(*x2, *y2)], stroke);
                }
            }
            Op::Image {
                x,
                y,
                w,
                h,
                key,
                data,
            } => {
                let at = Rect::from_min_size(to(*x, *y), vec2(w * scale, h * scale));
                match pictures.texture(painter.ctx(), key, data) {
                    Some(tex) => {
                        let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                        painter.image(tex.id(), at, whole, Color32::WHITE);
                    }
                    None => {
                        painter.rect_stroke(
                            at,
                            0.0,
                            Stroke::new(1.0, Color32::from_gray(160)),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
            Op::Text {
                x,
                y,
                text,
                size,
                bold,
                color,
                ..
            } => {
                let font = if *bold {
                    FontId::new(size * scale, fonts::semibold())
                } else {
                    FontId::proportional(size * scale)
                };
                painter.text(to(*x, *y), Align2::LEFT_BOTTOM, text, font, col(*color));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use jiff::civil::date;
    use ksched_core::{DayBreak, Sheet, SubBoardSettings, ops};

    type State = (ReportsScreen, History, bool);

    fn production() -> History {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let cast = h.schedule().categories().next().unwrap().id;
        let e = ops::new_element(h.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
        let ana = e.id;
        h.execute(Command::InsertElement(e)).unwrap();
        h.execute(Command::Board(
            ksched_core::BoardCommand::SetSubBoardSettings {
                board,
                id: sub,
                settings: SubBoardSettings {
                    start_date: Some(date(2026, 10, 16)),
                    ..Default::default()
                },
            },
        ))
        .unwrap();
        for i in 0..3 {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let sheet = Sheet {
                id,
                scene_number: format!("{}", i + 1),
                set: "KITCHEN".into(),
                int_ext: "INT".into(),
                time_of_day: "DAY".into(),
                elements: vec![ana.into()],
                ..Default::default()
            };
            let last = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .last()
                .copied();
            let cmd = ops::add_sheet(h.schedule(), sheet, board, sub, last).unwrap();
            h.execute(cmd).unwrap();
            let brk = h.schedule_mut_for_ids().new_day_break_id();
            let at = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .len();
            h.execute(Command::Board(ksched_core::BoardCommand::InsertDayBreak {
                board,
                sub,
                index: at,
                day_break: DayBreak {
                    id: brk,
                    label: String::new(),
                },
            }))
            .unwrap();
        }
        h
    }

    fn harness(history: History) -> Harness<'static, State> {
        let tokens = Tokens::dark();
        let mut screen = ReportsScreen::default();
        screen.set_today(date(2026, 10, 13));
        screen.set_current(
            history
                .schedule()
                .boards()
                .first()
                .map(|b| (b.id, b.sub_boards[0].id)),
        );
        let mut h = Harness::builder()
            .with_size(vec2(1500.0, 950.0))
            .build_ui_state(
                move |ui, (screen, history, ready): &mut State| {
                    if !*ready {
                        fonts::install(ui.ctx());
                        *ready = true;
                        return;
                    }
                    screen.ui(ui, &tokens, history);
                },
                (screen, history, false),
            );
        h.run();
        h
    }

    #[test]
    fn the_default_report_is_the_one_line_schedule_with_pages() {
        let mut h = harness(production());
        assert_eq!(h.state().0.kind(), ReportKind::OneLine);
        let (screen, history, _) = h.state_mut();
        let (doc, pages) = screen.built(history).as_ref().unwrap();
        assert_eq!(doc.title, "One-line Schedule");
        assert!(!pages.is_empty());
        h.get_by_label("Page 1 of 1");
    }

    #[test]
    fn choosing_a_report_changes_the_document_and_errors_are_explained() {
        let mut h = harness(production());
        h.get_all_by_label("Calendar Report")
            .next()
            .unwrap()
            .click();
        h.run_steps(3);
        assert_eq!(h.state().0.kind(), ReportKind::Calendar);
        let (screen, history, _) = h.state_mut();
        assert_eq!(
            screen.built(history).as_ref().unwrap().0.sections[0].name,
            "October 2026"
        );

        // Remove the start date: the Calendar Report asks for one.
        let (board, sub) = history
            .schedule()
            .boards()
            .first()
            .map(|b| (b.id, b.sub_boards[0].id))
            .unwrap();
        history
            .execute(Command::Board(
                ksched_core::BoardCommand::SetSubBoardSettings {
                    board,
                    id: sub,
                    settings: Default::default(),
                },
            ))
            .unwrap();
        h.run_steps(3);
        h.get_by_label("This report needs a start date on the Sub-Board.");
    }

    #[test]
    fn the_preview_follows_the_document_and_exports_are_valid_files() {
        let mut h = harness(production());
        let dir = tempfile::tempdir().unwrap();
        let (screen, history, _) = h.state_mut();
        let pdf_path = dir.path().join("out.pdf");
        screen.export_pdf_to(history, &pdf_path).unwrap();
        assert!(lopdf::Document::load_mem(&std::fs::read(&pdf_path).unwrap()).is_ok());

        screen.def.kind = ReportKind::DailyCategoryTotal;
        let xlsx_path = dir.path().join("out.xlsx");
        screen.export_excel_to(history, &xlsx_path).unwrap();
        let wb: calamine::Xlsx<_> = calamine::open_workbook(&xlsx_path).unwrap();
        assert!(!calamine::Reader::sheet_names(&wb).is_empty());

        // Editing the document rebuilds the report.
        let before = screen.built(history).as_ref().unwrap().0.dump();
        let sheet = history.schedule().sheets().next().unwrap().clone();
        history.execute(Command::RemoveSheet(sheet.id)).unwrap();
        let after = screen.built(history).as_ref().unwrap().0.dump();
        assert_ne!(before, after, "the report was rebuilt after the edit");
    }

    #[test]
    fn production_info_goes_into_the_header_as_one_undo_step() {
        let mut h = harness(production());
        h.get_by_label("Production Info...").click();
        h.run_steps(3);
        let dialog = h.state_mut().0.dialog.as_mut().unwrap();
        dialog.info.title = "Night Train".into();
        h.run_steps(2);
        h.get_by_label("Apply").click();
        h.run_steps(3);
        assert_eq!(h.state().1.schedule().production().title, "Night Train");
        let (screen, history, _) = h.state_mut();
        assert_eq!(
            screen.built(history).as_ref().unwrap().0.header.production,
            "Night Train"
        );
        assert!(history.undo());
        assert_eq!(history.schedule().production().title, "");
    }

    #[test]
    fn settings_files_keep_the_look_but_not_the_board_and_report_missing_categories() {
        let mut h = harness(production());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dood.ksreport");
        {
            let (screen, history, _) = h.state_mut();
            screen.def.kind = ReportKind::Dood;
            screen.def.font = ReportFont::Large;
            screen.def.page.paper = Paper::A4;
            screen.def.from = Some(date(2026, 10, 16));
            screen.def.categories = vec![history.schedule().categories().next().unwrap().id];
            screen.save_settings_to(history.schedule(), &path).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains("report-settings") && !text.contains("board"),
                "{text}"
            );
        }
        // Another schedule, another screen: the settings come back and the Board stays its own.
        let other = production();
        let mut screen = ReportsScreen::default();
        screen.set_current(
            other
                .schedule()
                .boards()
                .first()
                .map(|b| (b.id, b.sub_boards[0].id)),
        );
        let missing = screen.load_settings_from(other.schedule(), &path).unwrap();
        assert!(missing.is_empty());
        assert_eq!(
            (screen.kind(), screen.def.font, screen.def.page.paper),
            (ReportKind::Dood, ReportFont::Large, Paper::A4)
        );
        assert_eq!(screen.def.from, Some(date(2026, 10, 16)));
        assert_eq!(screen.from_text, "2026-10-16");
        assert_eq!(screen.def.categories.len(), 1);
        assert!(
            screen
                .load_settings_from(other.schedule(), &dir.path().join("missing.ksreport"))
                .is_err()
        );
    }

    #[test]
    fn print_all_and_selected_open_the_one_line_report() {
        let mut h = harness(production());
        let (board, sub) = h.state().0.selection.unwrap();
        let first = h
            .state()
            .1
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items[0];
        h.state_mut().0.def.kind = ReportKind::Dood;
        h.state_mut()
            .0
            .open_one_line((board, sub), Some(vec![first]));
        h.run_steps(2);
        assert_eq!(h.state().0.kind(), ReportKind::OneLine);
        let (screen, history, _) = h.state_mut();
        assert_eq!(screen.built(history).as_ref().unwrap().0.row_count(), 1);
    }
}

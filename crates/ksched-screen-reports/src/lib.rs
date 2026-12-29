//! The Reports screen (plan M5): pick a report, set its options, see the pages as they will
//! print, and export them to PDF or Excel or print them.
//!
//! The preview draws the same pages the PDF is made from.

mod filter;
mod headers;
mod options;
mod print;
mod saved;

use std::path::{Path, PathBuf};

use egui::{Align2, Color32, Frame, Rect, RichText, Sense, Stroke, vec2};
use jiff::civil::Date;
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, BoardId, CategoryId, History, Item, ProductionInfo, RedFlagId, Schedule,
    SubBoardId, WeekStart,
};
use ksched_i18n::{t, tr};
use ksched_report::page::Page;
use ksched_report::{
    Document, ReportDef, ReportError, ReportKind, ReportSettings, build_report, build_sheet,
    paginate, pdf, xlsx,
};
use ksched_screen_board::designer::{self, DesignerState};
use ksched_ui::{ImageCache, Tokens, widgets};

use filter::FilterDialog;
use headers::HeaderDialog;
use print::{Answer, PrintDialog};
pub use saved::Which;

type Built = Result<(Document, Vec<Page>), ReportError>;

struct Cache {
    revision: u64,
    def: ReportDef,
    built: Built,
}

struct ProductionDialog {
    info: ProductionInfo,
}

/// Asks for the name of a report.
struct NameDialog {
    /// The report being renamed. `None`: a new one.
    renames: Option<String>,
    name: String,
}

pub struct ReportsScreen {
    which: Which,
    def: ReportDef,
    /// Changes to other reports that were not saved, kept while the schedule is open.
    drafts: Vec<(Which, ReportDef)>,
    naming: Option<NameDialog>,
    headers: Option<HeaderDialog>,
    filter: Option<FilterDialog>,
    designer: Option<DesignerState>,
    printing: Option<PrintDialog>,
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
            which: Which::BuiltIn(ReportKind::OneLine),
            def: ReportDef::new(ReportKind::OneLine),
            drafts: Vec::new(),
            naming: None,
            headers: None,
            filter: None,
            designer: None,
            printing: None,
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

    /// Shows another report of the list, with the changes made to it before.
    fn select(&mut self, s: &Schedule, which: Which) {
        if which == self.which {
            return;
        }
        self.leave();
        let draft = self.drafts.iter().position(|(w, _)| *w == which);
        self.def = match draft {
            Some(at) => self.drafts.remove(at).1,
            None => self.fresh(s, &which),
        };
        self.which = which;
        self.arrive();
    }

    /// Puts the current report aside. What the Board or the Red Flags tab chose does not stay.
    fn leave(&mut self) {
        let mut def = self.def.clone();
        def.only_items = None;
        def.only_flags = None;
        self.drafts.retain(|(w, _)| *w != self.which);
        self.drafts.push((self.which.clone(), def));
    }

    fn arrive(&mut self) {
        self.from_text = self.def.from.map(|d| d.to_string()).unwrap_or_default();
        self.to_text = self.def.to.map(|d| d.to_string()).unwrap_or_default();
        self.date_error = false;
        self.page = 0;
    }

    /// A report as it was saved, or the usual one on the paper and for the dates in use.
    fn fresh(&self, s: &Schedule, which: &Which) -> ReportDef {
        if let Some(def) = saved::stored(s, which) {
            return def;
        }
        let kind = match which {
            Which::BuiltIn(kind) => *kind,
            Which::Own(_) => ReportKind::OneLine,
        };
        let mut def = saved::usual(s, kind);
        def.page.paper = self.def.page.paper;
        (def.from, def.to) = (self.def.from, self.def.to);
        def
    }

    /// Whether the settings differ from those saved.
    fn changed(&self, s: &Schedule) -> bool {
        let saved = saved::stored(s, &self.which);
        let saved = saved.unwrap_or_else(|| saved::usual(s, self.def.kind));
        saved.save_as("") != self.def.save_as("")
    }

    /// Switches to the One-line Schedule for the Board's "Print All" and "Print Selected".
    pub fn open_one_line(&mut self, current: (BoardId, SubBoardId), only: Option<Vec<Item>>) {
        self.leave();
        self.which = Which::BuiltIn(ReportKind::OneLine);
        self.def = ReportDef::new(ReportKind::OneLine);
        self.def.only_items = only;
        self.chosen_subs.clear();
        self.selection = Some(current);
        self.from_text.clear();
        self.to_text.clear();
        self.page = 0;
    }

    /// Shows the Red Flag Report with only these flags.
    pub fn open_red_flags(&mut self, current: (BoardId, SubBoardId), only: Vec<RedFlagId>) {
        self.open_one_line(current, None);
        self.which = Which::BuiltIn(ReportKind::RedFlag);
        self.def = ReportDef::new(ReportKind::RedFlag);
        self.def.only_flags = Some(only);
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
        let def = self.effective(history.schedule());
        let doc = build_sheet(history.schedule(), &def, self.today()).map_err(|e| e.message())?;
        let bytes = xlsx::write(&doc).map_err(|e| e.to_string())?;
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }

    /// Writes this report to a `.ksreport` file, with the strip layout and the header layout it uses.
    pub fn save_settings_to(&self, s: &Schedule, path: &Path) -> Result<(), String> {
        let mut settings = ReportSettings::of(&self.def);
        if settings.look.title.is_empty()
            && let Which::Own(name) = &self.which
        {
            settings.look.title = name.clone();
        }
        let bytes = ksched_io::portable::export_report_settings(s, &settings, &self.def.categories)
            .map_err(|e| e.to_string())?;
        let mut file: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if let Some(layout) = self
            .strip_layout(s)
            .filter(|_| self.def.kind.shows_strips())
        {
            let bytes = ksched_io::portable::export_layout(s, layout).map_err(|e| e.to_string())?;
            file["strip_layout"] = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        }
        let mut headers = s.header_layouts().iter();
        if let Some(header) = headers.find(|l| l.name == self.def.look.header_layout) {
            file["header_layout"] = serde_json::to_value(header).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
        std::fs::write(path, text + "\n").map_err(|e| e.to_string())
    }

    /// The layout of the strips of this report.
    fn strip_layout<'a>(&self, s: &'a Schedule) -> Option<&'a ksched_core::design::StripLayout> {
        let of_board = || s.layout(s.board(self.selection?.0)?.layout);
        self.def.layout.and_then(|l| s.layout(l)).or_else(of_board)
    }

    /// Adds the report of a `.ksreport` file to the list, with its layouts if this schedule does not
    /// have them, and shows it. Returns the names of categories this schedule lacks.
    pub fn load_settings_from(
        &mut self,
        history: &mut History,
        path: &Path,
    ) -> Result<Vec<String>, String> {
        use ksched_io::portable::{import_layout, import_report_settings};
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let s = history.schedule();
        let imported =
            import_report_settings::<ReportSettings>(s, &bytes).map_err(|e| e.to_string())?;
        let file: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let mut missing = imported.missing;
        let mut def = ReportDef::new(imported.settings.kind);
        imported.settings.apply(&mut def);
        def.categories = imported.categories;

        let mut commands = Vec::new();
        if let Some(layout) = file.get("strip_layout") {
            let bytes = serde_json::to_vec(layout).map_err(|e| e.to_string())?;
            let id = history.schedule_mut_for_ids().new_layout_id();
            let s = history.schedule();
            let found = import_layout(s, &bytes, id).map_err(|e| e.to_string())?;
            missing.extend(found.missing);
            missing.sort();
            missing.dedup();
            let same = |l: &&ksched_core::design::StripLayout| {
                let own = ksched_core::design::StripLayout {
                    id: l.id,
                    ..found.layout.clone()
                };
                **l == own
            };
            // One it has already is used, not added again.
            def.layout = match s.layouts().iter().find(same) {
                Some(l) => Some(l.id),
                None => {
                    commands.push(Command::Board(BoardCommand::InsertLayout {
                        index: s.layouts().len(),
                        layout: found.layout,
                    }));
                    Some(id)
                }
            };
        }
        let s = history.schedule();
        if let Some(header) = file.get("header_layout") {
            let header: ksched_core::HeaderLayout =
                serde_json::from_value(header.clone()).map_err(|e| e.to_string())?;
            let mut all = s.header_layouts().to_vec();
            if !all.iter().any(|l| l.name == header.name) {
                all.push(header);
                commands.push(Command::Board(BoardCommand::SetHeaderLayouts(all)));
            }
        }
        let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned());
        let wanted = match def.look.title.trim() {
            "" => stem.unwrap_or_default(),
            title => title.to_string(),
        };
        let name = saved::free_name(s, &wanted);
        let mut all: Vec<_> = saved::list(s).into_iter().map(|(_, r)| r).collect();
        all.push(def.save_as(&name));
        commands.push(Command::Board(BoardCommand::SetSavedReports(all)));
        let done = history.execute(Command::Compound(commands));
        done.map_err(|e| e.to_string())?;
        self.select(history.schedule(), Which::Own(name));
        Ok(missing)
    }

    fn do_save_settings(&mut self, s: &Schedule) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                t!("files_ui.settings_filter"),
                &[ksched_io::portable::REPORT_EXT],
            )
            .set_file_name(format!(
                "{}.{}",
                self.which.title().replace(['/', '\\', ':'], "-"),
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

    fn do_load_settings(&mut self, history: &mut History) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                t!("files_ui.settings_filter"),
                &[ksched_io::portable::REPORT_EXT],
            )
            .pick_file();
        if let Some(path) = picked {
            self.status = match self.load_settings_from(history, &path) {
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
        format!("{name} - {}", self.which.title()).replace(['/', '\\', ':'], "-")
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

    /// Asks how to print the report.
    pub fn print(&mut self, history: &History) {
        if self.built(history).is_ok() {
            self.printing = Some(PrintDialog::new());
        }
    }

    /// Writes the PDF to a temporary file and opens it in the system viewer.
    fn open_in_viewer(&mut self, history: &History) {
        let path: PathBuf = std::env::temp_dir().join(format!("{}.pdf", self.file_stem(history)));
        self.status = match self
            .export_pdf_to(history, &path)
            .and_then(|()| open_with_system(&path).map_err(|e| e.to_string()))
        {
            Ok(()) => t!("reports_screen.print_started", name = file_name(&path)),
            Err(e) => t!("file_actions.error", message = e),
        };
    }

    fn print_dialog(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &History) {
        let Some(mut dialog) = self.printing.take() else {
            return;
        };
        let Ok((_, pages)) = self.built(history) else {
            return;
        };
        let pages = pages.clone();
        let (paper, title) = (self.def.page.paper, self.file_stem(history));
        match dialog.show(ctx, tokens, pages.len(), paper, &title) {
            None => self.printing = Some(dialog),
            Some(Answer::Cancel) => {}
            Some(Answer::Viewer) => self.open_in_viewer(history),
            Some(Answer::Print(job, chosen)) => {
                let chosen: Vec<Page> = chosen.iter().map(|i| pages[*i].clone()).collect();
                let path = std::env::temp_dir().join(format!("{title}.pdf"));
                let sent = pdf::write(&chosen)
                    .map_err(|e| e.to_string())
                    .and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
                    .and_then(|()| print::send(&job, &path));
                // The print queue has its own copy.
                let _ = std::fs::remove_file(&path);
                self.status = match sent {
                    Ok(()) => t!("print.sent", printer = job.printer),
                    Err(e) => t!("file_actions.error", message = e),
                };
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tokens: &Tokens, history: &mut History) {
        // The report was deleted or renamed by an undo.
        let gone = |(w, _): &(Which, _)| *w == self.which;
        if !saved::list(history.schedule()).iter().any(gone) {
            self.which = Which::BuiltIn(self.def.kind);
        }
        egui::Panel::left("reports-options")
            .default_size(300.0)
            .frame(Frame::NONE.fill(tokens.panel_bg).inner_margin(10.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("report-options")
                    .show(ui, |ui| self.options(ui, tokens, history));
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
        self.name_dialog(ui.ctx(), tokens, history);
        self.header_dialog(ui.ctx(), tokens, history);
        self.filter_dialog(ui.ctx(), tokens, history.schedule());
        self.strip_designer(ui.ctx(), tokens, history);
        self.print_dialog(ui.ctx(), tokens, history);
    }

    fn name_dialog(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &mut History) {
        let Some(mut dialog) = self.naming.take() else {
            return;
        };
        let s = history.schedule();
        let taken = saved::name_taken(s, &dialog.name, dialog.renames.as_deref());
        let title = match &dialog.renames {
            Some(_) => t!("reports_screen.rename"),
            None => t!("reports_screen.save_as"),
        };
        let mut answer = None;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_width(320.0);
                let label = ui.label(t!("reports_screen.report_name"));
                let edit = egui::TextEdit::singleline(&mut dialog.name);
                let edit = ui.add(edit.desired_width(f32::INFINITY));
                edit.labelled_by(label.id);
                if taken {
                    ui.colored_label(tokens.danger, t!("reports_screen.name_taken"));
                }
                let ready = !taken && !dialog.name.trim().is_empty();
                answer = widgets::dialog_buttons(ui, ready, &t!("common.save"));
            });
        let name = dialog.name.trim().to_string();
        let new = Which::Own(name.clone());
        let done = match (answer, &dialog.renames) {
            (None, _) => {
                self.naming = Some(dialog);
                return;
            }
            (Some(false), _) => return,
            (Some(true), Some(old)) => saved::rename(history, old, &name),
            (Some(true), None) => {
                let done = saved::save(history, &new, &self.def, Some(&self.which));
                // The one it was made from goes back to how it was saved.
                self.drafts.retain(|(w, _)| *w != self.which);
                done
            }
        };
        match done {
            Ok(()) => {
                self.which = new;
                self.status = t!("reports_screen.saved", name = name);
            }
            Err(e) => self.status = t!("file_actions.error", message = e),
        }
    }

    fn header_dialog(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &mut History) {
        let Some(mut dialog) = self.headers.take() else {
            return;
        };
        let s = history.schedule();
        let def = self.effective(s);
        match dialog.show(ctx, tokens, s, &def, self.today()) {
            None => self.headers = Some(dialog),
            Some(false) => {}
            Some(true) => {
                let renamed = dialog.renamed();
                let rename = |def: &mut ReportDef| {
                    let now = &mut def.look.header_layout;
                    if let Some((_, new)) = renamed.iter().find(|(old, _)| old == now) {
                        *now = new.clone();
                    }
                };
                let mut commands: Vec<Command> = dialog.command(history).into_iter().collect();
                // The reports that use a layout go on using it under its new name.
                let mut reports = s.saved_reports().to_vec();
                for report in &mut reports {
                    if let Some(mut def) = ReportDef::from_saved(report) {
                        rename(&mut def);
                        *report = def.save_as(&report.name);
                    }
                }
                if !renamed.is_empty() && reports != s.saved_reports() {
                    commands.push(Command::Board(BoardCommand::SetSavedReports(reports)));
                }
                for (_, def) in &mut self.drafts {
                    rename(def);
                }
                self.def.look.header_layout = dialog.chosen();
                if !commands.is_empty()
                    && let Err(e) = history.execute(Command::Compound(commands))
                {
                    self.status = t!("file_actions.error", message = e);
                }
            }
        }
    }

    fn filter_dialog(&mut self, ctx: &egui::Context, tokens: &Tokens, s: &Schedule) {
        if let Some(mut dialog) = self.filter.take() {
            match dialog.show(ctx, tokens, s) {
                None => self.filter = Some(dialog),
                Some(true) => self.def.elements = dialog.chosen(),
                Some(false) => {}
            }
        }
    }

    /// The Board's designer, for the layout of this report. Both draw their strips from one library.
    fn strip_designer(&mut self, ctx: &egui::Context, tokens: &Tokens, history: &mut History) {
        if let Some(mut state) = self.designer.take() {
            let open = designer::show(&mut state, ctx, tokens, history);
            let shown = self.strip_layout(history.schedule()).map(|l| l.id);
            // Another layout chosen there is the one the report is for.
            if shown != Some(state.layout()) {
                self.def.layout = Some(state.layout());
            }
            if open {
                self.designer = Some(state);
            }
        }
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
                self.print(history);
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
            .id_salt("report-pages")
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
                            let label = ui.label(label);
                            ui.add(egui::TextEdit::singleline(value).desired_width(240.0))
                                .labelled_by(label.id);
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
    ksched_ui::draw::paint(painter, rect.min, scale, &page.ops, Some(pictures));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use jiff::civil::date;
    use ksched_core::{DayBreak, Sheet, SubBoardSettings, ops};
    use ksched_report::ReportFont;
    use ksched_report::page::Paper;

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
                        ksched_ui::fonts::install(ui.ctx());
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
        let mut other = production();
        let mut screen = ReportsScreen::default();
        screen.set_current(
            other
                .schedule()
                .boards()
                .first()
                .map(|b| (b.id, b.sub_boards[0].id)),
        );
        let missing = screen.load_settings_from(&mut other, &path).unwrap();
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
                .load_settings_from(&mut other, &dir.path().join("missing.ksreport"))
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

    fn name(h: &mut Harness<'static, State>, text: &str) {
        h.state_mut().0.naming.as_mut().unwrap().name = text.into();
        h.run_steps(2);
        h.get_by_label("Save").click();
        h.run_steps(3);
    }

    #[test]
    fn a_report_of_ones_own_is_saved_renamed_and_deleted() {
        let mut h = harness(production());
        h.get_by_label("Shooting Schedule").click();
        h.run_steps(3);
        h.state_mut().0.def.look.cover = true;
        h.run_steps(2);
        h.get_by_label("THIS REPORT").click();
        h.run_steps(3);
        h.get_by_label("Save as New Report...").click();
        h.run_steps(3);
        name(&mut h, "For wardrobe");
        assert_eq!(h.state().0.which, Which::Own("For wardrobe".into()));
        assert_eq!(h.state().1.schedule().saved_reports().len(), 13);

        // The one it came from is as before, and changes that were not saved stay with their report.
        h.state_mut().0.def.font = ReportFont::Large;
        h.get_by_label("Shooting Schedule").click();
        h.run_steps(3);
        assert!(!h.state().0.def.look.cover);
        h.get_by_label("For wardrobe").click();
        h.run_steps(3);
        assert!(h.state().0.def.look.cover && h.state().0.def.font == ReportFont::Large);
        h.get_by_label("SAVE").click();
        h.run_steps(3);
        assert!(!h.state().0.changed(h.state().1.schedule()));

        h.get_by_label("THIS REPORT").click();
        h.run_steps(3);
        h.get_by_label("Rename...").click();
        h.run_steps(3);
        name(&mut h, "Wardrobe");
        h.get_by_label("Wardrobe");
        h.get_by_label("THIS REPORT").click();
        h.run_steps(3);
        h.get_by_label("Delete Report").click();
        h.run_steps(3);
        assert!(h.query_by_label("Wardrobe").is_none());
        assert_eq!(h.state().0.kind(), ReportKind::ShootingSchedule);
        assert!(h.state_mut().1.undo());
        h.run_steps(3);
        h.get_by_label("Wardrobe").click();
        h.run_steps(3);
        assert!(h.state().0.def.look.cover);
    }

    #[test]
    fn a_header_layout_is_made_used_and_renamed_with_its_reports() {
        let mut h = harness(production());
        h.get_by_label("Edit...").click();
        h.run_steps(3);
        h.get_by_label("Header Layouts");
        h.get_by_label("Save & Close").click();
        h.run_steps(3);
        assert_eq!(h.state().0.def.look.header_layout, "My header");
        let (screen, history, _) = h.state_mut();
        let built = screen.built(history).as_ref().unwrap();
        assert!(built.0.header.layout.is_some());
        let one = screen.which.clone();
        saved::save(history, &one, &screen.def.clone(), None).unwrap();

        let mut dialog = HeaderDialog::new(history.schedule(), "My header");
        dialog.rename_for_test("Studio");
        screen.headers = Some(dialog);
        h.run_steps(3);
        h.get_by_label("Save & Close").click();
        h.run_steps(3);
        let s = h.state().1.schedule();
        assert_eq!(s.header_layouts()[0].name, "Studio");
        let kept = saved::stored(s, &one).unwrap();
        assert_eq!(kept.look.header_layout, "Studio");
        assert_eq!(h.state().0.def.look.header_layout, "Studio");
    }

    #[test]
    fn a_report_file_brings_its_layouts_and_adds_a_report() {
        let mut h = harness(production());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("handout.ksreport");
        let (screen, history, _) = h.state_mut();
        let mut layout = history.schedule().layouts()[0].clone();
        layout.id = history.schedule_mut_for_ids().new_layout_id();
        layout.name = "Handout".into();
        layout.show_red_flags = false;
        screen.def.layout = Some(layout.id);
        let add = BoardCommand::InsertLayout { index: 1, layout };
        history.execute(Command::Board(add)).unwrap();
        screen.save_settings_to(history.schedule(), &path).unwrap();

        let mut other = production();
        let mut screen = ReportsScreen::default();
        screen.load_settings_from(&mut other, &path).unwrap();
        assert_eq!(screen.which, Which::Own("handout".into()));
        assert_eq!(other.schedule().layouts().len(), 2);
        let shown = screen.strip_layout(other.schedule()).unwrap();
        assert_eq!(
            (shown.name.as_str(), shown.show_red_flags),
            ("Handout", false)
        );
        // Again: another report, but the layout is there already.
        screen.load_settings_from(&mut other, &path).unwrap();
        assert_eq!(screen.which, Which::Own("handout 2".into()));
        assert_eq!(other.schedule().layouts().len(), 2);
        assert!(other.undo() && other.undo());
        assert!(other.schedule().saved_reports().is_empty());
        assert_eq!(other.schedule().layouts().len(), 1);
    }

    #[test]
    fn printing_asks_first_and_the_strip_designer_opens_from_a_report() {
        let mut h = harness(production());
        // No printer is asked in a test: the dialog is given one, and is cancelled.
        h.state_mut().0.printing = Some(PrintDialog::with(print::Printers {
            names: vec!["Office".into()],
            usual: None,
        }));
        h.run_steps(3);
        h.get_by_label("Two-sided");
        h.get_by_label("Cancel").click();
        h.run_steps(3);
        assert!(h.state().0.printing.is_none());

        h.get_by_label("Design...").click();
        h.run_steps(3);
        h.get_by_label("Strip Designer");
        h.get_by_label("Cancel").click();
        h.run_steps(3);
        assert!(h.state().0.designer.is_none() && h.state().0.def.layout.is_none());

        h.get_by_label("Filter...").click();
        h.run_steps(3);
        h.get_by_label("Cast Members (0/1)").click();
        h.run_steps(3);
        h.get_by_label("Apply").click();
        h.run_steps(3);
        assert_eq!(h.state().0.def.elements.len(), 1);
        h.get_by_label("Scenes with 1 element");
    }
}

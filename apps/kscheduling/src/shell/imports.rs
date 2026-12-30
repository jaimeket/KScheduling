//! Script revisions, tables (CSV) in and out, and the templates that come with the app.

use ksched_ui::widgets::Named as _;
use std::path::{Path, PathBuf};

use egui::{Align2, Color32, RichText, Sense, vec2};
use jiff::civil::Date;
use ksched_core::{HeaderKey, Production, Schedule, new_production};
use ksched_i18n::{t, tr};
use ksched_io::csv::{self, Column, Table};
use ksched_io::revise::{self, COLORS, Change, Comparison, Edit, Kind};
use ksched_io::scene::{CAST, ImportSummary, add_scenes};
use ksched_io::script::{Script, ScriptError, ScriptNote, read_script};
use ksched_io::{sex, ssi, uss};
use ksched_screen_breakdown::category_name;
use ksched_ui::{Tokens, fonts, widgets};

use super::{Action, Shell, file_name};

/// The dialog that is open.
#[derive(Default)]
pub(super) enum Importing {
    #[default]
    Nothing,
    Templates,
    Revision(Box<Revision>),
    Table(Box<TableImport>),
}

pub(super) struct Revision {
    file: String,
    script: Script,
    episode: Option<String>,
    comparison: Comparison,
    /// The state of the schedule it was compared with.
    seen: u64,
    name: String,
    color: usize,
    date: String,
}

pub(super) struct TableImport {
    file: String,
    table: Table,
    columns: Vec<Column>,
}

fn color_name(at: usize) -> String {
    tr(&format!("revisions.{}", COLORS[at].0))
}

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn window(title: String) -> egui::Window<'static> {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
}

/// Room for a list, whatever the size of the window and the interface.
fn list_height(ctx: &egui::Context, around: f32) -> f32 {
    (ctx.content_rect().height() - around).clamp(120.0, 420.0)
}

fn shortened(text: &str) -> String {
    match text.char_indices().nth(70) {
        Some((at, _)) => format!("{}...", &text[..at]),
        None => text.replace('\n', " "),
    }
}

impl Revision {
    fn new(s: &Schedule, seen: u64, file: String, script: Script) -> Self {
        let color = revise::next_color(s);
        // Its name says which colour it is: "Blue Rev. (1/5/27)".
        let own = script
            .revision
            .as_deref()
            .unwrap_or_default()
            .to_lowercase();
        let color = COLORS
            .iter()
            .position(|(name, _)| own.starts_with(name))
            .unwrap_or(color);
        Revision {
            comparison: revise::compare(s, &script, None),
            name: script.revision.clone().unwrap_or_else(|| color_name(color)),
            date: jiff::Zoned::now().date().to_string(),
            episode: None,
            file,
            script,
            seen,
            color,
        }
    }

    fn compare(&mut self, s: &Schedule, seen: u64) {
        self.comparison = revise::compare(s, &self.script, self.episode.as_deref());
        self.seen = seen;
    }

    fn count(&self, kind: Kind) -> usize {
        let of_kind = |c: &&Change| c.kind == kind;
        self.comparison.changes.iter().filter(of_kind).count()
    }

    fn date(&self) -> Result<Option<Date>, ()> {
        match self.date.trim() {
            "" => Ok(None),
            text => text.parse().map(Some).map_err(|_| ()),
        }
    }

    fn head(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) -> bool {
        let mut again = false;
        ui.horizontal(|ui| {
            let label = ui.label(t!("revisions.name"));
            let name = egui::TextEdit::singleline(&mut self.name).desired_width(170.0);
            ui.add(name).labelled_by(label.id);
            egui::ComboBox::from_id_salt("revision-color")
                .selected_text(color_name(self.color))
                .show_ui(ui, |ui| {
                    for at in 0..COLORS.len() {
                        let picked = ui.selectable_label(self.color == at, color_name(at));
                        if picked.clicked() {
                            // A name of the user's own stays.
                            if self.name == color_name(self.color) {
                                self.name = color_name(at);
                            }
                            self.color = at;
                        }
                    }
                })
                .response
                .named(t!("revisions.color"));
            let (swatch, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            ui.painter().rect(
                swatch,
                2.0,
                rgb(COLORS[self.color].1),
                egui::Stroke::new(1.0, tokens.field_border),
                egui::StrokeKind::Inside,
            );
            let label = ui.label(t!("revisions.date"));
            let date = egui::TextEdit::singleline(&mut self.date).desired_width(90.0);
            ui.add(date).labelled_by(label.id);
            if self.date().is_err() {
                ui.colored_label(tokens.warning, t!("revisions.bad_date"));
            }
        });
        let key = s.header_category(HeaderKey::Episode).map(|c| c.id);
        let episodes = key.map(|c| ksched_core::ops::elements_in_order(s, c));
        let episodes = episodes.unwrap_or_default();
        if !episodes.is_empty() {
            ui.horizontal(|ui| {
                ui.label(t!("revisions.episode"));
                let every = t!("revisions.whole_schedule");
                egui::ComboBox::from_id_salt("revision-episode")
                    .selected_text(self.episode.clone().unwrap_or_else(|| every.clone()))
                    .show_ui(ui, |ui| {
                        let mut choice = |ui: &mut egui::Ui, value: Option<String>, name: &str| {
                            let on = self.episode == value;
                            if ui.selectable_label(on, name).clicked() && !on {
                                self.episode = value;
                                again = true;
                            }
                        };
                        choice(ui, None, &every);
                        for e in episodes {
                            choice(ui, Some(e.name.clone()), &e.name);
                        }
                    })
                    .response
                    .named(t!("revisions.episode"));
            });
        }
        again
    }

    fn list(&mut self, ui: &mut egui::Ui, tokens: &Tokens) {
        for (at, change) in self.comparison.changes.iter_mut().enumerate() {
            ui.push_id(at, |ui| {
                ui.horizontal(|ui| {
                    let (word, color) = match change.kind {
                        Kind::Added => (t!("revisions.added"), tokens.success),
                        Kind::Changed => (t!("revisions.changed"), tokens.accent_ink),
                        Kind::Removed => (t!("revisions.removed"), tokens.danger),
                    };
                    let text = format!("{}  {}", change.number, change.heading);
                    let name = RichText::new(text).family(fonts::semibold());
                    ui.checkbox(&mut change.accept, name);
                    ui.label(RichText::new(word).color(color));
                    if change.sheets.len() > 1 {
                        let parts = t!("revisions.strips", count = change.sheets.len());
                        ui.label(RichText::new(parts).color(tokens.text_dim));
                    }
                });
                let one = change.edits.len() == 1;
                ui.add_enabled_ui(change.accept, |ui| {
                    ui.indent("edits", |ui| {
                        for (edit, accept) in &mut change.edits {
                            let text = edit_text(edit);
                            // One change alone is ticked on the line above.
                            if edit.is_note() || one {
                                ui.label(RichText::new(text).color(tokens.text_dim));
                            } else {
                                ui.checkbox(accept, text);
                            }
                        }
                    });
                });
            });
        }
    }

    /// `Some(true)` to go on, `Some(false)` to stop.
    fn show(
        &mut self,
        ctx: &egui::Context,
        tokens: &Tokens,
        s: &Schedule,
        seen: u64,
    ) -> Option<bool> {
        if self.seen != seen {
            // Something else changed the schedule, such as an undo.
            self.compare(s, seen);
        }
        let mut answer = None;
        window(t!("revisions.title")).show(ctx, |ui| {
            ui.set_width(660.0_f32.min(ctx.content_rect().width() - 40.0));
            ui.label(RichText::new(&self.file).color(tokens.text_dim));
            if self.head(ui, tokens, s) {
                self.compare(s, seen);
            }
            ui.add_space(4.0);
            let counts = [
                t!("revisions.count_added", count = self.count(Kind::Added)),
                t!("revisions.count_changed", count = self.count(Kind::Changed)),
                t!("revisions.count_removed", count = self.count(Kind::Removed)),
                t!("revisions.count_same", count = self.comparison.same),
            ];
            ui.label(RichText::new(counts.join(" · ")).family(fonts::semibold()));
            if self.comparison.by_heading {
                ui.colored_label(tokens.warning, t!("revisions.by_heading"));
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("revision-changes")
                .max_height(list_height(ctx, 300.0))
                .auto_shrink([false, true])
                .show(ui, |ui| self.list(ui, tokens));
            ui.separator();
            ui.label(RichText::new(t!("revisions.help")).color(tokens.text_dim));
            let some = self.comparison.changes.iter().any(|c| c.accept);
            let ready = some && self.date().is_ok() && !self.name.trim().is_empty();
            answer = widgets::dialog_buttons(ui, ready, &t!("revisions.accept"));
        });
        answer
    }
}

fn edit_text(edit: &Edit) -> String {
    let nothing = |text: &str| match text.trim() {
        "" => "-".to_string(),
        text => shortened(text),
    };
    let from_to = |what: String, from: &str, to: &str| {
        let (from, to) = (nothing(from), nothing(to));
        t!("revisions.from_to", what = what, from = from, to = to)
    };
    match edit {
        Edit::Header(key, from, to) => from_to(tr(&format!("categories.{}", key.key())), from, to),
        Edit::Pages(from, to) => {
            from_to(t!("scene_header.pages"), &from.to_string(), &to.to_string())
        }
        Edit::PagesByHand(from, to) => t!("revisions.pages_by_hand", from = from, to = to),
        Edit::ScriptPages(from, to) => from_to(t!("scene_header.script_pages"), from, to),
        Edit::Synopsis(from, to) => from_to(t!("scene_header.synopsis"), from, to),
        Edit::Add(tag) => t!(
            "revisions.add_element",
            name = tag.name,
            category = tag.category
        ),
        Edit::Remove(_, name) => t!("revisions.remove_element", name = name),
        Edit::Restore => t!("revisions.restore"),
        Edit::Text => t!("revisions.text_marked"),
    }
}

fn column_name(s: &Schedule, column: &Column) -> String {
    match column {
        Column::Ignore => t!("table_import.ignore"),
        Column::SceneNumber => t!("strip_fields.scene_number"),
        Column::Header(key) => tr(&format!("categories.{}", key.key())),
        Column::Pages => t!("scene_header.pages"),
        Column::Eighths => t!("table_import.eighths"),
        Column::ScriptPages => t!("scene_header.script_pages"),
        Column::Synopsis => t!("scene_header.synopsis"),
        Column::Comments => t!("scene_header.comments"),
        Column::ShootTime => t!("scene_header.shoot_time"),
        Column::ScreenTime => t!("scene_header.screen_time"),
        Column::Status => t!("table_import.status"),
        Column::CastIds => t!("table_import.cast_ids"),
        Column::Grouped => t!("table_import.grouped"),
        Column::Elements(name) => {
            let known = s.categories().find(|c| c.name == *name);
            known.map_or(name.clone(), category_name)
        }
    }
}

impl TableImport {
    fn choices(s: &Schedule) -> Vec<Column> {
        let mut all = vec![Column::Ignore, Column::SceneNumber];
        all.extend(HeaderKey::ALL.map(Column::Header));
        all.extend([
            Column::Pages,
            Column::Eighths,
            Column::ScriptPages,
            Column::Synopsis,
            Column::Comments,
            Column::ShootTime,
            Column::ScreenTime,
            Column::Status,
            Column::CastIds,
            Column::Grouped,
            Column::Elements(CAST.into()),
        ]);
        let rest = s.categories().filter(|c| c.name != CAST);
        all.extend(rest.map(|c| Column::Elements(c.name.clone())));
        all
    }

    fn show(&mut self, ctx: &egui::Context, tokens: &Tokens, s: &Schedule) -> Option<bool> {
        let mut answer = None;
        window(t!("table_import.title")).show(ctx, |ui| {
            ui.set_width(660.0_f32.min(ctx.content_rect().width() - 40.0));
            ui.label(RichText::new(&self.file).color(tokens.text_dim));
            ui.label(t!("table_import.help"));
            ui.separator();
            let choices = Self::choices(s);
            egui::ScrollArea::vertical()
                .id_salt("table-columns")
                .max_height(list_height(ctx, 230.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Grid::new("table-columns-grid")
                        .num_columns(3)
                        .striped(true)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            for (at, name) in self.table.names.iter().enumerate() {
                                ui.label(RichText::new(name).family(fonts::semibold()));
                                let Some(column) = self.columns.get_mut(at) else {
                                    continue;
                                };
                                egui::ComboBox::from_id_salt(("column", at))
                                    .width(190.0)
                                    .selected_text(column_name(s, column))
                                    .show_ui(ui, |ui| {
                                        for c in &choices {
                                            let label = column_name(s, c);
                                            ui.selectable_value(column, c.clone(), label);
                                        }
                                    })
                                    .response
                                    .named(name.as_str());
                                let cells = self.table.rows.iter().filter_map(|r| r.get(at));
                                let mut cells = cells.filter(|c| !c.trim().is_empty());
                                let sample = cells.next().map(|c| shortened(c));
                                let sample = RichText::new(sample.unwrap_or_default());
                                ui.add(egui::Label::new(sample.color(tokens.text_dim)).truncate());
                                ui.end_row();
                            }
                        });
                });
            ui.separator();
            let some = self.columns.iter().any(|c| *c != Column::Ignore);
            let main = t!("table_import.import", count = self.table.rows.len());
            answer = widgets::dialog_buttons(ui, some, &main);
        });
        answer
    }
}

/// `Imported 12 scenes.`, and what else is new.
fn done_text(done: &ImportSummary) -> String {
    let mut text = t!("files.import_done", count = done.scenes);
    if done.new_categories > 0 {
        text.push(' ');
        text.push_str(&t!(
            "script_import.new_categories",
            count = done.new_categories
        ));
    }
    text
}

impl Shell {
    /// Compares a new version of the script with the schedule and shows what is different.
    pub fn open_revision(&mut self, name: &str, extension: &str, bytes: &[u8]) {
        match read_script(extension, bytes) {
            Ok(script) => {
                let (s, seen) = (self.doc.history.schedule(), self.doc.history.revision());
                let revision = Revision::new(s, seen, name.into(), script);
                if revision.comparison.changes.is_empty() {
                    self.status = t!("revisions.nothing", name = name);
                } else {
                    self.doc.importing = Importing::Revision(Box::new(revision));
                }
            }
            Err(e) => self.script_refused(&e),
        }
    }

    pub(super) fn script_refused(&mut self, error: &ScriptError) {
        self.status = match error {
            ScriptError::Unrecognized(what) => {
                t!("script_import.unrecognized", extension = what)
            }
            ScriptError::MovieMagic => t!("script_import.movie_magic"),
            e => t!("file_actions.error", message = e),
        };
    }

    /// Shows the columns of a table, to say what each is before its scenes are imported.
    pub fn open_table(&mut self, name: &str, bytes: &[u8]) {
        match csv::read(&sex::decode(bytes)) {
            Some(table) => {
                self.doc.importing = Importing::Table(Box::new(TableImport {
                    file: name.into(),
                    columns: csv::guess(self.doc.history.schedule(), &table.names),
                    table,
                }));
            }
            None => self.status = t!("table_import.no_rows", name = name),
        }
    }

    pub(super) fn script_read(&mut self, done: ksched_io::script::ScriptImport) {
        self.status = done_text(&done.summary);
        for note in &done.notes {
            let note = match note {
                ScriptNote::TagsNotImported => t!("script_import.tags_not_imported"),
                ScriptNote::Repeated(count) => t!("script_import.repeated", count = count),
            };
            self.status = t!(
                "script_import.imported_with_note",
                message = self.status.clone(),
                note = note
            );
        }
    }

    pub(super) fn pick_file(
        &mut self,
        filter: String,
        extensions: &[&str],
    ) -> Option<(PathBuf, Vec<u8>)> {
        let dialog = rfd::FileDialog::new().add_filter(filter, extensions);
        let path = dialog.pick_file()?;
        let bytes = std::fs::read(&path);
        Some((path, self.report(bytes)?))
    }

    pub(super) fn export_table(&mut self, action: &Action) {
        let s = self.doc.history.schedule();
        let (name, text) = match (action, self.doc.selection) {
            (Action::ExportDood, Some((board, sub))) => {
                let week = self.prefs.week_start.weekday();
                let text = ksched_report::csv::day_out_of_days(s, board, sub, week);
                (t!("table_import.dood_file"), text)
            }
            (Action::ExportDood, None) => (String::new(), None),
            (_, at) => {
                let board = at.map(|a| a.0).or(s.boards().first().map(|b| b.id));
                let text = ksched_report::csv::breakdown(s, board);
                (t!("table_import.breakdown_file"), Some(text))
            }
        };
        let Some(text) = text else {
            self.status = t!("table_import.no_dates");
            return;
        };
        let picked = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .set_file_name(format!("{name}.csv"))
            .save_file();
        if let Some(path) = picked {
            let written = std::fs::write(&path, text);
            if self.report(written).is_some() {
                self.status = t!("file_actions.saved", name = file_name(&path));
            }
        }
    }

    /// Opens a Universal Schedule as a new document: saving asks where.
    pub fn open_universal(&mut self, name: &str, bytes: &[u8]) {
        if let Some(schedule) = self.report(uss::read(bytes)) {
            self.add_document(schedule, None);
            self.status = t!("exchange.opened", name = name);
        }
    }

    /// The schedule for another program, and what the file leaves out, in words.
    pub fn exchange_file(&self, universal: bool) -> Option<(Vec<u8>, String)> {
        let s = self.doc.history.schedule();
        let (bytes, omitted, quantities, rest) = if universal {
            let (bytes, lost) = uss::write(s, jiff::Zoned::now().date())?;
            let rest = t!("exchange.calendars", count = lost.calendars);
            (bytes, lost.omitted, lost.quantities, (lost.calendars, rest))
        } else {
            let made = Some(ssi::write(s)).filter(|m| m.scenes > 0)?;
            let rest = (usize::from(made.letters_changed), t!("exchange.letters"));
            (made.bytes, made.omitted, made.quantities, rest)
        };
        let out = [
            (omitted, t!("exchange.omitted", count = omitted)),
            (quantities, t!("exchange.quantities", count = quantities)),
            rest,
        ];
        let out = out.into_iter().filter(|(n, _)| *n > 0);
        let out: Vec<String> = out.map(|(_, what)| what).collect();
        Some((bytes, out.join(", ")))
    }

    pub(super) fn export_exchange(&mut self, action: &Action) {
        let universal = *action == Action::ExportUniversal;
        let Some((bytes, left_out)) = self.exchange_file(universal) else {
            self.status = t!("exchange.no_scenes");
            return;
        };
        let (filter, ext) = match universal {
            true => (t!("exchange.filter"), uss::EXT),
            false => (t!("exchange.sex_filter"), "sex"),
        };
        let name = self
            .doc
            .history
            .schedule()
            .name()
            .replace(['/', ':', '\\'], "-");
        let picked = rfd::FileDialog::new()
            .add_filter(filter, &[ext])
            .set_file_name(format!("{name}.{ext}"))
            .save_file();
        if let Some(path) = picked {
            let written = std::fs::write(&path, bytes);
            if self.report(written).is_some() {
                let name = file_name(&path);
                self.status = match left_out.is_empty() {
                    true => t!("file_actions.saved", name = name),
                    false => t!("exchange.saved_without", name = name, what = left_out),
                };
            }
        }
    }

    pub(super) fn show_templates(&mut self) {
        self.doc.importing = Importing::Templates;
    }

    pub(super) fn importing_dialog(&mut self, ctx: &egui::Context) {
        let tokens = self.tokens;
        let seen = self.doc.history.revision();
        match std::mem::take(&mut self.doc.importing) {
            Importing::Nothing => {}
            Importing::Templates => self.templates_dialog(ctx),
            Importing::Revision(mut r) => {
                match r.show(ctx, &tokens, self.doc.history.schedule(), seen) {
                    None => self.doc.importing = Importing::Revision(r),
                    Some(false) => {}
                    Some(true) => {
                        let is = (r.name.as_str(), COLORS[r.color].1, r.date().unwrap_or(None));
                        let episode = r.episode.as_deref();
                        let done = &r.comparison;
                        let count = done.changes.iter().filter(|c| c.accept).count();
                        let made =
                            revise::apply(&mut self.doc.history, &r.script, done, is, episode);
                        if self.report(made).is_some() {
                            self.status = t!("revisions.done", count = count, name = r.name);
                        }
                    }
                }
            }
            Importing::Table(mut t) => match t.show(ctx, &tokens, self.doc.history.schedule()) {
                None => self.doc.importing = Importing::Table(t),
                Some(false) => {}
                Some(true) => {
                    let (scenes, unread) = csv::scenes(&t.table, &t.columns);
                    let made = add_scenes(&scenes, &mut self.doc.history);
                    if let Some(done) = self.report(made) {
                        self.status = done_text(&done);
                        if unread > 0 {
                            let note = t!("table_import.unread", count = unread);
                            self.status = format!("{} {note}", self.status);
                        }
                    }
                }
            },
        }
    }

    fn templates_dialog(&mut self, ctx: &egui::Context) {
        let tokens = self.tokens;
        let (mut picked, mut from_file, mut open) = (None, false, true);
        window(t!("templates.title")).show(ctx, |ui| {
            ui.set_width(470.0);
            for kind in Production::ALL {
                let name = tr(&format!("templates.{}", kind.key()));
                let about = tr(&format!("templates.{}_about", kind.key()));
                let text = RichText::new(name).family(fonts::semibold());
                if ui
                    .add(egui::Button::new(text).min_size(vec2(240.0, 26.0)))
                    .clicked()
                {
                    picked = Some(kind);
                }
                ui.label(RichText::new(about).color(tokens.text_dim));
                ui.add_space(6.0);
            }
            ui.separator();
            ui.horizontal(|ui| {
                from_file = ui.button(t!("templates.from_file")).clicked();
                let cancel = ui.button(t!("common.cancel")).clicked();
                open = !cancel && !ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if let Some(kind) = picked {
            let schedule = new_production(kind, self.free_name());
            self.add_document(schedule, None);
            let name = tr(&format!("templates.{}", kind.key()));
            self.status = t!("recovery.from_template", name = name);
        } else if from_file {
            self.pick_template();
        } else if open {
            self.doc.importing = Importing::Templates;
        }
    }
}

pub(super) fn extension(path: &Path) -> String {
    let ext = path.extension().map(|e| e.to_string_lossy().into_owned());
    ext.unwrap_or_default()
}

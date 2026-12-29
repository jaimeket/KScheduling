//! The header layouts of the schedule: what is at the top and the foot of a report page.

use egui::{Align2, Color32, RichText, Sense, TextEdit, vec2};
use jiff::civil::Date;
use ksched_core::command::Command;
use ksched_core::{BoardCommand, HeaderLayout, History, Schedule};
use ksched_i18n::{t, tr};
use ksched_report::{HEADER_FIELDS, ReportDef, header_preview, new_header_layout};
use ksched_ui::widgets::Named as _;
use ksched_ui::{Tokens, widgets};

/// A layout being edited: three texts for the top, a line each.
struct Draft {
    /// The name it had, if it is not new.
    was: Option<String>,
    name: String,
    top: [String; 3],
    foot: [String; 3],
}

impl Draft {
    fn new(layout: &HeaderLayout, was: Option<String>) -> Self {
        Draft {
            was,
            name: layout.name.clone(),
            top: [&layout.left, &layout.center, &layout.right].map(|l| l.join("\n")),
            foot: layout.footer.clone(),
        }
    }

    fn layout(&self) -> HeaderLayout {
        let lines = |text: &String| -> Vec<String> {
            text.lines().map(|l| l.trim_end().to_string()).collect()
        };
        let [left, center, right] = self.top.each_ref().map(lines);
        HeaderLayout {
            name: self.name.trim().into(),
            left,
            center,
            right,
            footer: self.foot.clone(),
        }
    }
}

pub struct HeaderDialog {
    drafts: Vec<Draft>,
    at: usize,
}

fn free_name(drafts: &[Draft], wanted: &str) -> String {
    let taken = |n: &str| drafts.iter().any(|d| d.name.trim().eq_ignore_ascii_case(n));
    let mut numbered = (2..).map(|i| format!("{wanted} {i}"));
    match taken(wanted) {
        true => numbered.find(|n| !taken(n)).unwrap_or_default(),
        false => wanted.into(),
    }
}

impl HeaderDialog {
    /// Opens at the layout with this name, or with a first one to start from.
    pub fn new(s: &Schedule, name: &str) -> Self {
        let all = s.header_layouts().iter();
        let mut drafts: Vec<Draft> = all.map(|l| Draft::new(l, Some(l.name.clone()))).collect();
        if drafts.is_empty() {
            let first = new_header_layout(&t!("headers.first_name"));
            drafts.push(Draft::new(&first, None));
        }
        let at = drafts.iter().position(|d| d.name == name).unwrap_or(0);
        HeaderDialog { drafts, at }
    }

    /// The names that changed: before and after.
    pub fn renamed(&self) -> Vec<(String, String)> {
        let changed = self.drafts.iter().filter_map(|d| {
            let (was, now) = (d.was.clone()?, d.name.trim().to_string());
            (was != now).then_some((was, now))
        });
        changed.collect()
    }

    /// The name of the layout that is shown.
    pub fn chosen(&self) -> String {
        self.drafts[self.at].name.trim().into()
    }

    /// The command that keeps the layouts, if anything changed.
    pub fn command(&self, history: &History) -> Option<Command> {
        let layouts: Vec<HeaderLayout> = self.drafts.iter().map(Draft::layout).collect();
        (layouts != history.schedule().header_layouts())
            .then_some(Command::Board(BoardCommand::SetHeaderLayouts(layouts)))
    }

    #[cfg(test)]
    pub fn rename_for_test(&mut self, name: &str) {
        self.drafts[self.at].name = name.into();
    }

    fn valid(&self) -> bool {
        let names = self.drafts.iter().map(|d| d.name.trim().to_lowercase());
        let mut names: Vec<String> = names.collect();
        names.sort();
        let count = names.len();
        names.dedup();
        names.len() == count && !names.iter().any(String::is_empty)
    }

    /// `Some(true)` to save, `Some(false)` to leave everything as it was.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        tokens: &Tokens,
        s: &Schedule,
        def: &ReportDef,
        today: Date,
    ) -> Option<bool> {
        let mut answer = None;
        let screen = ctx.content_rect().size();
        egui::Window::new(t!("headers.title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_width((screen.x - 60.0).min(760.0));
                egui::ScrollArea::vertical()
                    .id_salt("header-dialog")
                    .max_height((screen.y - 150.0).max(150.0))
                    .show(ui, |ui| {
                        self.choose(ui, tokens);
                        ui.add_space(6.0);
                        self.fields(ui, tokens);
                        ui.add_space(8.0);
                        self.preview(ui, tokens, s, def, today);
                    });
                answer = widgets::dialog_buttons(ui, self.valid(), &t!("common.save_and_close"));
            });
        answer
    }

    fn choose(&mut self, ui: &mut egui::Ui, tokens: &Tokens) {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("header-layout")
                .width(170.0)
                .selected_text(self.drafts[self.at].name.clone())
                .show_ui(ui, |ui| {
                    for (i, d) in self.drafts.iter().enumerate() {
                        ui.selectable_value(&mut self.at, i, &d.name);
                    }
                })
                .response
                .named(t!("reports_screen.header"));
            let label = ui.label(t!("headers.name"));
            let name = TextEdit::singleline(&mut self.drafts[self.at].name).desired_width(170.0);
            ui.add(name).labelled_by(label.id);
            if ui.button(t!("headers.new")).clicked() {
                let name = free_name(&self.drafts, &t!("headers.first_name"));
                self.drafts
                    .push(Draft::new(&new_header_layout(&name), None));
                self.at = self.drafts.len() - 1;
            }
            if ui.button(t!("designer.duplicate")).clicked() {
                let mut copy = self.drafts[self.at].layout();
                let name = t!("board_screen.copy_of", name = copy.name);
                copy.name = free_name(&self.drafts, &name);
                self.drafts.push(Draft::new(&copy, None));
                self.at = self.drafts.len() - 1;
            }
            // One always stays, as in the manual.
            let button = egui::Button::new(t!("designer.delete"));
            if ui.add_enabled(self.drafts.len() > 1, button).clicked() {
                self.drafts.remove(self.at);
                self.at = self.at.min(self.drafts.len() - 1);
            }
            if !self.valid() {
                ui.colored_label(tokens.danger, t!("headers.bad_name"));
            }
        });
    }

    /// The three texts of the top and the three of the foot, each with a menu of fields to add.
    fn fields(&mut self, ui: &mut egui::Ui, tokens: &Tokens) {
        let draft = &mut self.drafts[self.at];
        let places = ["left", "center", "right"].map(|p| tr(&format!("headers.{p}")));
        for (part, texts) in [
            (t!("headers.top"), &mut draft.top),
            (t!("headers.foot"), &mut draft.foot),
        ] {
            let top = part == t!("headers.top");
            ui.label(RichText::new(&part).family(ksched_ui::fonts::semibold()));
            ui.columns(3, |columns| {
                for ((ui, text), place) in columns.iter_mut().zip(texts).zip(&places) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(place).color(tokens.text_dim));
                        let menu = t!("headers.add_field");
                        widgets::link_menu(ui, tokens, true, &menu, |ui| {
                            for field in HEADER_FIELDS {
                                let name = tr(&format!("headers.field_{field}"));
                                if ui.button(name).clicked() {
                                    // Each on a line of its own, where there are lines.
                                    if !text.is_empty() {
                                        text.push(if top { '\n' } else { ' ' });
                                    }
                                    text.push_str(&format!("{{{field}}}"));
                                }
                            }
                        });
                    });
                    let edit = match top {
                        true => TextEdit::multiline(text).desired_rows(3),
                        false => TextEdit::singleline(text),
                    };
                    let label = format!("{part}: {place}");
                    let edit = ui.add(edit.desired_width(f32::INFINITY));
                    edit.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, &label)
                    });
                }
            });
            ui.add_space(4.0);
        }
        ui.label(RichText::new(t!("headers.help")).color(tokens.text_dim));
    }

    /// The top and the foot of a page of the current report.
    fn preview(
        &self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        def: &ReportDef,
        today: Date,
    ) {
        let Ok(page) = header_preview(s, def, &self.drafts[self.at].layout(), today) else {
            return;
        };
        ui.label(RichText::new(t!("reports_screen.preview")).color(tokens.text_dim));
        let scale = (ui.available_width() / page.width).min(1.0);
        let size = vec2(page.width, page.height) * scale;
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::WHITE);
        ksched_ui::draw::paint(&painter, rect.min, scale, &page.ops, None);
    }
}

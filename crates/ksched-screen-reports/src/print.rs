//! The print dialog. The pages go to the system's own print command (CUPS, on macOS and Linux), which
//! needs no more permissions than the app has. Where there is none, the PDF viewer prints.

use ksched_ui::widgets::Named as _;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};

use egui::{Align2, RichText, vec2};
use ksched_i18n::t;
use ksched_report::page::Paper;
use ksched_ui::{Tokens, widgets};

/// The printers of this computer, and which one is the usual one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Printers {
    pub names: Vec<String>,
    pub usual: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub printer: String,
    pub copies: u32,
    pub two_sided: bool,
    pub paper: Paper,
    pub title: String,
}

pub enum Answer {
    Cancel,
    /// Open the PDF in the system's viewer instead.
    Viewer,
    /// The job, and the pages to print, counted from 0.
    Print(Job, Vec<usize>),
}

pub struct PrintDialog {
    waiting: Option<Receiver<Printers>>,
    printers: Printers,
    printer: String,
    copies: u32,
    pages: String,
    two_sided: bool,
}

/// Runs a command of CUPS in the plain language its answers are read in.
fn ask(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).env("LC_ALL", "C").output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn read_printers(list: &str, usual: &str) -> Printers {
    let names = list.lines().map(str::trim).filter(|l| !l.is_empty());
    // `system default destination: Office`, or a sentence without a colon when there is none.
    let usual = usual
        .split_once(':')
        .map(|(_, name)| name.trim().to_string());
    Printers {
        names: names.map(str::to_string).collect(),
        usual: usual.filter(|n| !n.is_empty()),
    }
}

fn find_printers() -> Printers {
    if cfg!(windows) {
        return Printers::default();
    }
    read_printers(&ask("lpstat", &["-e"]), &ask("lpstat", &["-d"]))
}

/// `1-3, 5`: which pages of `total`, counted from 0. Empty is all of them. `None` if it cannot be read
/// or names a page there is not.
pub fn page_list(text: &str, total: usize) -> Option<Vec<usize>> {
    if text.trim().is_empty() {
        return Some((0..total).collect());
    }
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let read = |x: &str| x.trim().parse::<usize>().ok();
        let (a, b) = (read(a)?, read(b)?);
        if a == 0 || b < a || b > total {
            return None;
        }
        out.extend(a - 1..b);
    }
    out.sort_unstable();
    out.dedup();
    (!out.is_empty()).then_some(out)
}

/// What `lp` is told.
pub fn arguments(job: &Job, file: &Path) -> Vec<String> {
    let sides = match job.two_sided {
        true => "sides=two-sided-long-edge",
        false => "sides=one-sided",
    };
    let media = match job.paper {
        Paper::Letter => "media=Letter",
        Paper::A4 => "media=A4",
    };
    let mut args: Vec<String> = ["-d", &job.printer, "-n"].map(String::from).to_vec();
    args.push(job.copies.to_string());
    args.extend(
        [
            "-t",
            &job.title,
            "-o",
            sides,
            "-o",
            media,
            "-o",
            "fit-to-page",
        ]
        .map(String::from),
    );
    // After this nothing is an option, whatever the name of the file.
    args.push("--".into());
    args.push(file.to_string_lossy().into_owned());
    args
}

/// Hands the file to the print queue, which makes a copy of it.
pub fn send(job: &Job, file: &Path) -> Result<(), String> {
    let out = Command::new("lp").args(arguments(job, file)).output();
    let out = out.map_err(|e| e.to_string())?;
    match out.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&out.stderr).trim().to_string()),
    }
}

impl PrintDialog {
    /// Looks for the printers in the background: a network printer can take a while to answer.
    pub fn new() -> Self {
        let (tell, waiting) = channel();
        std::thread::spawn(move || tell.send(find_printers()));
        PrintDialog {
            waiting: Some(waiting),
            ..Self::with(Printers::default())
        }
    }

    pub fn with(printers: Printers) -> Self {
        let first = printers.usual.clone().or(printers.names.first().cloned());
        PrintDialog {
            waiting: None,
            printer: first.unwrap_or_default(),
            printers,
            copies: 1,
            pages: String::new(),
            two_sided: false,
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        tokens: &Tokens,
        total: usize,
        paper: Paper,
        title: &str,
    ) -> Option<Answer> {
        use std::sync::mpsc::TryRecvError;
        match self.waiting.as_ref().map(Receiver::try_recv) {
            Some(Ok(found)) => {
                let found = Self::with(found);
                (self.printers, self.printer) = (found.printers, found.printer);
                self.waiting = None;
            }
            Some(Err(TryRecvError::Disconnected)) => self.waiting = None,
            Some(Err(TryRecvError::Empty)) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            None => {}
        }
        let mut answer = None;
        egui::Window::new(t!("print.title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_width(400.0);
                let pages = page_list(&self.pages, total);
                egui::Grid::new("print-grid")
                    .num_columns(2)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(t!("print.printer"));
                        if self.waiting.is_some() {
                            ui.label(RichText::new(t!("print.looking")).color(tokens.text_dim));
                        } else if self.printers.names.is_empty() {
                            ui.colored_label(tokens.warning, t!("print.none"));
                        } else {
                            egui::ComboBox::from_id_salt("printer")
                                .width(240.0)
                                .selected_text(self.printer.clone())
                                .show_ui(ui, |ui| {
                                    for name in &self.printers.names {
                                        let now = &mut self.printer;
                                        ui.selectable_value(now, name.clone(), name);
                                    }
                                })
                                .response
                                .named(t!("print.printer"));
                        }
                        ui.end_row();
                        ui.label(t!("print.copies"));
                        ui.add(egui::DragValue::new(&mut self.copies).range(1..=99))
                            .named(t!("print.copies"));
                        ui.end_row();
                        let label = ui.label(t!("print.pages"));
                        ui.horizontal(|ui| {
                            let hint = t!("print.pages_hint", total = total);
                            let edit = egui::TextEdit::singleline(&mut self.pages);
                            let edit = edit.desired_width(130.0).hint_text(hint);
                            ui.add(edit).labelled_by(label.id);
                            if pages.is_none() {
                                ui.colored_label(tokens.danger, t!("print.bad_pages"));
                            }
                        });
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut self.two_sided, t!("print.two_sided"));
                        ui.end_row();
                    });
                ui.add_space(4.0);
                if ui.button(t!("print.viewer")).clicked() {
                    answer = Some(Answer::Viewer);
                }
                let ready = pages.is_some() && !self.printer.is_empty();
                match widgets::dialog_buttons(ui, ready, &t!("reports_screen.print")) {
                    Some(true) => {
                        let job = Job {
                            printer: self.printer.clone(),
                            copies: self.copies,
                            two_sided: self.two_sided,
                            paper,
                            title: title.into(),
                        };
                        answer = Some(Answer::Print(job, pages.unwrap_or_default()));
                    }
                    Some(false) => answer = Some(Answer::Cancel),
                    None => {}
                }
            });
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ranges_are_read_and_checked() {
        assert_eq!(page_list("", 3), Some(vec![0, 1, 2]));
        assert_eq!(page_list("1-2, 4, 2", 5), Some(vec![0, 1, 3]));
        for wrong in ["0", "6", "3-1", "x", "1-9", ",", "-"] {
            assert_eq!(page_list(wrong, 5), None, "{wrong}");
        }
    }

    #[test]
    fn the_answers_of_the_system_are_read_and_its_command_is_told_everything() {
        let found = read_printers("Office\nHall_2\n", "system default destination: Hall_2\n");
        assert_eq!(found.names, ["Office", "Hall_2"]);
        assert_eq!(found.usual.as_deref(), Some("Hall_2"));
        let none = read_printers("", "no system default destination\n");
        assert_eq!(none, Printers::default());

        let job = Job {
            printer: "Hall_2".into(),
            copies: 3,
            two_sided: true,
            paper: Paper::A4,
            title: "One-line".into(),
        };
        let told = arguments(&job, Path::new("/tmp/-x.pdf")).join(" ");
        assert_eq!(
            told,
            "-d Hall_2 -n 3 -t One-line -o sides=two-sided-long-edge -o media=A4 -o fit-to-page \
             -- /tmp/-x.pdf"
        );
    }
}

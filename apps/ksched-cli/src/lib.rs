//! The command-line tool. [`run`] takes the arguments and returns what to print, so it can be
//! tested without a process.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use ksched_core::{History, Schedule};
use ksched_report::{ReportDef, ReportKind, build_report, paginate, pdf, xlsx};

#[derive(Parser)]
#[command(
    name = "ksched-cli",
    version,
    about = "KScheduling on the command line"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check a .ksched file and print what is in it.
    Validate { file: PathBuf },
    /// Make a new schedule from a script (.fdx or .sex), from a template if you give one.
    Import {
        script: PathBuf,
        /// The .ksched file to write.
        #[arg(short, long)]
        output: PathBuf,
        /// A .kstemplate to start from (default: the built-in categories).
        #[arg(long)]
        template: Option<PathBuf>,
        /// The schedule's name (default: the output file name).
        #[arg(long)]
        name: Option<String>,
    },
    /// Make a report. The output extension picks the format: .pdf or .xlsx.
    Report {
        file: PathBuf,
        /// one-line, vertical, shooting, dood, dood-summary, daily-total, breakdown, calendar,
        /// elements, element-detail, conflicts, red-flags
        #[arg(short, long)]
        kind: String,
        #[arg(short, long)]
        output: PathBuf,
        /// First date to include (YYYY-MM-DD).
        #[arg(long)]
        from: Option<String>,
        /// Last date to include (YYYY-MM-DD).
        #[arg(long)]
        to: Option<String>,
        /// Print on A4 instead of Letter.
        #[arg(long)]
        a4: bool,
    },
}

/// The report kinds by their command-line names.
pub const KINDS: [(&str, ReportKind); 12] = [
    ("one-line", ReportKind::OneLine),
    ("vertical", ReportKind::OneLineVertical),
    ("shooting", ReportKind::ShootingSchedule),
    ("dood", ReportKind::Dood),
    ("dood-summary", ReportKind::DoodSummary),
    ("daily-total", ReportKind::DailyCategoryTotal),
    ("breakdown", ReportKind::Breakdown),
    ("calendar", ReportKind::Calendar),
    ("elements", ReportKind::ElementList),
    ("element-detail", ReportKind::ElementDetail),
    ("conflicts", ReportKind::Conflict),
    ("red-flags", ReportKind::RedFlag),
];

fn parse_date(label: &str, text: &str) -> Result<jiff::civil::Date> {
    text.parse()
        .with_context(|| format!("--{label} must look like 2026-10-16, not `{text}`"))
}

fn read_script(path: &Path, history: &mut History) -> Result<ksched_io::script::ScriptImport> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    ksched_io::script::import_script(&ext, &bytes, history)
        .with_context(|| format!("cannot import {}", path.display()))
}

/// Runs the tool with `args` (the first is the program name). Returns the text to print.
pub fn run(args: impl IntoIterator<Item = String>) -> Result<String> {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        // --help and --version are answers, not errors.
        Err(e) if !e.use_stderr() => return Ok(e.to_string().trim_end().to_string()),
        Err(e) => bail!("{e}"),
    };
    match cli.command {
        Command::Validate { file } => {
            let s = ksched_io::load(&file)
                .with_context(|| format!("cannot open {}", file.display()))?;
            s.check_invariants()
                .map_err(|e| anyhow::anyhow!("{} is damaged: {e}", file.display()))?;
            Ok(format!(
                "{}: ok\n  name: {}\n  scenes: {}\n  elements: {}\n  boards: {}\n  red flags: {}\n  pictures: {}",
                file.display(),
                s.name(),
                s.sheets().count(),
                s.panel_elements().count(),
                s.boards().len(),
                s.red_flags().count(),
                s.images().count()
            ))
        }
        Command::Import {
            script,
            output,
            template,
            name,
        } => {
            let name = name.unwrap_or_else(|| {
                output
                    .file_stem()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Schedule".into())
            });
            let schedule = match &template {
                Some(t) => ksched_io::new_from_template(t, &name)
                    .with_context(|| format!("cannot open template {}", t.display()))?,
                None => Schedule::with_builtin_categories(&name),
            };
            let mut history = History::new(schedule);
            let done = read_script(&script, &mut history)?;
            ksched_io::save(&output, history.schedule())?;
            let mut text = format!(
                "imported {} scenes and {} new cast into {}",
                done.summary.scenes,
                done.summary.new_elements,
                output.display()
            );
            if done
                .notes
                .contains(&ksched_io::script::ScriptNote::TagsNotImported)
            {
                text.push_str("\nnote: tagged elements were found but are not imported yet");
            }
            Ok(text)
        }
        Command::Report {
            file,
            kind,
            output,
            from,
            to,
            a4,
        } => {
            let s = ksched_io::load(&file)
                .with_context(|| format!("cannot open {}", file.display()))?;
            let Some((_, kind)) = KINDS.iter().find(|(n, _)| *n == kind) else {
                bail!(
                    "unknown report `{kind}`; choose one of: {}",
                    KINDS.iter().map(|k| k.0).collect::<Vec<_>>().join(", ")
                );
            };
            let mut def = ReportDef::new(*kind);
            def.from = from.as_deref().map(|d| parse_date("from", d)).transpose()?;
            def.to = to.as_deref().map(|d| parse_date("to", d)).transpose()?;
            if a4 {
                def.page.paper = ksched_report::Paper::A4;
            }
            let today = jiff::Zoned::now().date();
            let doc =
                build_report(&s, &def, today).map_err(|e| anyhow::anyhow!("{}", e.message()))?;
            let ext = output
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let bytes = match ext.as_str() {
                "pdf" => pdf::write(&paginate(&doc, &def.page))?,
                "xlsx" => {
                    if !kind.exports_excel() {
                        bail!("this report cannot be exported to Excel");
                    }
                    xlsx::write(&doc)?
                }
                other => bail!("the output must end in .pdf or .xlsx, not `.{other}`"),
            };
            std::fs::write(&output, bytes)
                .with_context(|| format!("cannot write {}", output.display()))?;
            Ok(format!(
                "wrote {} ({} rows)",
                output.display(),
                doc.row_count()
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::command::Command as Cmd;
    use ksched_testkit::{Shape, big_production};

    fn args(list: &[&str]) -> Vec<String> {
        std::iter::once("ksched-cli")
            .chain(list.iter().copied())
            .map(String::from)
            .collect()
    }

    fn small_file(dir: &Path) -> PathBuf {
        let p = big_production(Shape {
            scenes: 12,
            cast: 6,
            props: 4,
            units: 1,
            episodes: 1,
            per_day: 3,
        });
        let path = dir.join("small.ksched");
        ksched_io::save(&path, p.history.schedule()).unwrap();
        path
    }

    const FDX: &str = r#"<?xml version="1.0"?><FinalDraft><Content>
<Paragraph Type="Scene Heading"><Text>INT. KITCHEN - DAY</Text></Paragraph>
<Paragraph Type="Character"><Text>ANA</Text></Paragraph>
<Paragraph Type="Scene Heading"><Text>EXT. ROOF - NIGHT</Text></Paragraph>
<Paragraph Type="Character"><Text>BEN</Text></Paragraph></Content></FinalDraft>"#;

    #[test]
    fn validate_describes_a_good_file_and_refuses_a_bad_one() {
        let dir = tempfile::tempdir().unwrap();
        let out = run(args(&[
            "validate",
            small_file(dir.path()).to_str().unwrap(),
        ]))
        .unwrap();
        assert!(
            out.contains("ok") && out.contains("scenes: 12") && out.contains("elements: 10"),
            "{out}"
        );
        let bad = dir.path().join("bad.ksched");
        std::fs::write(&bad, b"nope").unwrap();
        let err = run(args(&["validate", bad.to_str().unwrap()]))
            .unwrap_err()
            .to_string();
        assert!(err.contains("cannot open"), "{err}");
        assert!(run(args(&["validate", "/no/such/file.ksched"])).is_err());
    }

    #[test]
    fn import_makes_a_schedule_from_a_script_and_a_template() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("film.fdx");
        std::fs::write(&script, FDX).unwrap();
        let out_path = dir.path().join("film.ksched");
        let text = run(args(&[
            "import",
            script.to_str().unwrap(),
            "-o",
            out_path.to_str().unwrap(),
        ]))
        .unwrap();
        assert!(text.contains("imported 2 scenes and 2 new cast"), "{text}");
        let s = ksched_io::load(&out_path).unwrap();
        assert_eq!((s.name(), s.sheets().count()), ("film", 2));
        s.check_invariants().unwrap();

        // From a template: its categories (here a user one) come along.
        let mut base = Schedule::with_builtin_categories("Base");
        let id = base.new_category_id();
        let mut h = History::new(base);
        h.execute(Cmd::InsertCategory(ksched_core::Category {
            id,
            name: "Drones".into(),
            ..Default::default()
        }))
        .unwrap();
        let template = dir.path().join("base.kstemplate");
        ksched_io::save_template(&template, h.schedule()).unwrap();
        let out2 = dir.path().join("second.ksched");
        run(args(&[
            "import",
            script.to_str().unwrap(),
            "-o",
            out2.to_str().unwrap(),
            "--template",
            template.to_str().unwrap(),
            "--name",
            "Second",
        ]))
        .unwrap();
        let second = ksched_io::load(&out2).unwrap();
        assert_eq!(second.name(), "Second");
        assert!(second.categories().any(|c| c.name == "Drones"));

        let bad = dir.path().join("x.txt");
        std::fs::write(&bad, "plain").unwrap();
        assert!(
            run(args(&[
                "import",
                bad.to_str().unwrap(),
                "-o",
                out2.to_str().unwrap()
            ]))
            .is_err()
        );
    }

    #[test]
    fn report_writes_pdf_and_excel_and_explains_mistakes() {
        let dir = tempfile::tempdir().unwrap();
        let file = small_file(dir.path());
        let pdf_path = dir.path().join("one-line.pdf");
        let text = run(args(&[
            "report",
            file.to_str().unwrap(),
            "-k",
            "one-line",
            "-o",
            pdf_path.to_str().unwrap(),
            "--a4",
        ]))
        .unwrap();
        assert!(text.contains("wrote"), "{text}");
        assert!(lopdf::Document::load_mem(&std::fs::read(&pdf_path).unwrap()).is_ok());

        let xlsx_path = dir.path().join("elements.xlsx");
        run(args(&[
            "report",
            file.to_str().unwrap(),
            "-k",
            "elements",
            "-o",
            xlsx_path.to_str().unwrap(),
        ]))
        .unwrap();
        let wb: calamine::Xlsx<_> = calamine::open_workbook(&xlsx_path).unwrap();
        assert!(!calamine::Reader::sheet_names(&wb).is_empty());

        let e = |list: &[&str]| run(args(list)).unwrap_err().to_string();
        assert!(
            e(&[
                "report",
                file.to_str().unwrap(),
                "-k",
                "nope",
                "-o",
                "x.pdf"
            ])
            .contains("unknown report")
        );
        assert!(
            e(&[
                "report",
                file.to_str().unwrap(),
                "-k",
                "calendar",
                "-o",
                dir.path().join("c.xlsx").to_str().unwrap()
            ])
            .contains("cannot be exported to Excel")
        );
        assert!(
            e(&[
                "report",
                file.to_str().unwrap(),
                "-k",
                "one-line",
                "-o",
                "out.doc"
            ])
            .contains(".pdf or .xlsx")
        );
        assert!(
            e(&[
                "report",
                file.to_str().unwrap(),
                "-k",
                "one-line",
                "-o",
                "x.pdf",
                "--from",
                "soon"
            ])
            .contains("--from")
        );
        // Help and the version are plain answers.
        let help = run(args(&["--help"])).unwrap();
        assert!(
            help.contains("validate") && help.contains("import") && help.contains("report"),
            "{help}"
        );
        assert!(
            run(args(&["--version"]))
                .unwrap()
                .starts_with("ksched-cli ")
        );
        assert!(run(args(&[])).is_err(), "no command is a usage error");
    }

    #[test]
    fn every_kind_has_a_name_and_they_are_unique() {
        let names: std::collections::BTreeSet<_> = KINDS.iter().map(|k| k.0).collect();
        assert_eq!(names.len(), ReportKind::ALL.len());
        for kind in ReportKind::ALL {
            assert!(
                KINDS.iter().any(|(_, k)| *k == kind),
                "{kind:?} has no command-line name"
            );
        }
    }
}

//! The command-line tool. [`run`] takes the arguments and returns what to print, so it can be
//! tested without a process.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use ksched_core::{History, Production, Schedule, new_production};
use ksched_report::{ReportDef, ReportKind, build_report, build_sheet, csv, paginate, pdf, xlsx};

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
    /// Make a new schedule from a script (.fdx, .sex) or a table (.csv), from a template if you give one.
    Import {
        script: PathBuf,
        /// The .ksched file to write.
        #[arg(short, long)]
        output: PathBuf,
        /// A .kstemplate to start from, or one of ours: feature, episodic, commercial, vertical,
        /// multi_camera (default: the built-in categories).
        #[arg(long)]
        template: Option<PathBuf>,
        /// The schedule's name (default: the output file name).
        #[arg(long)]
        name: Option<String>,
    },
    /// Write the scenes or the Day-Out-of-Days as a table (.csv).
    Export {
        file: PathBuf,
        /// breakdown or dood
        #[arg(short, long)]
        kind: String,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Make a report. The output extension picks the format: .pdf or .xlsx.
    Report {
        file: PathBuf,
        /// one-line, vertical, shooting, dood, dood-summary, daily-total, breakdown, calendar,
        /// elements, element-detail, conflicts, red-flags, or the name of a report saved in the schedule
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
    if ext.eq_ignore_ascii_case("csv") {
        let table = ksched_io::csv::read(&ksched_io::sex::decode(&bytes))
            .with_context(|| format!("no rows in {}", path.display()))?;
        let columns = ksched_io::csv::guess(history.schedule(), &table.names);
        let (scenes, _) = ksched_io::csv::scenes(&table, &columns);
        return Ok(ksched_io::script::ScriptImport {
            summary: ksched_io::scene::add_scenes(&scenes, history)?,
            notes: Vec::new(),
        });
    }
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
            let ours = template.as_deref().and_then(Path::to_str);
            let ours = ours.and_then(|t| Production::ALL.into_iter().find(|p| p.key() == t));
            let schedule = match &template {
                _ if ours.is_some() => {
                    new_production(ours.unwrap_or(Production::Feature), name.as_str())
                }
                Some(t) => ksched_io::new_from_template(t, &name)
                    .with_context(|| format!("cannot open template {}", t.display()))?,
                None => Schedule::with_builtin_categories(&name),
            };
            let mut history = History::new(schedule);
            let done = read_script(&script, &mut history)?;
            ksched_io::save(&output, history.schedule())?;
            let mut text = format!(
                "imported {} scenes and {} new elements into {}",
                done.summary.scenes,
                done.summary.new_elements,
                output.display()
            );
            if done
                .notes
                .contains(&ksched_io::script::ScriptNote::TagsNotImported)
            {
                text.push_str("\nnote: the file has tags that could not be read");
            }
            Ok(text)
        }
        Command::Export { file, kind, output } => {
            let s = ksched_io::load(&file)
                .with_context(|| format!("cannot open {}", file.display()))?;
            let board = s.boards().first().context("the schedule has no Board")?;
            let text = match kind.as_str() {
                "breakdown" => csv::breakdown(&s, Some(board.id)),
                "dood" => {
                    let sub = board.sub_boards.iter().find(|x| !x.boneyard);
                    let sub = sub.context("the Board has no Sub-Board")?.id;
                    csv::day_out_of_days(&s, board.id, sub, jiff::civil::Weekday::Sunday)
                        .context("the Sub-Board has no start date or no days")?
                }
                other => bail!("unknown table `{other}`; choose breakdown or dood"),
            };
            std::fs::write(&output, text)
                .with_context(|| format!("cannot write {}", output.display()))?;
            Ok(format!("wrote {}", output.display()))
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
            let own = s.saved_reports().iter().find(|r| r.name == kind);
            let mut def = match KINDS.iter().find(|(n, _)| *n == kind) {
                Some((_, kind)) => ReportDef::new(*kind),
                None => match own.and_then(ReportDef::from_saved) {
                    Some(def) => def,
                    None => bail!(
                        "unknown report `{kind}`; choose one of: {}, or one saved in the schedule",
                        KINDS.iter().map(|k| k.0).collect::<Vec<_>>().join(", ")
                    ),
                },
            };
            let kind = def.kind;
            if let Some(date) = from.as_deref() {
                def.from = Some(parse_date("from", date)?);
            }
            if let Some(date) = to.as_deref() {
                def.to = Some(parse_date("to", date)?);
            }
            if a4 {
                def.page.paper = ksched_report::Paper::A4;
            }
            let today = jiff::Zoned::now().date();
            let ext = output
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let make = match ext.as_str() {
                "xlsx" => build_sheet,
                _ => build_report,
            };
            let doc = make(&s, &def, today).map_err(|e| anyhow::anyhow!("{}", e.message()))?;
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
        assert!(
            text.contains("imported 2 scenes and 2 new elements"),
            "{text}"
        );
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

    /// What we export, we can read again.
    #[test]
    fn a_breakdown_goes_out_as_csv_and_comes_back_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let file = small_file(dir.path());
        let table = dir.path().join("t.csv");
        let back = dir.path().join("back.ksched");
        let (file, table, back) = (
            file.to_str().unwrap(),
            table.to_str().unwrap(),
            back.to_str().unwrap(),
        );
        run(args(&["export", file, "-k", "breakdown", "-o", table])).unwrap();
        run(args(&[
            "import",
            table,
            "-o",
            back,
            "--template",
            "episodic",
        ]))
        .unwrap();
        let rows = |path: &str| {
            let s = ksched_io::load(Path::new(path)).unwrap();
            let mut rows: Vec<String> = s
                .sheets()
                .map(|x| {
                    let names = x.elements.iter().map(|a| {
                        let e = s.element(a.element).unwrap();
                        format!("{} {} {:?}", e.board_id, e.name, a.quantity)
                    });
                    let names: std::collections::BTreeSet<_> = names.collect();
                    let head = (&x.scene_number, &x.set, &x.location, &x.episode, &x.unit);
                    let rest = (
                        x.pages,
                        x.shoot_time,
                        x.screen_time,
                        &x.description,
                        &x.comments,
                    );
                    format!("{head:?} {rest:?} {names:?}")
                })
                .collect();
            rows.sort();
            rows
        };
        assert_eq!(rows(file), rows(back));
        let days = dir.path().join("d.csv");
        run(args(&[
            "export",
            file,
            "-k",
            "dood",
            "-o",
            days.to_str().unwrap(),
        ]))
        .unwrap();
        assert!(run(args(&["export", file, "-k", "x", "-o", table])).is_err());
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

    #[test]
    fn a_report_saved_in_the_schedule_prints_by_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let (mut h, ..) = ksched_testkit::midnight_express::midnight_express();
        let mut def = ReportDef::new(ReportKind::Dood);
        def.look.title = "For wardrobe".into();
        let kept = vec![def.save_as("Wardrobe")];
        let set = ksched_core::BoardCommand::SetSavedReports(kept);
        h.execute(Cmd::Board(set)).unwrap();
        let file = dir.path().join("a.ksched");
        ksched_io::save(&file, h.schedule()).unwrap();
        let (file, out) = (file.to_str().unwrap(), dir.path().join("out.xlsx"));
        let out = out.to_str().unwrap();
        run(args(&["report", file, "-k", "Wardrobe", "-o", out])).unwrap();
        // The totals of the workbook are formulas.
        use calamine::Reader;
        let mut book: calamine::Xlsx<_> = calamine::open_workbook(out).unwrap();
        let formulas = book.worksheet_formula("Cast Members").unwrap();
        assert!(formulas.used_cells().any(|(.., f)| f.contains("SUM(")));
        let wrong = run(args(&["report", file, "-k", "Grips", "-o", out]));
        let message = wrong.unwrap_err().to_string();
        assert!(message.contains("one saved in the schedule"), "{message}");
    }
}

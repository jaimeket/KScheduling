//! The app is killed while it works (plan §5.1). These tests run themselves again as a child
//! process and kill it without warning.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};
use std::time::{Duration, Instant};

use ksched_core::command::Command;
use ksched_core::{History, Schedule, ops};
use ksched_io::safety::{AutoSaver, Timing, orphans};

const ROLE: &str = "KSCHED_CRASH_TEST_DIR";

fn edit(h: &mut History, n: usize) {
    let cast = h.schedule().categories().next().unwrap().id;
    let e = ops::new_element(h.schedule_mut_for_ids(), cast, &format!("E{n}"), None).unwrap();
    h.execute(Command::InsertElement(e)).unwrap();
}

fn child_dir() -> Option<PathBuf> {
    std::env::var_os(ROLE).map(PathBuf::from)
}

/// Runs `test` of this file as a child, lets it report for `run`, kills it, and returns what it
/// printed with the time each line arrived.
fn run_and_kill(test: &str, dir: &Path, run: Duration) -> (Vec<(Instant, usize)>, Instant) {
    let mut child = Process::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(ROLE, dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let reader = std::thread::spawn(move || {
        out.lines()
            .map_while(Result::ok)
            .filter_map(|l| Some((Instant::now(), l.strip_prefix("edit ")?.parse().ok()?)))
            .collect::<Vec<_>>()
    });
    std::thread::sleep(run);
    child.kill().unwrap();
    let killed = Instant::now();
    child.wait().unwrap();
    (reader.join().unwrap(), killed)
}

#[test]
fn killing_the_app_mid_edit_loses_at_most_the_last_moments() {
    let timing = Timing {
        idle: Duration::from_millis(100),
        max: Duration::from_millis(300),
    };
    if let Some(dir) = child_dir() {
        let mut saver = AutoSaver::start(&dir, timing).unwrap();
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        for n in 1..=usize::MAX {
            edit(&mut h, n);
            // The leading newline keeps the test runner's own output on another line.
            println!("\nedit {n}");
            for _ in 0..4 {
                saver.tick(Instant::now(), &h, None);
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let (edits, killed) = run_and_kill(
        "killing_the_app_mid_edit_loses_at_most_the_last_moments",
        dir.path(),
        Duration::from_millis(2500),
    );
    let found = orphans(dir.path());
    assert_eq!(found.len(), 1, "one recovery copy");
    let recovered = found[0].load().expect("the copy opens").elements().count();
    // The longest wait, plus generous room for a slow disk on a busy machine.
    let safe = killed - (timing.max + Duration::from_millis(1200));
    let expected = edits
        .iter()
        .filter(|(t, _)| *t <= safe)
        .map(|(_, n)| *n)
        .max()
        .expect("edits were made early enough to count");
    assert!(
        recovered >= expected,
        "recovered {recovered} edits, {expected} were old enough"
    );
}

#[test]
fn killing_the_app_during_a_save_never_damages_the_file() {
    if let Some(dir) = child_dir() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        for n in 1..=usize::MAX {
            edit(&mut h, n);
            ksched_io::save(&dir.join("film.ksched"), h.schedule()).unwrap();
            println!("\nedit {n}");
        }
    }
    for round in 0..8 {
        let dir = tempfile::tempdir().unwrap();
        let (saves, _) = run_and_kill(
            "killing_the_app_during_a_save_never_damages_the_file",
            dir.path(),
            Duration::from_millis(400 + round * 37),
        );
        let done = saves.last().map_or(0, |(_, n)| *n);
        assert!(done > 0, "the child saved something");
        let s = ksched_io::load(&dir.path().join("film.ksched")).expect("the file opens");
        assert!(s.elements().count() >= done);
    }
}

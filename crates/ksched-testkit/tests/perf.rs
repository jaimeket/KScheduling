//! Timings for a 600-scene feature and a 10 x 60 series (plan M7). The bounds are generous (debug
//! build); the numbers are printed so a regression is easy to see:
//! `cargo test -p ksched-testkit --release --test perf -- --nocapture`.

use std::time::{Duration, Instant};

use ksched_engine::conflicts::{conflicts, red_flag_hits};
use ksched_engine::dood;
use ksched_engine::shoot_calendar;
use ksched_report::{ReportDef, ReportKind, build_report, paginate, pdf, xlsx};
use ksched_testkit::{Production, Shape, big_production};

fn time<R>(label: &str, limit: Duration, f: impl FnOnce() -> R) -> R {
    let start = Instant::now();
    let r = f();
    let took = start.elapsed();
    println!("{label}: {took:?}");
    assert!(took < limit, "{label} took {took:?} (limit {limit:?})");
    r
}

fn exercise(name: &str, p: &Production) {
    let s = p.history.schedule();
    let (board, sub) = (p.board, p.units[0]);
    let today = jiff::civil::date(2026, 10, 13);
    println!("--- {name}");
    time("shoot calendar", Duration::from_millis(100), || {
        shoot_calendar(s, board, sub)
    });
    time("conflicts", Duration::from_millis(200), || {
        conflicts(s, board)
    });
    time("red flag hits", Duration::from_millis(100), || {
        red_flag_hits(s, board, sub)
    });
    let cast = s.categories().next().unwrap().id;
    time("DOOD (cast)", Duration::from_millis(300), || {
        dood::compute(s, board, sub, cast, jiff::civil::Weekday::Sunday)
    });
    time("check invariants", Duration::from_millis(200), || {
        s.check_invariants().unwrap()
    });
    for kind in [
        ReportKind::OneLine,
        ReportKind::ShootingSchedule,
        ReportKind::Dood,
        ReportKind::DailyCategoryTotal,
        ReportKind::Breakdown,
        ReportKind::ElementList,
    ] {
        let def = ReportDef::new(kind);
        let doc = time(&format!("build {kind:?}"), Duration::from_secs(2), || {
            build_report(s, &def, today).unwrap()
        });
        let pages = time(
            &format!("paginate {kind:?} ({} rows)", doc.row_count()),
            Duration::from_secs(3),
            || paginate(&doc, &def.page),
        );
        time(
            &format!("pdf {kind:?} ({} pages)", pages.len()),
            Duration::from_secs(8),
            || pdf::write(&pages).unwrap(),
        );
        if kind.exports_excel() {
            time(&format!("xlsx {kind:?}"), Duration::from_secs(3), || {
                xlsx::write(&doc).unwrap()
            });
        }
    }
    time("save .ksched", Duration::from_secs(2), || {
        ksched_io::to_bytes(s).unwrap()
    });
    let bytes = ksched_io::to_bytes(s).unwrap();
    println!("file size: {} KiB", bytes.len() / 1024);
    time("load .ksched", Duration::from_secs(2), || {
        ksched_io::from_bytes(&bytes).unwrap()
    });
}

#[test]
fn a_600_scene_feature() {
    let p = time("build the feature", Duration::from_secs(20), || {
        big_production(Shape::FEATURE)
    });
    exercise("feature", &p);
}

#[test]
fn a_ten_episode_series_with_two_units() {
    let p = time("build the series", Duration::from_secs(20), || {
        big_production(Shape::SERIES)
    });
    exercise("series", &p);
}

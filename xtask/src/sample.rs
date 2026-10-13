//! `cargo xtask sample`: writes the sample script and schedule into `samples/`.

use std::path::Path;

use anyhow::Result;

pub fn write(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(
        dir.join("night-train.fdx"),
        ksched_testkit::sample::sample_script_fdx(),
    )?;
    let history = ksched_testkit::sample::sample_production();
    ksched_io::save(&dir.join("night-train.ksched"), history.schedule())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files committed in `samples/` still open: a changed file format must regenerate them
    /// (`cargo xtask sample`).
    #[test]
    fn the_committed_sample_opens_and_is_valid() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/night-train.ksched");
        let schedule = ksched_io::load(&path)
            .expect("samples/night-train.ksched opens: run `cargo xtask sample`");
        schedule.check_invariants().unwrap();
        assert_eq!(schedule.sheets().count(), 18);
        let script = std::fs::read_to_string(path.with_file_name("night-train.fdx")).unwrap();
        let mut h = ksched_core::History::new(ksched_core::Schedule::with_builtin_categories("T"));
        assert_eq!(ksched_io::fdx::import(&script, &mut h).unwrap().scenes, 18);
    }

    #[test]
    fn the_sample_files_are_written_and_open() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path()).unwrap();
        let schedule = ksched_io::load(&dir.path().join("night-train.ksched")).unwrap();
        schedule.check_invariants().unwrap();
        assert_eq!(
            (schedule.name(), schedule.sheets().count()),
            ("Night Train", 18)
        );
        let script = std::fs::read_to_string(dir.path().join("night-train.fdx")).unwrap();
        assert!(script.contains("COMPARTMENT 4"));
    }
}

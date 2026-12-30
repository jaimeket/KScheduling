//! `cargo xtask sample`: writes the sample scripts and schedules into `samples/`.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use ksched_testkit::dracula;
use resvg::{tiny_skia, usvg};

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

/// The full-size sample. Its pictures are drawn from the `.svg` files in `pictures/`.
pub fn write_dracula(dir: &Path) -> Result<()> {
    let mut pictures = Vec::new();
    for (file, _) in dracula::PICTURES {
        let path = dir.join("pictures").join(file);
        let drawing = path.with_extension("svg");
        let drawing = std::fs::read_to_string(&drawing)
            .with_context(|| format!("cannot read {}", drawing.display()))?;
        let data = picture_png(&drawing)?;
        std::fs::write(&path, &data)?;
        pictures.push((file, data));
    }
    std::fs::write(dir.join("dracula.fdx"), dracula::script_fdx())?;
    std::fs::write(dir.join("dracula-blue.fdx"), dracula::blue_script_fdx())?;
    std::fs::write(dir.join("dracula-pickups.csv"), dracula::PICKUPS_CSV)?;
    let history = dracula::production(&pictures);
    ksched_io::save(&dir.join("dracula.ksched"), history.schedule())?;
    Ok(())
}

fn picture_png(svg: &str) -> Result<Vec<u8>> {
    let mut options = usvg::Options::default();
    let font = include_bytes!("../../assets/fonts/LiberationSans-Regular.ttf");
    options.fontdb_mut().load_font_data(font.to_vec());
    let tree = usvg::Tree::from_str(svg, &options).context("the drawing does not parse")?;
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| anyhow!("an empty drawing"))?;
    resvg::render(&tree, Default::default(), &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| anyhow!("cannot encode the drawing: {e}"))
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

    /// `samples/dracula` is what the user guide is about.
    #[test]
    fn the_committed_dracula_is_what_we_write() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/dracula");
        let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
        let hint = "run `cargo xtask sample`";
        assert!(
            read("dracula.fdx") == dracula::script_fdx().into_bytes(),
            "{hint}"
        );
        let blue = dracula::blue_script_fdx().into_bytes();
        assert!(read("dracula-blue.fdx") == blue, "{hint}");
        let pictures = dracula::PICTURES.map(|(f, _)| (f, read(&format!("pictures/{f}"))));
        let schedule = ksched_io::load(&dir.join("dracula.ksched")).unwrap();
        assert!(
            &schedule == dracula::production(&pictures).schedule(),
            "{hint}"
        );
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

//! App icons from the brand SVG (plan §2.3). The art sits at 80.5% of the canvas on the Apple
//! icon grid, with a transparent margin.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use resvg::{tiny_skia, usvg};

/// The icon as a PNG of `size` x `size` pixels.
pub fn icon_png(svg: &str, size: u32) -> Result<Vec<u8>> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())
        .context("the icon SVG does not parse")?;
    let art = (size as f32 * 0.805).round().max(1.0);
    let scale = art / tree.size().width();
    let offset = (size as f32 - art) / 2.0;
    let mut pixmap =
        tiny_skia::Pixmap::new(size, size).ok_or_else(|| anyhow!("bad icon size {size}"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale).post_translate(offset, offset),
        &mut pixmap.as_mut(),
    );
    pixmap
        .encode_png()
        .map_err(|e| anyhow!("cannot encode the icon: {e}"))
}

/// The files of a macOS `.iconset` (`iconutil -c icns` turns the folder into an `.icns`).
pub const ICONSET: [(&str, u32); 10] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
];

pub fn write_iconset(svg: &str, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, size) in ICONSET {
        std::fs::write(dir.join(name), icon_png(svg, size)?)
            .with_context(|| format!("cannot write {name}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = include_str!("../../assets/brand/kscheduling-icon.svg");

    #[test]
    fn the_icon_is_a_png_of_the_right_size_with_a_transparent_margin() {
        let png = icon_png(SVG, 128).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let pixmap = tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!((pixmap.width(), pixmap.height()), (128, 128));
        let at = |x: u32, y: u32| pixmap.pixel(x, y).unwrap();
        assert_eq!(at(3, 64).alpha(), 0, "margin");
        let yellow = at(20, 64);
        assert_eq!(
            (yellow.red(), yellow.green(), yellow.blue(), yellow.alpha()),
            (0xEF, 0xC0, 0x41, 255)
        );
    }

    #[test]
    fn the_iconset_is_written_with_every_size() {
        let dir = tempfile::tempdir().unwrap();
        write_iconset(SVG, &dir.path().join("x.iconset")).unwrap();
        for (name, size) in ICONSET {
            let png = std::fs::read(dir.path().join("x.iconset").join(name)).unwrap();
            let pm = tiny_skia::Pixmap::decode_png(&png).unwrap();
            assert_eq!(pm.width(), size, "{name}");
        }
    }
}

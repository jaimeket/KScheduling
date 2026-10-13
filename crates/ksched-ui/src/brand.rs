//! Brand artwork (plan §2.3), rendered from the SVGs in `assets/brand/`. Two identities that
//! must not be mixed up:
//!
//! - **KScheduling, the app:** `kscheduling-icon.svg` (window icon, empty states) and
//!   `kscheduling-mark.svg` (the mark alone, tinted for the header bar).
//! - **Ketcom, the creator:** `logo.svg` and `logo-simple.svg`, for About and credits only.

use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};

/// The app icon: black mark on a yellow rounded square (full-bleed artwork).
pub const APP_ICON_SVG: &str = include_str!("../../../assets/brand/kscheduling-icon.svg");
/// The app mark alone, filled with brand black and cropped to its bounds. Tinted before drawing.
pub const APP_MARK_SVG: &str = include_str!("../../../assets/brand/kscheduling-mark.svg");
/// Ketcom's logo: creator credit in About only.
pub const KETCOM_LOGO_SVG: &str = include_str!("../../../assets/brand/logo.svg");
/// Ketcom's mark alone (black on transparent): creator credit only.
pub const KETCOM_LOGO_SIMPLE_SVG: &str = include_str!("../../../assets/brand/logo-simple.svg");

/// The fill colour of the mark, replaced when tinting.
const MARK_FILL: &str = "#1A171B";

/// Rasterises an SVG so that its longer side is `max_side` pixels.
pub fn rasterize(svg: &str, max_side: u32) -> Option<ColorImage> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let scale = max_side as f32 / size.width().max(size.height());
    let w = (size.width() * scale).round().max(1.0) as u32;
    let h = (size.height() * scale).round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia stores premultiplied RGBA, which is what egui expects here.
    Some(ColorImage::from_rgba_premultiplied(
        [w as usize, h as usize],
        pixmap.data(),
    ))
}

/// The app mark recoloured to `tint`. On dark UI the tint is the accent (or white): the mark
/// must never be black on black.
pub fn app_mark(tint: Color32, max_side: u32) -> Option<ColorImage> {
    let hex = format!("#{:02X}{:02X}{:02X}", tint.r(), tint.g(), tint.b());
    rasterize(&APP_MARK_SVG.replace(MARK_FILL, &hex), max_side)
}

/// Window/Dock icon for eframe: the app icon on the Apple icon grid (artwork at 80.5% of the
/// canvas, transparent margin), straight (unmultiplied) RGBA at 256 px.
pub fn app_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    const CANVAS: u32 = 256;
    const ART: u32 = 206; // 80.5% of 256
    let tree = usvg::Tree::from_str(APP_ICON_SVG, &usvg::Options::default()).ok()?;
    let scale = ART as f32 / tree.size().width();
    let mut pixmap = tiny_skia::Pixmap::new(CANVAS, CANVAS)?;
    let offset = (CANVAS - ART) as f32 / 2.0;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale).post_translate(offset, offset),
        &mut pixmap.as_mut(),
    );
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Some((rgba, CANVAS, CANVAS))
}

/// Brand textures uploaded once at startup.
pub struct BrandTextures {
    /// The app mark in the accent colour, for the header bar.
    pub mark: TextureHandle,
    /// The app icon, for empty states and About.
    pub icon: TextureHandle,
    /// Ketcom's logo: creator credit in About only.
    pub ketcom: TextureHandle,
}

impl BrandTextures {
    pub fn load(ctx: &egui::Context, tint: Color32) -> Self {
        // Rendered at 4x the largest on-screen size so they stay crisp on Retina displays.
        let mark = app_mark(tint, 128).expect("bundled kscheduling-mark.svg parses");
        let icon = rasterize(APP_ICON_SVG, 512).expect("bundled kscheduling-icon.svg parses");
        let ketcom = rasterize(KETCOM_LOGO_SVG, 256).expect("bundled logo.svg parses");
        BrandTextures {
            mark: ctx.load_texture("kscheduling-mark", mark, TextureOptions::LINEAR),
            icon: ctx.load_texture("kscheduling-icon", icon, TextureOptions::LINEAR),
            ketcom: ctx.load_texture("ketcom-logo", ketcom, TextureOptions::LINEAR),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YELLOW: Color32 = Color32::from_rgb(0xEF, 0xC0, 0x41);

    #[test]
    fn bundled_artwork_rasterizes() {
        for svg in [
            APP_ICON_SVG,
            APP_MARK_SVG,
            KETCOM_LOGO_SVG,
            KETCOM_LOGO_SIMPLE_SVG,
        ] {
            let img = rasterize(svg, 64).unwrap();
            assert_eq!(img.size.iter().max(), Some(&64));
        }
    }

    #[test]
    fn tint_replaces_the_mark_colour() {
        assert!(APP_MARK_SVG.contains(MARK_FILL), "mark fill changed");
        let mark = app_mark(YELLOW, 64).unwrap();
        assert!(
            mark.pixels
                .iter()
                .any(|p| p.a() == 255 && (p.r(), p.g(), p.b()) == (0xEF, 0xC0, 0x41))
        );
        assert!(!mark.pixels.iter().any(|p| p.a() == 255 && p.r() == 0x1A));
    }

    #[test]
    fn window_icon_is_on_the_apple_grid() {
        let (rgba, w, h) = app_icon_rgba().unwrap();
        assert_eq!((w, h, rgba.len()), (256, 256, 256 * 256 * 4));
        let px = |x: u32, y: u32| &rgba[((y * w + x) * 4) as usize..][..4];
        // Transparent margin, then the yellow square near its edge.
        assert_eq!(px(5, 128)[3], 0);
        assert_eq!(px(40, 128), &[0xEF, 0xC0, 0x41, 255]);
    }
}

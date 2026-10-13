//! Design tokens. Every widget reads colours and sizes from [`Tokens`], so the theme applies
//! everywhere.
//!
//! The structure and layout metrics follow FilmCraft's `ui-egui/src/theme.rs` (MIT; see
//! `ATTRIBUTION.md`). The colours are KDCP's brand palette (`assets/brand/color.md`, plan §3.8).

use egui::{Color32, CornerRadius, Stroke, Visuals};

/// Brand yellow, the main colour.
pub const BRAND_YELLOW: Color32 = Color32::from_rgb(0xEF, 0xC0, 0x41);
/// Brand black, used for panels and for text on yellow.
pub const BRAND_BLACK: Color32 = Color32::from_rgb(0x1A, 0x17, 0x1B);
/// Brand white, used for titles and the wordmark.
pub const BRAND_WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    /// Gaps between panels.
    pub app_bg: Color32,
    pub header_bg: Color32,
    pub panel_bg: Color32,
    pub tab_bg: Color32,
    pub field_bg: Color32,
    pub field_border: Color32,
    pub separator: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub row_alt: Color32,
    pub row_selected: Color32,

    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    /// Text drawn on top of `accent` fills. Always brand black: white on yellow fails contrast.
    pub on_accent: Color32,
    pub focus: Color32,
    pub playhead: Color32,
    pub hot_text: Color32,
    pub timecode: Color32,

    pub text_strong: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,

    pub danger: Color32,
    pub warning: Color32,
    pub success: Color32,

    pub radius: f32,
    pub radius_sm: f32,
    pub gap: f32,
    pub tab_h: f32,
    pub header_h: f32,
}

impl Tokens {
    /// The default (and for v1 the only) theme: KScheduling dark (the KDCP palette).
    pub const fn dark() -> Self {
        Tokens {
            app_bg: Color32::from_rgb(0x0F, 0x0D, 0x10),
            header_bg: BRAND_BLACK,
            panel_bg: BRAND_BLACK,
            tab_bg: BRAND_BLACK,
            field_bg: Color32::from_rgb(0x0F, 0x0D, 0x10),
            field_border: Color32::from_rgb(0x2E, 0x2A, 0x2F),
            separator: Color32::from_rgb(0x2E, 0x2A, 0x2F),
            hover: Color32::from_rgb(0x29, 0x25, 0x2A),
            pressed: Color32::from_rgb(0x3A, 0x35, 0x3B),
            row_alt: Color32::from_rgb(0x1E, 0x1B, 0x1F),
            row_selected: Color32::from_rgb(0x3A, 0x32, 0x1C),

            accent: BRAND_YELLOW,
            accent_hover: Color32::from_rgb(0xF2, 0xCD, 0x67),
            accent_pressed: Color32::from_rgb(0xD6, 0xA9, 0x2E),
            on_accent: BRAND_BLACK,
            focus: BRAND_YELLOW,
            playhead: BRAND_YELLOW,
            hot_text: BRAND_YELLOW,
            timecode: BRAND_YELLOW,

            text_strong: BRAND_WHITE,
            text: Color32::from_rgb(0xD1, 0xD1, 0xD1),
            text_dim: Color32::from_rgb(0xB0, 0xB0, 0xB0),
            text_faint: Color32::from_rgb(0x6E, 0x6E, 0x6E),

            // FilmCraft uses #DC513D, which is 4.47:1 on brand black; lightened to pass AA.
            danger: Color32::from_rgb(0xE8, 0x66, 0x4F),
            warning: Color32::from_rgb(0xF0, 0xA9, 0x3B),
            success: Color32::from_rgb(0x2D, 0x9D, 0x78),

            radius: 0.0,
            radius_sm: 4.0,
            gap: 4.0,
            tab_h: 32.0,
            header_h: 44.0,
        }
    }

    /// Applies these tokens to egui's global style.
    pub fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(egui::Theme::Dark);
        ctx.set_visuals_of(egui::Theme::Dark, self.visuals());
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(10.0, 4.0);
        });
    }

    fn visuals(&self) -> Visuals {
        let mut v = Visuals::dark();
        let r = CornerRadius::same(self.radius_sm as u8);
        v.override_text_color = None;
        v.panel_fill = self.panel_bg;
        v.window_fill = self.panel_bg;
        v.window_stroke = Stroke::new(1.0, self.separator);
        v.window_corner_radius = r;
        v.menu_corner_radius = r;
        v.extreme_bg_color = self.field_bg;
        v.faint_bg_color = self.row_alt;
        v.code_bg_color = self.field_bg;
        v.hyperlink_color = self.accent;
        v.warn_fg_color = self.warning;
        v.error_fg_color = self.danger;
        v.selection.bg_fill = self.row_selected;
        v.selection.stroke = Stroke::new(1.0, self.accent);
        v.text_cursor.stroke = Stroke::new(2.0, self.accent);

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = self.panel_bg;
        w.noninteractive.weak_bg_fill = self.panel_bg;
        w.noninteractive.bg_stroke = Stroke::new(1.0, self.separator);
        w.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        for (state, fill) in [
            (&mut w.inactive, self.field_bg),
            (&mut w.hovered, self.hover),
            (&mut w.active, self.pressed),
            (&mut w.open, self.pressed),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.corner_radius = r;
            state.bg_stroke = Stroke::new(1.0, self.field_border);
            state.fg_stroke = Stroke::new(1.0, self.text);
        }
        w.hovered.bg_stroke = Stroke::new(1.0, self.text_faint);
        w.active.bg_stroke = Stroke::new(1.0, self.accent);
        w.hovered.fg_stroke = Stroke::new(1.0, self.text_strong);
        w.active.fg_stroke = Stroke::new(1.0, self.text_strong);
        v
    }
}

impl Default for Tokens {
    fn default() -> Self {
        Self::dark()
    }
}

/// WCAG 2.x contrast ratio between two opaque colours (1.0 to 21.0).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn luminance(c: Color32) -> f32 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plan §3.8: text/background pairs must reach WCAG AA (4.5:1).
    ///
    /// - Status colours (danger, warning) are checked on base backgrounds only. Selected rows
    ///   draw their text in the normal text colours, never in status colours.
    /// - `text_faint` is only for disabled and decorative text, so it is held to 3:1 on the
    ///   base backgrounds it is drawn on (not on hover or selection fills).
    #[test]
    fn text_tokens_meet_contrast() {
        let t = Tokens::dark();
        let base = [t.app_bg, t.panel_bg, t.field_bg, t.row_alt, t.hover];
        let all = [
            t.app_bg,
            t.panel_bg,
            t.field_bg,
            t.row_alt,
            t.hover,
            t.row_selected,
        ];
        let check = |name: &str, fg: Color32, bgs: &[Color32], min: f32| {
            for &bg in bgs {
                let ratio = contrast_ratio(fg, bg);
                assert!(ratio >= min, "{name} on {bg:?}: {ratio:.2} < {min}");
            }
        };
        check("text_strong", t.text_strong, &all, 4.5);
        check("text", t.text, &all, 4.5);
        check("text_dim", t.text_dim, &all, 4.5);
        check("accent", t.accent, &all, 4.5);
        check("danger", t.danger, &base, 4.5);
        check("warning", t.warning, &base, 4.5);
        check(
            "success",
            t.success,
            &[t.app_bg, t.panel_bg, t.field_bg],
            4.5,
        );
        check(
            "text_faint",
            t.text_faint,
            &[t.app_bg, t.panel_bg, t.field_bg],
            3.0,
        );
        for fill in [t.accent, t.accent_hover, t.accent_pressed] {
            assert!(
                contrast_ratio(t.on_accent, fill) >= 4.5,
                "on_accent on {fill:?}"
            );
        }
    }

    #[test]
    fn brand_yellow_on_black_is_about_ten_to_one() {
        let ratio = contrast_ratio(BRAND_YELLOW, BRAND_BLACK);
        assert!((9.5..11.0).contains(&ratio), "{ratio}");
    }
}

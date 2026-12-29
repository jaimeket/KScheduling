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

/// The looks to choose from (Preferences > Appearance).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Dark,
    LightGrey,
}

/// How much room rows and buttons take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Every colour and size of the interface. Strip colours are not here: they belong to the
/// schedule and never change with the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    /// Title bar and tab bar: black in both themes.
    pub header_bg: Color32,
    pub tab_bg: Color32,
    pub bar_text: Color32,
    pub bar_text_dim: Color32,
    pub bar_hover: Color32,

    /// Behind everything (gaps, empty space).
    pub app_bg: Color32,
    pub panel_bg: Color32,
    /// The band behind the sheet header and the toolbars.
    pub band_bg: Color32,
    pub field_bg: Color32,
    pub field_border: Color32,
    pub separator: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub row_alt: Color32,
    pub row_selected: Color32,

    /// Yellow as a surface, always under black text.
    pub accent_fill: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    /// The edge of a yellow button.
    pub accent_edge: Color32,
    /// Text on `accent_fill`: always brand black, white on yellow is unreadable.
    pub on_accent: Color32,
    /// Yellow that must be read or seen as a line: text, links, icons, focus.
    pub accent_ink: Color32,

    pub text_strong: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,

    pub danger: Color32,
    pub warning: Color32,
    pub success: Color32,

    /// Day-Out-of-Days cells, each with the text on it.
    pub day_work: Color32,
    pub on_day_work: Color32,
    pub day_hold: Color32,
    pub on_day_hold: Color32,
    /// Travel, fitting, rehearsal.
    pub day_event: Color32,
    pub on_day_event: Color32,
    pub day_off: Color32,

    pub radius_sm: f32,
    pub tab_h: f32,
    pub header_h: f32,
    pub row_h: f32,
}

impl Tokens {
    pub const fn new(theme: Theme, density: Density) -> Self {
        let mut t = match theme {
            Theme::Dark => Self::dark(),
            Theme::LightGrey => Self::light_grey(),
        };
        if matches!(density, Density::Compact) {
            t.row_h = 20.0;
            t.tab_h = 28.0;
            t.header_h = 34.0;
        }
        t
    }

    /// The default theme: the KDCP palette.
    pub const fn dark() -> Self {
        Tokens {
            dark: true,
            header_bg: BRAND_BLACK,
            tab_bg: BRAND_BLACK,
            bar_text: BRAND_WHITE,
            bar_text_dim: rgb(0xB0B0B0),
            bar_hover: rgb(0x332E34),

            app_bg: rgb(0x0F0D10),
            panel_bg: BRAND_BLACK,
            band_bg: rgb(0x262227),
            field_bg: rgb(0x0F0D10),
            field_border: rgb(0x7A757B),
            separator: rgb(0x3D383E),
            hover: rgb(0x332E34),
            pressed: rgb(0x443E45),
            row_alt: rgb(0x1F1C20),
            row_selected: rgb(0x3A321C),

            accent_fill: BRAND_YELLOW,
            accent_hover: rgb(0xF2CD67),
            accent_pressed: rgb(0xD6A92E),
            accent_edge: BRAND_YELLOW,
            on_accent: BRAND_BLACK,
            accent_ink: BRAND_YELLOW,

            text_strong: BRAND_WHITE,
            text: rgb(0xD1D1D1),
            text_dim: rgb(0xB0B0B0),
            text_faint: rgb(0x858086),

            danger: rgb(0xEE7560),
            warning: rgb(0xF08A3B),
            success: rgb(0x3BB38C),

            day_work: BRAND_YELLOW,
            on_day_work: BRAND_BLACK,
            day_hold: rgb(0x6B5620),
            on_day_hold: BRAND_WHITE,
            day_event: rgb(0x1F7A5C),
            on_day_event: BRAND_WHITE,
            day_off: rgb(0x39343A),

            radius_sm: 3.0,
            tab_h: 34.0,
            header_h: 42.0,
            row_h: 26.0,
        }
    }

    /// Grey but clearer: light work area, strong borders, darker yellow wherever it is read.
    pub const fn light_grey() -> Self {
        Tokens {
            dark: false,
            header_bg: BRAND_BLACK,
            tab_bg: rgb(0x2A262B),
            bar_text: BRAND_WHITE,
            bar_text_dim: rgb(0xC4C4C4),
            bar_hover: rgb(0x443E45),

            app_bg: rgb(0xE6E7E9),
            panel_bg: rgb(0xF4F4F5),
            band_bg: rgb(0xDCDDDF),
            field_bg: BRAND_WHITE,
            field_border: rgb(0x70757C),
            separator: rgb(0xB4B7BC),
            hover: rgb(0xE2E3E6),
            pressed: rgb(0xCDD0D4),
            row_alt: rgb(0xEBECEE),
            row_selected: rgb(0xEAD9A6),

            accent_fill: BRAND_YELLOW,
            accent_hover: rgb(0xF2CD67),
            accent_pressed: rgb(0xD6A92E),
            accent_edge: rgb(0x7A5800),
            on_accent: BRAND_BLACK,
            accent_ink: rgb(0x6B4D00),

            text_strong: rgb(0x000000),
            text: rgb(0x111214),
            text_dim: rgb(0x3C4046),
            text_faint: rgb(0x6B7076),

            danger: rgb(0xA32414),
            warning: rgb(0x744400),
            success: rgb(0x14573F),

            day_work: rgb(0x2A262B),
            on_day_work: BRAND_WHITE,
            day_hold: rgb(0xA7ABB1),
            on_day_hold: BRAND_BLACK,
            day_event: rgb(0x1F7A5C),
            on_day_event: BRAND_WHITE,
            day_off: rgb(0xCDD0D4),

            radius_sm: 3.0,
            tab_h: 34.0,
            header_h: 42.0,
            row_h: 26.0,
        }
    }

    /// Applies these tokens to egui's global style.
    pub fn apply(&self, ctx: &egui::Context) {
        let theme = if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("ksched-tokens"), *self));
        ctx.set_theme(theme);
        ctx.set_visuals_of(theme, self.visuals());
        let compact = self.row_h < 24.0;
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = if compact {
                egui::vec2(6.0, 3.0)
            } else {
                egui::vec2(8.0, 6.0)
            };
            style.spacing.button_padding = if compact {
                egui::vec2(8.0, 1.0)
            } else {
                egui::vec2(10.0, 3.0)
            };
            style.spacing.interact_size.y = if compact { 19.0 } else { 23.0 };
            style.visuals.widgets.noninteractive.expansion = 0.0;
        });
    }

    /// The tokens applied last, for shared widgets that are not handed them.
    pub fn of(ctx: &egui::Context) -> Tokens {
        ctx.data(|d| d.get_temp(egui::Id::new("ksched-tokens")))
            .unwrap_or_default()
    }

    fn visuals(&self) -> Visuals {
        let mut v = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        let r = CornerRadius::same(self.radius_sm as u8);
        v.override_text_color = None;
        v.panel_fill = self.panel_bg;
        v.window_fill = self.panel_bg;
        v.window_stroke = Stroke::new(1.0, self.field_border);
        v.window_corner_radius = r;
        v.menu_corner_radius = r;
        v.extreme_bg_color = self.field_bg;
        v.text_edit_bg_color = Some(self.field_bg);
        v.faint_bg_color = self.row_alt;
        v.code_bg_color = self.field_bg;
        v.hyperlink_color = self.accent_ink;
        v.warn_fg_color = self.warning;
        v.error_fg_color = self.danger;
        v.selection.bg_fill = self.row_selected;
        v.selection.stroke = Stroke::new(1.0, self.accent_ink);
        v.text_cursor.stroke = Stroke::new(2.0, self.accent_ink);
        v.weak_text_color = Some(self.text_dim);

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = self.panel_bg;
        w.noninteractive.weak_bg_fill = self.panel_bg;
        w.noninteractive.bg_stroke = Stroke::new(1.0, self.separator);
        w.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        w.noninteractive.corner_radius = r;
        for (state, fill) in [
            (&mut w.inactive, self.field_bg),
            (&mut w.hovered, self.hover),
            (&mut w.active, self.pressed),
            (&mut w.open, self.pressed),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.corner_radius = r;
            state.expansion = 0.0;
            state.bg_stroke = Stroke::new(1.0, self.field_border);
            state.fg_stroke = Stroke::new(1.0, self.text);
        }
        w.hovered.bg_stroke = Stroke::new(1.0, self.text_dim);
        w.active.bg_stroke = Stroke::new(1.0, self.accent_ink);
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

    fn themes() -> [(&'static str, Tokens); 2] {
        [("dark", Tokens::dark()), ("grey", Tokens::light_grey())]
    }

    /// Plan §3.8: text reaches WCAG AA (4.5:1) on everything it is drawn on, in both themes.
    /// `text_faint` is only for disabled and decorative text, so it is held to 3:1.
    #[test]
    fn text_meets_contrast_in_every_theme() {
        for (theme, t) in themes() {
            let base = [
                t.app_bg, t.panel_bg, t.band_bg, t.field_bg, t.row_alt, t.hover,
            ];
            let selected = [t.row_selected];
            let bars = [t.header_bg, t.tab_bg, t.bar_hover];
            let check = |name: &str, fg: Color32, bgs: &[Color32], min: f32| {
                for &bg in bgs {
                    let ratio = contrast_ratio(fg, bg);
                    assert!(
                        ratio >= min,
                        "{theme}: {name} on {bg:?}: {ratio:.2} < {min}"
                    );
                }
            };
            for (name, fg) in [
                ("text_strong", t.text_strong),
                ("text", t.text),
                ("text_dim", t.text_dim),
                ("accent_ink", t.accent_ink),
            ] {
                check(name, fg, &base, 4.5);
                check(name, fg, &selected, 4.5);
            }
            for (name, fg) in [
                ("danger", t.danger),
                ("warning", t.warning),
                ("success", t.success),
            ] {
                check(name, fg, &base, 4.5);
            }
            check("bar_text", t.bar_text, &bars, 4.5);
            check("bar_text_dim", t.bar_text_dim, &bars, 4.5);
            check("text_faint", t.text_faint, &base, 3.0);
            for fill in [t.accent_fill, t.accent_hover, t.accent_pressed] {
                check("on_accent", t.on_accent, &[fill], 4.5);
            }
            check("work", t.on_day_work, &[t.day_work], 4.5);
            check("hold", t.on_day_hold, &[t.day_hold], 4.5);
            check("event", t.on_day_event, &[t.day_event], 4.5);
        }
    }

    /// The outline of a field, and of a yellow button, must be visible (WCAG 1.4.11: 3:1).
    #[test]
    fn borders_are_visible_in_every_theme() {
        for (theme, t) in themes() {
            for bg in [t.panel_bg, t.band_bg, t.field_bg] {
                let ratio = contrast_ratio(t.field_border, bg);
                assert!(ratio >= 3.0, "{theme}: border on {bg:?}: {ratio:.2}");
                let ratio = contrast_ratio(t.accent_edge, bg);
                assert!(ratio >= 3.0, "{theme}: button edge on {bg:?}: {ratio:.2}");
            }
        }
    }

    /// The owner's rule: yellow, never Movie Magic's blue.
    #[test]
    fn no_interface_colour_is_blue() {
        for (theme, t) in themes() {
            let v = t.visuals();
            let w = &v.widgets;
            let mut all = vec![
                v.hyperlink_color,
                v.selection.bg_fill,
                v.selection.stroke.color,
                v.text_cursor.stroke.color,
                v.window_fill,
                v.window_stroke.color,
            ];
            for s in [
                &w.noninteractive,
                &w.inactive,
                &w.hovered,
                &w.active,
                &w.open,
            ] {
                all.extend([
                    s.bg_fill,
                    s.weak_bg_fill,
                    s.bg_stroke.color,
                    s.fg_stroke.color,
                ]);
            }
            for c in all {
                let (r, g, b) = (c.r() as i32, c.g() as i32, c.b() as i32);
                assert!(b - r.max(g) < 16, "{theme}: {c:?} is blue");
            }
        }
    }

    #[test]
    fn brand_yellow_on_black_is_about_ten_to_one() {
        let ratio = contrast_ratio(BRAND_YELLOW, BRAND_BLACK);
        assert!((9.5..11.0).contains(&ratio), "{ratio}");
    }
}

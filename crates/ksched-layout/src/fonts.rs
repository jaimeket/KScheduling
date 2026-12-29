//! Print fonts (Liberation Sans, SIL OFL) and text measuring, so layout is the same for the
//! preview, the PDF and the tests.

use std::sync::LazyLock;

use ab_glyph::{Font, FontRef, ScaleFont};

pub const REGULAR: &[u8] = include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf");
pub const BOLD: &[u8] = include_bytes!("../../../assets/fonts/LiberationSans-Bold.ttf");
pub const ITALIC: &[u8] = include_bytes!("../../../assets/fonts/LiberationSans-Italic.ttf");
pub const BOLD_ITALIC: &[u8] =
    include_bytes!("../../../assets/fonts/LiberationSans-BoldItalic.ttf");

struct Faces {
    regular: FontRef<'static>,
    bold: FontRef<'static>,
    italic: FontRef<'static>,
    bold_italic: FontRef<'static>,
}

static FACES: LazyLock<Faces> = LazyLock::new(|| Faces {
    regular: FontRef::try_from_slice(REGULAR).expect("bundled regular font"),
    bold: FontRef::try_from_slice(BOLD).expect("bundled bold font"),
    italic: FontRef::try_from_slice(ITALIC).expect("bundled italic font"),
    bold_italic: FontRef::try_from_slice(BOLD_ITALIC).expect("bundled bold italic font"),
});

/// The font file bytes for a style.
pub fn font_bytes(bold: bool, italic: bool) -> &'static [u8] {
    match (bold, italic) {
        (false, false) => REGULAR,
        (true, false) => BOLD,
        (false, true) => ITALIC,
        (true, true) => BOLD_ITALIC,
    }
}

/// The width of one character, for a style and size.
fn advance(pt: f32, bold: bool, italic: bool) -> impl Fn(char) -> f32 {
    let face = match (bold, italic) {
        (false, false) => &FACES.regular,
        (true, false) => &FACES.bold,
        (false, true) => &FACES.italic,
        (true, true) => &FACES.bold_italic,
    };
    // `PxScale` is the glyph *height*; the point size is the em size.
    let em = face.units_per_em().unwrap_or(2048.0);
    let scale = ab_glyph::PxScale::from(pt * face.height_unscaled() / em);
    let scaled = face.as_scaled(scale);
    move |c| scaled.h_advance(scaled.glyph_id(c))
}

/// The width of `text` on one line, in points.
pub fn width(text: &str, pt: f32, bold: bool, italic: bool) -> f32 {
    text.chars().map(advance(pt, bold, italic)).sum()
}

/// `text` shortened with an ellipsis so that it fits `max` points.
pub fn truncate(text: &str, max: f32, pt: f32, bold: bool, italic: bool) -> String {
    let advance = advance(pt, bold, italic);
    let dots = advance('…');
    let mut used = 0.0;
    // How much of the text still leaves room for the ellipsis.
    let mut keep = 0;
    for (at, c) in text.char_indices() {
        used += advance(c);
        if used > max {
            return format!("{}…", &text[..keep]);
        }
        if used + dots <= max {
            keep = at + c.len_utf8();
        }
    }
    text.to_string()
}

/// `text` broken into lines of at most `max` points. Newlines always break; words that are
/// longer than a line are cut.
pub fn wrap(text: &str, max: f32, pt: f32, bold: bool, italic: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let mut word = word.to_string();
            loop {
                let candidate = if line.is_empty() {
                    word.clone()
                } else {
                    format!("{line} {word}")
                };
                if width(&candidate, pt, bold, italic) <= max {
                    line = candidate;
                    break;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    continue;
                }
                // A single word wider than the line: cut it where it stops fitting.
                let mut head = String::new();
                for c in word.chars() {
                    if width(&format!("{head}{c}"), pt, bold, italic) > max && !head.is_empty() {
                        break;
                    }
                    head.push(c);
                }
                let rest: String = word.chars().skip(head.chars().count()).collect();
                lines.push(head);
                if rest.is_empty() {
                    break;
                }
                word = rest;
            }
        }
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_scale_with_size_and_bold_is_wider() {
        let w10 = width("Shooting Schedule", 10.0, false, false);
        assert!((width("Shooting Schedule", 20.0, false, false) - 2.0 * w10).abs() < 0.01);
        assert!(width("Shooting Schedule", 10.0, true, false) > w10);
        assert_eq!(width("", 10.0, false, false), 0.0);
    }

    #[test]
    fn widths_use_the_em_size() {
        // In Liberation Sans an `M` is 0.833 em wide and a space 0.278 em.
        let m = width("M", 100.0, false, false);
        assert!((m - 83.3).abs() < 1.0, "{m}");
        let space = width(" ", 100.0, false, false);
        assert!((space - 27.8).abs() < 1.0, "{space}");
    }

    #[test]
    fn truncation_fits_and_adds_an_ellipsis() {
        let t = truncate("A very long set name indeed", 60.0, 10.0, false, false);
        assert!(
            t.ends_with('…') && width(&t, 10.0, false, false) <= 60.0,
            "{t}"
        );
        assert_eq!(truncate("Short", 60.0, 10.0, false, false), "Short");
    }

    #[test]
    fn wrapping_respects_newlines_width_and_long_words() {
        let lines = wrap(
            "one two three four five six seven",
            50.0,
            10.0,
            false,
            false,
        );
        assert!(lines.len() > 2);
        assert!(
            lines.iter().all(|l| width(l, 10.0, false, false) <= 50.0),
            "{lines:?}"
        );
        assert_eq!(wrap("a\nb", 100.0, 10.0, false, false), ["a", "b"]);
        assert_eq!(wrap("", 100.0, 10.0, false, false), [""]);
        let long = wrap(
            "Supercalifragilisticexpialidocious",
            40.0,
            10.0,
            false,
            false,
        );
        assert!(long.len() > 1 && long.concat() == "Supercalifragilisticexpialidocious");
    }
}

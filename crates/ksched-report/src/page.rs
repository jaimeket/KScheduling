//! Page layout: turns a [`Document`] into pages of drawing operations (the "draw list").
//! The same pages feed the on-screen preview and the PDF.

use crate::doc::{Align, Cell, Cover, Document, Rgb, Row, RowKind, Section};
use crate::fonts;

use ksched_core::design::Lines;
use ksched_layout::draw;
pub use ksched_layout::draw::Op;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Paper {
    #[default]
    Letter,
    A4,
}

impl Paper {
    /// Portrait width and height in points.
    pub fn size(self) -> (f32, f32) {
        match self {
            Paper::Letter => (612.0, 792.0),
            Paper::A4 => (595.28, 841.89),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LineMode {
    None,
    /// A line under every row.
    #[default]
    Rows,
    /// Cell borders.
    Grid,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PageStyle {
    pub paper: Paper,
    pub margin: f32,
    pub lines: LineMode,
    pub dotted: bool,
}

impl Default for PageStyle {
    fn default() -> Self {
        PageStyle {
            paper: Paper::Letter,
            margin: 36.0,
            lines: LineMode::Rows,
            dotted: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub ops: Vec<Op>,
}

impl Page {
    /// The text drawn on the page, in drawing order (for tests).
    pub fn texts(&self) -> Vec<&str> {
        self.ops
            .iter()
            .filter_map(|o| {
                if let Op::Text { text, .. } = o {
                    Some(text.as_str())
                } else {
                    None
                }
            })
            .collect()
    }
}

const PAD_X: f32 = 3.0;
const PAD_Y: f32 = 2.2;
const LINE_FACTOR: f32 = 1.2;
const HEADER_H: f32 = 46.0;
const FOOTER_H: f32 = 22.0;
const BULLET: &str = "\u{2022} ";
/// About as wide as the bullet.
const HANGING: &str = "\u{2002}\u{200A}";
const GREY: Rgb = [0x88, 0x88, 0x88];

fn luminance(c: Rgb) -> f32 {
    (0.2126 * f32::from(c[0]) + 0.7152 * f32::from(c[1]) + 0.0722 * f32::from(c[2])) / 255.0
}

/// The text of a cell as laid out for a width: its lines.
fn cell_lines(cell: &Cell, width: f32) -> Vec<String> {
    let inner = (width - 2.0 * PAD_X).max(4.0);
    if cell.wrap || cell.text.contains('\n') {
        let wrap = |text: &str, max| fonts::wrap(text, max, cell.size, cell.bold, cell.italic);
        let mut lines = Vec::new();
        for paragraph in cell.text.split('\n') {
            // What follows a bullet stays to the right of it.
            match paragraph.strip_prefix(BULLET) {
                Some(rest) => {
                    let indent = fonts::width(BULLET, cell.size, cell.bold, cell.italic);
                    let parts = wrap(rest, (inner - indent).max(4.0)).into_iter();
                    lines.extend(parts.enumerate().map(|(i, part)| match i {
                        0 => format!("{BULLET}{part}"),
                        _ => format!("{HANGING}{part}"),
                    }));
                }
                None => lines.extend(wrap(paragraph, inner)),
            }
        }
        lines
    } else {
        vec![fonts::truncate(
            &cell.text,
            inner,
            cell.size,
            cell.bold,
            cell.italic,
        )]
    }
}

/// The height of a cell's content: its text, then its picture below.
fn cell_height(cell: &Cell, width: f32) -> f32 {
    let text = if cell.text.is_empty() && cell.image.is_some() {
        0.0
    } else {
        cell_lines(cell, width).len() as f32 * cell.size * LINE_FACTOR
    };
    let picture = cell.image.as_ref().map_or(0.0, |i| {
        i.display_size((width - 2.0 * PAD_X).max(4.0)).1 + 2.0
    });
    text + picture
}

/// Widths of the cells of a line within `total`.
fn cell_widths(line: &[Cell], total: f32) -> Vec<f32> {
    let sum: f32 = line.iter().map(|c| c.weight).sum::<f32>().max(0.0001);
    line.iter().map(|c| total * c.weight / sum).collect()
}

/// The height of a row at a content width.
pub fn row_height(row: &Row, total: f32) -> f32 {
    if let Some(art) = &row.art {
        return draw::strip_height(&art.strip, total, art.scale);
    }
    row.lines
        .iter()
        .map(|line| {
            let widths = cell_widths(line, total);
            let tallest = line
                .iter()
                .zip(&widths)
                .map(|(c, w)| cell_height(c, *w))
                .fold(0.0, f32::max);
            tallest.max(8.0) + 2.0 * PAD_Y
        })
        .sum()
}

fn draw_row(ops: &mut Vec<Op>, row: &Row, x0: f32, y0: f32, total: f32, style: &PageStyle) -> f32 {
    if let Some(art) = &row.art {
        // The layout says which lines a strip has. The report can take them away, or dot them.
        let mut strip = art.strip.clone();
        if style.lines == LineMode::None {
            strip.lines = Lines::None;
        }
        strip.dotted |= style.dotted;
        return draw::strip(ops, &strip, (x0, y0), total, art.scale);
    }
    let style = &PageStyle {
        lines: row.lines_as.unwrap_or(style.lines),
        ..*style
    };
    let height = row_height(row, total);
    if let Some(fill) = row.fill {
        ops.push(Op::Rect {
            x: x0,
            y: y0,
            w: total,
            h: height,
            fill,
        });
    }
    let mut y = y0;
    for line in &row.lines {
        let widths = cell_widths(line, total);
        let line_h = line
            .iter()
            .zip(&widths)
            .map(|(c, w)| cell_height(c, *w))
            .fold(0.0, f32::max)
            .max(8.0)
            + 2.0 * PAD_Y;
        let mut x = x0;
        for (cell, w) in line.iter().zip(&widths) {
            if let Some(fill) = cell.fill {
                ops.push(Op::Rect {
                    x,
                    y,
                    w: *w,
                    h: line_h,
                    fill,
                });
            }
            let background = cell.fill.or(row.fill);
            let color = cell.color.unwrap_or(match background {
                Some(b) if luminance(b) < 0.4 => [255, 255, 255],
                _ => [0, 0, 0],
            });
            for (i, text) in cell_lines(cell, *w).into_iter().enumerate() {
                if text.is_empty() {
                    continue;
                }
                let tw = fonts::width(&text, cell.size, cell.bold, cell.italic);
                let tx = match cell.align {
                    Align::Left => x + PAD_X,
                    Align::Center => x + (w - tw) / 2.0,
                    Align::Right => x + w - PAD_X - tw,
                };
                let baseline = y + PAD_Y + cell.size * 0.88 + i as f32 * cell.size * LINE_FACTOR;
                ops.push(Op::Text {
                    x: tx,
                    y: baseline,
                    text,
                    size: cell.size,
                    bold: cell.bold,
                    italic: cell.italic,
                    color,
                });
            }
            if let Some(img) = &cell.image {
                let text_h = if cell.text.is_empty() {
                    0.0
                } else {
                    cell_lines(cell, *w).len() as f32 * cell.size * LINE_FACTOR
                };
                let (iw, ih) = img.display_size((w - 2.0 * PAD_X).max(4.0));
                let ix = match cell.align {
                    Align::Left => x + PAD_X,
                    Align::Center => x + (w - iw) / 2.0,
                    Align::Right => x + w - PAD_X - iw,
                };
                ops.push(Op::Image {
                    x: ix,
                    y: y + PAD_Y + text_h,
                    w: iw,
                    h: ih,
                    key: img.key.clone(),
                    data: img.data.clone(),
                });
            }
            if style.lines == LineMode::Grid {
                ops.push(Op::Line {
                    x1: x,
                    y1: y,
                    x2: x,
                    y2: y + line_h,
                    color: GREY,
                    width: 0.4,
                    dotted: style.dotted,
                });
            }
            x += w;
        }
        if style.lines == LineMode::Grid {
            ops.push(Op::Line {
                x1: x0 + total,
                y1: y,
                x2: x0 + total,
                y2: y + line_h,
                color: GREY,
                width: 0.4,
                dotted: style.dotted,
            });
        }
        y += line_h;
    }
    if style.lines != LineMode::None {
        ops.push(Op::Line {
            x1: x0,
            y1: y0 + height,
            x2: x0 + total,
            y2: y0 + height,
            color: GREY,
            width: 0.4,
            dotted: style.dotted,
        });
    }
    height
}

/// The height of the header of every page.
fn header_height(doc: &Document) -> f32 {
    match &doc.header.layout {
        Some(texts) => {
            let lines = texts.top.iter().map(Vec::len).max().unwrap_or_default();
            if lines == 0 {
                0.0
            } else {
                lines as f32 * TOP_LINE + 14.0
            }
        }
        None if doc.header.show_production || !doc.title.is_empty() => HEADER_H,
        None => 0.0,
    }
}

/// The top and the foot of a page, with little between them.
pub fn page_frame(doc: &Document, style: &PageStyle) -> Page {
    let header_h = header_height(doc);
    let mut page = Page {
        width: style.paper.size().1,
        height: 2.0 * style.margin + header_h + 46.0,
        ops: Vec::new(),
    };
    decorate(&mut page, doc, style, 1, 1, header_h);
    page
}

/// Lays out the whole document. Every section starts on a new page.
pub fn paginate(doc: &Document, style: &PageStyle) -> Vec<Page> {
    let header_h = header_height(doc);
    let mut pages: Vec<Page> = Vec::new();
    for section in &doc.sections {
        layout_section(section, style, header_h, &mut pages);
    }
    if pages.is_empty() {
        let (w, h) = style.paper.size();
        pages.push(Page {
            width: w,
            height: h,
            ops: Vec::new(),
        });
    }
    let total = pages.len();
    for (i, page) in pages.iter_mut().enumerate() {
        decorate(page, doc, style, i + 1, total, header_h);
    }
    // The cover has no number: the page after it is the first.
    if let Some(cover) = &doc.cover {
        let (w, h) = (pages[0].width, pages[0].height);
        pages.insert(0, cover_page(cover, (w, h), style.margin));
    }
    pages
}

fn layout_section(section: &Section, style: &PageStyle, header_h: f32, pages: &mut Vec<Page>) {
    let (pw, ph) = style.paper.size();
    let (w, h) = if section.landscape {
        (ph, pw)
    } else {
        (pw, ph)
    };
    let x0 = style.margin;
    let total = w - 2.0 * style.margin;
    let (top, bottom) = (style.margin + header_h, h - style.margin - FOOTER_H);
    let repeat: Vec<&Row> = section
        .rows
        .iter()
        .take_while(|r| r.kind == RowKind::Header)
        .collect();
    pages.push(Page {
        width: w,
        height: h,
        ops: Vec::new(),
    });
    let mut y = top;
    // Whether the page holds a body row yet (column headings do not count).
    let mut has_body = false;
    let rows = &section.rows;
    for (i, row) in rows.iter().enumerate() {
        let height = row_height(row, total);
        if i < repeat.len() {
            let page = pages.last_mut().expect("a page exists");
            y += draw_row(&mut page.ops, row, x0, y, total, style);
            continue;
        }
        let room = bottom - top - repeat.iter().map(|r| row_height(r, total)).sum::<f32>();
        let mut need = height;
        let mut last = i;
        while rows[last].keep_with_next && last + 1 < rows.len() {
            last += 1;
            let more = need + row_height(&rows[last], total);
            // More than a page cannot stay together.
            if more > room {
                break;
            }
            need = more;
        }
        // A group that fits on a page starts a new one rather than be cut in two.
        if row.group.is_some() && row.group != i.checked_sub(1).and_then(|p| rows[p].group) {
            let mates = rows[i..].iter().take_while(|r| r.group == row.group);
            let whole: f32 = mates.map(|r| row_height(r, total)).sum();
            if whole <= room {
                need = need.max(whole);
            }
        }
        if has_body && (row.page_break_before || y + need > bottom) {
            pages.push(Page {
                width: w,
                height: h,
                ops: Vec::new(),
            });
            y = top;
            // Column headings repeat on every page of the section.
            let page = pages.last_mut().expect("a page exists");
            for r in &repeat {
                y += draw_row(&mut page.ops, r, x0, y, total, style);
            }
        }
        let page = pages.last_mut().expect("a page exists");
        y += draw_row(&mut page.ops, row, x0, y, total, style);
        has_body = true;
    }
}

fn decorate(
    page: &mut Page,
    doc: &Document,
    style: &PageStyle,
    number: usize,
    total: usize,
    header_h: f32,
) {
    let (m, w) = (style.margin, page.width);
    if let Some(texts) = &doc.header.layout {
        let mut ops = Vec::new();
        let fill = |t: &str| {
            let t = t.replace("{pages}", &total.to_string());
            t.replace("{page}", &number.to_string())
        };
        let aligns = [Align::Left, Align::Center, Align::Right];
        let across = (m, w - 2.0 * m);
        for (lines, align) in texts.top.iter().zip(aligns) {
            for (i, line) in lines.iter().enumerate() {
                let y = m + 10.0 + i as f32 * TOP_LINE;
                let font = if i == 0 { (11.0, true) } else { (9.0, false) };
                ops.push(text_at(&fill(line), across, y, align, font));
            }
        }
        if header_h > 0.0 {
            ops.push(rule(m, w - m, m + header_h - 6.0));
        }
        for (text, align) in texts.foot.iter().zip(aligns) {
            let y = page.height - m - 6.0;
            ops.push(text_at(&fill(text), across, y, align, (8.5, false)));
        }
        ops.append(&mut page.ops);
        page.ops = ops;
        return;
    }
    let mut ops = Vec::new();
    if header_h > 0.0 {
        let h = &doc.header;
        let mut y = m + 10.0;
        if h.show_production && !h.production.is_empty() {
            ops.push(Op::Text {
                x: m,
                y,
                text: h.production.clone(),
                size: 11.0,
                bold: true,
                italic: false,
                color: [0, 0, 0],
            });
            if !h.company.is_empty() {
                let tw = fonts::width(&h.production, 11.0, true, false);
                ops.push(Op::Text {
                    x: m + tw + 8.0,
                    y,
                    text: h.company.clone(),
                    size: 9.0,
                    bold: false,
                    italic: false,
                    color: [0x55, 0x55, 0x55],
                });
            }
        }
        if h.show_date && !h.printed.is_empty() {
            let tw = fonts::width(&h.printed, 9.0, false, false);
            ops.push(Op::Text {
                x: w - m - tw,
                y,
                text: h.printed.clone(),
                size: 9.0,
                bold: false,
                italic: false,
                color: [0x55, 0x55, 0x55],
            });
        }
        y += 18.0;
        if !doc.title.is_empty() {
            ops.push(Op::Text {
                x: m,
                y,
                text: doc.title.clone(),
                size: 14.0,
                bold: true,
                italic: false,
                color: [0, 0, 0],
            });
            if !doc.subtitle.is_empty() {
                let tw = fonts::width(&doc.title, 14.0, true, false);
                ops.push(Op::Text {
                    x: m + tw + 10.0,
                    y,
                    text: doc.subtitle.clone(),
                    size: 10.0,
                    bold: false,
                    italic: false,
                    color: [0x55, 0x55, 0x55],
                });
            }
        }
        ops.push(rule(m, w - m, m + header_h - 6.0));
    }
    let footer_y = page.height - m - 6.0;
    if doc.header.show_page_numbers {
        let text = format!("{number} / {total}");
        let tw = fonts::width(&text, 8.5, false, false);
        ops.push(Op::Text {
            x: w - m - tw,
            y: footer_y,
            text,
            size: 8.5,
            bold: false,
            italic: false,
            color: [0x55, 0x55, 0x55],
        });
    }
    ops.push(Op::Text {
        x: m,
        y: footer_y,
        text: "KScheduling".into(),
        size: 8.0,
        bold: false,
        italic: true,
        color: [0x88, 0x88, 0x88],
    });
    // Header and footer go under the body so a row never hides them.
    ops.append(&mut page.ops);
    page.ops = ops;
}

/// The height of a line of a header layout.
const TOP_LINE: f32 = 13.0;

fn rule(x1: f32, x2: f32, y: f32) -> Op {
    Op::Line {
        x1,
        y1: y,
        x2,
        y2: y,
        color: [0, 0, 0],
        width: 0.8,
        dotted: false,
    }
}

/// A line of text in the space from `x`, `w` wide. `font` is its size, and whether it is bold.
fn text_at(text: &str, (x, w): (f32, f32), y: f32, align: Align, font: (f32, bool)) -> Op {
    let (size, bold) = font;
    let text = fonts::truncate(text, w, size, bold, false);
    let wide = fonts::width(&text, size, bold, false);
    let x = match align {
        Align::Left => x,
        Align::Center => x + (w - wide) / 2.0,
        Align::Right => x + w - wide,
    };
    Op::Text {
        x,
        y,
        text,
        size,
        bold,
        italic: false,
        color: [0, 0, 0],
    }
}

fn cover_page(cover: &Cover, (width, height): (f32, f32), margin: f32) -> Page {
    let across = (margin, width - 2.0 * margin);
    let mut ops = Vec::new();
    let mut y = height * 0.3;
    let mut center = |text: &str, font: (f32, bool), step: f32| {
        // A long title takes more lines rather than be cut.
        for line in fonts::wrap(text, across.1, font.0, font.1, false) {
            ops.push(text_at(&line, across, y, Align::Center, font));
            y += step;
        }
    };
    center(&cover.title, (30.0, true), 36.0);
    if !cover.company.is_empty() {
        center(&cover.company, (13.0, false), 20.0);
    }
    center("", (9.0, false), 24.0);
    center(&cover.report, (18.0, true), 24.0);
    for line in &cover.about {
        center(line, (11.0, false), 16.0);
    }
    center("", (9.0, false), 30.0);
    let half = across.1 / 2.0;
    for (role, name) in &cover.people {
        let (left, right) = ((margin, half - 6.0), (margin + half + 6.0, half - 6.0));
        ops.push(text_at(role, left, y, Align::Right, (10.5, false)));
        ops.push(text_at(name, right, y, Align::Left, (10.5, true)));
        y += 17.0;
    }
    Page { width, height, ops }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> Vec<Row> {
        (0..n)
            .map(|i| Row::single(vec![Cell::new(format!("row {i}"), 1.0, 10.0)]))
            .collect()
    }

    fn doc(sections: Vec<Section>) -> Document {
        Document {
            title: "Test".into(),
            sections,
            ..Default::default()
        }
    }

    #[test]
    fn rows_flow_onto_new_pages_and_each_section_starts_a_page() {
        let one = Section {
            name: "A".into(),
            landscape: false,
            rows: rows(120),
        };
        let two = Section {
            name: "B".into(),
            landscape: true,
            rows: rows(3),
        };
        let pages = paginate(&doc(vec![one, two]), &PageStyle::default());
        assert!(pages.len() >= 4, "{}", pages.len());
        let last = pages.last().unwrap();
        assert!(last.width > last.height, "the second section is landscape");
        assert!(last.texts().contains(&"row 0"));
        assert!(pages[0].texts().contains(&"row 0") && !pages[0].texts().contains(&"row 119"));
        // Row text stays in order across pages.
        let all: Vec<&str> = pages
            .iter()
            .take(pages.len() - 1)
            .flat_map(|p| p.texts())
            .filter(|t| t.starts_with("row"))
            .collect();
        assert_eq!(all.len(), 120);
        assert_eq!(all[119], "row 119");
    }

    #[test]
    fn page_numbers_and_header_are_added() {
        let pages = paginate(
            &Document {
                title: "One-line Schedule".into(),
                header: crate::doc::HeaderInfo {
                    production: "My Film".into(),
                    printed: "2026-10-13".into(),
                    ..Default::default()
                },
                sections: vec![Section {
                    rows: rows(100),
                    ..Default::default()
                }],
                ..Default::default()
            },
            &PageStyle::default(),
        );
        let n = pages.len();
        assert!(n > 1);
        for (i, p) in pages.iter().enumerate() {
            let t = p.texts();
            assert!(
                t.contains(&"My Film")
                    && t.contains(&"One-line Schedule")
                    && t.contains(&"2026-10-13")
            );
            assert!(t.iter().any(|s| *s == format!("{} / {n}", i + 1)));
        }
    }

    #[test]
    fn page_breaks_header_repeat_and_keep_with_next() {
        let mut section = Section::default();
        section
            .rows
            .push(Row::single(vec![Cell::new("COLUMN", 1.0, 10.0).bold()]).kind(RowKind::Header));
        section.rows.extend(rows(5));
        section
            .rows
            .push(Row::single(vec![Cell::new("new page", 1.0, 10.0)]).page_break());
        let pages = paginate(&doc(vec![section]), &PageStyle::default());
        assert_eq!(pages.len(), 2);
        assert!(
            pages[1].texts().contains(&"COLUMN"),
            "headings repeat after a page break"
        );
        assert!(pages[1].texts().contains(&"new page") && !pages[0].texts().contains(&"new page"));

        // A heading kept with the next row moves with it.
        let mut s = Section::default();
        s.rows.extend(rows(52));
        s.rows
            .push(Row::single(vec![Cell::new("HEADING", 1.0, 10.0)]).keep_with_next());
        s.rows
            .push(Row::single(vec![Cell::new("tall", 1.0, 10.0).wrapped(); 1]));
        let pages = paginate(&doc(vec![s]), &PageStyle::default());
        for p in &pages {
            let t = p.texts();
            assert_eq!(
                t.contains(&"HEADING"),
                t.contains(&"tall"),
                "heading and its row share a page"
            );
        }
    }

    #[test]
    fn wrapped_cells_make_taller_rows_and_alignment_places_text() {
        let long = "word ".repeat(60);
        let tall = Row::single(vec![Cell::new(long, 1.0, 10.0).wrapped()]);
        let short = Row::single(vec![Cell::new("x", 1.0, 10.0)]);
        assert!(row_height(&tall, 500.0) > 2.0 * row_height(&short, 500.0));
        let pages = paginate(
            &doc(vec![Section {
                rows: vec![Row::single(vec![
                    Cell::new("L", 1.0, 10.0),
                    Cell::new("R", 1.0, 10.0).align(Align::Right),
                ])],
                ..Default::default()
            }]),
            &PageStyle::default(),
        );
        let xs: Vec<(&str, f32)> = pages[0]
            .ops
            .iter()
            .filter_map(|o| {
                if let Op::Text { text, x, .. } = o {
                    Some((text.as_str(), *x))
                } else {
                    None
                }
            })
            .collect();
        let l = xs.iter().find(|t| t.0 == "L").unwrap().1;
        let r = xs.iter().find(|t| t.0 == "R").unwrap().1;
        assert!(l < 100.0 && r > 500.0, "{l} {r}");
    }

    #[test]
    fn light_text_is_chosen_on_dark_fills() {
        let row = Row::single(vec![Cell::new("on black", 1.0, 10.0)]).with_fill([0, 0, 0]);
        let pages = paginate(
            &doc(vec![Section {
                rows: vec![row],
                ..Default::default()
            }]),
            &PageStyle::default(),
        );
        let colour = pages[0].ops.iter().find_map(|o| match o {
            Op::Text { text, color, .. } if text == "on black" => Some(*color),
            _ => None,
        });
        assert_eq!(colour, Some([255, 255, 255]));
    }
}

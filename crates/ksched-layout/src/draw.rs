//! The draw list: what a page or a strip looks like, as simple operations. The Board, the Strip
//! Designer, the report preview and the PDF all draw these, so what is designed is what prints.

use ksched_core::design::{Align, Lines, VAlign};

use crate::fonts;
use crate::{ResolvedCell, ResolvedStrip};

pub type Rgb = [u8; 3];

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Rgb,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Rgb,
        width: f32,
        dotted: bool,
    },
    /// `y` is the baseline.
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        bold: bool,
        italic: bool,
        color: Rgb,
    },
    /// A PNG or JPEG drawn in the box.
    Image {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        key: String,
        data: std::sync::Arc<Vec<u8>>,
    },
    /// A filled shape with a thin black edge (the conflict and red flag marks).
    Mark { points: Vec<(f32, f32)>, fill: Rgb },
}

/// Room at the left and right of a cell's text.
/// The height of a line of text, times its size.
const LINE_FACTOR: f32 = 1.2;
/// Where the baseline is in a line of text, times its size.
const BASELINE: f32 = 0.95;
/// The colour of the conflict mark.
const CONFLICT: Rgb = [0xF0, 0x8A, 0x3B];

/// Where one cell of a strip is, before scaling. A cell that a merged one leaves no room for has no
/// width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedCell {
    pub row: usize,
    pub col: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placement {
    pub cells: Vec<PlacedCell>,
    pub rows: Vec<f32>,
}

impl Placement {
    pub fn height(&self) -> f32 {
        self.rows.iter().sum()
    }
}

/// The left edge and width of the cells of every row. A cell merged with the rows below keeps its
/// place there, and the cells of those rows share what is left.
fn columns(rows: &[Vec<ResolvedCell>], width: f32) -> Vec<Vec<(f32, f32)>> {
    let mut out: Vec<Vec<(f32, f32)>> = Vec::with_capacity(rows.len());
    for (r, row) in rows.iter().enumerate() {
        let mut taken: Vec<(f32, f32)> = Vec::new();
        for (above, placed) in out.iter().enumerate() {
            for (cell, (x, w)) in rows[above].iter().zip(placed) {
                if *w > 0.0 && above + usize::from(cell.merge_down) >= r {
                    taken.push((*x, x + w));
                }
            }
        }
        taken.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut gaps: Vec<(f32, f32)> = Vec::new();
        let mut at = 0.0;
        for (a, b) in taken.into_iter().chain([(width, width)]) {
            if a - at > 0.5 {
                gaps.push((at, a));
            }
            at = b.max(at);
        }
        out.push(fill_gaps(row, &gaps));
    }
    out
}

/// Places a row of cells by weight in the gaps, one after the other. Cells do not straddle two gaps:
/// the nearest border between cells goes to the end of the gap.
fn fill_gaps(row: &[ResolvedCell], gaps: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let free: f32 = gaps.iter().map(|g| g.1 - g.0).sum();
    let weights: f32 = row.iter().map(|c| c.weight as f32).sum::<f32>().max(1.0);
    let mut borders = vec![0.0];
    for c in row {
        let last = borders[borders.len() - 1];
        borders.push(last + free * c.weight as f32 / weights);
    }
    let (mut end, mut from) = (0.0, 1);
    for gap in gaps.iter().take(gaps.len().saturating_sub(1)) {
        end += gap.1 - gap.0;
        let nearest = (from..row.len()).min_by(|a, b| {
            (borders[*a] - end)
                .abs()
                .total_cmp(&(borders[*b] - end).abs())
        });
        if let Some(k) = nearest {
            borders[k] = end;
            from = k + 1;
        }
    }
    borders
        .windows(2)
        .map(|b| {
            let mut start = 0.0;
            let mut best = (0.0, 0.0);
            for gap in gaps {
                let len = gap.1 - gap.0;
                let (a, z) = (b[0].max(start), b[1].min(start + len));
                if z - a > best.1 {
                    best = (gap.0 + a - start, z - a);
                }
                start += len;
            }
            best
        })
        .collect()
}

fn lines_of(cell: &ResolvedCell, inner: f32) -> Vec<String> {
    if cell.wrap {
        fonts::wrap(&cell.text, inner, cell.pt, cell.bold, cell.italic)
    } else {
        let one_line = cell.text.replace('\n', " ");
        vec![fonts::truncate(
            &one_line,
            inner,
            cell.pt,
            cell.bold,
            cell.italic,
        )]
    }
}

/// Places every cell of a strip `width` wide.
pub fn place(strip: &ResolvedStrip, width: f32) -> Placement {
    let columns = columns(&strip.rows, width);
    let need = |cell: &ResolvedCell, w: f32| {
        let lines = if cell.wrap && w > 2.0 * strip.pad_x {
            lines_of(cell, w - 2.0 * strip.pad_x).len()
        } else {
            1
        };
        lines as f32 * cell.pt * LINE_FACTOR + 2.0 * strip.pad
    };
    let last = strip.rows.len().saturating_sub(1);
    let mut rows: Vec<f32> = strip
        .rows
        .iter()
        .enumerate()
        .map(|(r, row)| {
            let tallest = row
                .iter()
                .zip(&columns[r])
                // A cell over several rows is seen to below.
                .filter(|(c, _)| c.merge_down == 0 || r == last)
                .map(|(c, (_, w))| need(c, *w))
                .fold(0.0, f32::max);
            let usual = strip.usual_pt * LINE_FACTOR + 2.0 * strip.pad;
            let tallest = if tallest == 0.0 { usual } else { tallest };
            tallest.max(strip.heights.get(r).copied().unwrap_or(0.0))
        })
        .collect();
    for (r, row) in strip.rows.iter().enumerate() {
        for (cell, (_, w)) in row.iter().zip(&columns[r]) {
            let end = (r + usize::from(cell.merge_down)).min(last);
            let missing = need(cell, *w) - rows[r..=end].iter().sum::<f32>();
            if *w > 0.0 && missing > 0.0 {
                rows[end] += missing;
            }
        }
    }
    let mut cells = Vec::new();
    let mut y = 0.0;
    for (r, row) in strip.rows.iter().enumerate() {
        for (c, (cell, (x, w))) in row.iter().zip(&columns[r]).enumerate() {
            let end = (r + usize::from(cell.merge_down)).min(last);
            cells.push(PlacedCell {
                row: r,
                col: c,
                x: *x,
                y,
                w: *w,
                h: rows[r..=end].iter().sum(),
            });
        }
        y += rows[r];
    }
    Placement { cells, rows }
}

fn mix(a: Rgb, b: Rgb, share: f32) -> Rgb {
    std::array::from_fn(|i| {
        (f32::from(a[i]) * share + f32::from(b[i]) * (1.0 - share)).round() as u8
    })
}

/// The height of a strip in a column `width` wide, at `scale`.
pub fn strip_height(strip: &ResolvedStrip, width: f32, scale: f32) -> f32 {
    place(strip, width / scale).height() * scale
}

/// Draws a strip with its top left corner at `x`, `y`; returns its height. `scale` is the size of the
/// text: 1.0 on the Board.
pub fn strip(
    ops: &mut Vec<Op>,
    strip: &ResolvedStrip,
    (x, y): (f32, f32),
    width: f32,
    scale: f32,
) -> f32 {
    let placement = place(strip, width / scale);
    let height = placement.height() * scale;
    ops.push(Op::Rect {
        x,
        y,
        w: width,
        h: height,
        fill: strip.fill,
    });
    let marks = strip.marks_width();
    let first_row = placement.rows.first().copied().unwrap_or(0.0);
    for at in &placement.cells {
        let cell = &strip.rows[at.row][at.col];
        // The marks have the top right corner to themselves.
        let at_corner = at.row == 0 && (at.x + at.w) * scale > width - 1.0;
        let w = at.w - if at_corner { marks } else { 0.0 };
        let inner = w - 2.0 * strip.pad_x;
        if inner < cell.pt * 0.5 || cell.text.is_empty() {
            continue;
        }
        let lines = lines_of(cell, inner);
        let text_h = lines.len() as f32 * cell.pt * LINE_FACTOR;
        let top = match cell.valign {
            VAlign::Top => strip.pad,
            VAlign::Middle => (at.h - text_h) / 2.0,
            VAlign::Bottom => at.h - strip.pad - text_h,
        };
        for (n, text) in lines.into_iter().enumerate() {
            if text.is_empty() {
                continue;
            }
            let free = inner - fonts::width(&text, cell.pt, cell.bold, cell.italic);
            let indent = match cell.align {
                Align::Left => 0.0,
                Align::Center => free / 2.0,
                Align::Right => free,
            };
            let baseline = at.y + top + (n as f32 * LINE_FACTOR + BASELINE) * cell.pt;
            ops.push(Op::Text {
                x: x + (at.x + strip.pad_x + indent) * scale,
                y: y + baseline * scale,
                text,
                size: cell.pt * scale,
                bold: cell.bold,
                italic: cell.italic,
                color: cell.color.unwrap_or(strip.ink),
            });
        }
    }
    draw_lines(ops, strip, &placement, (x, y), width, scale);
    draw_marks(ops, strip, (x + width, y), first_row * scale, scale);
    height
}

fn draw_lines(
    ops: &mut Vec<Op>,
    strip: &ResolvedStrip,
    placement: &Placement,
    (x, y): (f32, f32),
    width: f32,
    scale: f32,
) {
    let height = placement.height() * scale;
    let mut line = |x1: f32, y1: f32, x2: f32, y2: f32, share: f32, w: f32| {
        ops.push(Op::Line {
            x1,
            y1,
            x2,
            y2,
            color: mix(strip.ink, strip.fill, share),
            width: w * scale,
            dotted: strip.dotted,
        });
    };
    let (all, vertical) = (
        strip.lines == Lines::All,
        matches!(strip.lines, Lines::All | Lines::Vertical),
    );
    for at in placement.cells.iter().filter(|c| c.w > 0.0) {
        let (right, bottom) = ((at.x + at.w) * scale, (at.y + at.h) * scale);
        let (left, top) = (x + at.x * scale, y + at.y * scale);
        if vertical && right < width - 1.0 {
            line(x + right, top, x + right, y + bottom, 0.3, 0.8);
        }
        if all && bottom < height - 1.0 {
            line(left, y + bottom, x + right, y + bottom, 0.3, 0.8);
        }
    }
    // Between strips: stronger, and quieter on the dark ones.
    let share = if strip.ink[0] > 0x80 { 0.35 } else { 0.7 };
    if matches!(strip.lines, Lines::All | Lines::Horizontal) {
        line(x, y + height, x + width, y + height, share, 1.0);
    }
    if all {
        line(x, y, x + width, y, share, 1.0);
        line(x, y, x, y + height, share, 1.0);
        line(x + width, y, x + width, y + height, share, 1.0);
    }
}

/// The width a conflict or red flag mark takes.
const MARK_W: f32 = 18.0;

impl ResolvedStrip {
    fn marks_width(&self) -> f32 {
        let marks = usize::from(self.conflict) + usize::from(self.flag.is_some());
        marks as f32 * MARK_W
    }
}

/// The marks in the top right corner, `right` being its place: a triangle for a conflict, a disc in the
/// colour of the red flag.
fn draw_marks(
    ops: &mut Vec<Op>,
    strip: &ResolvedStrip,
    (right, y): (f32, f32),
    row_h: f32,
    scale: f32,
) {
    let mut x = right - (MARK_W / 2.0 + 2.0) * scale;
    let y = y + row_h.min(24.0 * scale) / 2.0;
    let r = 6.0 * scale;
    if strip.conflict {
        ops.push(Op::Mark {
            points: vec![(x - r, y - r), (x + r, y - r), (x, y + r)],
            fill: CONFLICT,
        });
        x -= MARK_W * scale;
    }
    if let Some(fill) = strip.flag {
        let points = (0..20)
            .map(|i| {
                let a = i as f32 / 20.0 * std::f32::consts::TAU;
                (x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        ops.push(Op::Mark { points, fill });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::design::{BarDesign, Cell, CellStyle, FieldKind};

    fn cell(text: &str, weight: u32, merge_down: u8) -> Cell {
        Cell {
            style: CellStyle {
                merge_down,
                ..Default::default()
            },
            ..Cell::new(FieldKind::CustomText(text.into()), weight)
        }
    }

    fn resolve(design: &BarDesign) -> ResolvedStrip {
        ResolvedStrip::with_texts(design, |c| match &c.field {
            FieldKind::CustomText(t) => t.clone(),
            _ => String::new(),
        })
    }

    fn rects(p: &Placement) -> Vec<(f32, f32, f32, f32)> {
        p.cells.iter().map(|c| (c.x, c.y, c.w, c.h)).collect()
    }

    #[test]
    fn cells_below_a_merged_one_share_what_it_leaves() {
        let design = BarDesign {
            rows: vec![
                vec![cell("66 B", 20, 1), cell("INT", 20, 0), cell("SET", 60, 0)],
                vec![cell("NIGHT", 1, 0), cell("SYNOPSIS", 3, 0)],
            ],
            ..Default::default()
        };
        let p = place(&resolve(&design), 1000.0);
        let h = p.rows[0];
        assert_eq!(p.rows, [h, h]);
        assert_eq!(
            rects(&p),
            [
                (0.0, 0.0, 200.0, 2.0 * h),
                (200.0, 0.0, 200.0, h),
                (400.0, 0.0, 600.0, h),
                (200.0, h, 200.0, h),
                (400.0, h, 600.0, h),
            ]
        );
    }

    #[test]
    fn a_merged_cell_in_the_middle_is_never_crossed() {
        let design = BarDesign {
            rows: vec![
                vec![cell("a", 40, 0), cell("mid", 20, 2), cell("b", 40, 0)],
                vec![cell("c", 45, 0), cell("d", 55, 0)],
                vec![cell("one", 1, 0)],
            ],
            ..Default::default()
        };
        let p = place(&resolve(&design), 100.0);
        let row = |r: usize| -> Vec<(f32, f32)> {
            let cells = p.cells.iter().filter(|c| c.row == r);
            cells.map(|c| (c.x, c.x + c.w)).collect()
        };
        assert_eq!(row(1), [(0.0, 40.0), (60.0, 100.0)]);
        assert_eq!(row(2), [(0.0, 40.0)], "one cell keeps to one side");
    }

    #[test]
    fn a_row_with_no_room_left_disappears_without_harm() {
        let design = BarDesign {
            rows: vec![vec![cell("all", 1, 3)], vec![cell("hidden", 1, 0)]],
            ..Default::default()
        };
        let strip = resolve(&design);
        assert_eq!(place(&strip, 500.0).cells[1].w, 0.0);
        let mut ops = Vec::new();
        super::strip(&mut ops, &strip, (0.0, 0.0), 500.0, 1.0);
        let texts = ops.iter().filter(|o| matches!(o, Op::Text { .. }));
        assert_eq!(texts.count(), 1);
    }

    #[test]
    fn scaling_height_shows_all_of_the_text() {
        let long = "word ".repeat(40);
        let mut design = BarDesign {
            rows: vec![
                vec![cell(&long, 1, 1), cell("x", 1, 0)],
                vec![cell("y", 1, 0)],
            ],
            ..Default::default()
        };
        let usual = strip_height(&resolve(&design), 400.0, 1.0);
        design.rows[0][0].style.scale_height = true;
        let strip = resolve(&design);
        assert!(strip_height(&strip, 400.0, 1.0) > 2.0 * usual);
        let mut ops = Vec::new();
        let height = super::strip(&mut ops, &strip, (0.0, 0.0), 400.0, 1.0);
        let mut words = 0;
        for op in &ops {
            if let Op::Text { text, y, .. } = op {
                words += text.matches("word").count();
                assert!(*y > 0.0 && *y < height);
            }
        }
        assert_eq!(words, 40);
        assert!(strip_height(&strip, 800.0, 1.0) < height, "less when wider");
    }

    #[test]
    fn a_row_is_as_tall_as_asked_but_never_too_low_for_its_text() {
        let mut design = BarDesign {
            rows: vec![vec![cell("a", 1, 0)]],
            ..Default::default()
        };
        let usual = place(&resolve(&design), 100.0).height();
        design.heights = vec![60];
        assert_eq!(place(&resolve(&design), 100.0).height(), 60.0);
        design.heights = vec![3];
        assert_eq!(place(&resolve(&design), 100.0).height(), usual);
    }

    #[test]
    fn lines_follow_the_design() {
        let mut design = BarDesign {
            rows: vec![
                vec![cell("a", 1, 0), cell("b", 1, 0)],
                vec![cell("c", 1, 0)],
            ],
            ..Default::default()
        };
        // Lines across and down.
        let mut count = |lines, dotted| {
            (design.lines, design.dotted) = (lines, dotted);
            let mut ops = Vec::new();
            super::strip(&mut ops, &resolve(&design), (0.0, 0.0), 100.0, 1.0);
            let mut n = (0, 0);
            for op in ops {
                if let Op::Line {
                    x1, x2, dotted: d, ..
                } = op
                {
                    assert_eq!(d, dotted);
                    if x1 == x2 { n.1 += 1 } else { n.0 += 1 }
                }
            }
            n
        };
        assert_eq!(count(Lines::None, false), (0, 0));
        assert_eq!(
            count(Lines::Horizontal, true),
            (1, 0),
            "only below the strip"
        );
        assert_eq!(count(Lines::Vertical, false), (0, 1));
        assert_eq!(
            count(Lines::All, true),
            (4, 3),
            "between cells, and all around"
        );
    }

    #[test]
    fn a_strip_at_another_scale_is_the_same_picture() {
        let design = BarDesign {
            rows: vec![
                vec![cell("66 B", 1, 1), cell("HOSPITAL", 4, 0)],
                vec![cell("D", 1, 0)],
            ],
            ..Default::default()
        };
        let mut strip = resolve(&design);
        (strip.conflict, strip.flag) = (true, Some([1, 2, 3]));
        let (mut board, mut page) = (Vec::new(), Vec::new());
        let h = super::strip(&mut board, &strip, (0.0, 0.0), 960.0, 1.0);
        let p = super::strip(&mut page, &strip, (0.0, 0.0), 720.0, 0.75);
        assert!((h * 0.75 - p).abs() < 0.01);
        assert_eq!(board.len(), page.len());
        for (a, b) in board.iter().zip(&page) {
            match (a, b) {
                (
                    Op::Text {
                        x, y, text, size, ..
                    },
                    Op::Text {
                        x: x2,
                        y: y2,
                        text: t2,
                        size: s2,
                        ..
                    },
                ) => {
                    assert_eq!(text, t2);
                    assert!((x * 0.75 - x2).abs() < 0.05 && (y * 0.75 - y2).abs() < 0.05);
                    assert!((size * 0.75 - s2).abs() < 0.01);
                }
                _ => assert_eq!(std::mem::discriminant(a), std::mem::discriminant(b)),
            }
        }
    }
}

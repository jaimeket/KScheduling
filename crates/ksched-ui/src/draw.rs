//! Paints a draw list (pages and strips) with egui, in the fonts the PDF uses.

use egui::{Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use ksched_layout::draw::{Op, Rgb};

use crate::fonts::print_family;
use crate::images::ImageCache;

pub fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Paints `ops` with their origin at `origin`, `scale` times their size. Pictures need a cache; without
/// one their place stays empty.
pub fn paint(
    painter: &Painter,
    origin: Pos2,
    scale: f32,
    ops: &[Op],
    mut pictures: Option<&mut ImageCache>,
) {
    let to = |x: f32, y: f32| origin + vec2(x * scale, y * scale);
    for op in ops {
        match op {
            Op::Rect { x, y, w, h, fill } => {
                let rect = Rect::from_min_size(to(*x, *y), vec2(w * scale, h * scale));
                painter.rect_filled(rect, 0.0, rgb(*fill));
            }
            Op::Line {
                x1,
                y1,
                x2,
                y2,
                color,
                width,
                dotted,
            } => {
                let stroke = Stroke::new((width * scale).max(0.5), rgb(*color));
                let ends = [to(*x1, *y1), to(*x2, *y2)];
                if *dotted {
                    painter.extend(Shape::dashed_line(&ends, stroke, 1.5, 2.5));
                } else {
                    painter.line_segment(ends, stroke);
                }
            }
            Op::Mark { points, fill } => {
                let points = points.iter().map(|(x, y)| to(*x, *y)).collect();
                let edge = Stroke::new(scale.min(1.0), Color32::BLACK);
                painter.add(Shape::convex_polygon(points, rgb(*fill), edge));
            }
            Op::Image {
                x,
                y,
                w,
                h,
                key,
                data,
            } => {
                let at = Rect::from_min_size(to(*x, *y), vec2(w * scale, h * scale));
                let texture = pictures
                    .as_mut()
                    .and_then(|cache| cache.texture(painter.ctx(), key, data));
                if let Some(tex) = texture {
                    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.image(tex.id(), at, whole, Color32::WHITE);
                } else {
                    let edge = Stroke::new(1.0, Color32::from_gray(160));
                    painter.rect_stroke(at, 0.0, edge, egui::StrokeKind::Inside);
                }
            }
            Op::Text {
                x,
                y,
                text,
                size,
                bold,
                italic,
                color,
            } => {
                let font = FontId::new(size * scale, print_family(*bold, *italic));
                let galley = painter.layout_no_wrap(text.clone(), font, rgb(*color));
                // The baseline of the text goes to `y`.
                let baseline = galley
                    .rows
                    .first()
                    .and_then(|r| r.glyphs.first().map(|g| r.pos.y + g.pos.y))
                    .unwrap_or_default();
                painter.galley(to(*x, *y) - vec2(0.0, baseline), galley, rgb(*color));
            }
        }
    }
}

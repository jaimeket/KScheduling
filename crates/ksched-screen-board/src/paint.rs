//! Painting of resolved strips, shared by the Board and the designer preview.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, vec2};
use ksched_core::design::Align;
use ksched_layout::{ResolvedStrip, text_color_for};

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Height of one layout row: its largest font plus padding.
pub fn row_height(cells: &[ksched_layout::ResolvedCell]) -> f32 {
    cells.iter().map(|c| c.size.points()).fold(12.0, f32::max) + 10.0
}

/// Draws the strip's colour and cells into `rect`.
pub fn strip(painter: &Painter, rect: Rect, strip: &ResolvedStrip) {
    painter.rect_filled(rect.shrink2(vec2(0.0, 0.5)), 0.0, rgb(strip.fill));
    let ink = rgb(text_color_for(strip.fill));
    let mut y = rect.top();
    // Thin, and never stronger than the text.
    let line = Stroke::new(1.0, ink.gamma_multiply(0.28));
    for cells in &strip.rows {
        let row_h = row_height(cells);
        let weights: f32 = cells.iter().map(|c| c.weight as f32).sum::<f32>().max(1.0);
        let mut x = rect.left();
        for cell in cells {
            let w = rect.width() * cell.weight as f32 / weights;
            let cell_rect = Rect::from_min_size(Pos2::new(x, y), vec2(w, row_h));
            let (anchor, px) = match cell.align {
                Align::Left => (Align2::LEFT_CENTER, cell_rect.left() + 6.0),
                Align::Center => (Align2::CENTER_CENTER, cell_rect.center().x),
                Align::Right => (Align2::RIGHT_CENTER, cell_rect.right() - 6.0),
            };
            painter.with_clip_rect(cell_rect.shrink(1.0)).text(
                Pos2::new(px, cell_rect.center().y),
                anchor,
                &cell.text,
                FontId::proportional(cell.size.points()),
                ink,
            );
            x += w;
            if x < rect.right() - 1.0 {
                painter.vline(x, y..=(y + row_h), line);
            }
        }
        y += row_h;
        if y < rect.bottom() - 2.0 {
            painter.hline(rect.x_range(), y, line);
        }
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, Color32::from_black_alpha(150)),
    );
}

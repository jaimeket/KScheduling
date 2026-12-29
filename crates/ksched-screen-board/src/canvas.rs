//! The setup table of the Strip Designer: the cells of a design at their real proportions. Fields are
//! dragged in, about and out; the borders between cells are dragged to size them.

use egui::{DragAndDrop, Rect, Sense, Stroke, pos2, vec2};
use ksched_core::Schedule;
use ksched_core::design::{BarDesign, Cell, FieldKind, Lines, MAX_ROWS};
use ksched_i18n::t;
use ksched_layout::draw::{Placement, place};
use ksched_layout::{ResolvedStrip, field_label};
use ksched_ui::{Icon, Tokens, widgets};

/// The table is a little larger than life, to have room for the names of the fields.
const SCALE: f32 = 1.35;
/// Room for the buttons that remove a row.
const SIDE: f32 = 26.0;
/// The place under the last row that makes a new one.
const NEW_ROW_H: f32 = 20.0;
/// The least width of a cell, on screen.
const MIN_W: f32 = 14.0;

/// What is being dragged.
#[derive(Clone, Debug, PartialEq)]
pub enum Carried {
    /// A field from the list.
    New(FieldKind),
    /// The cell at this row and place.
    Cell(usize, usize),
}

/// Where it would go: into a row, in front of the cell that has this place now.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Target {
    row: usize,
    at: usize,
}

/// Puts a field or a cell in its new place. Returns where the cell is then.
fn drop_into(design: &mut BarDesign, carried: &Carried, to: Target) -> Option<(usize, usize)> {
    let Target { row, mut at } = to;
    let cell = match carried {
        Carried::New(field) => new_cell(design, row, field),
        Carried::Cell(r, c) => {
            if *r == row && *c < at {
                at -= 1;
            }
            if design.rows.get(*r).is_none_or(|x| *c >= x.len()) {
                return None;
            }
            design.rows[*r].remove(*c)
        }
    };
    if row >= design.rows.len() {
        if design.rows.len() >= MAX_ROWS {
            return None;
        }
        design.rows.push(Vec::new());
    }
    let row = row.min(design.rows.len() - 1);
    let at = at.min(design.rows[row].len());
    design.rows[row].insert(at, cell);
    Some((row, at))
}

/// A new cell gets an average share of its row.
fn new_cell(design: &BarDesign, row: usize, field: &FieldKind) -> Cell {
    let weights = design.rows.get(row).filter(|r| !r.is_empty());
    let share = weights.map_or(20, |r| {
        r.iter().map(|c| c.weight).sum::<u32>() / r.len() as u32
    });
    Cell::new(field.clone(), share.max(1))
}

/// Adds a field after the selected cell, or at the end.
pub fn add(
    design: &mut BarDesign,
    selected: Option<(usize, usize)>,
    field: &FieldKind,
) -> (usize, usize) {
    if design.rows.is_empty() {
        design.rows.push(Vec::new());
    }
    let last = design.rows.len() - 1;
    let to = match selected.filter(|(r, c)| design.rows.get(*r).is_some_and(|x| *c < x.len())) {
        Some((row, c)) => Target { row, at: c + 1 },
        None => Target {
            row: last,
            at: design.rows[last].len(),
        },
    };
    drop_into(design, &Carried::New(field.clone()), to).unwrap_or((last, 0))
}

/// The place a pointer at `x`, `y` (in the units of the placement) points at.
fn target(design: &BarDesign, placement: &Placement, x: f32, y: f32) -> Option<Target> {
    let mut top = 0.0;
    for (row, h) in placement.rows.iter().enumerate() {
        if y < top + h {
            let cells = placement.cells.iter().filter(|c| c.row == row && c.w > 0.0);
            // In front of the first cell whose middle is to the right.
            let at = cells
                .filter(|c| c.x + c.w / 2.0 > x)
                .map(|c| c.col)
                .min()
                .unwrap_or(design.rows[row].len());
            return Some(Target { row, at });
        }
        top += h;
    }
    (design.rows.len() < MAX_ROWS).then_some(Target {
        row: design.rows.len(),
        at: 0,
    })
}

/// Shows the table and changes the design and the selected cell.
pub fn show(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    s: &Schedule,
    design: &mut BarDesign,
    selected: &mut Option<(usize, usize)>,
) {
    if design.rows.is_empty() {
        design.rows.push(Vec::new());
    }
    let width = (ui.available_width() - SIDE).max(200.0);
    // The names of the fields stand in for the texts.
    let mut plain = design.clone();
    plain.lines = Lines::All;
    let names = ResolvedStrip::with_texts(&plain, |cell| match &cell.field {
        FieldKind::CustomText(text) if !text.trim().is_empty() => format!("\u{201c}{text}\u{201d}"),
        field => field_label(field, s),
    });
    let placement = place(&names, width / SCALE);
    let height = placement.height() * SCALE;
    let can_grow = design.rows.len() < MAX_ROWS;
    let extra = if can_grow { NEW_ROW_H } else { 0.0 };
    let (area, _) = ui.allocate_exact_size(vec2(width + SIDE, height + extra), Sense::hover());
    let table = Rect::from_min_size(area.min, vec2(width, height));
    let painter = ui.painter().clone();
    painter.rect_filled(table, 0.0, tokens.field_bg);

    // The cells.
    for at in placement.cells.iter().filter(|c| c.w > 0.0) {
        let place = (at.row, at.col);
        let rect = Rect::from_min_size(
            table.min + vec2(at.x, at.y) * SCALE,
            vec2(at.w, at.h) * SCALE,
        );
        let id = ui.id().with(("cell", at.row, at.col));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        if resp.clicked() || resp.drag_started() {
            *selected = Some(place);
        }
        resp.dnd_set_drag_payload(Carried::Cell(at.row, at.col));
        let cell = &design.rows[at.row][at.col];
        let is_selected = *selected == Some(place);
        let fill = match () {
            _ if is_selected => tokens.row_selected,
            _ if resp.hovered() => tokens.hover,
            _ if cell.style.merge_down > 0 => tokens.band_bg,
            _ => tokens.field_bg,
        };
        painter.rect_filled(rect.shrink(1.0), 0.0, fill);
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, tokens.field_border),
            egui::StrokeKind::Middle,
        );
        let name = names.rows[at.row][at.col].text.clone();
        painter.with_clip_rect(rect.shrink(3.0)).text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            &name,
            egui::FontId::proportional(12.0),
            tokens.text,
        );
        if is_selected {
            painter.rect_stroke(
                rect.shrink(1.0),
                0.0,
                Stroke::new(2.0, tokens.accent_ink),
                egui::StrokeKind::Inside,
            );
        }
        let label = t!(
            "designer.cell",
            field = name,
            row = at.row + 1,
            place = at.col + 1
        );
        resp.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                true,
                is_selected,
                label.clone(),
            )
        });
    }

    columns(ui, tokens, design, &placement, table);
    rows(ui, tokens, design, &placement, table);

    // A button per row to take it away.
    let mut top = table.top();
    let mut remove = None;
    for (r, h) in placement.rows.iter().enumerate() {
        let side = pos2(table.right() + 4.0, top + h * SCALE / 2.0 - 10.0);
        let at = Rect::from_min_size(side, vec2(20.0, 20.0));
        let mut place = ui.new_child(egui::UiBuilder::new().id_salt(("row", r)).max_rect(at));
        let name = t!("designer.remove_this_row", row = r + 1);
        if placement.rows.len() > 1
            && widgets::icon_button(&mut place, Icon::Close, &name).clicked()
        {
            remove = Some(r);
        }
        top += h * SCALE;
    }
    if can_grow {
        let below = Rect::from_min_size(table.left_bottom(), vec2(width, NEW_ROW_H));
        painter.rect_stroke(
            below.shrink(2.0),
            0.0,
            Stroke::new(1.0, tokens.field_border.gamma_multiply(0.5)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            below.center(),
            egui::Align2::CENTER_CENTER,
            t!("designer.new_row_here"),
            egui::FontId::proportional(11.0),
            tokens.text_dim,
        );
    }

    drop_zone(ui, tokens, design, selected, &placement, area, table);
    if let Some(r) = remove {
        design.rows.remove(r);
        if r < design.heights.len() {
            design.heights.remove(r);
        }
        *selected = None;
    }
}

/// Follows what is being dragged, and takes it in when it is let go.
fn drop_zone(
    ui: &egui::Ui,
    tokens: &Tokens,
    design: &mut BarDesign,
    selected: &mut Option<(usize, usize)>,
    placement: &Placement,
    area: Rect,
    table: Rect,
) {
    let Some(carried) = DragAndDrop::payload::<Carried>(ui.ctx()) else {
        return;
    };
    let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else {
        return;
    };
    let over = area.expand(6.0).contains(pos).then(|| {
        let at = (pos - table.min) / SCALE;
        target(design, placement, at.x, at.y)
    });
    let released = ui.input(|i| i.pointer.any_released());
    if let Some(Some(to)) = over {
        ui.painter().add(mark(tokens, design, placement, table, to));
        if released && let Some(place) = drop_into(design, &carried, to) {
            *selected = Some(place);
        }
    } else if released
        && let Carried::Cell(r, c) = *carried
        && over.is_none()
    {
        // Dragged off the strip: gone.
        if design.rows.get(r).is_some_and(|row| c < row.len()) {
            design.rows[r].remove(c);
            *selected = None;
        }
    }
    if released {
        DragAndDrop::clear_payload(ui.ctx());
    }
}

/// The line that shows where a field would go.
fn mark(
    tokens: &Tokens,
    design: &BarDesign,
    placement: &Placement,
    table: Rect,
    to: Target,
) -> egui::Shape {
    let stroke = Stroke::new(3.0, tokens.accent_ink);
    let Some(h) = placement.rows.get(to.row) else {
        let y = table.bottom() + NEW_ROW_H / 2.0;
        return egui::Shape::hline(table.x_range(), y, stroke);
    };
    let top = table.top() + placement.rows[..to.row].iter().sum::<f32>() * SCALE;
    let cells = || {
        placement
            .cells
            .iter()
            .filter(|c| c.row == to.row && c.w > 0.0)
    };
    let x = if to.at < design.rows[to.row].len() {
        cells().find(|c| c.col == to.at).map(|c| c.x)
    } else {
        cells().next_back().map(|c| c.x + c.w)
    };
    let x = table.left() + x.unwrap_or(0.0) * SCALE;
    egui::Shape::vline(x, top..=top + h * SCALE, stroke)
}

/// The borders between cells of a row: dragging one gives width from one cell to the other.
fn columns(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    design: &mut BarDesign,
    placement: &Placement,
    table: Rect,
) {
    for pair in placement.cells.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        // Only cells that touch: something merged may stand between them.
        if a.row != b.row || a.w <= 0.0 || b.w <= 0.0 || (a.x + a.w - b.x).abs() > 0.5 {
            continue;
        }
        let x = table.left() + b.x * SCALE;
        let y = table.top() + a.y * SCALE;
        let handle = Rect::from_min_size(pos2(x - 4.0, y), vec2(8.0, a.h.min(b.h) * SCALE));
        let id = ui.id().with(("border", a.row, a.col));
        let resp = ui
            .interact(handle, id, Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if resp.hovered() || resp.dragged() {
            ui.painter()
                .vline(x, handle.y_range(), Stroke::new(3.0, tokens.accent_ink));
        }
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let (left, right) = (a.x * SCALE, (b.x + b.w) * SCALE);
            let to = (p.x - table.left()).clamp(left + MIN_W, (right - MIN_W).max(left + MIN_W));
            resize(&mut design.rows[a.row], a.col, (to - left) / (right - left));
        }
    }
}

/// Gives the cell at `at` this share of what it and the next one have together.
fn resize(row: &mut [Cell], at: usize, share: f32) {
    // In fine units, so that every pixel counts.
    let total: u32 = row.iter().map(|c| c.weight.max(1)).sum();
    if total < 1000 {
        for c in row.iter_mut() {
            c.weight = (c.weight.max(1) * 1000 + total / 2) / total;
        }
    }
    let both = row[at].weight + row[at + 1].weight;
    let first = (both as f32 * share.clamp(0.0, 1.0)).round() as u32;
    row[at].weight = first.clamp(1, both.saturating_sub(1).max(1));
    row[at + 1].weight = (both - row[at].weight.min(both)).max(1);
}

/// The borders under the rows: dragging one makes the row taller. No less than its text needs.
fn rows(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    design: &mut BarDesign,
    placement: &Placement,
    table: Rect,
) {
    let mut top = 0.0;
    for (r, h) in placement.rows.iter().enumerate() {
        let y = table.top() + (top + h) * SCALE;
        let handle = Rect::from_min_size(pos2(table.left(), y - 3.0), vec2(table.width(), 6.0));
        let resp = ui
            .interact(
                handle,
                ui.id().with(("row-border", r)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text(t!("designer.row_height_hint"));
        if resp.hovered() || resp.dragged() {
            ui.painter()
                .hline(table.x_range(), y, Stroke::new(3.0, tokens.accent_ink));
        }
        let new = match resp.interact_pointer_pos().filter(|_| resp.dragged()) {
            Some(p) => Some(((p.y - table.top()) / SCALE - top).clamp(0.0, 200.0) as u16),
            None => resp.double_clicked().then_some(0),
        };
        if let Some(new) = new {
            if design.heights.len() <= r {
                design.heights.resize(r + 1, 0);
            }
            design.heights[r] = new;
        }
        top += h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn design(rows: &[&[&str]]) -> BarDesign {
        let cell = |t: &&str| Cell::new(FieldKind::CustomText((*t).into()), 10);
        BarDesign {
            rows: rows.iter().map(|r| r.iter().map(cell).collect()).collect(),
            ..Default::default()
        }
    }

    fn texts(d: &BarDesign) -> Vec<String> {
        let text = |c: &Cell| match &c.field {
            FieldKind::CustomText(t) => t.clone(),
            other => format!("{other:?}"),
        };
        let row = |r: &Vec<Cell>| r.iter().map(text).collect::<Vec<_>>().join(" ");
        d.rows.iter().map(row).collect()
    }

    #[test]
    fn cells_move_within_a_row_to_another_and_to_a_new_one() {
        let mut d = design(&[&["a", "b", "c"], &["d"]]);
        let to = |row, at| Target { row, at };
        assert_eq!(
            drop_into(&mut d, &Carried::Cell(0, 0), to(0, 3)),
            Some((0, 2))
        );
        assert_eq!(texts(&d), ["b c a", "d"]);
        assert_eq!(
            drop_into(&mut d, &Carried::Cell(0, 1), to(1, 0)),
            Some((1, 0))
        );
        assert_eq!(texts(&d), ["b a", "c d"]);
        assert_eq!(
            drop_into(&mut d, &Carried::Cell(1, 1), to(2, 0)),
            Some((2, 0))
        );
        assert_eq!(texts(&d), ["b a", "c", "d"]);
        let new = Carried::New(FieldKind::Pages);
        drop_into(&mut d, &new, to(3, 0)).unwrap();
        assert_eq!(d.rows.len(), 4);
        let before = d.clone();
        assert_eq!(drop_into(&mut d, &new, to(4, 0)), None, "four rows at most");
        assert_eq!(d, before);
    }

    #[test]
    fn a_border_moves_width_between_its_two_cells_only() {
        let mut d = design(&[&["a", "b", "c", "d"]]);
        resize(&mut d.rows[0], 1, 0.75);
        let w: Vec<u32> = d.rows[0].iter().map(|c| c.weight).collect();
        assert_eq!(w, [250, 375, 125, 250]);
        resize(&mut d.rows[0], 1, 0.0);
        assert!(d.rows[0].iter().all(|c| c.weight >= 1));
    }
}

//! The rows the Board draws, with heights and offsets, so only the visible ones are laid out.

use std::collections::HashMap;

use ksched_core::design::{MAX_ROWS, StripLayout};
use ksched_core::{Banner, BannerId, BannerSize, Board, DayBreakId, Item, SheetId, SubBoard};
use ksched_engine::Calendar;

/// Which parts of the Board are shown (View menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewOptions {
    pub total_strips: bool,
    pub banners: bool,
    pub shoot_days: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        ViewOptions {
            total_strips: true,
            banners: true,
            shoot_days: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Strip(SheetId),
    Banner(BannerId),
    DayBreak(DayBreakId),
    /// The read-only Shoot Day strip above a Day Break. It moves with its Day Break.
    ShootDay(DayBreakId),
}

impl RowKind {
    /// The item this row stands for when selected or dragged.
    pub fn item(self) -> Item {
        match self {
            RowKind::Strip(id) => Item::Strip(id),
            RowKind::Banner(id) => Item::Banner(id),
            RowKind::DayBreak(id) | RowKind::ShootDay(id) => Item::DayBreak(id),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub kind: RowKind,
    pub offset: f32,
    pub height: f32,
}

pub const DAY_BREAK_H: f32 = 28.0;
pub const SHOOT_DAY_H: f32 = 28.0;
const BANNER_H: f32 = 30.0;
const THIN_BANNER_H: f32 = 16.0;
const MIN_STRIP_H: f32 = 26.0;

/// Height of a strip for `layout`: each layout row is as tall as its largest font plus padding.
pub fn strip_height(layout: &StripLayout) -> f32 {
    let total: f32 = layout
        .rows
        .iter()
        .take(MAX_ROWS)
        .map(|row| row.iter().map(|c| c.size.points()).fold(12.0, f32::max) + 10.0)
        .sum();
    total.max(MIN_STRIP_H)
}

pub fn banner_height(b: &Banner) -> f32 {
    match b.size {
        BannerSize::Standard => BANNER_H,
        BannerSize::Thin => THIN_BANNER_H,
    }
}

/// All rows of a Sub-Board in order, and their total height.
pub fn build_rows(
    board: &Board,
    sub: &SubBoard,
    layout: &StripLayout,
    view: &ViewOptions,
) -> (Vec<Row>, f32) {
    let strip_h = strip_height(layout);
    let mut rows = Vec::with_capacity(sub.items.len() + 8);
    let mut y = 0.0;
    let mut push = |kind, height: f32| {
        rows.push(Row {
            kind,
            offset: y,
            height,
        });
        y += height;
    };
    for item in &sub.items {
        match item {
            Item::Strip(id) => push(RowKind::Strip(*id), strip_h),
            Item::Banner(id) => {
                if view.banners {
                    let h = board.banner(*id).map_or(BANNER_H, banner_height);
                    push(RowKind::Banner(*id), h);
                }
            }
            Item::DayBreak(id) => {
                if view.shoot_days {
                    push(RowKind::ShootDay(*id), SHOOT_DAY_H);
                }
                push(RowKind::DayBreak(*id), DAY_BREAK_H);
            }
        }
    }
    (rows, y)
}

/// Index of the row containing vertical position `y`.
pub fn row_at(rows: &[Row], y: f32) -> Option<usize> {
    let after = rows.partition_point(|r| r.offset <= y);
    after
        .checked_sub(1)
        .filter(|i| y < rows[*i].offset + rows[*i].height)
}

/// Which day (index into `Calendar::days`) each strip is shot in.
pub fn day_index(calendar: &Calendar) -> HashMap<SheetId, usize> {
    let mut map = HashMap::new();
    for (i, day) in calendar.days.iter().enumerate() {
        for s in &day.strips {
            map.insert(*s, i);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::command::Command;
    use ksched_core::{BoardCommand, DayBreak, History, Schedule, Sheet};

    #[test]
    fn rows_have_offsets_and_hit_testing_finds_them() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        for _ in 0..3 {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                ..Default::default()
            }))
            .unwrap();
            h.execute(Command::Board(BoardCommand::MoveItem {
                board,
                item: Item::Strip(id),
                sub,
                index: 99,
            }))
            .unwrap();
        }
        let day = h.schedule_mut_for_ids().new_day_break_id();
        h.execute(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub,
            index: 2,
            day_break: DayBreak {
                id: day,
                label: String::new(),
            },
        }))
        .unwrap();
        let b = h.schedule().board(board).unwrap();
        let layout = h.schedule().layout(b.layout).unwrap();
        let (rows, total) = build_rows(
            b,
            b.sub_board(sub).unwrap(),
            layout,
            &ViewOptions::default(),
        );
        // strip, strip, shoot day, day break, strip
        assert_eq!(rows.len(), 5);
        assert!(
            matches!(rows[2].kind, RowKind::ShootDay(_))
                && matches!(rows[3].kind, RowKind::DayBreak(_))
        );
        assert_eq!(rows[2].kind.item(), rows[3].kind.item());
        let h0 = strip_height(layout);
        assert_eq!(rows[1].offset, h0);
        assert_eq!(total, 3.0 * h0 + SHOOT_DAY_H + DAY_BREAK_H);
        assert_eq!(row_at(&rows, 0.0), Some(0));
        assert_eq!(row_at(&rows, h0 + 1.0), Some(1));
        assert_eq!(row_at(&rows, total - 0.1), Some(4));
        assert_eq!(row_at(&rows, total + 1.0), None);

        let hidden = ViewOptions {
            shoot_days: false,
            ..Default::default()
        };
        let (rows, _) = build_rows(b, b.sub_board(sub).unwrap(), layout, &hidden);
        assert_eq!(rows.len(), 4);
    }
}

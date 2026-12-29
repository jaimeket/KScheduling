//! The rows the Board draws, with heights and offsets, so only the visible ones are laid out.

use std::collections::HashMap;

use ksched_core::design::{BarDesign, StripKind, StripLayout};
use ksched_core::{BannerId, Board, DayBreakId, Item, Schedule, SheetId, SubBoard};
use ksched_engine::Calendar;
use ksched_layout::draw::strip_height;
use ksched_layout::{Bar, ResolvedStrip, resolve_bar, resolve_strip};

/// Which parts of the Board are shown (View menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewOptions {
    pub banners: bool,
    pub shoot_days: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        ViewOptions {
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

/// What the rows are built from.
pub struct Source<'a> {
    pub schedule: &'a Schedule,
    pub board: &'a Board,
    pub sub: &'a SubBoard,
    pub layout: &'a StripLayout,
    pub calendar: &'a Calendar,
    /// The width the strips are drawn in: text that wraps needs it.
    pub width: f32,
    /// The banner being edited, and how tall its editor is.
    pub editing: Option<(BannerId, f32)>,
}

fn wraps(design: &BarDesign) -> bool {
    design.rows.iter().flatten().any(|c| c.style.scale_height)
}

/// All rows of a Sub-Board in order, and their total height.
pub fn build_rows(from: &Source, view: &ViewOptions) -> (Vec<Row>, f32) {
    let Source {
        schedule: s,
        board,
        sub,
        layout,
        calendar,
        width,
        editing,
    } = *from;
    let strip = layout.design(StripKind::Strip).unwrap_or_default();
    let usual = ResolvedStrip::usual_height(&strip);
    let wrapped = wraps(&strip);
    let day_of = day_index(calendar);
    let bar = |bar: Bar| strip_height(&resolve_bar(layout, &bar, s), width, 1.0);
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
            Item::Strip(id) => {
                let height = match s.sheet(*id) {
                    Some(sheet) if wrapped => {
                        let day = day_of.get(id).map(|i| &calendar.days[*i]);
                        strip_height(&resolve_strip(layout, sheet, s, day), width, 1.0)
                    }
                    _ => usual,
                };
                push(RowKind::Strip(*id), height);
            }
            Item::Banner(id) => {
                let Some(banner) = board.banner(*id).filter(|_| view.banners) else {
                    continue;
                };
                let segment = calendar.units.get(id);
                let height = match editing {
                    Some((edited, height)) if edited == *id => height,
                    _ => bar(Bar::Banner { banner, segment }),
                };
                push(RowKind::Banner(*id), height);
            }
            Item::DayBreak(id) => {
                let Some(day) = calendar.day_for_break(*id) else {
                    continue;
                };
                let label = board.day_break(*id).map_or("", |d| d.label.as_str());
                if view.shoot_days {
                    push(RowKind::ShootDay(*id), bar(Bar::ShootDay { day, label }));
                }
                push(RowKind::DayBreak(*id), bar(Bar::DayBreak { day, label }));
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
        let calendar = ksched_engine::shoot_calendar(h.schedule(), board, sub).unwrap();
        let source = Source {
            schedule: h.schedule(),
            board: b,
            sub: b.sub_board(sub).unwrap(),
            layout,
            calendar: &calendar,
            width: 900.0,
            editing: None,
        };
        let (rows, total) = build_rows(&source, &ViewOptions::default());
        // strip, strip, shoot day, day break, strip
        assert_eq!(rows.len(), 5);
        assert!(
            matches!(rows[2].kind, RowKind::ShootDay(_))
                && matches!(rows[3].kind, RowKind::DayBreak(_))
        );
        assert_eq!(rows[2].kind.item(), rows[3].kind.item());
        let h0 = ResolvedStrip::usual_height(&layout.design(StripKind::Strip).unwrap());
        assert_eq!(rows[1].offset, h0);
        assert!((total - 3.0 * h0 - rows[2].height - rows[3].height).abs() < 0.01);
        assert_eq!(row_at(&rows, 0.0), Some(0));
        assert_eq!(row_at(&rows, h0 + 1.0), Some(1));
        assert_eq!(row_at(&rows, total - 0.1), Some(4));
        assert_eq!(row_at(&rows, total + 1.0), None);

        let hidden = ViewOptions {
            shoot_days: false,
            ..Default::default()
        };
        let (rows, _) = build_rows(&source, &hidden);
        assert_eq!(rows.len(), 4);
    }
}

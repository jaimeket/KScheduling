//! Productions to test with. [`big_production`] builds a feature film or a series of any size,
//! deterministically, so timings are comparable from run to run.

pub mod dracula;
pub mod midnight_express;
pub mod sample;

use jiff::civil::date;
use ksched_core::command::Command;
use ksched_core::{
    BoardCommand, DayBreak, ElementId, History, Item, Schedule, Sheet, SheetId, SubBoard,
    SubBoardId, SubBoardSettings, ops,
};

/// A production's shape.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub scenes: usize,
    pub cast: usize,
    pub props: usize,
    /// Shooting units; scenes are split between them.
    pub units: usize,
    /// Episodes (1 for a feature). Scenes are spread over them in order.
    pub episodes: usize,
    /// Scenes per shooting day.
    pub per_day: usize,
}

impl Shape {
    /// A feature film of 600 scenes, one unit.
    pub const FEATURE: Shape = Shape {
        scenes: 600,
        cast: 60,
        props: 120,
        units: 1,
        episodes: 1,
        per_day: 4,
    };
    /// A series: 10 episodes of 60 scenes, two units.
    pub const SERIES: Shape = Shape {
        scenes: 600,
        cast: 40,
        props: 80,
        units: 2,
        episodes: 10,
        per_day: 4,
    };
}

pub struct Production {
    pub history: History,
    pub board: ksched_core::BoardId,
    pub units: Vec<SubBoardId>,
    pub sheets: Vec<SheetId>,
    pub cast: Vec<ElementId>,
}

/// A small deterministic pseudo-random sequence (no dependency).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

/// Builds a production of the given shape: scenes with 2-6 cast and 0-3 props, all scheduled
/// into the units (scenes in order, a day break every `per_day` strips), with start dates.
pub fn big_production(shape: Shape) -> Production {
    let mut h = History::new(Schedule::with_builtin_categories("Big production"));
    let board = h.schedule().boards()[0].id;
    let first = h.schedule().boards()[0].sub_boards[0].id;
    let mut units = vec![first];
    for n in 1..shape.units {
        let id = h.schedule_mut_for_ids().new_sub_board_id();
        h.execute(Command::Board(BoardCommand::InsertSubBoard {
            board,
            index: n,
            sub: SubBoard {
                id,
                name: format!("Unit {}", n + 1),
                ..Default::default()
            },
        }))
        .expect("a unit can be added");
        units.push(id);
    }
    let cats: Vec<_> = h.schedule().categories().map(|c| c.id).collect();
    let (cast_cat, prop_cat) = (cats[0], cats[6]);
    let add = |h: &mut History, cat, name: String| -> ElementId {
        let e = ops::new_element(h.schedule_mut_for_ids(), cat, &name, None).expect("element");
        let id = e.id;
        h.execute(Command::InsertElement(e))
            .expect("insert element");
        id
    };
    let cast: Vec<ElementId> = (0..shape.cast)
        .map(|i| add(&mut h, cast_cat, format!("CAST {i:03}")))
        .collect();
    let props: Vec<ElementId> = (0..shape.props)
        .map(|i| add(&mut h, prop_cat, format!("PROP {i:03}")))
        .collect();

    let mut rng = Lcg(42);
    let mut sheets = Vec::with_capacity(shape.scenes);
    let sets = [
        "KITCHEN", "ROOF", "STATION", "OFFICE", "GARDEN", "CAR", "BRIDGE", "CELLAR",
    ];
    let mut placed = vec![0usize; units.len()];
    for n in 0..shape.scenes {
        let unit = n * shape.units / shape.scenes.max(1);
        let sub = units[unit.min(units.len() - 1)];
        let mut elements: Vec<ElementId> = Vec::new();
        for _ in 0..2 + rng.next(5) {
            let e = cast[rng.next(cast.len())];
            if !elements.contains(&e) {
                elements.push(e);
            }
        }
        for _ in 0..rng.next(4) {
            if props.is_empty() {
                break;
            }
            let e = props[rng.next(props.len())];
            if !elements.contains(&e) {
                elements.push(e);
            }
        }
        let id = h.schedule_mut_for_ids().new_sheet_id();
        let episode = if shape.episodes > 1 {
            format!("EP{}", 1 + n * shape.episodes / shape.scenes)
        } else {
            String::new()
        };
        let sheet = Sheet {
            id,
            scene_number: (n + 1).to_string(),
            int_ext: if rng.next(2) == 0 {
                "INT".into()
            } else {
                "EXT".into()
            },
            time_of_day: if rng.next(3) == 0 {
                "NIGHT".into()
            } else {
                "DAY".into()
            },
            set: sets[rng.next(sets.len())].into(),
            pages: ksched_core::PageCount::from_eighths(2 + rng.next(14) as u32),
            description: format!("Synopsis of scene {}.", n + 1),
            episode,
            elements: elements.into_iter().map(Into::into).collect(),
            ..Default::default()
        };
        let last = h
            .schedule()
            .board(board)
            .and_then(|b| b.sub_board(sub))
            .and_then(|s| s.items.last().copied());
        let cmd = ops::add_sheet(h.schedule(), sheet, board, sub, last).expect("add sheet");
        h.execute(cmd).expect("insert sheet");
        sheets.push(id);
        let u = units.iter().position(|x| *x == sub).unwrap_or(0);
        placed[u] += 1;
        if placed[u] % shape.per_day.max(1) == 0 {
            let brk = h.schedule_mut_for_ids().new_day_break_id();
            let at = h
                .schedule()
                .board(board)
                .unwrap()
                .sub_board(sub)
                .unwrap()
                .items
                .len();
            h.execute(Command::Board(BoardCommand::InsertDayBreak {
                board,
                sub,
                index: at,
                day_break: DayBreak {
                    id: brk,
                    label: String::new(),
                },
            }))
            .expect("day break");
        }
    }
    for (i, sub) in units.iter().enumerate() {
        let start = date(2026, 10, 19)
            .checked_add(jiff::ToSpan::days(7 * i as i64))
            .unwrap_or(date(2026, 10, 19));
        h.execute(Command::Board(BoardCommand::SetSubBoardSettings {
            board,
            id: *sub,
            settings: SubBoardSettings {
                start_date: Some(start),
                ..Default::default()
            },
        }))
        .expect("settings");
    }
    Production {
        history: h,
        board,
        units,
        sheets,
        cast,
    }
}

/// The strips of a Sub-Board in order.
pub fn strips_of(p: &Production, sub: SubBoardId) -> Vec<SheetId> {
    p.history
        .schedule()
        .board(p.board)
        .and_then(|b| b.sub_board(sub))
        .map(|s| {
            s.items
                .iter()
                .filter_map(|i| {
                    if let Item::Strip(id) = i {
                        Some(*id)
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_feature_has_the_requested_shape_and_valid_boards() {
        let p = big_production(Shape::FEATURE);
        let s = p.history.schedule();
        assert_eq!(
            (s.sheets().count(), p.cast.len(), p.units.len()),
            (600, 60, 1)
        );
        assert_eq!(strips_of(&p, p.units[0]).len(), 600);
        s.check_invariants().unwrap();
        // Deterministic: the same shape gives the same document.
        let q = big_production(Shape::FEATURE);
        assert_eq!(p.history.schedule(), q.history.schedule());
    }

    #[test]
    fn the_series_splits_scenes_between_two_units_and_ten_episodes() {
        let p = big_production(Shape::SERIES);
        assert_eq!(p.units.len(), 2);
        assert_eq!(strips_of(&p, p.units[0]).len(), 300);
        assert_eq!(strips_of(&p, p.units[1]).len(), 300);
        let eps: std::collections::BTreeSet<_> = p
            .history
            .schedule()
            .sheets()
            .map(|s| s.episode.clone())
            .collect();
        assert_eq!(eps.len(), 10);
        p.history.schedule().check_invariants().unwrap();
    }
}

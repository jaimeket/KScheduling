//! The templates that come with the app: one for each kind of production.
//!
//! Each is an empty schedule with its own extra categories, strip, sort order and day length. The page
//! and time figures are common practice, and only the starting values of the dialogs.

use serde::{Deserialize, Serialize};

use crate::board::SubBoard;
use crate::design::{Align, Cell, FieldKind};
use crate::model::{Category, Schedule};
use crate::ops::SortKey;

/// What limits the length of a shooting day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DayLimit {
    PageEighths(u32),
    ShootMinutes(u32),
    ScreenSeconds(u32),
}

/// How this production usually sorts its strips and fills its days: where the dialogs start.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Planning {
    #[serde(default)]
    pub sort: Vec<SortKey>,
    #[serde(default)]
    pub day_limit: Option<DayLimit>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Production {
    Feature,
    Episodic,
    Commercial,
    Vertical,
    MultiCamera,
}

impl Production {
    pub const ALL: [Production; 5] = [
        Production::Feature,
        Production::Episodic,
        Production::Commercial,
        Production::Vertical,
        Production::MultiCamera,
    ];

    /// Its name on the command line, and in the locale files.
    pub fn key(self) -> &'static str {
        match self {
            Production::Feature => "feature",
            Production::Episodic => "episodic",
            Production::Commercial => "commercial",
            Production::Vertical => "vertical",
            Production::MultiCamera => "multi_camera",
        }
    }

    fn categories(self) -> &'static [&'static str] {
        match self {
            Production::Feature | Production::Episodic | Production::Vertical => &[],
            Production::Commercial => &[
                "Hero Product",
                "Client/Agency",
                "Prop Styling",
                "Camera Car",
            ],
            Production::MultiCamera => &["Audience", "Playback"],
        }
    }

    fn planning(self) -> Planning {
        let pages = |n: u32| DayLimit::PageEighths(n * 8);
        let (sort, limit) = match self {
            Production::Feature => (
                [SortKey::Location, SortKey::IntExt, SortKey::TimeOfDay],
                pages(4),
            ),
            Production::Episodic => (
                [SortKey::Location, SortKey::Set, SortKey::TimeOfDay],
                pages(7),
            ),
            // Shots have no pages: the time each needs fills the day.
            Production::Commercial => (
                [SortKey::Location, SortKey::Set, SortKey::SceneNumber],
                DayLimit::ShootMinutes(12 * 60),
            ),
            Production::Vertical => (
                [SortKey::Location, SortKey::Set, SortKey::ScriptDay],
                pages(12),
            ),
            Production::MultiCamera => (
                [SortKey::Episode, SortKey::SceneNumber, SortKey::Set],
                pages(12),
            ),
        };
        Planning {
            sort: sort.to_vec(),
            day_limit: Some(limit),
        }
    }
}

/// A new, empty schedule for a kind of production.
pub fn new_production(kind: Production, name: impl Into<String>) -> Schedule {
    let mut s = Schedule::with_builtin_categories(name);
    for name in kind.categories() {
        let id = s.new_category_id();
        let category = Category {
            id,
            name: (*name).into(),
            use_in_daily_quantity: true,
            ..Default::default()
        };
        s.categories.insert(id, category);
    }
    if let Some(row) = s.layouts.first_mut().and_then(|l| l.rows.first_mut()) {
        match kind {
            Production::Feature => {}
            Production::Episodic | Production::Vertical | Production::MultiCamera => {
                row.insert(0, Cell::new(FieldKind::Episode, 8));
            }
            Production::Commercial => {
                if let Some(pages) = row.iter_mut().find(|c| c.field == FieldKind::Pages) {
                    *pages = Cell {
                        align: Align::Right,
                        ..Cell::new(FieldKind::ShootTime, 12)
                    };
                }
            }
        }
    }
    if kind == Production::MultiCamera {
        let id = s.new_sub_board_id();
        if let Some(board) = s.boards.first_mut() {
            board.sub_boards[0].name = "Pre-Shoot".into();
            let tape = SubBoard {
                id,
                name: "Tape Night".into(),
                ..Default::default()
            };
            board.sub_boards.insert(1, tape);
        }
    }
    s.planning = kind.planning();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_is_a_valid_schedule_of_its_own() {
        let mut seen = Vec::new();
        for kind in Production::ALL {
            let s = new_production(kind, "Next");
            s.check_invariants().unwrap();
            assert_eq!((s.name(), s.sheets().count()), ("Next", 0));
            assert!(s.layouts().iter().all(|l| l.is_valid()));
            let json = serde_json::to_string(&s).unwrap();
            assert_eq!(serde_json::from_str::<Schedule>(&json).unwrap(), s);
            // The planning is setup, so a template of the user's own keeps it.
            assert_eq!(s.clone().into_template().planning(), s.planning());
            assert!(!seen.contains(&json), "{kind:?} is like another");
            seen.push(json);
        }
        let s = new_production(Production::Commercial, "Ad");
        assert!(s.categories().any(|c| c.name == "Hero Product"));
        assert_eq!(s.planning().day_limit, Some(DayLimit::ShootMinutes(720)));
    }
}

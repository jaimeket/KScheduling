//! Boards, Sub-Boards and what they hold (program.md §2).
//!
//! The sheet is the source of truth. A Board holds one *position* for every sheet, so each sheet
//! appears exactly once in every Board. Banners and Day Breaks belong to one Board.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::design::{Align, FontSize};
use crate::ids::{
    BannerId, BoardId, DayBreakId, ElementId, EventId, LayoutId, SheetId, SubBoardId,
};

/// One entry of a Sub-Board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Item {
    Strip(SheetId),
    Banner(BannerId),
    DayBreak(DayBreakId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BannerSize {
    #[default]
    Standard,
    /// Half height.
    Thin,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Banner {
    pub id: BannerId,
    pub text: String,
    pub size: BannerSize,
    /// Minutes added to the day's estimated time.
    #[serde(default)]
    pub duration_minutes: u32,
    /// A Unit Banner: the strips below it, down to the next one or the Day Break, are this unit's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<ElementId>,
    #[serde(default)]
    pub style: BannerStyle,
}

/// How a Banner looks. The defaults are the usual orange banner (teal for a Unit Banner).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BannerStyle {
    pub bold: bool,
    pub italic: bool,
    pub size: FontSize,
    pub align: Align,
    pub color: Option<[u8; 3]>,
}

impl Default for BannerStyle {
    fn default() -> Self {
        BannerStyle {
            bold: false,
            italic: false,
            size: FontSize::Default,
            align: Align::Center,
            color: None,
        }
    }
}

pub const BANNER_COLOR: [u8; 3] = [0xF2, 0xA6, 0x5A];
pub const UNIT_BANNER_COLOR: [u8; 3] = [0x5F, 0xB8, 0xAE];

impl Banner {
    pub fn is_unit(&self) -> bool {
        self.unit.is_some()
    }

    pub fn fill(&self) -> [u8; 3] {
        self.style.color.unwrap_or(if self.is_unit() {
            UNIT_BANNER_COLOR
        } else {
            BANNER_COLOR
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayBreak {
    pub id: DayBreakId,
    /// Custom text shown on the Shoot Day strip.
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    #[default]
    None,
    Travel,
    Fitting,
    Unavailable,
    Rehearsal,
    CameraTest,
}

impl EventKind {
    pub const ALL: [EventKind; 6] = [
        EventKind::None,
        EventKind::Travel,
        EventKind::Fitting,
        EventKind::Unavailable,
        EventKind::Rehearsal,
        EventKind::CameraTest,
    ];
}

/// A date range on the calendar for some elements. Events are not red flags and never cause
/// conflicts. Only Travel, Fitting, Unavailable and Rehearsal reach the Day-Out-of-Days.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub kind: EventKind,
    pub name: String,
    pub start: Date,
    pub end: Date,
    pub color: [u8; 3],
    pub elements: Vec<ElementId>,
}

/// Hold and drop rules for one element on one Sub-Board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoodRule {
    pub allow_hold: bool,
    /// Needs `allow_hold`.
    pub allow_drop: bool,
    /// Minimum calendar days between the drop and the pick-up.
    pub min_days: u32,
}

/// Dates for a Sub-Board. Ignored in the Boneyard.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubBoardSettings {
    pub start_date: Option<Date>,
    /// Working days, Monday first.
    pub working_week: [bool; 7],
    pub off_days: BTreeSet<Date>,
}

impl Default for SubBoardSettings {
    fn default() -> Self {
        SubBoardSettings {
            start_date: None,
            working_week: [true, true, true, true, true, false, false],
            off_days: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubBoard {
    pub id: SubBoardId,
    pub name: String,
    /// The Boneyard holds unscheduled strips. Each Board has exactly one.
    #[serde(default)]
    pub boneyard: bool,
    pub items: Vec<Item>,
    #[serde(default)]
    pub settings: SubBoardSettings,
    /// Calendar events of this Sub-Board.
    #[serde(default)]
    pub events: BTreeMap<EventId, Event>,
    /// Day-Out-of-Days rules per element on this Sub-Board. They override the defaults of the
    /// element and its category.
    #[serde(default)]
    pub dood_rules: BTreeMap<ElementId, DoodRule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub id: BoardId,
    pub name: String,
    pub sub_boards: Vec<SubBoard>,
    #[serde(default)]
    pub banners: BTreeMap<BannerId, Banner>,
    #[serde(default)]
    pub day_breaks: BTreeMap<DayBreakId, DayBreak>,
    pub layout: LayoutId,
}

impl Board {
    pub fn sub_board(&self, id: SubBoardId) -> Option<&SubBoard> {
        self.sub_boards.iter().find(|s| s.id == id)
    }

    pub fn boneyard(&self) -> Option<&SubBoard> {
        self.sub_boards.iter().find(|s| s.boneyard)
    }

    /// The Sub-Board holding `item`, and its index there.
    pub fn locate(&self, item: Item) -> Option<(SubBoardId, usize)> {
        self.sub_boards.iter().find_map(|s| {
            s.items
                .iter()
                .position(|i| *i == item)
                .map(|index| (s.id, index))
        })
    }

    pub fn banner(&self, id: BannerId) -> Option<&Banner> {
        self.banners.get(&id)
    }

    pub fn day_break(&self, id: DayBreakId) -> Option<&DayBreak> {
        self.day_breaks.get(&id)
    }
}

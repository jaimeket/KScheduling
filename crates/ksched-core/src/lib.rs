//! The document model (plan §3.2) and its command/undo framework (§3.5). No UI dependency.
//!
//! Every change to a [`Schedule`] goes through a [`Command`] run by a [`History`].

pub mod board;
pub mod board_cmds;
pub mod command;
pub mod design;
pub mod drag;
mod element_ops;
pub mod find;
pub mod header;
pub mod ids;
pub mod model;
pub mod ops;
pub mod templates;
pub mod values;

pub use board::{
    Banner, BannerSize, BannerStyle, Board, DayBreak, DoodRule, Event, EventKind, Item, SubBoard,
    SubBoardSettings,
};
pub use board_cmds::BoardCommand;
pub use command::{Command, History};
pub use drag::StripDrag;
pub use header::HeaderKey;
pub use ids::{
    BannerId, BoardId, CategoryId, DayBreakId, ElementId, EventId, LayoutId, RedFlagId,
    RedFlagTypeId, RevisionId, SheetId, SubBoardId,
};
pub use model::{
    Assignment, BUILTIN_CATEGORIES, Category, Element, ElementLink, ElementSort, EpisodeScope,
    HeaderLayout, Image, Labels, ProductionInfo, RedFlag, RedFlagType, SavedReport, Schedule,
    ScriptRevision, Sheet, SheetStatus,
};
pub use templates::{DayLimit, Planning, Production, new_production};
pub use values::{ClockTime, DateFormat, PageCount, ScreenTime, ValueError, WeekStart};

/// An image for tests and generators.
pub fn schedule_image(name: &str, ext: &str, data: Vec<u8>) -> Image {
    Image::new(name, ext, data)
}

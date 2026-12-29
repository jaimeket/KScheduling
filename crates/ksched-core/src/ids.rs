//! Typed IDs. Sheets reference elements by ID, never by name, so rename, merge and
//! move-to-category are safe.

use serde::{Deserialize, Serialize};

macro_rules! id_type {
    ($($(#[$doc:meta])* $name:ident),+) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u64);
    )+};
}

id_type!(
    /// A category of elements (Cast Members, Props, Set, ...).
    CategoryId,
    /// A breakdown element (one actor, one prop, one set).
    ElementId,
    /// A breakdown sheet (one scene).
    SheetId
);

id_type!(
    /// A Board: a set of arrangements (Sub-Boards) of the same strips.
    BoardId,
    /// One ordering of strips inside a Board (or its Boneyard).
    SubBoardId,
    /// A free-text separator on a Board.
    BannerId,
    /// The end of a shooting day on a Sub-Board.
    DayBreakId,
    /// A saved strip layout.
    LayoutId
);

id_type!(
    /// A calendar event (travel, fitting, rehearsal...) on a Sub-Board.
    EventId
);

id_type!(
    /// A red flag: an element unavailable on a date.
    RedFlagId,
    /// A kind of red flag (with a colour).
    RedFlagTypeId
);

id_type!(
    /// A revision of the script (Blue, Pink...).
    RevisionId
);

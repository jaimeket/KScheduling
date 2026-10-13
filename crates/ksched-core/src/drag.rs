//! What is being dragged between Board panes (plain data, so Boards and the Calendar can share it).

use crate::board::Item;
use crate::ids::{BoardId, SubBoardId};

/// Strips, banners or day breaks being dragged out of a Sub-Board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripDrag {
    pub board: BoardId,
    pub sub: SubBoardId,
    pub items: Vec<Item>,
}

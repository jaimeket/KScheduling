//! Commands on Boards, Sub-Boards, banners, day breaks, layouts and holidays. Each returns its
//! inverse, like every [`Command`].

use std::collections::BTreeSet;

use jiff::civil::Date;

use crate::board::{Banner, Board, DayBreak, DoodRule, Event, Item, SubBoard, SubBoardSettings};
use crate::command::{Command, CommandError};
use crate::design::{BarDesign, ColorRule, MAX_ROWS, StripLayout};
use crate::ids::{
    BannerId, BoardId, DayBreakId, ElementId, EventId, LayoutId, RedFlagId, RedFlagTypeId,
    SubBoardId,
};
use crate::model::{
    HeaderLayout, Image, Labels, RedFlag, RedFlagType, SavedReport, Schedule, ScriptRevision,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardCommand {
    InsertBoard {
        index: usize,
        board: Board,
    },
    RemoveBoard(BoardId),
    RenameBoard {
        id: BoardId,
        name: String,
    },
    MoveBoard {
        id: BoardId,
        to: usize,
    },
    SetBoardLayout {
        board: BoardId,
        layout: LayoutId,
    },
    /// The Sub-Board must be empty and not a Boneyard.
    InsertSubBoard {
        board: BoardId,
        index: usize,
        sub: SubBoard,
    },
    /// Its items go to the end of the Boneyard.
    RemoveSubBoard {
        board: BoardId,
        id: SubBoardId,
    },
    RenameSubBoard {
        board: BoardId,
        id: SubBoardId,
        name: String,
    },
    MoveSubBoard {
        board: BoardId,
        id: SubBoardId,
        to: usize,
    },
    SetSubBoardSettings {
        board: BoardId,
        id: SubBoardId,
        settings: SubBoardSettings,
    },
    /// Moves any item of the Board to `index` of `sub` (clamped), from wherever it is now.
    MoveItem {
        board: BoardId,
        item: Item,
        sub: SubBoardId,
        index: usize,
    },
    /// Reorders a Sub-Board: `items` must hold exactly the items it has now.
    SetItems {
        board: BoardId,
        sub: SubBoardId,
        items: Vec<Item>,
    },
    InsertBanner {
        board: BoardId,
        sub: SubBoardId,
        index: usize,
        banner: Banner,
    },
    RemoveBanner {
        board: BoardId,
        id: BannerId,
    },
    UpdateBanner {
        board: BoardId,
        banner: Banner,
    },
    InsertDayBreak {
        board: BoardId,
        sub: SubBoardId,
        index: usize,
        day_break: DayBreak,
    },
    RemoveDayBreak {
        board: BoardId,
        id: DayBreakId,
    },
    UpdateDayBreak {
        board: BoardId,
        day_break: DayBreak,
    },
    /// Calendar events: the date range must not end before it starts.
    InsertEvent {
        board: BoardId,
        sub: SubBoardId,
        event: Event,
    },
    RemoveEvent {
        board: BoardId,
        sub: SubBoardId,
        id: EventId,
    },
    UpdateEvent {
        board: BoardId,
        sub: SubBoardId,
        event: Event,
    },
    /// Sets or (with `None`) clears an element's Day-Out-of-Days rule on a Sub-Board.
    SetDoodRule {
        board: BoardId,
        sub: SubBoardId,
        element: ElementId,
        rule: Option<DoodRule>,
    },
    /// A red flag type. The built-in one cannot be renamed, and only its colour can change.
    InsertRedFlagType {
        index: usize,
        kind: RedFlagType,
    },
    /// Fails if flags still use it (use `ops::remove_red_flag_type`) or it is built in.
    RemoveRedFlagType(RedFlagTypeId),
    UpdateRedFlagType(RedFlagType),
    MoveRedFlagType {
        id: RedFlagTypeId,
        to: usize,
    },
    /// The element and the type must exist.
    InsertRedFlag(RedFlag),
    RemoveRedFlag(RedFlagId),
    UpdateRedFlag(RedFlag),
    /// Stores a picture (by hash). Adding the same picture again changes nothing.
    InsertImage(Image),
    /// Removes a picture nobody uses any more.
    RemoveImage(String),
    SetHolidays(BTreeSet<Date>),
    /// Company move days (`M` in the Day-Out-of-Days).
    SetMoveDays(BTreeSet<Date>),
    InsertLayout {
        index: usize,
        layout: StripLayout,
    },
    RemoveLayout(LayoutId),
    UpdateLayout(StripLayout),
    SetColorRules(Vec<ColorRule>),
    SetRevisions(Vec<ScriptRevision>),
    SetSavedReports(Vec<SavedReport>),
    SetHeaderLayouts(Vec<HeaderLayout>),
    SetLabels(Labels),
    /// How strips look on the Calendar; `None` for the usual look.
    SetCalendarStrip(Option<BarDesign>),
}

fn board_mut(s: &mut Schedule, id: BoardId) -> Result<&mut Board, CommandError> {
    s.boards
        .iter_mut()
        .find(|b| b.id == id)
        .ok_or(CommandError::NoBoard)
}

fn sub_mut(board: &mut Board, id: SubBoardId) -> Result<&mut SubBoard, CommandError> {
    board
        .sub_boards
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or(CommandError::NoSubBoard)
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn check_layout(l: &StripLayout) -> Result<(), CommandError> {
    if !l.is_valid() {
        return Err(CommandError::InvalidBoard);
    }
    Ok(())
}

/// A Unit Banner names an element of the Unit category.
fn check_unit(s: &Schedule, banner: &Banner) -> Result<(), CommandError> {
    match banner.unit {
        Some(id) if s.header_of(id) != Some(crate::header::HeaderKey::Unit) => {
            Err(CommandError::NoElement)
        }
        _ => Ok(()),
    }
}

/// Takes `item` out of wherever it is in `board`: `(sub, index)`.
fn take(board: &mut Board, item: Item) -> Result<(SubBoardId, usize), CommandError> {
    let (sub, index) = board.locate(item).ok_or(CommandError::NoItem)?;
    sub_mut(board, sub)?.items.remove(index);
    Ok((sub, index))
}

fn move_back(board: BoardId, item: Item, (sub, index): (SubBoardId, usize)) -> Command {
    Command::Board(BoardCommand::MoveItem {
        board,
        item,
        sub,
        index,
    })
}

impl BoardCommand {
    pub fn apply(self, s: &mut Schedule) -> Result<Command, CommandError> {
        use BoardCommand::*;
        let inverse = |c: BoardCommand| Command::Board(c);
        Ok(match self {
            InsertBoard { index, board } => {
                if s.boards
                    .iter()
                    .any(|b| b.id == board.id || same_name(&b.name, &board.name))
                {
                    return Err(CommandError::Duplicate);
                }
                s.check_board(&board)
                    .map_err(|_| CommandError::InvalidBoard)?;
                let id = board.id;
                s.boards.insert(index.min(s.boards.len()), board);
                inverse(RemoveBoard(id))
            }
            RemoveBoard(id) => {
                if s.boards.len() < 2 {
                    return Err(CommandError::LastBoard);
                }
                let index = s
                    .boards
                    .iter()
                    .position(|b| b.id == id)
                    .ok_or(CommandError::NoBoard)?;
                inverse(InsertBoard {
                    index,
                    board: s.boards.remove(index),
                })
            }
            RenameBoard { id, name } => {
                if name.trim().is_empty()
                    || s.boards
                        .iter()
                        .any(|b| b.id != id && same_name(&b.name, &name))
                {
                    return Err(CommandError::Duplicate);
                }
                let old = std::mem::replace(&mut board_mut(s, id)?.name, name);
                inverse(RenameBoard { id, name: old })
            }
            MoveBoard { id, to } => {
                let from = s
                    .boards
                    .iter()
                    .position(|b| b.id == id)
                    .ok_or(CommandError::NoBoard)?;
                let board = s.boards.remove(from);
                s.boards.insert(to.min(s.boards.len()), board);
                inverse(MoveBoard { id, to: from })
            }
            SetBoardLayout { board, layout } => {
                if s.layout(layout).is_none() {
                    return Err(CommandError::NoLayout);
                }
                let old = std::mem::replace(&mut board_mut(s, board)?.layout, layout);
                inverse(SetBoardLayout { board, layout: old })
            }
            InsertSubBoard { board, index, sub } => {
                let b = board_mut(s, board)?;
                if sub.boneyard
                    || !sub.items.is_empty()
                    || b.sub_boards
                        .iter()
                        .any(|x| x.id == sub.id || same_name(&x.name, &sub.name))
                {
                    return Err(CommandError::Duplicate);
                }
                let id = sub.id;
                b.sub_boards.insert(index.min(b.sub_boards.len()), sub);
                inverse(RemoveSubBoard { board, id })
            }
            RemoveSubBoard { board, id } => {
                let b = board_mut(s, board)?;
                let index = b
                    .sub_boards
                    .iter()
                    .position(|x| x.id == id)
                    .ok_or(CommandError::NoSubBoard)?;
                if b.sub_boards[index].boneyard {
                    return Err(CommandError::BoneyardFixed);
                }
                if b.sub_boards.iter().filter(|x| !x.boneyard).count() < 2 {
                    return Err(CommandError::LastSubBoard);
                }
                let mut sub = b.sub_boards.remove(index);
                let items = std::mem::take(&mut sub.items);
                let boneyard = b
                    .sub_boards
                    .iter_mut()
                    .find(|x| x.boneyard)
                    .ok_or(CommandError::NoSubBoard)?;
                boneyard.items.extend(items.iter().copied());
                // Undo: put the empty Sub-Board back, then each item at its old place.
                let mut undo = vec![inverse(InsertSubBoard { board, index, sub })];
                undo.extend(
                    items
                        .iter()
                        .enumerate()
                        .map(|(i, item)| move_back(board, *item, (id, i))),
                );
                Command::Compound(undo)
            }
            RenameSubBoard { board, id, name } => {
                let b = board_mut(s, board)?;
                if name.trim().is_empty()
                    || b.sub_boards
                        .iter()
                        .any(|x| x.id != id && same_name(&x.name, &name))
                {
                    return Err(CommandError::Duplicate);
                }
                let old = std::mem::replace(&mut sub_mut(b, id)?.name, name);
                inverse(RenameSubBoard {
                    board,
                    id,
                    name: old,
                })
            }
            MoveSubBoard { board, id, to } => {
                let b = board_mut(s, board)?;
                let from = b
                    .sub_boards
                    .iter()
                    .position(|x| x.id == id)
                    .ok_or(CommandError::NoSubBoard)?;
                let sub = b.sub_boards.remove(from);
                b.sub_boards.insert(to.min(b.sub_boards.len()), sub);
                inverse(MoveSubBoard {
                    board,
                    id,
                    to: from,
                })
            }
            SetSubBoardSettings {
                board,
                id,
                settings,
            } => {
                let sub = sub_mut(board_mut(s, board)?, id)?;
                let old = std::mem::replace(&mut sub.settings, settings);
                inverse(SetSubBoardSettings {
                    board,
                    id,
                    settings: old,
                })
            }
            MoveItem {
                board,
                item,
                sub,
                index,
            } => {
                let omitted = matches!(item, Item::Strip(id)
                    if s.sheet(id).is_some_and(crate::model::Sheet::is_omitted));
                let b = board_mut(s, board)?;
                let target = b.sub_board(sub).ok_or(CommandError::NoSubBoard)?;
                if omitted && !target.boneyard {
                    return Err(CommandError::Omitted);
                }
                let from = take(b, item)?;
                let target = sub_mut(b, sub)?;
                target.items.insert(index.min(target.items.len()), item);
                move_back(board, item, from)
            }
            SetItems { board, sub, items } => {
                let target = sub_mut(board_mut(s, board)?, sub)?;
                let (mut a, mut b) = (target.items.clone(), items.clone());
                a.sort();
                b.sort();
                if a != b {
                    return Err(CommandError::InvalidBoard);
                }
                let old = std::mem::replace(&mut target.items, items);
                inverse(SetItems {
                    board,
                    sub,
                    items: old,
                })
            }
            InsertBanner {
                board,
                sub,
                index,
                banner,
            } => {
                check_unit(s, &banner)?;
                let b = board_mut(s, board)?;
                if b.banners.contains_key(&banner.id) {
                    return Err(CommandError::Duplicate);
                }
                let (id, item) = (banner.id, Item::Banner(banner.id));
                let target = sub_mut(b, sub)?;
                target.items.insert(index.min(target.items.len()), item);
                b.banners.insert(id, banner);
                inverse(RemoveBanner { board, id })
            }
            RemoveBanner { board, id } => {
                let b = board_mut(s, board)?;
                let (sub, index) = take(b, Item::Banner(id))?;
                let banner = b.banners.remove(&id).ok_or(CommandError::NoItem)?;
                inverse(InsertBanner {
                    board,
                    sub,
                    index,
                    banner,
                })
            }
            UpdateBanner { board, banner } => {
                check_unit(s, &banner)?;
                let slot = board_mut(s, board)?
                    .banners
                    .get_mut(&banner.id)
                    .ok_or(CommandError::NoItem)?;
                inverse(UpdateBanner {
                    board,
                    banner: std::mem::replace(slot, banner),
                })
            }
            InsertDayBreak {
                board,
                sub,
                index,
                day_break,
            } => {
                let b = board_mut(s, board)?;
                if b.day_breaks.contains_key(&day_break.id) {
                    return Err(CommandError::Duplicate);
                }
                let (id, item) = (day_break.id, Item::DayBreak(day_break.id));
                let target = sub_mut(b, sub)?;
                target.items.insert(index.min(target.items.len()), item);
                b.day_breaks.insert(id, day_break);
                inverse(RemoveDayBreak { board, id })
            }
            RemoveDayBreak { board, id } => {
                let b = board_mut(s, board)?;
                let (sub, index) = take(b, Item::DayBreak(id))?;
                let day_break = b.day_breaks.remove(&id).ok_or(CommandError::NoItem)?;
                inverse(InsertDayBreak {
                    board,
                    sub,
                    index,
                    day_break,
                })
            }
            UpdateDayBreak { board, day_break } => {
                let slot = board_mut(s, board)?
                    .day_breaks
                    .get_mut(&day_break.id)
                    .ok_or(CommandError::NoItem)?;
                inverse(UpdateDayBreak {
                    board,
                    day_break: std::mem::replace(slot, day_break),
                })
            }
            InsertEvent { board, sub, event } => {
                let target = sub_mut(board_mut(s, board)?, sub)?;
                if event.end < event.start || target.events.contains_key(&event.id) {
                    return Err(CommandError::Duplicate);
                }
                let id = event.id;
                target.events.insert(id, event);
                inverse(RemoveEvent { board, sub, id })
            }
            RemoveEvent { board, sub, id } => {
                let target = sub_mut(board_mut(s, board)?, sub)?;
                let event = target.events.remove(&id).ok_or(CommandError::NoItem)?;
                inverse(InsertEvent { board, sub, event })
            }
            UpdateEvent { board, sub, event } => {
                if event.end < event.start {
                    return Err(CommandError::Duplicate);
                }
                let target = sub_mut(board_mut(s, board)?, sub)?;
                let slot = target
                    .events
                    .get_mut(&event.id)
                    .ok_or(CommandError::NoItem)?;
                inverse(UpdateEvent {
                    board,
                    sub,
                    event: std::mem::replace(slot, event),
                })
            }
            SetDoodRule {
                board,
                sub,
                element,
                rule,
            } => {
                let target = sub_mut(board_mut(s, board)?, sub)?;
                let old = match rule {
                    Some(r) => target.dood_rules.insert(element, r),
                    None => target.dood_rules.remove(&element),
                };
                inverse(SetDoodRule {
                    board,
                    sub,
                    element,
                    rule: old,
                })
            }
            SetMoveDays(days) => inverse(SetMoveDays(std::mem::replace(&mut s.move_days, days))),
            InsertRedFlagType { index, kind } => {
                if s.red_flag_types
                    .iter()
                    .any(|t| t.id == kind.id || same_name(&t.name, &kind.name))
                    || kind.builtin
                {
                    return Err(CommandError::Duplicate);
                }
                let id = kind.id;
                s.red_flag_types
                    .insert(index.min(s.red_flag_types.len()), kind);
                inverse(RemoveRedFlagType(id))
            }
            RemoveRedFlagType(id) => {
                let index = s
                    .red_flag_types
                    .iter()
                    .position(|t| t.id == id)
                    .ok_or(CommandError::NoItem)?;
                if s.red_flag_types[index].builtin {
                    return Err(CommandError::Builtin);
                }
                if s.red_flags.values().any(|f| f.kind == id) {
                    return Err(CommandError::CategoryNotEmpty);
                }
                inverse(InsertRedFlagType {
                    index,
                    kind: s.red_flag_types.remove(index),
                })
            }
            UpdateRedFlagType(kind) => {
                if s.red_flag_types
                    .iter()
                    .any(|t| t.id != kind.id && same_name(&t.name, &kind.name))
                    || kind.name.trim().is_empty()
                {
                    return Err(CommandError::Duplicate);
                }
                let slot = s
                    .red_flag_types
                    .iter_mut()
                    .find(|t| t.id == kind.id)
                    .ok_or(CommandError::NoItem)?;
                if slot.builtin && (!kind.builtin || slot.name != kind.name) {
                    return Err(CommandError::Builtin);
                }
                inverse(UpdateRedFlagType(std::mem::replace(slot, kind)))
            }
            MoveRedFlagType { id, to } => {
                let from = s
                    .red_flag_types
                    .iter()
                    .position(|t| t.id == id)
                    .ok_or(CommandError::NoItem)?;
                let kind = s.red_flag_types.remove(from);
                s.red_flag_types
                    .insert(to.min(s.red_flag_types.len()), kind);
                inverse(MoveRedFlagType { id, to: from })
            }
            InsertRedFlag(flag) => {
                if s.red_flags.contains_key(&flag.id) {
                    return Err(CommandError::Duplicate);
                }
                if !s.elements.contains_key(&flag.element) {
                    return Err(CommandError::NoElement);
                }
                if s.red_flag_type(flag.kind).is_none() {
                    return Err(CommandError::NoItem);
                }
                let id = flag.id;
                s.red_flags.insert(id, flag);
                inverse(RemoveRedFlag(id))
            }
            RemoveRedFlag(id) => inverse(InsertRedFlag(
                s.red_flags.remove(&id).ok_or(CommandError::NoItem)?,
            )),
            UpdateRedFlag(flag) => {
                if !s.elements.contains_key(&flag.element) {
                    return Err(CommandError::NoElement);
                }
                if s.red_flag_type(flag.kind).is_none() {
                    return Err(CommandError::NoItem);
                }
                let slot = s.red_flags.get_mut(&flag.id).ok_or(CommandError::NoItem)?;
                inverse(UpdateRedFlag(std::mem::replace(slot, flag)))
            }
            InsertImage(image) => {
                if s.images.contains_key(&image.hash) {
                    return Err(CommandError::Duplicate);
                }
                let hash = image.hash.clone();
                s.images.insert(hash.clone(), image);
                inverse(RemoveImage(hash))
            }
            RemoveImage(hash) => {
                if s.image_in_use(&hash) {
                    return Err(CommandError::CategoryNotEmpty);
                }
                inverse(InsertImage(
                    s.images.remove(&hash).ok_or(CommandError::NoItem)?,
                ))
            }
            SetHolidays(days) => inverse(SetHolidays(std::mem::replace(&mut s.holidays, days))),
            InsertLayout { index, layout } => {
                check_layout(&layout)?;
                if s.layout(layout.id).is_some() {
                    return Err(CommandError::Duplicate);
                }
                let id = layout.id;
                s.layouts.insert(index.min(s.layouts.len()), layout);
                inverse(RemoveLayout(id))
            }
            RemoveLayout(id) => {
                if s.boards.iter().any(|b| b.layout == id) || s.layouts.len() < 2 {
                    return Err(CommandError::LayoutInUse);
                }
                let index = s
                    .layouts
                    .iter()
                    .position(|l| l.id == id)
                    .ok_or(CommandError::NoLayout)?;
                inverse(InsertLayout {
                    index,
                    layout: s.layouts.remove(index),
                })
            }
            UpdateLayout(layout) => {
                check_layout(&layout)?;
                let slot = s
                    .layouts
                    .iter_mut()
                    .find(|l| l.id == layout.id)
                    .ok_or(CommandError::NoLayout)?;
                inverse(UpdateLayout(std::mem::replace(slot, layout)))
            }
            SetColorRules(rules) => {
                inverse(SetColorRules(std::mem::replace(&mut s.color_rules, rules)))
            }
            SetRevisions(v) => inverse(SetRevisions(std::mem::replace(&mut s.revisions, v))),
            SetSavedReports(v) => {
                inverse(SetSavedReports(std::mem::replace(&mut s.saved_reports, v)))
            }
            SetHeaderLayouts(v) => inverse(SetHeaderLayouts(std::mem::replace(
                &mut s.header_layouts,
                v,
            ))),
            SetLabels(v) => inverse(SetLabels(std::mem::replace(&mut s.labels, v))),
            SetCalendarStrip(v) => {
                if v.as_ref().is_some_and(|d| d.rows.len() > MAX_ROWS) {
                    return Err(CommandError::InvalidBoard);
                }
                inverse(SetCalendarStrip(std::mem::replace(
                    &mut s.calendar_strip,
                    v,
                )))
            }
        })
    }
}

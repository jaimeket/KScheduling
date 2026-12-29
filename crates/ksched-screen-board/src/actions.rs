//! What the Board does with a selection, as pure functions that build [`Command`]s. The UI
//! only picks the arguments.

use ksched_core::command::{Command, CommandError};
use ksched_core::{
    Banner, BannerId, BoardCommand, BoardId, DayBreak, DayBreakId, HeaderKey, History, Item,
    Schedule, Sheet, SheetId, SheetStatus, SubBoardId, ops,
};

/// What Copy holds, as it was then. A pasted strip gets a sheet of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copied {
    Strip(Box<Sheet>),
    Banner(Banner),
    DayBreak(DayBreak),
}

/// What Cut or Copy put on the clipboard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clipboard {
    pub cut: Vec<Item>,
    pub copied: Vec<Copied>,
}

impl Clipboard {
    pub fn is_empty(&self) -> bool {
        self.cut.is_empty() && self.copied.is_empty()
    }
}

/// The selection a click produced. `order` is the items as displayed.
pub fn click_selection(
    order: &[Item],
    current: &[Item],
    anchor: Option<Item>,
    clicked: Item,
    toggle: bool,
    range: bool,
) -> Vec<Item> {
    if range && let Some(anchor) = anchor {
        let (a, b) = (
            order.iter().position(|i| *i == anchor),
            order.iter().position(|i| *i == clicked),
        );
        if let (Some(a), Some(b)) = (a, b) {
            return order[a.min(b)..=a.max(b)].to_vec();
        }
    }
    if toggle {
        let mut next = current.to_vec();
        match next.iter().position(|i| *i == clicked) {
            Some(p) => {
                next.remove(p);
            }
            None => next.push(clicked),
        }
        return next;
    }
    vec![clicked]
}

/// `items` with `moving` taken out and put back before `before` (or at the end). The moved items
/// keep the order they had in `items`.
pub fn reorder(items: &[Item], moving: &[Item], before: Option<Item>) -> Vec<Item> {
    let in_order: Vec<Item> = items
        .iter()
        .filter(|i| moving.contains(i))
        .copied()
        .collect();
    let mut rest: Vec<Item> = items
        .iter()
        .filter(|i| !moving.contains(i))
        .copied()
        .collect();
    let at = before
        .and_then(|b| rest.iter().position(|i| *i == b))
        .unwrap_or(rest.len());
    for (n, item) in in_order.into_iter().enumerate() {
        rest.insert(at + n, item);
    }
    rest
}

/// Moves `moving` (already in `sub`) to before `before`: one `SetItems`.
pub fn drop_within(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    moving: &[Item],
    before: Option<Item>,
) -> Result<Command, CommandError> {
    let current = &s
        .board(board)
        .ok_or(CommandError::NoBoard)?
        .sub_board(sub)
        .ok_or(CommandError::NoSubBoard)?
        .items;
    Ok(Command::Board(BoardCommand::SetItems {
        board,
        sub,
        items: reorder(current, moving, before),
    }))
}

/// Cut and paste: the items go into `sub` after `after` (or at the top when `None` and
/// `at_end` is false, else at the end). Items from other Sub-Boards are brought over first.
pub fn paste_cut(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    clip: &[Item],
    after: Option<Item>,
) -> Result<Command, CommandError> {
    let b = s.board(board).ok_or(CommandError::NoBoard)?;
    let target = b.sub_board(sub).ok_or(CommandError::NoSubBoard)?;
    let mut commands = Vec::new();
    for item in clip {
        if !target.items.contains(item) && b.locate(*item).is_some() {
            commands.push(Command::Board(BoardCommand::MoveItem {
                board,
                item: *item,
                sub,
                index: usize::MAX,
            }));
        }
    }
    let mut current = target.items.clone();
    for c in &commands {
        if let Command::Board(BoardCommand::MoveItem { item, .. }) = c {
            current.push(*item);
        }
    }
    let rest: Vec<Item> = current
        .iter()
        .filter(|i| !clip.contains(i))
        .copied()
        .collect();
    let at = after
        .and_then(|a| rest.iter().position(|i| *i == a))
        .map_or(rest.len(), |p| p + 1);
    let mut items = rest;
    for (n, item) in clip.iter().filter(|i| current.contains(i)).enumerate() {
        items.insert(at + n, *item);
    }
    commands.push(Command::Board(BoardCommand::SetItems { board, sub, items }));
    Ok(Command::Compound(commands))
}

/// Paste of what Copy holds, below `after`: new strips (each with a new sheet), banners and day breaks,
/// and the command that adds them.
pub fn paste_copied(
    h: &mut History,
    board: BoardId,
    sub: SubBoardId,
    copied: &[Copied],
    after: Option<Item>,
) -> Result<(Vec<Item>, Command), CommandError> {
    let target = h
        .schedule()
        .board(board)
        .ok_or(CommandError::NoBoard)?
        .sub_board(sub)
        .ok_or(CommandError::NoSubBoard)?;
    let boneyard = target.boneyard;
    let start = index_at(&target.items, after, Side::Below);
    let mut commands = Vec::new();
    let mut new = Vec::new();
    for (n, c) in copied.iter().enumerate() {
        let index = start + n;
        let command = match c {
            Copied::Strip(sheet) => {
                let mut sheet = ops::copy_sheet(h.schedule_mut_for_ids(), sheet);
                if !boneyard {
                    // Pasting a scene that was cut from the script into a day puts it back in.
                    sheet.status = SheetStatus::Active;
                }
                let item = Item::Strip(sheet.id);
                commands.push(Command::InsertSheet(sheet));
                BoardCommand::MoveItem {
                    board,
                    item,
                    sub,
                    index,
                }
            }
            Copied::Banner(b) => BoardCommand::InsertBanner {
                board,
                sub,
                index,
                banner: Banner {
                    id: h.schedule_mut_for_ids().new_banner_id(),
                    ..b.clone()
                },
            },
            Copied::DayBreak(d) => BoardCommand::InsertDayBreak {
                board,
                sub,
                index,
                day_break: DayBreak {
                    id: h.schedule_mut_for_ids().new_day_break_id(),
                    ..d.clone()
                },
            },
        };
        new.push(match &command {
            BoardCommand::MoveItem { item, .. } => *item,
            BoardCommand::InsertBanner { banner, .. } => Item::Banner(banner.id),
            BoardCommand::InsertDayBreak { day_break, .. } => Item::DayBreak(day_break.id),
            _ => continue,
        });
        commands.push(Command::Board(command));
    }
    Ok((new, Command::Compound(commands)))
}

/// The selected items as they follow each other on the Board.
pub fn in_order(s: &Schedule, board: BoardId, sub: SubBoardId, items: &[Item]) -> Vec<Item> {
    let all = s.board(board).and_then(|b| b.sub_board(sub));
    all.map(|sb| {
        let picked = sb.items.iter().filter(|i| items.contains(i));
        picked.copied().collect()
    })
    .unwrap_or_default()
}

/// What Copy puts on the clipboard from a selection.
pub fn copy_items(s: &Schedule, board: BoardId, items: &[Item]) -> Vec<Copied> {
    let Some(b) = s.board(board) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|i| match i {
            Item::Banner(id) => b.banner(*id).cloned().map(Copied::Banner),
            Item::DayBreak(id) => b.day_break(*id).cloned().map(Copied::DayBreak),
            Item::Strip(id) => s.sheet(*id).map(|s| Copied::Strip(Box::new(s.clone()))),
        })
        .collect()
}

/// Deleting strips deletes their sheets from every Board; banners and day breaks only leave
/// this Board.
pub fn delete_items(board: BoardId, items: &[Item]) -> Command {
    Command::Compound(
        items
            .iter()
            .map(|i| match i {
                Item::Strip(id) => Command::RemoveSheet(*id),
                Item::Banner(id) => Command::Board(BoardCommand::RemoveBanner { board, id: *id }),
                Item::DayBreak(id) => {
                    Command::Board(BoardCommand::RemoveDayBreak { board, id: *id })
                }
            })
            .collect(),
    )
}

pub fn has_strips(items: &[Item]) -> bool {
    items.iter().any(|i| matches!(i, Item::Strip(_)))
}

/// Moves items to the end of another Sub-Board of the same Board.
pub fn move_to_sub(board: BoardId, sub: SubBoardId, items: &[Item]) -> Command {
    Command::Compound(
        items
            .iter()
            .map(|i| {
                Command::Board(BoardCommand::MoveItem {
                    board,
                    item: *i,
                    sub,
                    index: usize::MAX,
                })
            })
            .collect(),
    )
}

/// Which side of a strip something new goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
}

/// The index in `items` beside `at` (or the end).
fn index_at(items: &[Item], at: Option<Item>, side: Side) -> usize {
    let position = at.and_then(|a| items.iter().position(|i| *i == a));
    match (position, side) {
        (Some(p), Side::Above) => p,
        (Some(p), Side::Below) => p + 1,
        (None, _) => items.len(),
    }
}

/// Marks scenes as omitted, or brings them back (one undo step).
pub fn omit(s: &Schedule, strips: &[SheetId], omitted: bool) -> Result<Command, CommandError> {
    let each = strips.iter().map(|id| ops::set_omitted(s, *id, omitted));
    Ok(Command::Compound(each.collect::<Result<_, _>>()?))
}

/// The name a Unit Banner has until the user gives another: the first unit there is.
pub fn usual_unit(s: &Schedule, fallback: &str) -> String {
    s.header_category(HeaderKey::Unit)
        .and_then(|c| {
            ops::elements_in_order(s, c.id)
                .first()
                .map(|e| e.name.clone())
        })
        .unwrap_or_else(|| fallback.to_string())
}

/// A single Day Break beside `at`.
pub fn insert_day_break(
    h: &mut History,
    board: BoardId,
    sub: SubBoardId,
    at: Option<Item>,
    side: Side,
) -> Result<(DayBreakId, Command), CommandError> {
    let items = &h
        .schedule()
        .board(board)
        .ok_or(CommandError::NoBoard)?
        .sub_board(sub)
        .ok_or(CommandError::NoSubBoard)?
        .items;
    let index = index_at(items, at, side);
    let id = h.schedule_mut_for_ids().new_day_break_id();
    Ok((
        id,
        Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub,
            index,
            day_break: DayBreak {
                id,
                label: String::new(),
            },
        }),
    ))
}

/// A new banner beside `at`; a Unit Banner if it names a unit, which is added if there is none of that
/// name yet.
pub fn insert_banner(
    h: &mut History,
    board: BoardId,
    sub: SubBoardId,
    at: Option<Item>,
    side: Side,
    text: &str,
    unit: Option<&str>,
) -> Result<(BannerId, Command), CommandError> {
    let items = &h
        .schedule()
        .board(board)
        .ok_or(CommandError::NoBoard)?
        .sub_board(sub)
        .ok_or(CommandError::NoSubBoard)?
        .items;
    let index = index_at(items, at, side);
    let id = h.schedule_mut_for_ids().new_banner_id();
    let mut commands = Vec::new();
    let mut banner = Banner {
        id,
        text: text.to_string(),
        ..Default::default()
    };
    if let Some(name) = unit {
        let (unit, new) = ops::header_element(h.schedule_mut_for_ids(), HeaderKey::Unit, name)?;
        commands.extend(new);
        banner.unit = Some(unit);
    }
    commands.push(Command::Board(BoardCommand::InsertBanner {
        board,
        sub,
        index,
        banner,
    }));
    Ok((id, Command::Compound(commands)))
}

/// Merges the selected strips into the first one (in display order).
pub fn merge_strips(s: &Schedule, strips: &[SheetId]) -> Option<Command> {
    let (keep, rest) = strips.split_first()?;
    ops::merge_many_sheets(s, *keep, rest).ok()
}

/// Strips of the Sub-Board whose text contains `needle` (scene, set, location, synopsis,
/// comments or any element name), in board order.
pub fn find_matches(s: &Schedule, board: BoardId, sub: SubBoardId, needle: &str) -> Vec<Item> {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let Some(sb) = s.board(board).and_then(|b| b.sub_board(sub)) else {
        return Vec::new();
    };
    sb.items
        .iter()
        .filter(|item| {
            let Item::Strip(id) = item else { return false };
            let Some(sheet) = s.sheet(*id) else {
                return false;
            };
            let mut fields = vec![
                &sheet.scene_number,
                &sheet.set,
                &sheet.location,
                &sheet.description,
                &sheet.comments,
                &sheet.sequence,
                &sheet.unit,
            ];
            let names: Vec<&String> = sheet
                .element_ids()
                .filter_map(|e| s.element(e))
                .map(|e| &e.name)
                .collect();
            fields.extend(names);
            fields.iter().any(|f| f.to_lowercase().contains(&needle))
        })
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::Sheet;

    fn strips(h: &mut History, n: usize) -> (BoardId, SubBoardId, Vec<Item>) {
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let mut items = Vec::new();
        for i in 0..n {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let cmd = ops::add_sheet(
                h.schedule(),
                Sheet {
                    id,
                    scene_number: (i + 1).to_string(),
                    set: format!("SET {i}"),
                    ..Default::default()
                },
                board,
                sub,
                items.last().copied(),
            )
            .unwrap();
            h.execute(cmd).unwrap();
            items.push(Item::Strip(id));
        }
        (board, sub, items)
    }

    fn history() -> History {
        History::new(Schedule::with_builtin_categories("T"))
    }

    fn items_of(h: &History, board: BoardId, sub: SubBoardId) -> Vec<Item> {
        h.schedule()
            .board(board)
            .unwrap()
            .sub_board(sub)
            .unwrap()
            .items
            .clone()
    }

    #[test]
    fn clicks_select_toggle_and_range() {
        let order: Vec<Item> = (1..=5).map(|i| Item::Strip(SheetId(i))).collect();
        let one = click_selection(&order, &[], None, order[1], false, false);
        assert_eq!(one, [order[1]]);
        let two = click_selection(&order, &one, Some(order[1]), order[3], true, false);
        assert_eq!(two, [order[1], order[3]]);
        let off = click_selection(&order, &two, Some(order[3]), order[1], true, false);
        assert_eq!(off, [order[3]]);
        let range = click_selection(&order, &[order[1]], Some(order[1]), order[4], false, true);
        assert_eq!(range, order[1..=4]);
        let back = click_selection(&order, &[order[3]], Some(order[3]), order[0], false, true);
        assert_eq!(back, order[0..=3]);
    }

    #[test]
    fn reorder_moves_a_group_before_a_target_keeping_its_order() {
        let i: Vec<Item> = (1..=6).map(|n| Item::Strip(SheetId(n))).collect();
        assert_eq!(
            reorder(&i, &[i[0], i[1]], Some(i[4])),
            [i[2], i[3], i[0], i[1], i[4], i[5]]
        );
        assert_eq!(
            reorder(&i, &[i[5], i[3]], Some(i[0])),
            [i[3], i[5], i[0], i[1], i[2], i[4]]
        );
        assert_eq!(
            reorder(&i, &[i[0]], None),
            [i[1], i[2], i[3], i[4], i[5], i[0]]
        );
    }

    #[test]
    fn dropping_is_one_undo_step() {
        let mut h = history();
        let (board, sub, items) = strips(&mut h, 4);
        let before = h.schedule().clone();
        h.execute(drop_within(h.schedule(), board, sub, &[items[3]], Some(items[0])).unwrap())
            .unwrap();
        assert_eq!(
            items_of(&h, board, sub),
            [items[3], items[0], items[1], items[2]]
        );
        h.undo();
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn cut_paste_lands_below_the_target_and_across_sub_boards() {
        let mut h = history();
        let (board, sub, items) = strips(&mut h, 4);
        h.execute(paste_cut(h.schedule(), board, sub, &[items[0]], Some(items[2])).unwrap())
            .unwrap();
        assert_eq!(
            items_of(&h, board, sub),
            [items[1], items[2], items[0], items[3]]
        );

        // From the Boneyard into the main Sub-Board.
        let yard = h.schedule().board(board).unwrap().boneyard().unwrap().id;
        h.execute(move_to_sub(board, yard, &[items[1]])).unwrap();
        assert!(!items_of(&h, board, sub).contains(&items[1]));
        h.execute(paste_cut(h.schedule(), board, sub, &[items[1]], Some(items[3])).unwrap())
            .unwrap();
        assert_eq!(
            items_of(&h, board, sub),
            [items[2], items[0], items[3], items[1]]
        );
        h.schedule().check_invariants().unwrap();
    }

    #[test]
    fn copy_paste_makes_new_strips_banners_and_day_breaks() {
        let mut h = history();
        let (board, sub, items) = strips(&mut h, 2);
        let (banner, cmd) = insert_banner(
            &mut h,
            board,
            sub,
            Some(items[0]),
            Side::Below,
            "ACT 1",
            None,
        )
        .unwrap();
        h.execute(cmd).unwrap();
        let (_, cmd) =
            insert_day_break(&mut h, board, sub, Some(Item::Banner(banner)), Side::Below).unwrap();
        h.execute(cmd).unwrap();
        let selection = items_of(&h, board, sub);
        let copied = copy_items(h.schedule(), board, &selection);
        assert_eq!(copied.len(), 4);
        let (new, cmd) = paste_copied(&mut h, board, sub, &copied, Some(items[1])).unwrap();
        h.execute(cmd).unwrap();
        h.schedule().check_invariants().unwrap();
        assert_eq!(h.schedule().board(board).unwrap().banners.len(), 2);
        let all = items_of(&h, board, sub);
        assert_eq!((all.len(), &all[4..]), (8, new.as_slice()));
        assert_eq!(h.schedule().sheets().count(), 4);
        h.undo();
        assert_eq!(items_of(&h, board, sub), selection);
    }

    #[test]
    fn a_pasted_strip_does_without_what_was_deleted_meanwhile() {
        let mut h = history();
        let (board, sub, items) = strips(&mut h, 1);
        let cast = h.schedule().categories().next().unwrap().id;
        let ana = ops::new_element(h.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
        let Item::Strip(id) = items[0] else {
            panic!("a strip")
        };
        h.execute(Command::InsertElement(ana.clone())).unwrap();
        h.execute(Command::AttachElement {
            sheet: id,
            element: ana.id.into(),
            index: 0,
        })
        .unwrap();
        let copied = copy_items(h.schedule(), board, &items);
        h.execute(Command::RemoveElement(ana.id)).unwrap();
        h.execute(Command::RemoveSheet(id)).unwrap();
        let (new, cmd) = paste_copied(&mut h, board, sub, &copied, None).unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(items_of(&h, board, sub), new);
        assert!(h.schedule().sheets().next().unwrap().elements.is_empty());
        h.schedule().check_invariants().unwrap();
    }

    #[test]
    fn deleting_strips_removes_sheets_from_every_board() {
        let mut h = history();
        let (board, _, items) = strips(&mut h, 3);
        let second = ops::new_board(h.schedule_mut_for_ids(), "Unit 2").unwrap();
        h.execute(Command::Board(BoardCommand::InsertBoard {
            index: 1,
            board: second,
        }))
        .unwrap();
        assert!(has_strips(&items));
        h.execute(delete_items(board, &items[..2])).unwrap();
        assert_eq!(h.schedule().sheets().count(), 1);
        h.schedule().check_invariants().unwrap();
        assert!(
            h.schedule().boards().iter().all(|b| b
                .sub_boards
                .iter()
                .map(|s| s.items.len())
                .sum::<usize>()
                == 1)
        );
        h.undo();
        assert_eq!(h.schedule().sheets().count(), 3);
        h.schedule().check_invariants().unwrap();
    }

    #[test]
    fn merge_and_find() {
        let mut h = history();
        let (board, sub, items) = strips(&mut h, 3);
        let ids: Vec<SheetId> = items
            .iter()
            .filter_map(|i| {
                if let Item::Strip(s) = i {
                    Some(*s)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(find_matches(h.schedule(), board, sub, "set 1"), [items[1]]);
        assert_eq!(find_matches(h.schedule(), board, sub, "SET").len(), 3);
        assert!(find_matches(h.schedule(), board, sub, "  ").is_empty());
        h.execute(merge_strips(h.schedule(), &ids).unwrap())
            .unwrap();
        assert_eq!(h.schedule().sheets().count(), 1);
        assert_eq!(items_of(&h, board, sub), [items[0]]);
        h.schedule().check_invariants().unwrap();
    }
}

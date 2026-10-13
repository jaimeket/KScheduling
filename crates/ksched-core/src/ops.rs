//! Schedule-wide operations, built from [`Command`]s so each one is a single undo step.

use std::collections::BTreeSet;

use crate::board::{Banner, Board, DayBreak, Event, Item, SubBoard};
use crate::board_cmds::BoardCommand;
use crate::command::{Command, CommandError};
use crate::ids::{BoardId, CategoryId, ElementId, SheetId, SubBoardId};
use crate::model::{Element, Schedule, Sheet};

/// The next whole-number Board ID for a category: one more than the largest numeric ID in use.
pub fn next_board_number(s: &Schedule, category: CategoryId) -> u64 {
    s.elements()
        .filter(|e| e.category == category)
        .filter_map(|e| e.board_id.trim().parse::<u64>().ok())
        .max()
        .map_or(1, |n| n + 1)
}

/// A new element. In a category with Automatic Board ID the next number is assigned; a caller
/// adding several in one command passes `board_number` itself.
pub fn new_element(
    s: &mut Schedule,
    category: CategoryId,
    name: &str,
    board_number: Option<u64>,
) -> Result<Element, CommandError> {
    let cat = s.category(category).ok_or(CommandError::NoCategory)?;
    let board_id = match (cat.auto_board_id, board_number) {
        (false, _) => String::new(),
        (true, Some(n)) => n.to_string(),
        (true, None) => next_board_number(s, category).to_string(),
    };
    Ok(Element {
        id: s.new_element_id(),
        category,
        name: name.to_string(),
        board_id,
        ..Default::default()
    })
}

/// Deletes a user category together with its elements (they leave every sheet).
pub fn delete_category(s: &Schedule, id: CategoryId) -> Result<Command, CommandError> {
    let cat = s.category(id).ok_or(CommandError::NoCategory)?;
    if cat.builtin.is_some() {
        return Err(CommandError::Builtin);
    }
    let mut commands: Vec<Command> = s
        .elements()
        .filter(|e| e.category == id)
        .map(|e| Command::RemoveElement(e.id))
        .collect();
    commands.push(Command::RemoveCategory(id));
    Ok(Command::Compound(commands))
}

/// Merges `absorb` into `keep` everywhere: sheets that used `absorb` use `keep` at the same
/// position (or just lose it when they already have `keep`), then `absorb` is deleted.
pub fn merge_elements(
    s: &Schedule,
    keep: ElementId,
    absorb: ElementId,
) -> Result<Command, CommandError> {
    if keep == absorb {
        return Err(CommandError::Duplicate);
    }
    s.element(keep).ok_or(CommandError::NoElement)?;
    s.element(absorb).ok_or(CommandError::NoElement)?;
    let mut commands = Vec::new();
    for sheet in s.sheets() {
        let Some(index) = sheet.elements.iter().position(|e| *e == absorb) else {
            continue;
        };
        commands.push(Command::DetachElement {
            sheet: sheet.id,
            element: absorb,
        });
        if !sheet.elements.contains(&keep) {
            commands.push(Command::AttachElement {
                sheet: sheet.id,
                element: keep,
                index,
            });
        }
    }
    commands.push(Command::RemoveElement(absorb));
    Ok(Command::Compound(commands))
}

/// Merges sheet `absorb` into `keep`: elements are combined, pages added, synopses joined, and
/// `absorb` is deleted. `keep` keeps its own header fields.
pub fn merge_sheets(s: &Schedule, keep: SheetId, absorb: SheetId) -> Result<Command, CommandError> {
    merge_many_sheets(s, keep, &[absorb])
}

/// Merges several sheets into `keep`, in the order given (one undo step).
pub fn merge_many_sheets(
    s: &Schedule,
    keep: SheetId,
    absorb: &[SheetId],
) -> Result<Command, CommandError> {
    if absorb.is_empty() || absorb.contains(&keep) {
        return Err(CommandError::Duplicate);
    }
    let mut merged = s.sheet(keep).ok_or(CommandError::NoSheet)?.clone();
    for id in absorb {
        merge_into(&mut merged, s.sheet(*id).ok_or(CommandError::NoSheet)?);
    }
    let mut commands = vec![Command::UpdateSheet(merged)];
    commands.extend(absorb.iter().map(|id| Command::RemoveSheet(*id)));
    Ok(Command::Compound(commands))
}

fn merge_into(merged: &mut Sheet, other: &Sheet) {
    for e in &other.elements {
        if !merged.elements.contains(e) {
            merged.elements.push(*e);
        }
    }
    merged.pages = merged.pages + other.pages;
    merged.screen_time = match (merged.screen_time, other.screen_time) {
        (Some(a), Some(b)) => Some(crate::values::ScreenTime::from_seconds(
            a.seconds() + b.seconds(),
        )),
        (a, b) => a.or(b),
    };
    if !other.description.is_empty() {
        if !merged.description.is_empty() {
            merged.description.push('\n');
        }
        merged.description.push_str(&other.description);
    }
}

/// Renumbers the Board IDs of a category from `start`, in the order of `elements` (the caller's
/// sort order). Locked elements keep their ID, and their numbers are skipped.
pub fn renumber(
    s: &Schedule,
    category: CategoryId,
    elements: &[ElementId],
    start: u64,
) -> Result<Command, CommandError> {
    s.category(category).ok_or(CommandError::NoCategory)?;
    let locked: BTreeSet<String> = s
        .elements()
        .filter(|e| e.category == category && e.id_locked)
        .map(|e| e.board_id.clone())
        .collect();
    let mut next = start;
    let mut commands = Vec::new();
    for id in elements {
        let e = s
            .element(*id)
            .filter(|e| e.category == category)
            .ok_or(CommandError::NoElement)?;
        if e.id_locked {
            continue;
        }
        while locked.contains(&next.to_string()) {
            next += 1;
        }
        if e.board_id != next.to_string() {
            let mut updated = e.clone();
            updated.board_id = next.to_string();
            commands.push(Command::UpdateElement(updated));
        }
        next += 1;
    }
    Ok(Command::Compound(commands))
}

/// A new Board: one Sub-Board and the Boneyard, with every strip in the Boneyard (program.md §2).
pub fn new_board(s: &mut Schedule, name: &str) -> Result<Board, CommandError> {
    let layout = s
        .layouts()
        .first()
        .map(|l| l.id)
        .ok_or(CommandError::NoLayout)?;
    let strips: Vec<Item> = s.sheets().map(|x| Item::Strip(x.id)).collect();
    let sub = |id, name: &str, boneyard, items| SubBoard {
        id,
        name: name.to_string(),
        boneyard,
        items,
        settings: Default::default(),
        ..Default::default()
    };
    Ok(Board {
        id: s.new_board_id(),
        name: name.to_string(),
        sub_boards: vec![
            sub(s.new_sub_board_id(), "Sub-Board 1", false, Vec::new()),
            sub(s.new_sub_board_id(), "Boneyard", true, strips),
        ],
        banners: Default::default(),
        day_breaks: Default::default(),
        layout,
    })
}

/// A copy of a Board with fresh IDs for it, its Sub-Boards, banners and day breaks.
pub fn duplicate_board(
    s: &mut Schedule,
    source: BoardId,
    name: &str,
) -> Result<Board, CommandError> {
    let mut copy = s.board(source).ok_or(CommandError::NoBoard)?.clone();
    copy.id = s.new_board_id();
    copy.name = name.to_string();
    let mut banner_ids = std::collections::BTreeMap::new();
    let mut break_ids = std::collections::BTreeMap::new();
    for sub in &mut copy.sub_boards {
        sub.id = s.new_sub_board_id();
        sub.events = std::mem::take(&mut sub.events)
            .into_values()
            .map(|e| {
                let id = s.new_event_id();
                (id, Event { id, ..e })
            })
            .collect();
        for item in &mut sub.items {
            match item {
                Item::Banner(id) => {
                    *id = *banner_ids.entry(*id).or_insert_with(|| s.new_banner_id());
                }
                Item::DayBreak(id) => {
                    *id = *break_ids.entry(*id).or_insert_with(|| s.new_day_break_id());
                }
                Item::Strip(_) => {}
            }
        }
    }
    copy.banners = std::mem::take(&mut copy.banners)
        .into_iter()
        .filter_map(|(old, b)| {
            banner_ids
                .get(&old)
                .map(|new| (*new, Banner { id: *new, ..b }))
        })
        .collect();
    copy.day_breaks = std::mem::take(&mut copy.day_breaks)
        .into_iter()
        .filter_map(|(old, d)| {
            break_ids
                .get(&old)
                .map(|new| (*new, DayBreak { id: *new, ..d }))
        })
        .collect();
    Ok(copy)
}

/// Adds a sheet. It goes after `after` in `sub` of `board` (or at the top when `None`) and at
/// the end of the Boneyard of every other Board.
pub fn add_sheet(
    s: &Schedule,
    sheet: Sheet,
    board: BoardId,
    sub: SubBoardId,
    after: Option<Item>,
) -> Result<Command, CommandError> {
    let b = s.board(board).ok_or(CommandError::NoBoard)?;
    let target = b.sub_board(sub).ok_or(CommandError::NoSubBoard)?;
    let index = match after {
        Some(item) => target
            .items
            .iter()
            .position(|i| *i == item)
            .map_or(target.items.len(), |p| p + 1),
        None => 0,
    };
    let item = Item::Strip(sheet.id);
    Ok(Command::Compound(vec![
        Command::InsertSheet(sheet),
        Command::Board(BoardCommand::MoveItem {
            board,
            item,
            sub,
            index,
        }),
    ]))
}

/// The header fields strips can be sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    SceneNumber,
    IntExt,
    Set,
    TimeOfDay,
    Location,
    Unit,
    Sequence,
    Episode,
    ScriptDay,
}

impl SortKey {
    pub const ALL: [SortKey; 9] = [
        SortKey::SceneNumber,
        SortKey::IntExt,
        SortKey::Set,
        SortKey::TimeOfDay,
        SortKey::Location,
        SortKey::Unit,
        SortKey::Sequence,
        SortKey::Episode,
        SortKey::ScriptDay,
    ];

    fn value(self, s: &Sheet) -> &str {
        match self {
            SortKey::SceneNumber => &s.scene_number,
            SortKey::IntExt => &s.int_ext,
            SortKey::Set => &s.set,
            SortKey::TimeOfDay => &s.time_of_day,
            SortKey::Location => &s.location,
            SortKey::Unit => &s.unit,
            SortKey::Sequence => &s.sequence,
            SortKey::Episode => &s.episode,
            SortKey::ScriptDay => &s.script_day,
        }
    }
}

/// Alphanumeric order where digit runs compare as numbers (`EP9` before `EP10`), ignoring case.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.trim().chars() {
            let digit = c.is_ascii_digit();
            match out.last_mut() {
                Some((d, text)) if *d == digit => text.extend(c.to_lowercase()),
                _ => out.push((digit, c.to_lowercase().collect())),
            }
        }
        out
    }
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(&y) {
        let ord = if p.0 && q.0 {
            let (n, m) = (p.1.trim_start_matches('0'), q.1.trim_start_matches('0'));
            n.len().cmp(&m.len()).then_with(|| n.cmp(m))
        } else {
            p.1.cmp(&q.1)
        };
        if ord.is_ne() {
            return ord;
        }
    }
    x.len().cmp(&y.len())
}

/// Sorts a Sub-Board by up to three header fields: banners stay on top (in their order), day
/// breaks are removed, strips are sorted alphanumerically with empty values last.
pub fn sort_sub_board(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    keys: &[SortKey],
) -> Result<Command, CommandError> {
    let b = s.board(board).ok_or(CommandError::NoBoard)?;
    let target = b.sub_board(sub).ok_or(CommandError::NoSubBoard)?;
    let mut commands = Vec::new();
    let mut banners = Vec::new();
    let mut strips: Vec<(&Sheet, Item)> = Vec::new();
    for item in &target.items {
        match item {
            Item::Banner(_) => banners.push(*item),
            Item::DayBreak(id) => commands.push(Command::Board(BoardCommand::RemoveDayBreak {
                board,
                id: *id,
            })),
            Item::Strip(id) => {
                if let Some(sheet) = s.sheet(*id) {
                    strips.push((sheet, *item));
                }
            }
        }
    }
    strips.sort_by(|(a, _), (c, _)| {
        for key in keys.iter().take(3) {
            let (x, y) = (key.value(a).trim(), key.value(c).trim());
            let ord = match (x.is_empty(), y.is_empty()) {
                (true, true) => std::cmp::Ordering::Equal,
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                (false, false) => natural_cmp(x, y),
            };
            if ord.is_ne() {
                return ord;
            }
        }
        std::cmp::Ordering::Equal
    });
    let mut items = banners;
    items.extend(strips.into_iter().map(|(_, i)| i));
    commands.push(Command::Board(BoardCommand::SetItems { board, sub, items }));
    Ok(Command::Compound(commands))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::History;
    use crate::model::Sheet;

    fn setup() -> (History, CategoryId) {
        let h = History::new(Schedule::with_builtin_categories("T"));
        let cast = h.schedule().categories().next().unwrap().id;
        (h, cast)
    }

    fn add(h: &mut History, cat: CategoryId, name: &str) -> ElementId {
        let e = new_element(h.schedule_mut_for_ids(), cat, name, None).unwrap();
        let id = e.id;
        h.execute(Command::InsertElement(e)).unwrap();
        id
    }

    #[test]
    fn automatic_board_ids_count_up_only_where_enabled() {
        let (mut h, cast) = setup();
        let a = add(&mut h, cast, "ANA");
        let b = add(&mut h, cast, "BEN");
        assert_eq!(h.schedule().element(a).unwrap().board_id, "1");
        assert_eq!(h.schedule().element(b).unwrap().board_id, "2");
        let extras = h.schedule().categories().nth(1).unwrap().id;
        let x = add(&mut h, extras, "CROWD");
        assert_eq!(h.schedule().element(x).unwrap().board_id, "");
    }

    #[test]
    fn renumber_skips_locked_ids_and_undoes_in_one_step() {
        let (mut h, cast) = setup();
        let ids: Vec<_> = ["A", "B", "C"]
            .iter()
            .map(|n| add(&mut h, cast, n))
            .collect();
        let mut locked = h.schedule().element(ids[0]).unwrap().clone();
        locked.board_id = "2".into();
        locked.id_locked = true;
        h.execute(Command::UpdateElement(locked)).unwrap();
        let before = h.schedule().clone();
        let cmd = renumber(h.schedule(), cast, &ids, 1).unwrap();
        h.execute(cmd).unwrap();
        let id = |i: usize| h.schedule().element(ids[i]).unwrap().board_id.clone();
        assert_eq!((id(0), id(1), id(2)), ("2".into(), "1".into(), "3".into()));
        h.undo();
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn merging_elements_moves_usage_without_duplicates() {
        let (mut h, cast) = setup();
        let (keep, absorb) = (add(&mut h, cast, "ANA"), add(&mut h, cast, "ANNA"));
        for (n, els) in [("1", vec![absorb]), ("2", vec![keep, absorb])] {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                scene_number: n.into(),
                elements: els,
                ..Default::default()
            }))
            .unwrap();
        }
        let before = h.schedule().clone();
        h.execute(merge_elements(h.schedule(), keep, absorb).unwrap())
            .unwrap();
        let sheets: Vec<_> = h.schedule().sheets().collect();
        assert_eq!(sheets[0].elements, [keep]);
        assert_eq!(sheets[1].elements, [keep]);
        assert!(h.schedule().element(absorb).is_none());
        h.undo();
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn merging_sheets_combines_content() {
        let (mut h, cast) = setup();
        let (a, b) = (add(&mut h, cast, "A"), add(&mut h, cast, "B"));
        let mut ids = Vec::new();
        for (els, pages, text) in [(vec![a], 3, "one"), (vec![a, b], 5, "two")] {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                elements: els,
                pages: crate::PageCount::from_eighths(pages),
                description: text.into(),
                ..Default::default()
            }))
            .unwrap();
            ids.push(id);
        }
        h.execute(merge_sheets(h.schedule(), ids[0], ids[1]).unwrap())
            .unwrap();
        let merged = h.schedule().sheet(ids[0]).unwrap();
        assert_eq!(merged.elements, [a, b]);
        assert_eq!(merged.pages.eighths(), 8);
        assert_eq!(merged.description, "one\ntwo");
        assert!(h.schedule().sheet(ids[1]).is_none());
    }

    #[test]
    fn user_categories_can_be_deleted_with_their_elements_but_builtins_cannot() {
        let (mut h, cast) = setup();
        assert_eq!(
            delete_category(h.schedule(), cast),
            Err(CommandError::Builtin)
        );
        let cat = h.schedule_mut_for_ids().new_category_id();
        h.execute(Command::InsertCategory(crate::Category {
            id: cat,
            name: "Drones".into(),
            ..Default::default()
        }))
        .unwrap();
        let e = add(&mut h, cat, "DRONE 1");
        let sheet = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id: sheet,
            elements: vec![e],
            ..Default::default()
        }))
        .unwrap();
        let before = h.schedule().clone();
        h.execute(delete_category(h.schedule(), cat).unwrap())
            .unwrap();
        assert!(h.schedule().category(cat).is_none());
        assert!(h.schedule().sheet(sheet).unwrap().elements.is_empty());
        h.undo();
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn natural_order_puts_ep9_before_ep10() {
        use std::cmp::Ordering::*;
        assert_eq!(natural_cmp("EP9", "EP10"), Less);
        assert_eq!(natural_cmp("ep2", "EP2"), Equal);
        assert_eq!(natural_cmp("12A", "12B"), Less);
        assert_eq!(natural_cmp("3", "12"), Less);
        assert_eq!(natural_cmp("007", "7"), Equal);
    }

    fn board_ids(h: &History) -> (BoardId, SubBoardId, SubBoardId) {
        let b = &h.schedule().boards()[0];
        (b.id, b.sub_boards[0].id, b.boneyard().unwrap().id)
    }

    #[test]
    fn new_sheets_land_in_the_boneyards_and_deleting_cascades() {
        let (mut h, _) = setup();
        let (board, main, yard) = board_ids(&h);
        let second = new_board(h.schedule_mut_for_ids(), "Unit 2").unwrap();
        h.execute(Command::Board(BoardCommand::InsertBoard {
            index: 1,
            board: second,
        }))
        .unwrap();
        let id = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id,
            ..Default::default()
        }))
        .unwrap();
        h.schedule().check_invariants().unwrap();
        assert_eq!(
            h.schedule().board(board).unwrap().locate(Item::Strip(id)),
            Some((yard, 0))
        );
        let unit2 = h.schedule().boards()[1].clone();
        assert_eq!(
            unit2.locate(Item::Strip(id)).map(|l| l.0),
            Some(unit2.boneyard().unwrap().id)
        );

        // Move into the main sub-board of board 1, then delete and undo: position is restored.
        h.execute(Command::Board(BoardCommand::MoveItem {
            board,
            item: Item::Strip(id),
            sub: main,
            index: 0,
        }))
        .unwrap();
        let before = h.schedule().clone();
        h.execute(Command::RemoveSheet(id)).unwrap();
        h.schedule().check_invariants().unwrap();
        assert!(
            h.schedule()
                .boards()
                .iter()
                .all(|b| b.locate(Item::Strip(id)).is_none())
        );
        h.undo();
        assert_eq!(h.schedule(), &before);
        h.schedule().check_invariants().unwrap();
    }

    #[test]
    fn add_sheet_goes_after_the_selected_strip() {
        let (mut h, _) = setup();
        let (board, main, _) = board_ids(&h);
        let mut ids = Vec::new();
        for _ in 0..2 {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            let cmd = add_sheet(
                h.schedule(),
                Sheet {
                    id,
                    ..Default::default()
                },
                board,
                main,
                ids.last().map(|i| Item::Strip(*i)),
            )
            .unwrap();
            h.execute(cmd).unwrap();
            ids.push(id);
        }
        let mid = h.schedule_mut_for_ids().new_sheet_id();
        let cmd = add_sheet(
            h.schedule(),
            Sheet {
                id: mid,
                ..Default::default()
            },
            board,
            main,
            Some(Item::Strip(ids[0])),
        )
        .unwrap();
        h.execute(cmd).unwrap();
        let items = &h
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(main)
            .unwrap()
            .items;
        assert_eq!(
            items,
            &[Item::Strip(ids[0]), Item::Strip(mid), Item::Strip(ids[1])]
        );
        h.undo();
        h.schedule().check_invariants().unwrap();
        assert_eq!(h.schedule().sheets().count(), 2);
    }

    #[test]
    fn removing_a_sub_board_moves_its_items_to_the_boneyard_and_undo_restores() {
        let (mut h, _) = setup();
        let (board, main, yard) = board_ids(&h);
        let extra = h.schedule_mut_for_ids().new_sub_board_id();
        h.execute(Command::Board(BoardCommand::InsertSubBoard {
            board,
            index: 1,
            sub: SubBoard {
                id: extra,
                name: "Extra".into(),
                boneyard: false,
                items: vec![],
                settings: Default::default(),
                ..Default::default()
            },
        }))
        .unwrap();
        let ids: Vec<_> = (0..3)
            .map(|_| {
                let id = h.schedule_mut_for_ids().new_sheet_id();
                h.execute(Command::InsertSheet(Sheet {
                    id,
                    ..Default::default()
                }))
                .unwrap();
                h.execute(Command::Board(BoardCommand::MoveItem {
                    board,
                    item: Item::Strip(id),
                    sub: extra,
                    index: 99,
                }))
                .unwrap();
                id
            })
            .collect();
        let before = h.schedule().clone();
        h.execute(Command::Board(BoardCommand::RemoveSubBoard {
            board,
            id: extra,
        }))
        .unwrap();
        h.schedule().check_invariants().unwrap();
        let yard_items = &h
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(yard)
            .unwrap()
            .items;
        assert_eq!(yard_items.len(), 3);
        h.undo();
        assert_eq!(h.schedule(), &before);
        assert!(
            h.execute(Command::Board(BoardCommand::RemoveSubBoard {
                board,
                id: yard
            }))
            .is_err(),
            "Boneyard is fixed"
        );
        let _ = (main, ids);
    }

    #[test]
    fn sort_orders_strips_keeps_banners_on_top_and_drops_day_breaks() {
        let (mut h, _) = setup();
        let (board, main, _) = board_ids(&h);
        for (sc, ep) in [("3", "EP10"), ("1", "EP9"), ("2", "")] {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                scene_number: sc.into(),
                episode: ep.into(),
                ..Default::default()
            }))
            .unwrap();
            h.execute(Command::Board(BoardCommand::MoveItem {
                board,
                item: Item::Strip(id),
                sub: main,
                index: 99,
            }))
            .unwrap();
        }
        let banner = h.schedule_mut_for_ids().new_banner_id();
        h.execute(Command::Board(BoardCommand::InsertBanner {
            board,
            sub: main,
            index: 2,
            banner: Banner {
                id: banner,
                text: "ACT 1".into(),
                ..Default::default()
            },
        }))
        .unwrap();
        let day = h.schedule_mut_for_ids().new_day_break_id();
        h.execute(Command::Board(BoardCommand::InsertDayBreak {
            board,
            sub: main,
            index: 0,
            day_break: DayBreak {
                id: day,
                label: String::new(),
            },
        }))
        .unwrap();
        let before = h.schedule().clone();

        let cmd = sort_sub_board(h.schedule(), board, main, &[SortKey::Episode]).unwrap();
        h.execute(cmd).unwrap();
        h.schedule().check_invariants().unwrap();
        let sub = h.schedule().board(board).unwrap().sub_board(main).unwrap();
        assert_eq!(sub.items[0], Item::Banner(banner), "banners on top");
        assert!(
            !sub.items.iter().any(|i| matches!(i, Item::DayBreak(_))),
            "day breaks removed"
        );
        let numbers: Vec<_> = sub.items[1..]
            .iter()
            .map(|i| match i {
                Item::Strip(id) => h.schedule().sheet(*id).unwrap().scene_number.clone(),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(numbers, ["1", "3", "2"], "EP9, EP10, then empty last");
        h.undo();
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn duplicated_boards_get_fresh_ids_and_keep_the_arrangement() {
        let (mut h, _) = setup();
        let (board, main, _) = board_ids(&h);
        let id = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id,
            ..Default::default()
        }))
        .unwrap();
        h.execute(Command::Board(BoardCommand::MoveItem {
            board,
            item: Item::Strip(id),
            sub: main,
            index: 0,
        }))
        .unwrap();
        let banner = h.schedule_mut_for_ids().new_banner_id();
        h.execute(Command::Board(BoardCommand::InsertBanner {
            board,
            sub: main,
            index: 0,
            banner: Banner {
                id: banner,
                text: "B".into(),
                ..Default::default()
            },
        }))
        .unwrap();
        let copy = duplicate_board(h.schedule_mut_for_ids(), board, "Copy").unwrap();
        h.execute(Command::Board(BoardCommand::InsertBoard {
            index: 1,
            board: copy,
        }))
        .unwrap();
        h.schedule().check_invariants().unwrap();
        let copy = &h.schedule().boards()[1];
        assert_ne!(copy.sub_boards[0].id, main);
        assert_eq!(copy.sub_boards[0].items.len(), 2);
        assert_eq!(copy.banners.len(), 1);
        assert!(!copy.banners.contains_key(&banner));
    }

    #[test]
    fn builtin_categories_keep_their_name_but_settings_change() {
        let (mut h, cast) = setup();
        let mut c = h.schedule().category(cast).unwrap().clone();
        c.allow_drop_pickup = false;
        h.execute(Command::UpdateCategory(c.clone())).unwrap();
        c.name = "Actors".into();
        assert_eq!(
            h.execute(Command::UpdateCategory(c)),
            Err(CommandError::Builtin)
        );
    }
}

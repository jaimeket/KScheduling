//! Schedule-wide operations, built from [`Command`]s so each one is a single undo step.

use std::collections::BTreeSet;

use crate::board::{Banner, Board, DayBreak, Event, Item, SubBoard};
use crate::board_cmds::BoardCommand;
use crate::command::{Command, CommandError};
use crate::header::{HeaderKey, same_name};
use crate::ids::{BoardId, CategoryId, ElementId, RedFlagTypeId, SheetId, SubBoardId};
use crate::model::{
    Assignment, Element, ElementLink, Image, RedFlag, Schedule, Sheet, SheetStatus,
};
use crate::values::{ClockTime, PageCount, ScreenTime};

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
/// position (or just lose it when they already have `keep`), its events, red flags and the links to it
/// go to `keep`, then `absorb` is deleted.
pub fn merge_elements(
    s: &Schedule,
    keep: ElementId,
    absorb: ElementId,
) -> Result<Command, CommandError> {
    if keep == absorb {
        return Err(CommandError::Duplicate);
    }
    let kept = s.element(keep).ok_or(CommandError::NoElement)?;
    s.element(absorb).ok_or(CommandError::NoElement)?;
    let header = s.header_of(keep);
    if header != s.header_of(absorb) {
        return Err(CommandError::HeaderElement);
    }
    let mut commands = Vec::new();
    for board in s.boards() {
        for banner in board.banners.values().filter(|b| b.unit == Some(absorb)) {
            commands.push(Command::Board(BoardCommand::UpdateBanner {
                board: board.id,
                banner: Banner {
                    unit: Some(keep),
                    ..banner.clone()
                },
            }));
        }
    }
    for sheet in s.sheets() {
        if let Some(key) = header {
            if sheet.header.get(&key) == Some(&absorb) {
                let mut updated = sheet.clone();
                *updated.header_text_mut(key) = kept.name.clone();
                commands.push(Command::UpdateSheet(updated));
            }
            continue;
        }
        let Some(index) = sheet.elements.iter().position(|a| a.element == absorb) else {
            continue;
        };
        commands.push(Command::DetachElement {
            sheet: sheet.id,
            element: absorb,
        });
        if !sheet.has(keep) {
            commands.push(Command::AttachElement {
                sheet: sheet.id,
                element: Assignment {
                    element: keep,
                    ..sheet.elements[index]
                },
                index,
            });
        }
    }
    for board in s.boards() {
        for sub in &board.sub_boards {
            let of_it = |e: &&Event| e.elements.contains(&absorb);
            for event in sub.events.values().filter(of_it) {
                let mut event = event.clone();
                if event.elements.contains(&keep) {
                    event.elements.retain(|e| *e != absorb);
                } else {
                    let place = event.elements.iter_mut().find(|e| **e == absorb);
                    *place.expect("checked above") = keep;
                }
                commands.push(Command::Board(BoardCommand::UpdateEvent {
                    board: board.id,
                    sub: sub.id,
                    event,
                }));
            }
        }
    }
    for flag in s.red_flags().filter(|f| f.element == absorb) {
        // One that `keep` has already goes with `absorb`, unless it says something else.
        let same = |f: &RedFlag| {
            f.element == keep && (f.date, f.kind, &f.note) == (flag.date, flag.kind, &flag.note)
        };
        if !s.red_flags().any(same) {
            commands.push(Command::Board(BoardCommand::UpdateRedFlag(RedFlag {
                element: keep,
                ..flag.clone()
            })));
        }
    }
    for from in s.elements().filter(|e| e.id != absorb) {
        if from.links.iter().any(|l| l.target == absorb) {
            let mut from = from.clone();
            let has = from.id == keep || from.links.iter().any(|l| l.target == keep);
            from.links.retain(|l| !(has && l.target == absorb));
            for link in from.links.iter_mut().filter(|l| l.target == absorb) {
                link.target = keep;
            }
            commands.push(Command::UpdateElement(from));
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
        if !merged.has(e.element) {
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

/// Marks a scene as cut from the script, or brings it back. An omitted scene goes to the Boneyard of
/// every Board; bringing it back leaves it there.
pub fn set_omitted(s: &Schedule, id: SheetId, omitted: bool) -> Result<Command, CommandError> {
    let mut sheet = s.sheet(id).ok_or(CommandError::NoSheet)?.clone();
    let mut commands = Vec::new();
    if omitted {
        sheet.status = SheetStatus::Omitted;
        let item = Item::Strip(id);
        for board in s.boards() {
            let yard = board.boneyard().ok_or(CommandError::NoSubBoard)?;
            if !yard.items.contains(&item) {
                commands.push(Command::Board(BoardCommand::MoveItem {
                    board: board.id,
                    item,
                    sub: yard.id,
                    index: usize::MAX,
                }));
            }
        }
    } else {
        sheet.status = SheetStatus::Active;
    }
    commands.push(Command::UpdateSheet(sheet));
    Ok(Command::Compound(commands))
}

/// One part of a scene that is split.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenePart {
    pub scene_number: String,
    pub pages: PageCount,
}

/// Splits a scene into parts that follow each other on every Board. The first part is the sheet itself;
/// the others are new sheets with the same header, elements and texts. The pages must add up to
/// those of the scene; the shoot and screen times are divided as the pages are.
pub fn split_sheet(
    s: &mut Schedule,
    id: SheetId,
    parts: &[ScenePart],
) -> Result<Command, CommandError> {
    let sheet = s.sheet(id).ok_or(CommandError::NoSheet)?.clone();
    let total: u32 = parts.iter().map(|p| p.pages.eighths()).sum();
    if parts.len() < 2 || total != sheet.pages.eighths() {
        return Err(CommandError::InvalidSplit);
    }
    // Shares of a number, by pages (or equal without any), that add up to it exactly.
    let count = parts.len() as u64;
    let share = |whole: u32, n: usize| {
        let upto = |n: usize| {
            let whole = u64::from(whole);
            match u64::from(total) {
                0 => whole * n as u64 / count,
                total => {
                    let pages = parts[..n].iter().map(|p| u64::from(p.pages.eighths()));
                    whole * pages.sum::<u64>() / total
                }
            }
        };
        (upto(n + 1) - upto(n)) as u32
    };
    let item = Item::Strip(id);
    let places: Vec<_> = s
        .boards()
        .iter()
        .filter_map(|b| b.locate(item).map(|(sub, index)| (b.id, sub, index)))
        .collect();
    let mut commands = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        let mut piece = Sheet {
            scene_number: part.scene_number.trim().to_string(),
            pages: part.pages,
            shoot_time: sheet.shoot_time.and_then(|t| {
                let minutes = share(u32::from(t.hour()) * 60 + u32::from(t.minute()), n) as u16;
                ClockTime::new(minutes / 60, minutes % 60).ok()
            }),
            screen_time: sheet
                .screen_time
                .map(|t| ScreenTime::from_seconds(share(t.seconds(), n))),
            ..sheet.clone()
        };
        if n == 0 {
            commands.push(Command::UpdateSheet(piece));
            continue;
        }
        piece.id = s.new_sheet_id();
        let new = Item::Strip(piece.id);
        commands.push(Command::InsertSheet(piece));
        for (board, sub, index) in &places {
            commands.push(Command::Board(BoardCommand::MoveItem {
                board: *board,
                item: new,
                sub: *sub,
                index: index + n,
            }));
        }
    }
    Ok(Command::Compound(commands))
}

/// A new sheet like `copied` (which may be from before other changes): what no longer exists is left
/// out, and header elements have the names they have now.
pub fn copy_sheet(s: &mut Schedule, copied: &Sheet) -> Sheet {
    let mut sheet = copied.clone();
    sheet.id = s.new_sheet_id();
    sheet.elements.retain(|a| s.element(a.element).is_some());
    sheet.images.retain(|hash| s.image(hash).is_some());
    let known = |id| s.revisions().iter().any(|r| r.id == id);
    sheet.revision = sheet.revision.filter(|r| known(*r));
    for (key, id) in sheet.header.clone() {
        if let Some(e) = s.element(id) {
            *sheet.header_text_mut(key) = e.name.clone();
        }
    }
    sheet
}

/// Puts items at the top or the bottom of the Sub-Board they are in, in the order they have.
pub fn move_to_edge(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    moving: &[Item],
    top: bool,
) -> Result<Command, CommandError> {
    let items = &s
        .board(board)
        .ok_or(CommandError::NoBoard)?
        .sub_board(sub)
        .ok_or(CommandError::NoSubBoard)?
        .items;
    let (mut picked, mut rest): (Vec<Item>, Vec<Item>) =
        items.iter().partition(|i| moving.contains(i));
    let items = if top {
        picked.append(&mut rest);
        picked
    } else {
        rest.append(&mut picked);
        rest
    };
    Ok(Command::Board(BoardCommand::SetItems { board, sub, items }))
}

/// The element named `name` in a header category, whatever the case. The second part adds it if there
/// is none yet.
pub fn header_element(
    s: &mut Schedule,
    key: HeaderKey,
    name: &str,
) -> Result<(ElementId, Option<Command>), CommandError> {
    let name = name.trim();
    let category = s.header_category(key).ok_or(CommandError::NoCategory)?.id;
    let found = s
        .elements()
        .find(|e| e.category == category && same_name(&e.name, name));
    if let Some(e) = found {
        return Ok((e.id, None));
    }
    let element = new_element(s, category, name, None)?;
    Ok((element.id, Some(Command::InsertElement(element))))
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

/// Puts `moving` into `sub`, right before `before` (or at the end), whichever Sub-Board of the
/// Board they come from. Items already in `sub` keep their relative order; items from elsewhere
/// arrive in the order given. One undo step.
pub fn place_before(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    moving: &[Item],
    before: Option<Item>,
) -> Result<Command, CommandError> {
    let b = s.board(board).ok_or(CommandError::NoBoard)?;
    let target = b.sub_board(sub).ok_or(CommandError::NoSubBoard)?;
    let mut commands = Vec::new();
    let mut current = target.items.clone();
    for item in moving {
        if !current.contains(item) {
            if b.locate(*item).is_none() {
                return Err(CommandError::NoItem);
            }
            commands.push(Command::Board(BoardCommand::MoveItem {
                board,
                item: *item,
                sub,
                index: usize::MAX,
            }));
            current.push(*item);
        }
    }
    let in_order: Vec<Item> = current
        .iter()
        .filter(|i| moving.contains(i))
        .copied()
        .collect();
    let mut items: Vec<Item> = current
        .iter()
        .filter(|i| !moving.contains(i))
        .copied()
        .collect();
    let at = before
        .and_then(|x| items.iter().position(|i| *i == x))
        .unwrap_or(items.len());
    for (n, item) in in_order.into_iter().enumerate() {
        items.insert(at + n, item);
    }
    commands.push(Command::Board(BoardCommand::SetItems { board, sub, items }));
    Ok(Command::Compound(commands))
}

/// The header fields strips can be sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

/// The elements of a category in its own order: by Board ID (numbers, then the likes of `1A`, then
/// those without one), by name, or as the user dragged them (new ones last).
pub fn elements_in_order(s: &Schedule, category: CategoryId) -> Vec<&Element> {
    let sort = s.category(category).map(|c| c.sort).unwrap_or_default();
    let by_id = sort == crate::ElementSort::BoardId;
    let mut list: Vec<&Element> = s.elements().filter(|e| e.category == category).collect();
    if sort == crate::ElementSort::Custom {
        list.sort_by_key(|e| (e.order == 0, e.order, e.id));
        return list;
    }
    list.sort_by(|a, b| {
        let name = natural_cmp(&a.name, &b.name);
        if !by_id {
            return name;
        }
        let key = |e: &Element| {
            let id = e.board_id.trim();
            let number = id.parse::<u64>().ok();
            (id.is_empty(), number.is_none(), number)
        };
        key(a)
            .cmp(&key(b))
            .then_with(|| natural_cmp(&a.board_id, &b.board_id))
            .then(name)
    });
    list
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

/// Removes a red flag type together with the flags of that type (one undo step).
pub fn remove_red_flag_type(s: &Schedule, id: RedFlagTypeId) -> Result<Command, CommandError> {
    s.red_flag_type(id).ok_or(CommandError::NoItem)?;
    let mut commands: Vec<Command> = s
        .red_flags()
        .filter(|f| f.kind == id)
        .map(|f| Command::Board(BoardCommand::RemoveRedFlag(f.id)))
        .collect();
    commands.push(Command::Board(BoardCommand::RemoveRedFlagType(id)));
    Ok(Command::Compound(commands))
}

pub use crate::element_ops::*;

/// One red flag per day from `from` to `to` (inclusive, at most a year).
pub fn add_red_flags(
    s: &mut Schedule,
    element: ElementId,
    kind: RedFlagTypeId,
    from: jiff::civil::Date,
    to: jiff::civil::Date,
    note: &str,
) -> Result<Command, CommandError> {
    use jiff::ToSpan;
    if s.element(element).is_none() {
        return Err(CommandError::NoElement);
    }
    if s.red_flag_type(kind).is_none() || to < from || (to - from).get_days() > 366 {
        return Err(CommandError::NoItem);
    }
    let mut commands = Vec::new();
    let mut date = from;
    while date <= to {
        let id = s.new_red_flag_id();
        commands.push(Command::Board(BoardCommand::InsertRedFlag(RedFlag {
            id,
            element,
            date,
            kind,
            note: note.to_string(),
        })));
        match date.checked_add(1.day()) {
            Ok(next) => date = next,
            Err(_) => break,
        }
    }
    Ok(Command::Compound(commands))
}

/// Every element that adding `element` to a sheet of `episode` also adds: its links, and their
/// links in turn.
pub fn linked_closure(s: &Schedule, element: ElementId, episode: &str) -> Vec<ElementId> {
    let mut out: Vec<ElementId> = Vec::new();
    let mut queue = vec![element];
    while let Some(id) = queue.pop() {
        let Some(e) = s.element(id) else { continue };
        for link in &e.links {
            if link.scope.covers(episode)
                && link.target != element
                && !out.contains(&link.target)
                && s.element(link.target).is_some()
            {
                out.push(link.target);
                queue.push(link.target);
            }
        }
    }
    out
}

/// Adds `element` to a sheet, with the elements linked to it (those not already there).
pub fn attach_element(
    s: &Schedule,
    sheet: SheetId,
    element: ElementId,
) -> Result<Command, CommandError> {
    let sh = s.sheet(sheet).ok_or(CommandError::NoSheet)?;
    s.element(element).ok_or(CommandError::NoElement)?;
    let mut commands = Vec::new();
    for id in std::iter::once(element).chain(linked_closure(s, element, &sh.episode)) {
        // A link can point at a Set or a Unit, but those are chosen in the header.
        if !sh.has(id) && (id == element || s.header_of(id).is_none()) {
            commands.push(Command::AttachElement {
                sheet,
                element: id.into(),
                index: usize::MAX,
            });
        }
    }
    Ok(Command::Compound(commands))
}

/// Links `link.target` to `from`. With `retroactive`, sheets that already have `from` get the
/// target too (for the episodes the link covers).
pub fn add_link(
    s: &Schedule,
    from: ElementId,
    link: ElementLink,
    retroactive: bool,
) -> Result<Command, CommandError> {
    let e = s.element(from).ok_or(CommandError::NoElement)?;
    s.element(link.target).ok_or(CommandError::NoElement)?;
    if link.target == from || e.links.iter().any(|l| l.target == link.target) {
        return Err(CommandError::Duplicate);
    }
    let mut updated = e.clone();
    updated.links.push(link.clone());
    let mut commands = vec![Command::UpdateElement(updated)];
    if retroactive {
        let mut with_link = s.clone();
        if let Some(slot) = with_link.elements.get_mut(&from) {
            slot.links.push(link);
        }
        for sheet in s.sheets().filter(|sh| sh.has(from)) {
            if let Ok(Command::Compound(more)) = attach_element(&with_link, sheet.id, from) {
                commands.extend(more);
            }
        }
    }
    Ok(Command::Compound(commands))
}

/// Deletes the link to `target`. Elements already added stay on their sheets.
pub fn remove_link(
    s: &Schedule,
    from: ElementId,
    target: ElementId,
) -> Result<Command, CommandError> {
    let e = s.element(from).ok_or(CommandError::NoElement)?;
    if !e.links.iter().any(|l| l.target == target) {
        return Err(CommandError::NoItem);
    }
    let mut updated = e.clone();
    updated.links.retain(|l| l.target != target);
    Ok(Command::UpdateElement(updated))
}

/// Which thing a picture belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageOwner {
    Element(ElementId),
    Sheet(SheetId),
}

/// Adds a picture to an element or a sheet (storing it if the schedule does not have it yet).
pub fn add_image(s: &Schedule, owner: ImageOwner, image: Image) -> Result<Command, CommandError> {
    let hash = image.hash.clone();
    let mut commands = Vec::new();
    if s.image(&hash).is_none() {
        commands.push(Command::Board(BoardCommand::InsertImage(image)));
    }
    match owner {
        ImageOwner::Element(id) => {
            let mut e = s.element(id).ok_or(CommandError::NoElement)?.clone();
            if e.images.contains(&hash) {
                return Err(CommandError::Duplicate);
            }
            e.images.push(hash);
            commands.push(Command::UpdateElement(e));
        }
        ImageOwner::Sheet(id) => {
            let mut sh = s.sheet(id).ok_or(CommandError::NoSheet)?.clone();
            if sh.images.contains(&hash) {
                return Err(CommandError::Duplicate);
            }
            sh.images.push(hash);
            commands.push(Command::UpdateSheet(sh));
        }
    }
    Ok(Command::Compound(commands))
}

/// Takes a picture off its owner, and out of the schedule if nobody else shows it.
pub fn remove_image(s: &Schedule, owner: ImageOwner, hash: &str) -> Result<Command, CommandError> {
    let mut commands = Vec::new();
    let others = |is_owner: &dyn Fn(&str) -> bool| {
        s.elements()
            .any(|e| e.images.iter().any(|h| h == hash) && !is_owner(&format!("e{}", e.id.0)))
            || s.sheets().any(|sh| {
                sh.images.iter().any(|h| h == hash) && !is_owner(&format!("s{}", sh.id.0))
            })
    };
    let still_used = match owner {
        ImageOwner::Element(id) => {
            let mut e = s.element(id).ok_or(CommandError::NoElement)?.clone();
            if !e.images.iter().any(|h| h == hash) {
                return Err(CommandError::NoItem);
            }
            e.images.retain(|h| h != hash);
            e.image_notes.remove(hash);
            e.report_image = e.report_image.filter(|h| h != hash);
            commands.push(Command::UpdateElement(e));
            others(&|key| key == format!("e{}", id.0))
        }
        ImageOwner::Sheet(id) => {
            let mut sh = s.sheet(id).ok_or(CommandError::NoSheet)?.clone();
            if !sh.images.iter().any(|h| h == hash) {
                return Err(CommandError::NoItem);
            }
            sh.images.retain(|h| h != hash);
            commands.push(Command::UpdateSheet(sh));
            others(&|key| key == format!("s{}", id.0))
        }
    };
    if !still_used {
        commands.push(Command::Board(BoardCommand::RemoveImage(hash.to_string())));
    }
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
                elements: els.into_iter().map(Into::into).collect(),
                ..Default::default()
            }))
            .unwrap();
        }
        let before = h.schedule().clone();
        h.execute(merge_elements(h.schedule(), keep, absorb).unwrap())
            .unwrap();
        let sheets: Vec<_> = h.schedule().sheets().collect();
        assert_eq!(sheets[0].elements, [keep.into()]);
        assert_eq!(sheets[1].elements, [keep.into()]);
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
                elements: els.into_iter().map(Into::into).collect(),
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
        assert_eq!(merged.elements, [a.into(), b.into()]);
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
            elements: vec![e.into()],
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
    fn place_before_brings_items_from_another_sub_board_to_the_right_spot() {
        let (mut h, _) = setup();
        let (board, main, yard) = board_ids(&h);
        let ids: Vec<_> = (0..4)
            .map(|_| {
                let id = h.schedule_mut_for_ids().new_sheet_id();
                h.execute(Command::InsertSheet(Sheet {
                    id,
                    ..Default::default()
                }))
                .unwrap();
                Item::Strip(id)
            })
            .collect();
        // Strips 0 and 1 live in the main Sub-Board; 2 and 3 stay in the Boneyard.
        for item in &ids[..2] {
            h.execute(Command::Board(BoardCommand::MoveItem {
                board,
                item: *item,
                sub: main,
                index: 99,
            }))
            .unwrap();
        }
        let before = h.schedule().clone();
        h.execute(
            place_before(h.schedule(), board, main, &[ids[3], ids[2]], Some(ids[1])).unwrap(),
        )
        .unwrap();
        let items = h
            .schedule()
            .board(board)
            .unwrap()
            .sub_board(main)
            .unwrap()
            .items
            .clone();
        // Items from another Sub-Board arrive in the order the caller gave (3 then 2).
        assert_eq!(items, [ids[0], ids[3], ids[2], ids[1]]);
        assert!(
            h.schedule()
                .board(board)
                .unwrap()
                .sub_board(yard)
                .unwrap()
                .items
                .is_empty()
        );
        h.schedule().check_invariants().unwrap();
        h.undo();
        assert_eq!(h.schedule(), &before);
        // No target means the end; unknown items are refused.
        h.execute(place_before(h.schedule(), board, main, &[ids[2]], None).unwrap())
            .unwrap();
        assert_eq!(
            h.schedule()
                .board(board)
                .unwrap()
                .sub_board(main)
                .unwrap()
                .items
                .last(),
            Some(&ids[2])
        );
        assert!(
            place_before(
                h.schedule(),
                board,
                main,
                &[Item::Strip(crate::SheetId(9999))],
                None
            )
            .is_err()
        );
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

    fn day(n: i64) -> jiff::civil::Date {
        use jiff::ToSpan;
        jiff::civil::date(2026, 10, 1)
            .checked_add(n.days())
            .unwrap()
    }

    #[test]
    fn red_flags_span_dates_and_go_with_their_element_and_type() {
        let (mut h, cast) = setup();
        let ana = add(&mut h, cast, "ANA");
        let kind = h.schedule().red_flag_types()[1].id;
        let cmd = add_red_flags(
            h.schedule_mut_for_ids(),
            ana,
            kind,
            day(3),
            day(5),
            "wedding",
        )
        .unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(h.schedule().red_flags().count(), 3);
        // Several flags on the same day are allowed.
        let hold = h.schedule().red_flag_types()[2].id;
        let cmd = add_red_flags(h.schedule_mut_for_ids(), ana, hold, day(3), day(3), "").unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(
            h.schedule()
                .red_flags()
                .filter(|f| f.date == day(3))
                .count(),
            2
        );

        let before = h.schedule().clone();
        h.execute(Command::RemoveElement(ana)).unwrap();
        assert_eq!(
            h.schedule().red_flags().count(),
            0,
            "flags leave with the element"
        );
        h.undo();
        assert_eq!(h.schedule(), &before);

        // A type cannot go while flags use it; the helper removes both in one step.
        assert!(
            h.execute(Command::Board(BoardCommand::RemoveRedFlagType(kind)))
                .is_err()
        );
        h.execute(remove_red_flag_type(h.schedule(), kind).unwrap())
            .unwrap();
        assert_eq!(h.schedule().red_flags().count(), 1);
        h.undo();
        assert_eq!(h.schedule(), &before);
        let builtin = h.schedule().red_flag_types()[0].id;
        assert_eq!(
            h.execute(Command::Board(BoardCommand::RemoveRedFlagType(builtin))),
            Err(CommandError::Builtin)
        );
    }

    #[test]
    fn linked_elements_are_added_with_the_main_one_for_the_right_episodes() {
        let (mut h, cast) = setup();
        let (hero, double, stunt) = (
            add(&mut h, cast, "HERO"),
            add(&mut h, cast, "DOUBLE"),
            add(&mut h, cast, "STUNT"),
        );
        // HERO links DOUBLE for all episodes, and DOUBLE links STUNT for EP2 only.
        h.execute(
            add_link(
                h.schedule(),
                hero,
                ElementLink {
                    target: double,
                    scope: crate::EpisodeScope::All,
                },
                false,
            )
            .unwrap(),
        )
        .unwrap();
        h.execute(
            add_link(
                h.schedule(),
                double,
                ElementLink {
                    target: stunt,
                    scope: crate::EpisodeScope::Only(vec!["EP2".into()]),
                },
                false,
            )
            .unwrap(),
        )
        .unwrap();

        let mut sheets = Vec::new();
        for ep in ["EP1", "EP2"] {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                episode: ep.into(),
                ..Default::default()
            }))
            .unwrap();
            sheets.push(id);
        }
        h.execute(attach_element(h.schedule(), sheets[0], hero).unwrap())
            .unwrap();
        h.execute(attach_element(h.schedule(), sheets[1], hero).unwrap())
            .unwrap();
        assert_eq!(
            h.schedule().sheet(sheets[0]).unwrap().elements,
            [hero.into(), double.into()]
        );
        assert_eq!(
            h.schedule().sheet(sheets[1]).unwrap().elements,
            [hero.into(), double.into(), stunt.into()]
        );
        // One undo step per attach.
        h.undo();
        assert!(h.schedule().sheet(sheets[1]).unwrap().elements.is_empty());
    }

    #[test]
    fn a_retroactive_link_reaches_existing_sheets_and_cycles_are_harmless() {
        let (mut h, cast) = setup();
        let (a, b) = (add(&mut h, cast, "A"), add(&mut h, cast, "B"));
        let id = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id,
            elements: vec![a.into()],
            ..Default::default()
        }))
        .unwrap();
        let before = h.schedule().clone();
        h.execute(
            add_link(
                h.schedule(),
                a,
                ElementLink {
                    target: b,
                    scope: Default::default(),
                },
                true,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            h.schedule().sheet(id).unwrap().elements,
            [a.into(), b.into()]
        );
        h.undo();
        assert_eq!(h.schedule(), &before);

        // Without retroactive the sheet is left alone.
        h.execute(
            add_link(
                h.schedule(),
                a,
                ElementLink {
                    target: b,
                    scope: Default::default(),
                },
                false,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(h.schedule().sheet(id).unwrap().elements, [a.into()]);
        // B links back to A: attaching either adds the other, once.
        h.execute(
            add_link(
                h.schedule(),
                b,
                ElementLink {
                    target: a,
                    scope: Default::default(),
                },
                false,
            )
            .unwrap(),
        )
        .unwrap();
        let other = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id: other,
            ..Default::default()
        }))
        .unwrap();
        h.execute(attach_element(h.schedule(), other, b).unwrap())
            .unwrap();
        assert_eq!(
            h.schedule().sheet(other).unwrap().elements,
            [b.into(), a.into()]
        );

        assert_eq!(
            add_link(
                h.schedule(),
                a,
                ElementLink {
                    target: a,
                    scope: Default::default()
                },
                false
            ),
            Err(CommandError::Duplicate)
        );
        assert_eq!(
            add_link(
                h.schedule(),
                a,
                ElementLink {
                    target: b,
                    scope: Default::default()
                },
                false
            ),
            Err(CommandError::Duplicate),
            "already linked"
        );
        h.execute(remove_link(h.schedule(), a, b).unwrap()).unwrap();
        assert!(h.schedule().element(a).unwrap().links.is_empty());
    }

    #[test]
    fn pictures_are_stored_once_shared_and_removed_with_their_last_user() {
        let (mut h, cast) = setup();
        let (ana, ben) = (add(&mut h, cast, "ANA"), add(&mut h, cast, "BEN"));
        let image = Image::new("headshot.png", "png", vec![1, 2, 3, 4]);
        let hash = image.hash.clone();
        assert_eq!(hash.len(), 64);
        h.execute(add_image(h.schedule(), ImageOwner::Element(ana), image.clone()).unwrap())
            .unwrap();
        h.execute(add_image(h.schedule(), ImageOwner::Element(ben), image.clone()).unwrap())
            .unwrap();
        assert_eq!(
            h.schedule().images().count(),
            1,
            "the same bytes are stored once"
        );
        assert_eq!(
            add_image(h.schedule(), ImageOwner::Element(ana), image),
            Err(CommandError::Duplicate)
        );
        h.schedule().check_invariants().unwrap();

        let before = h.schedule().clone();
        h.execute(remove_image(h.schedule(), ImageOwner::Element(ana), &hash).unwrap())
            .unwrap();
        assert_eq!(h.schedule().images().count(), 1, "BEN still shows it");
        h.execute(remove_image(h.schedule(), ImageOwner::Element(ben), &hash).unwrap())
            .unwrap();
        assert_eq!(
            h.schedule().images().count(),
            0,
            "the last user took it away"
        );
        h.undo();
        h.undo();
        assert_eq!(h.schedule(), &before);
        // An image still in use cannot be removed directly, and unknown ones cannot be shown.
        assert!(
            h.execute(Command::Board(BoardCommand::RemoveImage(hash)))
                .is_err()
        );
        let mut e = h.schedule().element(ana).unwrap().clone();
        e.images.push("nope".into());
        assert!(h.execute(Command::UpdateElement(e)).is_err());
        // Sheets can show pictures too.
        let id = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id,
            ..Default::default()
        }))
        .unwrap();
        let board_shot = Image::new("board.jpg", "jpg", vec![9, 9]);
        h.execute(add_image(h.schedule(), ImageOwner::Sheet(id), board_shot).unwrap())
            .unwrap();
        assert_eq!(h.schedule().sheet(id).unwrap().images.len(), 1);
    }

    #[test]
    fn episode_scopes_cover_the_right_sheets() {
        use crate::EpisodeScope::{All, Only};
        assert!(All.covers("") && All.covers("EP9"));
        assert!(Only(vec!["EP1".into(), " ep2 ".into()]).covers("EP2"));
        assert!(!Only(vec!["EP1".into()]).covers("EP3"));
        assert!(!Only(vec!["EP1".into()]).covers(""));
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

    #[test]
    fn a_split_scene_keeps_its_pages_and_times_and_its_place_on_every_board() {
        let mut s = Schedule::with_builtin_categories("T");
        let second = new_board(&mut s, "Second").unwrap();
        let mut h = crate::command::History::new(s);
        let run = |h: &mut crate::command::History, c| h.execute(c).unwrap();
        run(
            &mut h,
            Command::Board(BoardCommand::InsertBoard {
                index: 1,
                board: second,
            }),
        );
        let (board, sub) = {
            let b = &h.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let mut ids = Vec::new();
        for n in 1..=2 {
            let sheet = Sheet {
                id: h.schedule_mut_for_ids().new_sheet_id(),
                scene_number: n.to_string(),
                set: "BRIDGE".into(),
                pages: PageCount::from_eighths(11),
                shoot_time: ClockTime::new(4, 0).ok(),
                screen_time: Some(ScreenTime::from_seconds(100)),
                ..Default::default()
            };
            let after = ids.last().map(|id| Item::Strip(*id));
            ids.push(sheet.id);
            let add = add_sheet(h.schedule(), sheet, board, sub, after).unwrap();
            run(&mut h, add);
        }
        let before = h.schedule().clone();
        let part = |n: &str, eighths| ScenePart {
            scene_number: n.into(),
            pages: PageCount::from_eighths(eighths),
        };
        let wrong = [part("1A", 5), part("1B", 5)];
        let ids_of = h.schedule_mut_for_ids();
        assert_eq!(
            split_sheet(ids_of, ids[0], &wrong),
            Err(CommandError::InvalidSplit)
        );
        let parts = [part("1A", 5), part("1B", 5), part("1C", 1)];
        let cmd = split_sheet(h.schedule_mut_for_ids(), ids[0], &parts).unwrap();
        run(&mut h, cmd);
        h.schedule().check_invariants().unwrap();
        for b in h.schedule().boards() {
            let all: Vec<&str> = b
                .sub_boards
                .iter()
                .flat_map(|sb| &sb.items)
                .filter_map(|i| match i {
                    Item::Strip(id) => h.schedule().sheet(*id),
                    _ => None,
                })
                .map(|s| s.scene_number.as_str())
                .collect();
            assert_eq!(all, ["1A", "1B", "1C", "2"], "{}", b.name);
        }
        let of_one: Vec<&Sheet> = h
            .schedule()
            .sheets()
            .filter(|s| s.scene_number != "2")
            .collect();
        let sum = |f: &dyn Fn(&Sheet) -> u32| of_one.iter().map(|s| f(s)).sum::<u32>();
        assert_eq!(sum(&|s| s.pages.eighths()), 11);
        assert_eq!(sum(&|s| s.screen_time.unwrap().seconds()), 100);
        let minutes = |t: ClockTime| u32::from(t.hour()) * 60 + u32::from(t.minute());
        assert_eq!(sum(&|s| minutes(s.shoot_time.unwrap())), 240);
        assert!(of_one.iter().all(|s| s.set == "BRIDGE"));
        assert!(h.undo());
        assert_eq!(h.schedule(), &before);
    }
}

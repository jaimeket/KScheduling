//! Plan §3.5: for any random command sequence, undoing everything returns the original
//! document, and redoing everything returns the final one.

use ksched_core::BoardCommand;
use ksched_core::board::{Banner, DayBreak, Item, SubBoard};
use ksched_core::command::Command;
use ksched_core::ops;
use ksched_core::{Element, HeaderKey, History, PageCount, Schedule, Sheet};
use proptest::prelude::*;

#[derive(Clone, Debug)]
enum Op {
    AddElement(usize),
    RemoveElement(usize),
    Rename(usize, String),
    AddSheet(Vec<usize>),
    RemoveSheet(usize),
    SetPages(usize, u32),
    SetNumber(usize, String),
    Attach(usize, usize, usize),
    Detach(usize, usize),
    MergeElements(usize, usize),
    MergeSheets(usize, usize),
    Renumber(usize, u64),
    ToggleLock(usize),
    MoveItem(usize, usize, usize, usize),
    AddBanner(usize, usize, usize),
    AddDayBreak(usize, usize, usize),
    RemoveBanner(usize, usize),
    RemoveDayBreak(usize, usize),
    AddSubBoard(usize),
    RemoveSubBoard(usize, usize),
    AddBoard,
    DuplicateBoard(usize),
    RemoveBoard(usize),
    Sort(usize, usize),
    AddEvent(usize, usize, i8, i8, usize),
    RemoveEvent(usize, usize, usize),
    SetRule(usize, usize, usize, bool),
    SetMoveDays(Vec<i8>),
    AddFlag(usize, i8, i8, usize),
    RemoveFlag(usize),
    RemoveFlagType(usize),
    AddLink(usize, usize, bool),
    RemoveLink(usize, usize),
    AttachLinked(usize, usize),
    AddImage(bool, usize, u8),
    RemoveImage(bool, usize, usize),
    SetHeader(usize, usize, String),
    SetOmitted(usize, bool),
    SetQuantity(usize, usize, Option<u32>, bool),
    AddUnitBanner(usize, usize, usize, usize),
    ColorCategory(usize, u32),
    Split(usize, usize, u32),
    CopySheet(usize),
    ToEdge(usize, usize, usize, bool),
    ReorderElements(usize, usize),
    MoveElements(usize, usize, usize),
    MoveCategory(usize, usize),
    FlagDates(usize, usize, i8),
    CalendarStrip(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0..3usize).prop_map(Op::AddElement),
        (0..50usize).prop_map(Op::RemoveElement),
        (0..50usize, "[A-Z]{1,6}").prop_map(|(i, n)| Op::Rename(i, n)),
        prop::collection::vec(0..50usize, 0..4).prop_map(Op::AddSheet),
        (0..50usize).prop_map(Op::RemoveSheet),
        (0..50usize, 0..100u32).prop_map(|(i, p)| Op::SetPages(i, p)),
        (0..50usize, "[0-9A-Z]{1,4}").prop_map(|(i, n)| Op::SetNumber(i, n)),
        (0..50usize, 0..50usize, 0..5usize).prop_map(|(a, b, c)| Op::Attach(a, b, c)),
        (0..50usize, 0..50usize).prop_map(|(a, b)| Op::Detach(a, b)),
        (0..50usize, 0..50usize).prop_map(|(a, b)| Op::MergeElements(a, b)),
        (0..50usize, 0..50usize).prop_map(|(a, b)| Op::MergeSheets(a, b)),
        (0..3usize, 1..20u64).prop_map(|(c, n)| Op::Renumber(c, n)),
        (0..50usize).prop_map(Op::ToggleLock),
        (0..3usize, 0..50usize, 0..4usize, 0..60usize)
            .prop_map(|(b, i, s, x)| Op::MoveItem(b, i, s, x)),
        (0..3usize, 0..4usize, 0..60usize).prop_map(|(b, s, x)| Op::AddBanner(b, s, x)),
        (0..3usize, 0..4usize, 0..60usize).prop_map(|(b, s, x)| Op::AddDayBreak(b, s, x)),
        (0..3usize, 0..20usize).prop_map(|(b, i)| Op::RemoveBanner(b, i)),
        (0..3usize, 0..20usize).prop_map(|(b, i)| Op::RemoveDayBreak(b, i)),
        (0..3usize).prop_map(Op::AddSubBoard),
        (0..3usize, 0..4usize).prop_map(|(b, s)| Op::RemoveSubBoard(b, s)),
        Just(Op::AddBoard),
        (0..3usize).prop_map(Op::DuplicateBoard),
        (0..3usize).prop_map(Op::RemoveBoard),
        (0..3usize, 0..9usize).prop_map(|(b, k)| Op::Sort(b, k)),
        (0..3usize, 0..4usize, 0..60i8, -3..10i8, 0..6usize)
            .prop_map(|(b, s, d, l, k)| Op::AddEvent(b, s, d, l, k)),
        (0..3usize, 0..4usize, 0..8usize).prop_map(|(b, s, i)| Op::RemoveEvent(b, s, i)),
        (0..3usize, 0..4usize, 0..50usize, any::<bool>())
            .prop_map(|(b, s, e, on)| Op::SetRule(b, s, e, on)),
        prop::collection::vec(0..60i8, 0..4).prop_map(Op::SetMoveDays),
        (0..50usize, 0..60i8, 0..5i8, 0..4usize).prop_map(|(e, d, l, k)| Op::AddFlag(e, d, l, k)),
        (0..30usize).prop_map(Op::RemoveFlag),
        (0..5usize).prop_map(Op::RemoveFlagType),
        (0..50usize, 0..50usize, any::<bool>()).prop_map(|(a, b, r)| Op::AddLink(a, b, r)),
        (0..50usize, 0..50usize).prop_map(|(a, b)| Op::RemoveLink(a, b)),
        (0..50usize, 0..50usize).prop_map(|(s, e)| Op::AttachLinked(s, e)),
        (any::<bool>(), 0..50usize, 0..4u8)
            .prop_map(|(on_sheet, o, b)| Op::AddImage(on_sheet, o, b)),
        (any::<bool>(), 0..50usize, 0..4usize)
            .prop_map(|(on_sheet, o, i)| Op::RemoveImage(on_sheet, o, i)),
        // Few names, in both cases and blank, so that sheets share, change and lose elements.
        (0..50usize, 0..8usize, "[ABab]{0,1}").prop_map(|(s, k, n)| Op::SetHeader(s, k, n)),
        (0..50usize, any::<bool>()).prop_map(|(s, on)| Op::SetOmitted(s, on)),
        (
            0..50usize,
            0..5usize,
            prop::option::of(0..40u32),
            any::<bool>()
        )
            .prop_map(|(s, e, q, on)| Op::SetQuantity(s, e, q, on)),
        (0..3usize, 0..4usize, 0..60usize, 0..50usize)
            .prop_map(|(b, s, x, e)| Op::AddUnitBanner(b, s, x, e)),
        (0..30usize, 0..5u32).prop_map(|(c, o)| Op::ColorCategory(c, o)),
        (0..50usize, 2..5usize, 0..100u32).prop_map(|(s, n, p)| Op::Split(s, n, p)),
        (0..50usize).prop_map(Op::CopySheet),
        (0..3usize, 0..4usize, 0..60usize, any::<bool>())
            .prop_map(|(b, s, i, top)| Op::ToEdge(b, s, i, top)),
        (0..30usize, 0..9usize).prop_map(|(c, by)| Op::ReorderElements(c, by)),
        (0..50usize, 0..50usize, 0..30usize).prop_map(|(a, b, c)| Op::MoveElements(a, b, c)),
        (0..9usize, 0..9usize).prop_map(|(c, to)| Op::MoveCategory(c, to)),
        (0..50usize, 0..50usize, 1..28i8).prop_map(|(a, b, d)| Op::FlagDates(a, b, d)),
        (0..7usize).prop_map(Op::CalendarStrip),
    ]
}

fn board_sub(
    h: &History,
    b: usize,
    sb: usize,
) -> Option<(ksched_core::BoardId, ksched_core::SubBoardId)> {
    let board = pick_ref(h.schedule().boards(), b)?;
    Some((board.id, pick_ref(&board.sub_boards, sb)?.id))
}

fn pick_ref<T>(v: &[T], i: usize) -> Option<&T> {
    if v.is_empty() {
        None
    } else {
        Some(&v[i % v.len()])
    }
}

fn pick<T: Clone>(v: &[T], i: usize) -> Option<T> {
    if v.is_empty() {
        None
    } else {
        Some(v[i % v.len()].clone())
    }
}

/// Turns an op into a command against the current state. Indexes wrap, so most ops are valid;
/// invalid ones are rejected by `execute` and must leave the document unchanged.
fn build(h: &mut History, op: &Op) -> Option<Command> {
    let cats: Vec<_> = h.schedule().categories().map(|c| c.id).collect();
    let els: Vec<_> = h.schedule().elements().map(|e| e.id).collect();
    let sheets: Vec<_> = h.schedule().sheets().map(|s| s.id).collect();
    Some(match op {
        Op::AddElement(c) => {
            let category = pick(&cats, *c)?;
            let id = h.schedule_mut_for_ids().new_element_id();
            Command::InsertElement(Element {
                id,
                category,
                name: format!("E{}", id.0),
                ..Default::default()
            })
        }
        Op::RemoveElement(i) => Command::RemoveElement(pick(&els, *i)?),
        Op::Rename(i, name) => Command::RenameElement {
            id: pick(&els, *i)?,
            name: name.clone(),
        },
        Op::AddSheet(idx) => {
            let mut elements = Vec::new();
            for i in idx {
                let e = pick(&els, *i)?;
                if !elements.contains(&e) && h.schedule().header_of(e).is_none() {
                    elements.push(e);
                }
            }
            let id = h.schedule_mut_for_ids().new_sheet_id();
            Command::InsertSheet(Sheet {
                id,
                scene_number: id.0.to_string(),
                set: "SET".into(),
                pages: PageCount::ZERO,
                elements: elements.into_iter().map(Into::into).collect(),
                ..Default::default()
            })
        }
        Op::RemoveSheet(i) => Command::RemoveSheet(pick(&sheets, *i)?),
        Op::SetPages(i, p) => Command::SetSheetPages {
            id: pick(&sheets, *i)?,
            pages: PageCount::from_eighths(*p),
        },
        Op::SetNumber(i, n) => Command::SetSheetNumber {
            id: pick(&sheets, *i)?,
            scene_number: n.clone(),
        },
        Op::Attach(s, e, at) => Command::AttachElement {
            sheet: pick(&sheets, *s)?,
            element: pick(&els, *e)?.into(),
            index: *at,
        },
        Op::Detach(s, e) => Command::DetachElement {
            sheet: pick(&sheets, *s)?,
            element: pick(&els, *e)?,
        },
        Op::MergeElements(a, b) => {
            ops::merge_elements(h.schedule(), pick(&els, *a)?, pick(&els, *b)?).ok()?
        }
        Op::MergeSheets(a, b) => {
            ops::merge_sheets(h.schedule(), pick(&sheets, *a)?, pick(&sheets, *b)?).ok()?
        }
        Op::Renumber(c, start) => {
            let category = pick(&cats, *c)?;
            let in_cat: Vec<_> = h
                .schedule()
                .elements()
                .filter(|e| e.category == category)
                .map(|e| e.id)
                .collect();
            ops::renumber(h.schedule(), category, &in_cat, *start).ok()?
        }
        Op::MoveItem(b, i, sb, x) => {
            let board = pick(h.schedule().boards(), *b)?;
            let all: Vec<Item> = board
                .sub_boards
                .iter()
                .flat_map(|s| s.items.clone())
                .collect();
            let sub = pick(&board.sub_boards, *sb)?.id;
            Command::Board(BoardCommand::MoveItem {
                board: board.id,
                item: pick(&all, *i)?,
                sub,
                index: *x,
            })
        }
        Op::AddBanner(b, sb, x) => {
            let (board, sub) = board_sub(h, *b, *sb)?;
            let id = h.schedule_mut_for_ids().new_banner_id();
            Command::Board(BoardCommand::InsertBanner {
                board,
                sub,
                index: *x,
                banner: Banner {
                    id,
                    text: "B".into(),
                    ..Default::default()
                },
            })
        }
        Op::AddDayBreak(b, sb, x) => {
            let (board, sub) = board_sub(h, *b, *sb)?;
            let id = h.schedule_mut_for_ids().new_day_break_id();
            Command::Board(BoardCommand::InsertDayBreak {
                board,
                sub,
                index: *x,
                day_break: DayBreak {
                    id,
                    label: String::new(),
                },
            })
        }
        Op::AddUnitBanner(b, sb, x, e) => {
            let (board, sub) = board_sub(h, *b, *sb)?;
            let id = h.schedule_mut_for_ids().new_banner_id();
            let units: Vec<_> = els
                .iter()
                .copied()
                .filter(|e| h.schedule().header_of(*e) == Some(HeaderKey::Unit))
                .collect();
            Command::Board(BoardCommand::InsertBanner {
                board,
                sub,
                index: *x,
                banner: Banner {
                    id,
                    unit: Some(pick(&units, *e)?),
                    ..Default::default()
                },
            })
        }
        Op::SetHeader(s, k, name) => {
            let mut sheet = h.schedule().sheet(pick(&sheets, *s)?)?.clone();
            *sheet.header_text_mut(HeaderKey::ALL[*k]) = name.clone();
            Command::UpdateSheet(sheet)
        }
        Op::Split(s, n, first) => {
            let id = pick(&sheets, *s)?;
            let total = h.schedule().sheet(id)?.pages.eighths();
            let first = first % (total + 1);
            let part = |i: usize| ops::ScenePart {
                scene_number: format!("P{i}"),
                pages: PageCount::from_eighths(match i {
                    0 => first,
                    1 => total - first,
                    _ => 0,
                }),
            };
            let parts: Vec<_> = (0..*n).map(part).collect();
            ops::split_sheet(h.schedule_mut_for_ids(), id, &parts).ok()?
        }
        Op::CopySheet(s) => {
            let sheet = h.schedule().sheet(pick(&sheets, *s)?)?.clone();
            Command::InsertSheet(ops::copy_sheet(h.schedule_mut_for_ids(), &sheet))
        }
        Op::ToEdge(b, sb, i, top) => {
            let (board, sub) = board_sub(h, *b, *sb)?;
            let items = &h.schedule().board(board)?.sub_board(sub)?.items;
            let moving = [pick(items, *i)?, pick(items, i / 2)?];
            ops::move_to_edge(h.schedule(), board, sub, &moving, *top).ok()?
        }
        Op::SetOmitted(s, on) => ops::set_omitted(h.schedule(), pick(&sheets, *s)?, *on).ok()?,
        Op::SetQuantity(s, e, quantity, on) => {
            let mut sheet = h.schedule().sheet(pick(&sheets, *s)?)?.clone();
            let n = sheet.elements.len();
            let a = sheet.elements.get_mut(e % n.max(1))?;
            (a.quantity, a.in_daily_qty) = (*quantity, *on);
            Command::UpdateSheet(sheet)
        }
        Op::ReorderElements(c, by) => {
            let all: Vec<_> = h.schedule().all_categories().map(|c| c.id).collect();
            let category = pick(&all, *c)?;
            let list = ops::elements_in_order(h.schedule(), category);
            let mut order: Vec<_> = list.iter().map(|e| e.id).collect();
            if !order.is_empty() {
                let n = by % order.len();
                order.rotate_left(n);
            }
            ops::reorder_elements(h.schedule(), category, &order).ok()?
        }
        Op::MoveElements(a, b, c) => {
            let all: Vec<_> = h.schedule().panel_elements().map(|e| e.id).collect();
            let categories: Vec<_> = h.schedule().categories().map(|c| c.id).collect();
            let ids = [pick(&all, *a)?, pick(&all, *b)?];
            ops::move_elements(h.schedule(), &ids, pick(&categories, *c)?).ok()?
        }
        Op::MoveCategory(c, to) => {
            let own = h.schedule().categories().filter(|c| c.builtin.is_none());
            let own: Vec<_> = own.map(|c| c.id).collect();
            let before = own.get(*to).copied();
            ops::move_category(h.schedule(), pick(&own, *c)?, before).ok()?
        }
        Op::FlagDates(a, b, d) => {
            let all: Vec<_> = h.schedule().elements().map(|e| e.id).collect();
            let ids = [pick(&all, *a)?, pick(&all, *b)?];
            let kind = h.schedule().red_flag_types().first()?.id;
            let dates = [*d, 28 - *d / 2].map(|d| jiff::civil::date(2026, 10, d));
            let dates = dates.into_iter().collect();
            ops::flag_dates(h.schedule_mut_for_ids(), &ids, kind, &dates, "x").ok()?
        }
        Op::CalendarStrip(rows) => {
            let design = ksched_core::design::BarDesign {
                rows: vec![Vec::new(); *rows],
                ..Default::default()
            };
            let some = (*rows > 0).then_some(design);
            Command::Board(BoardCommand::SetCalendarStrip(some))
        }
        Op::ColorCategory(c, order) => {
            let all: Vec<_> = h.schedule().all_categories().cloned().collect();
            let mut category = pick(&all, *c)?;
            category.color = Some([*order as u8, 0, 0]);
            category.order = *order;
            Command::UpdateCategory(category)
        }
        Op::RemoveBanner(b, i) => {
            let board = pick(h.schedule().boards(), *b)?;
            let ids: Vec<_> = board.banners.keys().copied().collect();
            Command::Board(BoardCommand::RemoveBanner {
                board: board.id,
                id: pick(&ids, *i)?,
            })
        }
        Op::RemoveDayBreak(b, i) => {
            let board = pick(h.schedule().boards(), *b)?;
            let ids: Vec<_> = board.day_breaks.keys().copied().collect();
            Command::Board(BoardCommand::RemoveDayBreak {
                board: board.id,
                id: pick(&ids, *i)?,
            })
        }
        Op::AddSubBoard(b) => {
            let board = pick(h.schedule().boards(), *b)?.id;
            let id = h.schedule_mut_for_ids().new_sub_board_id();
            Command::Board(BoardCommand::InsertSubBoard {
                board,
                index: 0,
                sub: SubBoard {
                    id,
                    name: format!("S{}", id.0),
                    boneyard: false,
                    items: vec![],
                    ..Default::default()
                },
            })
        }
        Op::RemoveSubBoard(b, sb) => {
            let (board, id) = board_sub(h, *b, *sb)?;
            Command::Board(BoardCommand::RemoveSubBoard { board, id })
        }
        Op::AddBoard => {
            let n = h.schedule().boards().len();
            let name = format!("Board {n} {}", h.schedule().sheets().count());
            let board = ops::new_board(h.schedule_mut_for_ids(), &name).ok()?;
            Command::Board(BoardCommand::InsertBoard { index: n, board })
        }
        Op::DuplicateBoard(b) => {
            let src = pick(h.schedule().boards(), *b)?.id;
            let name = format!("Copy of {}", h.schedule().boards().len());
            let board = ops::duplicate_board(h.schedule_mut_for_ids(), src, &name).ok()?;
            Command::Board(BoardCommand::InsertBoard { index: 0, board })
        }
        Op::RemoveBoard(b) => Command::Board(BoardCommand::RemoveBoard(
            pick(h.schedule().boards(), *b)?.id,
        )),
        Op::Sort(b, k) => {
            let board = pick(h.schedule().boards(), *b)?;
            let sub = board.sub_boards.first()?.id;
            ops::sort_sub_board(h.schedule(), board.id, sub, &[ops::SortKey::ALL[*k]]).ok()?
        }
        Op::AddEvent(b, sb, d, len, k) => {
            use jiff::ToSpan;
            let (board, sub) = board_sub(h, *b, *sb)?;
            let start = jiff::civil::date(2026, 1, 1)
                .checked_add(i64::from(*d).days())
                .ok()?;
            let end = start.checked_add(i64::from(*len).days()).ok()?;
            let id = h.schedule_mut_for_ids().new_event_id();
            Command::Board(BoardCommand::InsertEvent {
                board,
                sub,
                event: ksched_core::Event {
                    id,
                    kind: ksched_core::EventKind::ALL[*k],
                    start,
                    end,
                    ..Default::default()
                },
            })
        }
        Op::RemoveEvent(b, sb, i) => {
            let (board, sub) = board_sub(h, *b, *sb)?;
            let ids: Vec<_> = h
                .schedule()
                .board(board)?
                .sub_board(sub)?
                .events
                .keys()
                .copied()
                .collect();
            Command::Board(BoardCommand::RemoveEvent {
                board,
                sub,
                id: pick(&ids, *i)?,
            })
        }
        Op::SetRule(b, sb, e, on) => {
            let (board, sub) = board_sub(h, *b, *sb)?;
            let element = pick(
                &h.schedule().elements().map(|e| e.id).collect::<Vec<_>>(),
                *e,
            )?;
            let rule = on.then_some(ksched_core::DoodRule {
                allow_hold: true,
                allow_drop: false,
                min_days: 2,
            });
            Command::Board(BoardCommand::SetDoodRule {
                board,
                sub,
                element,
                rule,
            })
        }
        Op::SetMoveDays(days) => {
            use jiff::ToSpan;
            let set = days
                .iter()
                .filter_map(|d| {
                    jiff::civil::date(2026, 1, 1)
                        .checked_add(i64::from(*d).days())
                        .ok()
                })
                .collect();
            Command::Board(BoardCommand::SetMoveDays(set))
        }
        Op::AddFlag(e, d, len, k) => {
            use jiff::ToSpan;
            let element = pick(&els, *e)?;
            let kinds: Vec<_> = h.schedule().red_flag_types().iter().map(|t| t.id).collect();
            let from = jiff::civil::date(2026, 1, 1)
                .checked_add(i64::from(*d).days())
                .ok()?;
            let to = from.checked_add(i64::from(*len).days()).ok()?;
            ops::add_red_flags(
                h.schedule_mut_for_ids(),
                element,
                pick(&kinds, *k)?,
                from,
                to,
                "n",
            )
            .ok()?
        }
        Op::RemoveFlag(i) => {
            let ids: Vec<_> = h.schedule().red_flags().map(|f| f.id).collect();
            Command::Board(BoardCommand::RemoveRedFlag(pick(&ids, *i)?))
        }
        Op::RemoveFlagType(i) => {
            let ids: Vec<_> = h.schedule().red_flag_types().iter().map(|t| t.id).collect();
            ops::remove_red_flag_type(h.schedule(), pick(&ids, *i)?).ok()?
        }
        Op::AddLink(a, b, retro) => {
            let link = ksched_core::ElementLink {
                target: pick(&els, *b)?,
                scope: Default::default(),
            };
            ops::add_link(h.schedule(), pick(&els, *a)?, link, *retro).ok()?
        }
        Op::RemoveLink(a, b) => {
            ops::remove_link(h.schedule(), pick(&els, *a)?, pick(&els, *b)?).ok()?
        }
        Op::AttachLinked(sh, e) => {
            ops::attach_element(h.schedule(), pick(&sheets, *sh)?, pick(&els, *e)?).ok()?
        }
        Op::AddImage(on_sheet, o, b) => {
            let image = ksched_core::schedule_image("p.png", "png", vec![*b; 3]);
            let owner = if *on_sheet {
                ops::ImageOwner::Sheet(pick(&sheets, *o)?)
            } else {
                ops::ImageOwner::Element(pick(&els, *o)?)
            };
            ops::add_image(h.schedule(), owner, image).ok()?
        }
        Op::RemoveImage(on_sheet, o, i) => {
            let (owner, shown) = if *on_sheet {
                let id = pick(&sheets, *o)?;
                (
                    ops::ImageOwner::Sheet(id),
                    h.schedule().sheet(id)?.images.clone(),
                )
            } else {
                let id = pick(&els, *o)?;
                (
                    ops::ImageOwner::Element(id),
                    h.schedule().element(id)?.images.clone(),
                )
            };
            ops::remove_image(h.schedule(), owner, &pick(&shown, *i)?).ok()?
        }
        Op::ToggleLock(i) => {
            let mut e = h.schedule().element(pick(&els, *i)?)?.clone();
            e.id_locked = !e.id_locked;
            Command::UpdateElement(e)
        }
    })
}

proptest! {
    #[test]
    fn undo_all_restores_and_redo_all_replays(ops in prop::collection::vec(op(), 0..80)) {
        let mut h = History::new(Schedule::with_builtin_categories("P"));
        let initial = h.schedule().clone();
        prop_assert_eq!(h.schedule().check_invariants(), Ok(()));

        let mut applied = 0;
        for op in &ops {
            if let Some(cmd) = build(&mut h, op) {
                let before = h.schedule().clone();
                match h.execute(cmd) {
                    Ok(()) => applied += 1,
                    Err(_) => prop_assert_eq!(h.schedule(), &before, "failed command changed state"),
                }
                // Every Board keeps its rules after every step.
                prop_assert_eq!(h.schedule().check_invariants(), Ok(()), "after {:?}", op);
            }
        }
        let finished = h.schedule().clone();

        for _ in 0..applied {
            prop_assert!(h.undo());
            prop_assert_eq!(h.schedule().check_invariants(), Ok(()));
        }
        prop_assert!(!h.can_undo());
        prop_assert_eq!(h.schedule(), &initial);

        for _ in 0..applied { prop_assert!(h.redo()); }
        prop_assert_eq!(h.schedule(), &finished);

        // What is saved is what comes back.
        let json = serde_json::to_string(&finished).expect("saves");
        let mut back: Schedule = serde_json::from_str(&json).expect("loads");
        // The bytes of the pictures are kept beside the JSON.
        for image in finished.images() {
            back.restore_image_data(&image.hash, image.data.to_vec());
        }
        prop_assert_eq!(&back, &finished);
        prop_assert_eq!(back.check_invariants(), Ok(()));
    }
}

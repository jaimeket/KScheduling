//! What the Elements and Red Flags screens do to several elements at once, and to categories. Each is
//! one command, so one undo step.

use std::collections::BTreeSet;

use jiff::civil::Date;

use crate::board_cmds::BoardCommand;
use crate::command::{Command, CommandError};
use crate::ids::{CategoryId, ElementId, RedFlagTypeId};
use crate::model::{Category, Element, ElementSort, RedFlag, Schedule};

/// Another category has this name already (whatever the case).
pub fn category_name_taken(s: &Schedule, name: &str, except: Option<CategoryId>) -> bool {
    let name = name.trim().to_lowercase();
    s.all_categories()
        .any(|c| Some(c.id) != except && c.name.trim().to_lowercase() == name)
}

/// A category to insert, below all the others.
pub fn new_category(s: &mut Schedule, name: &str) -> Result<Category, CommandError> {
    if name.trim().is_empty() || category_name_taken(s, name, None) {
        return Err(CommandError::Duplicate);
    }
    Ok(Category {
        id: s.new_category_id(),
        name: name.trim().to_string(),
        order: s.categories().map(|c| c.order).max().unwrap_or(0),
        ..Default::default()
    })
}

/// A category like this one, with its settings and properties but no elements.
pub fn duplicate_category(
    s: &mut Schedule,
    id: CategoryId,
    name: &str,
) -> Result<Category, CommandError> {
    let from = s.category(id).ok_or(CommandError::NoCategory)?.clone();
    if from.header().is_some() {
        return Err(CommandError::HeaderElement);
    }
    let new = new_category(s, name)?;
    Ok(Category {
        id: new.id,
        name: new.name,
        order: new.order,
        builtin: None,
        ..from
    })
}

/// Puts one of the user's categories in front of another of them, or last. The built-in ones keep
/// their places above.
pub fn move_category(
    s: &Schedule,
    id: CategoryId,
    before: Option<CategoryId>,
) -> Result<Command, CommandError> {
    let moved = s.category(id).ok_or(CommandError::NoCategory)?;
    if moved.builtin.is_some() {
        return Err(CommandError::Builtin);
    }
    let own = || s.categories().filter(|c| c.builtin.is_none());
    let mut order: Vec<&Category> = own().filter(|c| c.id != id).collect();
    let at = before.and_then(|b| order.iter().position(|c| c.id == b));
    order.insert(at.unwrap_or(order.len()), moved);
    let top = s.categories().filter(|c| c.builtin.is_some());
    let top = top.map(|c| c.order).max().unwrap_or(0);
    let changes = order.into_iter().zip(top + 1..).filter_map(|(c, order)| {
        let new = Category { order, ..c.clone() };
        (new != *c).then_some(Command::UpdateCategory(new))
    });
    Ok(Command::Compound(changes.collect()))
}

/// Lists the elements of a category in this order, from now on. Those left out go last.
pub fn reorder_elements(
    s: &Schedule,
    category: CategoryId,
    order: &[ElementId],
) -> Result<Command, CommandError> {
    let cat = s.category(category).ok_or(CommandError::NoCategory)?;
    let rest = crate::ops::elements_in_order(s, category);
    let rest = rest.iter().map(|e| e.id).filter(|e| !order.contains(e));
    let mut commands = Vec::new();
    if cat.sort != ElementSort::Custom {
        commands.push(Command::UpdateCategory(Category {
            sort: ElementSort::Custom,
            ..cat.clone()
        }));
    }
    for (id, order) in order.iter().copied().chain(rest).zip(1..) {
        let e = s.element(id).ok_or(CommandError::NoElement)?;
        if e.category != category {
            return Err(CommandError::NoElement);
        }
        if e.order != order {
            commands.push(Command::UpdateElement(Element { order, ..e.clone() }));
        }
    }
    Ok(Command::Compound(commands))
}

/// Locks or unlocks Board IDs.
pub fn lock_elements(s: &Schedule, ids: &[ElementId], locked: bool) -> Command {
    let found = ids.iter().filter_map(|id| s.element(*id));
    let changes = found.filter(|e| e.id_locked != locked).map(|e| {
        Command::UpdateElement(Element {
            id_locked: locked,
            ..e.clone()
        })
    });
    Command::Compound(changes.collect())
}

/// Moves elements to another category. The values of their properties go: each category has its own.
pub fn move_elements(
    s: &Schedule,
    ids: &[ElementId],
    to: CategoryId,
) -> Result<Command, CommandError> {
    s.category(to).ok_or(CommandError::NoCategory)?;
    if s.is_header(to) || ids.iter().any(|id| s.header_of(*id).is_some()) {
        return Err(CommandError::HeaderElement);
    }
    let mut commands = Vec::new();
    for id in ids {
        let e = s.element(*id).ok_or(CommandError::NoElement)?;
        if e.category != to {
            commands.push(Command::UpdateElement(Element {
                category: to,
                properties: Default::default(),
                order: 0,
                ..e.clone()
            }));
        }
    }
    Ok(Command::Compound(commands))
}

/// Makes several elements into the one to `keep`.
pub fn merge_all(
    s: &Schedule,
    keep: ElementId,
    others: &[ElementId],
) -> Result<Command, CommandError> {
    // Two of them may be on one sheet, so each merge starts from what the last one left.
    let mut trial = crate::command::History::new(s.clone());
    let mut commands = Vec::new();
    for id in others.iter().filter(|id| **id != keep) {
        let command = crate::ops::merge_elements(trial.schedule(), keep, *id)?;
        trial.execute(command.clone())?;
        commands.push(command);
    }
    Ok(Command::Compound(commands))
}

/// A red flag for each element on each date. A flag that is there already is not made twice.
pub fn flag_dates(
    s: &mut Schedule,
    elements: &[ElementId],
    kind: RedFlagTypeId,
    dates: &BTreeSet<Date>,
    note: &str,
) -> Result<Command, CommandError> {
    s.red_flag_type(kind).ok_or(CommandError::NoItem)?;
    let mut commands = Vec::new();
    for element in elements {
        s.element(*element).ok_or(CommandError::NoElement)?;
        for date in dates {
            let same = |f: &RedFlag| f.element == *element && f.date == *date && f.kind == kind;
            if s.red_flags().any(same) {
                continue;
            }
            let id = s.new_red_flag_id();
            commands.push(Command::Board(BoardCommand::InsertRedFlag(RedFlag {
                id,
                element: *element,
                date: *date,
                kind,
                note: note.trim().to_string(),
            })));
        }
    }
    Ok(Command::Compound(commands))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::History;
    use crate::ops::{elements_in_order, new_element};

    fn world() -> (History, CategoryId, Vec<ElementId>) {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let cast = h.schedule().categories().next().unwrap().id;
        let ids = ["ANA", "BEN", "CARLA"].map(|name| {
            let mut e = new_element(h.schedule_mut_for_ids(), cast, name, None).unwrap();
            e.properties.insert("Agent".into(), "X".into());
            let id = e.id;
            h.execute(Command::InsertElement(e)).unwrap();
            id
        });
        (h, cast, ids.to_vec())
    }

    fn names(h: &History, category: CategoryId) -> Vec<String> {
        let list = elements_in_order(h.schedule(), category);
        list.iter().map(|e| e.name.clone()).collect()
    }

    fn add(h: &mut History, category: Category) -> CategoryId {
        let id = category.id;
        h.execute(Command::InsertCategory(category)).unwrap();
        id
    }

    #[test]
    fn dragged_elements_stay_where_they_were_put_and_new_ones_go_last() {
        let (mut h, cast, ids) = world();
        let before = h.schedule().clone();
        let cmd = reorder_elements(h.schedule(), cast, &[ids[2], ids[0]]).unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(names(&h, cast), ["CARLA", "ANA", "BEN"]);
        let e = new_element(h.schedule_mut_for_ids(), cast, "AAA", None).unwrap();
        h.execute(Command::InsertElement(e)).unwrap();
        assert_eq!(names(&h, cast), ["CARLA", "ANA", "BEN", "AAA"]);
        h.undo();
        h.undo();
        assert_eq!(h.schedule(), &before);
        let other = h.schedule().categories().nth(1).unwrap().id;
        assert!(reorder_elements(h.schedule(), other, &ids).is_err());
    }

    #[test]
    fn several_elements_on_one_sheet_merge_into_one() {
        let (mut h, cast, ids) = world();
        let id = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(crate::model::Sheet {
            id,
            elements: ids.iter().map(|e| (*e).into()).collect(),
            ..Default::default()
        }))
        .unwrap();
        let before = h.schedule().clone();
        let cmd = merge_all(h.schedule(), ids[1], &ids).unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(names(&h, cast), ["BEN"]);
        let sheet = h.schedule().sheet(id).unwrap();
        assert_eq!(sheet.elements, [ids[1].into()]);
        h.schedule().check_invariants().unwrap();
        assert!(h.undo());
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn a_merge_keeps_the_events_red_flags_and_links_of_the_others() {
        use crate::board::{Event, EventKind};
        use crate::model::ElementLink;
        let (mut h, _, ids) = world();
        let day = jiff::civil::date(2027, 3, 1);
        let kind = h.schedule().red_flag_types()[1].id;
        let on = |d: Date| BTreeSet::from([d]);
        // ANA and BEN are both flagged on the first day, ANA alone on the second.
        for (who, date) in [(&ids[..2], day), (&ids[..1], day.tomorrow().unwrap())] {
            let cmd = flag_dates(h.schedule_mut_for_ids(), who, kind, &on(date), "away").unwrap();
            h.execute(cmd).unwrap();
        }
        let (board, sub) = {
            let b = h.schedule().boards().iter().next().unwrap();
            (b.id, b.sub_boards[0].id)
        };
        for elements in [vec![ids[0]], vec![ids[0], ids[1], ids[2]]] {
            let id = h.schedule_mut_for_ids().new_event_id();
            let event = Event {
                id,
                kind: EventKind::Travel,
                name: "Flight".into(),
                start: day,
                end: day,
                color: [0; 3],
                elements,
            };
            h.execute(Command::Board(BoardCommand::InsertEvent {
                board,
                sub,
                event,
            }))
            .unwrap();
        }
        let mut carla = h.schedule().element(ids[2]).unwrap().clone();
        carla.links.push(ElementLink {
            target: ids[0],
            scope: Default::default(),
        });
        h.execute(Command::UpdateElement(carla)).unwrap();

        let before = h.schedule().clone();
        let cmd = merge_all(h.schedule(), ids[1], &ids[..2]).unwrap();
        h.execute(cmd).unwrap();
        let s = h.schedule();
        assert!(s.red_flags().all(|f| f.element == ids[1]));
        assert_eq!(s.red_flags().count(), 2);
        let events = &s.board(board).unwrap().sub_board(sub).unwrap().events;
        let who: Vec<_> = events.values().map(|e| e.elements.clone()).collect();
        assert_eq!(who, [vec![ids[1]], vec![ids[1], ids[2]]]);
        assert_eq!(s.element(ids[2]).unwrap().links[0].target, ids[1]);
        s.check_invariants().unwrap();
        assert!(h.undo());
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn moving_elements_drops_their_property_values_and_header_ones_stay() {
        let (mut h, _, ids) = world();
        let props = h.schedule().categories().nth(6).unwrap().id;
        let cmd = move_elements(h.schedule(), &ids[..2], props).unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(names(&h, props), ["ANA", "BEN"]);
        let moved = h.schedule().element(ids[0]).unwrap();
        assert!(moved.properties.is_empty());
        assert!(h.undo());
        assert_eq!(h.schedule().element(ids[0]).unwrap().properties.len(), 1);
        let set = h.schedule().header_categories().next().unwrap().id;
        assert_eq!(
            move_elements(h.schedule(), &ids, set),
            Err(CommandError::HeaderElement)
        );
    }

    #[test]
    fn categories_are_copied_and_reordered_but_the_built_in_ones_stay_first() {
        let (mut h, cast, _) = world();
        let mut ids = Vec::new();
        for name in ["Drones", "Boats"] {
            let c = new_category(h.schedule_mut_for_ids(), name).unwrap();
            ids.push(add(&mut h, c));
        }
        let copy = duplicate_category(h.schedule_mut_for_ids(), cast, "Day Players").unwrap();
        assert!(copy.auto_board_id && copy.builtin.is_none());
        ids.push(add(&mut h, copy));
        let own = |h: &History| -> Vec<String> {
            let all = h.schedule().categories();
            all.skip(24).map(|c| c.name.clone()).collect()
        };
        assert_eq!(own(&h), ["Drones", "Boats", "Day Players"]);
        let cmd = move_category(h.schedule(), ids[2], Some(ids[0])).unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(own(&h), ["Day Players", "Drones", "Boats"]);
        // One made later goes below them all.
        let c = new_category(h.schedule_mut_for_ids(), "Zeppelins").unwrap();
        add(&mut h, c);
        assert_eq!(own(&h).last().unwrap(), "Zeppelins");
        assert_eq!(
            move_category(h.schedule(), cast, None),
            Err(CommandError::Builtin)
        );
        let taken = new_category(h.schedule_mut_for_ids(), " props ");
        assert_eq!(taken, Err(CommandError::Duplicate), "names are unique");
    }

    #[test]
    fn flags_go_on_every_chosen_date_once() {
        let (mut h, _, ids) = world();
        let kind = h.schedule().red_flag_types()[1].id;
        let day = |d| jiff::civil::date(2026, 10, d);
        let dates = BTreeSet::from([day(3), day(9)]);
        let add = |h: &mut History, dates: &BTreeSet<Date>| {
            let ids_ = h.schedule_mut_for_ids();
            let cmd = flag_dates(ids_, &ids[..2], kind, dates, " away ").unwrap();
            h.execute(cmd).unwrap();
            h.schedule().red_flags().count()
        };
        assert_eq!(add(&mut h, &dates), 4);
        assert_eq!(add(&mut h, &BTreeSet::from([day(9), day(10)])), 6);
        assert!(h.schedule().red_flags().all(|f| f.note == "away"));
        h.undo();
        assert_eq!(h.schedule().red_flags().count(), 4);
    }

    #[test]
    fn the_picture_that_prints_is_the_marked_one_or_the_newest() {
        let mut e = Element {
            images: vec!["old".into(), "new".into()],
            ..Default::default()
        };
        assert_eq!(e.printed_image().unwrap(), "new");
        e.report_image = Some("old".into());
        assert_eq!(e.printed_image().unwrap(), "old");
        e.report_image = Some("gone".into());
        assert_eq!(e.printed_image().unwrap(), "new");
    }
}

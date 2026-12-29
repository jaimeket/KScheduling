//! How many of a category a scene or a day needs.
//!
//! - *Daily*: what to order for the day. Each number entered on a sheet is added, unless "Use in
//!   Daily Qty" is unticked there (thirty extras reused from the scene before). A total that leaves
//!   something out is [`partial`](Quantity::partial) and is marked with `*`.
//! - *Full*: everything, reuse included.
//!
//! An element with no number is one person or thing. It counts once a day, in however many scenes
//! it is. The manual only describes entered numbers, so this last rule is ours.

use std::collections::BTreeMap;

use ksched_core::{CategoryId, ElementId, Schedule, Sheet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quantity {
    pub total: u32,
    /// Something was left out.
    pub partial: bool,
}

impl Quantity {
    /// As a day's total. With something left out, 0 or 1 would be misleading: only `*` shows.
    pub fn text(self) -> String {
        match (self.total, self.partial) {
            (0 | 1, true) => "*".into(),
            _ => self.number(),
        }
    }

    /// As a total over several days: always the number, with `*` if something was left out.
    pub fn number(self) -> String {
        format!("{}{}", self.total, if self.partial { "*" } else { "" })
    }
}

#[derive(Default)]
struct Count {
    entered: Option<u32>,
    /// It is on a sheet that gives no number.
    present: bool,
    partial: bool,
}

/// The daily quantity of each element of `category` in these scenes.
fn count<'a>(
    s: &Schedule,
    category: CategoryId,
    sheets: impl IntoIterator<Item = &'a Sheet>,
) -> BTreeMap<ElementId, Count> {
    // With the category's own "Use in Daily Quantity" off, the boxes on the sheets are hidden, so
    // they must not change the total.
    let boxes = s
        .category(category)
        .is_some_and(|c| c.use_in_daily_quantity);
    let mut map: BTreeMap<ElementId, Count> = BTreeMap::new();
    for sheet in sheets {
        for a in &sheet.elements {
            if s.element(a.element).is_none_or(|e| e.category != category) {
                continue;
            }
            let c = map.entry(a.element).or_default();
            if boxes && !a.in_daily_qty {
                c.partial = true;
            } else if let Some(n) = a.quantity {
                c.entered = Some(c.entered.unwrap_or(0).saturating_add(n));
            } else {
                c.present = true;
            }
        }
        for e in sheet.header.values() {
            if s.element(*e).is_some_and(|e| e.category == category) {
                map.entry(*e).or_default().present = true;
            }
        }
    }
    map
}

impl std::ops::Add for Quantity {
    type Output = Quantity;

    fn add(self, o: Quantity) -> Quantity {
        Quantity {
            total: self.total.saturating_add(o.total),
            partial: self.partial || o.partial,
        }
    }
}

impl std::iter::Sum for Quantity {
    fn sum<I: Iterator<Item = Quantity>>(all: I) -> Quantity {
        all.fold(Quantity::default(), std::ops::Add::add)
    }
}

impl From<Count> for Quantity {
    fn from(c: Count) -> Self {
        Quantity {
            total: c.entered.unwrap_or(u32::from(c.present)),
            partial: c.partial,
        }
    }
}

/// The scenes of one day (or a single scene): the total of a category.
pub fn daily<'a>(
    s: &Schedule,
    category: CategoryId,
    sheets: impl IntoIterator<Item = &'a Sheet>,
) -> Quantity {
    let elements = count(s, category, sheets);
    elements.into_values().map(Quantity::from).sum()
}

/// Everything entered for a category in these scenes, reuse included. Without a number, an element
/// counts in each scene.
pub fn full<'a>(
    s: &Schedule,
    category: CategoryId,
    sheets: impl IntoIterator<Item = &'a Sheet>,
) -> Quantity {
    let of = |id: ElementId| s.element(id).is_some_and(|e| e.category == category);
    let total = sheets
        .into_iter()
        .flat_map(|sheet| {
            let header = sheet.header.values().filter(|e| of(**e)).map(|_| 1);
            let panels = sheet.elements.iter().filter(|a| of(a.element));
            panels.map(|a| a.count()).chain(header)
        })
        .fold(0, u32::saturating_add);
    Quantity {
        total,
        partial: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::command::Command;
    use ksched_core::{Assignment, Element, History, Sheet};

    struct World {
        h: History,
        extras: CategoryId,
        props: CategoryId,
    }

    impl World {
        /// Extras of the day, props of the day, and both with reuse included.
        fn counts(&self) -> [String; 4] {
            let s = self.h.schedule();
            [
                daily(s, self.extras, s.sheets()).text(),
                daily(s, self.props, s.sheets()).text(),
                full(s, self.extras, s.sheets()).text(),
                full(s, self.props, s.sheets()).text(),
            ]
        }
    }

    /// Four scenes, each with the passengers and what `on` says of them, and a prop with no number.
    fn world(on: [(Option<u32>, bool); 4]) -> World {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let nth = |h: &History, n| h.schedule().categories().nth(n).unwrap().id;
        let (extras, props) = (nth(&h, 1), nth(&h, 6));
        let mut add = |category, name: &str| {
            let id = h.schedule_mut_for_ids().new_element_id();
            h.execute(Command::InsertElement(Element {
                id,
                category,
                name: name.into(),
                ..Default::default()
            }))
            .unwrap();
            id
        };
        let (crowd, gun) = (add(extras, "PASSENGERS"), add(props, "GUN"));
        for (quantity, in_daily_qty) in on {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                set: "PLATFORM".into(),
                elements: vec![
                    Assignment {
                        element: crowd,
                        quantity,
                        in_daily_qty,
                    },
                    gun.into(),
                ],
                ..Default::default()
            }))
            .unwrap();
        }
        World { h, extras, props }
    }

    #[test]
    fn every_ticked_number_is_added() {
        // The manual's example: thirty in each of four scenes is 120 unless reuse is unticked.
        assert_eq!(
            world([(Some(30), true); 4]).counts(),
            ["120", "1", "120", "4"]
        );
        let (new, reused) = ((Some(30), true), (Some(30), false));
        let w = world([new, reused, reused, reused]);
        assert_eq!(w.counts(), ["30*", "1", "120", "4"]);
    }

    #[test]
    fn without_a_number_an_element_counts_once_a_day() {
        assert_eq!(world([(None, true); 4]).counts(), ["1", "1", "4", "4"]);
        // A number on one of the sheets says more than its absence on the others.
        let w = world([(None, true), (Some(12), true), (None, true), (None, true)]);
        assert_eq!(w.counts()[0], "12");
    }

    #[test]
    fn a_partial_total_of_none_or_one_is_only_the_mark() {
        assert_eq!(world([(Some(30), false); 4]).counts()[0], "*");
        let one = Quantity {
            total: 1,
            partial: true,
        };
        assert_eq!((one.text(), one.number()), ("*".into(), "1*".into()));
        assert_eq!(Quantity::default().text(), "0");
    }

    #[test]
    fn with_the_category_switched_off_the_boxes_change_nothing() {
        let mut w = world([(Some(30), false); 4]);
        let mut c = w.h.schedule().category(w.extras).unwrap().clone();
        c.use_in_daily_quantity = false;
        w.h.execute(Command::UpdateCategory(c)).unwrap();
        assert_eq!(w.counts()[0], "120");
    }

    #[test]
    fn sets_and_locations_count_once_too() {
        let w = world([(None, true); 4]);
        let s = w.h.schedule();
        let set = s.header_category(ksched_core::HeaderKey::Set).unwrap().id;
        assert_eq!(daily(s, set, s.sheets()).text(), "1");
        assert_eq!(full(s, set, s.sheets()).text(), "4");
    }
}

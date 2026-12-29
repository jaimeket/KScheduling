//! What the One-line Schedule, the One-line Vertical and the Shooting Schedule share: the days of one
//! or several Sub-Boards, in the order they print.

use ksched_core::{ElementId, Item, Sheet, SubBoard};
use ksched_engine::{Calendar, DayInfo};

use super::{Ctx, Segment, segments};
use crate::defs::PageBreak;

/// A day of a Sub-Board, or its strips below the last Day Break.
pub(super) struct Part {
    /// Which of the Sub-Boards of [`Days`].
    pub unit: usize,
    pub items: Vec<Item>,
    /// Index into the days of the unit's calendar.
    pub day: Option<usize>,
    pub page_break: bool,
}

pub(super) struct Days<'a> {
    pub units: Vec<(&'a SubBoard, Calendar)>,
    pub parts: Vec<Part>,
}

impl Days<'_> {
    pub fn day(&self, part: &Part) -> Option<&DayInfo> {
        self.units[part.unit].1.days.get(part.day?)
    }

    /// Several units: each day says whose it is.
    pub fn merged(&self) -> bool {
        self.units.len() > 1
    }
}

/// Whether the element filter lets a scene through.
fn passes(filter: &[ElementId], sheet: Option<&Sheet>) -> bool {
    filter.is_empty() || sheet.is_some_and(|x| filter.iter().any(|e| x.has(*e)))
}

/// The days that print. Those of several Sub-Boards are merged by date; strips without a date come
/// last, one Sub-Board after the other.
pub(super) fn days<'a>(ctx: &Ctx<'a>) -> Days<'a> {
    let def = ctx.def;
    // Elements that were deleted since the filter was set do not count.
    let known = def.elements.iter().copied();
    let filter: Vec<ElementId> = known.filter(|e| ctx.s.element(*e).is_some()).collect();
    let has_range = def.from.is_some() || def.to.is_some();
    let mut units = Vec::new();
    let mut parts = Vec::new();
    for (unit, sub) in ctx.subs.iter().enumerate() {
        let calendar = ctx.calendar(sub);
        let segs = match &def.only_items {
            Some(only) => {
                let chosen = sub.items.iter().filter(|i| only.contains(i));
                vec![Segment {
                    items: chosen.copied().collect(),
                    day: None,
                }]
            }
            None => segments(&sub.items),
        };
        for seg in segs {
            let date = seg.day.and_then(|d| calendar.days.get(d)?.date);
            if has_range && !ctx.in_range(date) {
                continue;
            }
            let shown = |i: &Item| match i {
                Item::Strip(id) => passes(&filter, ctx.s.sheet(*id)),
                _ => true,
            };
            let items: Vec<Item> = seg.items.into_iter().filter(shown).collect();
            let strips = items.iter().any(|i| matches!(i, Item::Strip(_)));
            let selection = def.only_items.is_some();
            if items.is_empty()
                || (!strips && !selection && (def.skip_empty_days || !filter.is_empty()))
            {
                continue;
            }
            let part = Part {
                unit,
                items,
                day: seg.day,
                page_break: false,
            };
            parts.push((date, part));
        }
        units.push((*sub, calendar));
    }
    if units.len() > 1 {
        // The sort is stable: within a date the units keep their order.
        parts.sort_by_key(|(date, _)| (date.is_none(), *date));
    }
    if def.page_break == PageBreak::PerDay {
        let mut before = None;
        for (date, part) in &mut parts {
            let same_date = before == Some(*date) && date.is_some();
            part.page_break = before.is_some() && !same_date;
            before = Some(*date);
        }
    }
    Days {
        units,
        parts: parts.into_iter().map(|p| p.1).collect(),
    }
}

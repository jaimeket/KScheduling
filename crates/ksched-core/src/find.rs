//! Advanced Find & Replace (program.md §3.11): find sheets by Category, Synopsis, Set, Location,
//! D/N, Episode or Unit with equal / not equal / starts with / contains rules joined by AND or
//! OR, and replace in the matches.

use crate::command::{Command, CommandError};
use crate::ids::{CategoryId, ElementId, SheetId};
use crate::model::{Schedule, Sheet};
use crate::ops;
use crate::values::{PageCount, ScreenTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindField {
    /// The elements of a category.
    Category(CategoryId),
    Synopsis,
    Set,
    Location,
    DayNight,
    Episode,
    Unit,
    SceneNumber,
    IntExt,
    ScriptDay,
    Sequence,
    Comments,
    /// The page count: compared as a number, and not replaced.
    Pages,
    ScreenTime,
}

impl FindField {
    /// Pages and times are found by size (`from` a number `to` another), not by their letters.
    pub fn is_number(self) -> bool {
        matches!(self, FindField::Pages | FindField::ScreenTime)
    }

    /// The value of a sheet: eighths, or seconds. `None` when none was entered.
    fn number(self, sheet: &Sheet) -> Option<u32> {
        match self {
            FindField::Pages => Some(sheet.pages.eighths()),
            FindField::ScreenTime => sheet.screen_time.map(|t| t.seconds()),
            _ => None,
        }
    }

    /// The number a user typed: `1 4/8`, or `1:30`.
    pub fn parse(self, text: &str) -> Option<u32> {
        let text = text.trim();
        match self {
            FindField::Pages => text.parse::<PageCount>().ok().map(|p| p.eighths()),
            FindField::ScreenTime => text.parse::<ScreenTime>().ok().map(|t| t.seconds()),
            _ => None,
        }
    }

    fn text(self, sheet: &Sheet) -> Option<&str> {
        match self {
            FindField::Category(_) | FindField::Pages | FindField::ScreenTime => None,
            FindField::SceneNumber => Some(&sheet.scene_number),
            FindField::IntExt => Some(&sheet.int_ext),
            FindField::ScriptDay => Some(&sheet.script_day),
            FindField::Sequence => Some(&sheet.sequence),
            FindField::Comments => Some(&sheet.comments),
            FindField::Synopsis => Some(&sheet.description),
            FindField::Set => Some(&sheet.set),
            FindField::Location => Some(&sheet.location),
            FindField::DayNight => Some(&sheet.time_of_day),
            FindField::Episode => Some(&sheet.episode),
            FindField::Unit => Some(&sheet.unit),
        }
    }

    fn text_mut(self, sheet: &mut Sheet) -> Option<&mut String> {
        match self {
            FindField::Category(_) | FindField::Pages | FindField::ScreenTime => None,
            FindField::SceneNumber => Some(&mut sheet.scene_number),
            FindField::IntExt => Some(&mut sheet.int_ext),
            FindField::ScriptDay => Some(&mut sheet.script_day),
            FindField::Sequence => Some(&mut sheet.sequence),
            FindField::Comments => Some(&mut sheet.comments),
            FindField::Synopsis => Some(&mut sheet.description),
            FindField::Set => Some(&mut sheet.set),
            FindField::Location => Some(&mut sheet.location),
            FindField::DayNight => Some(&mut sheet.time_of_day),
            FindField::Episode => Some(&mut sheet.episode),
            FindField::Unit => Some(&mut sheet.unit),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindOp {
    Equals,
    NotEquals,
    StartsWith,
    Contains,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join {
    #[default]
    And,
    Or,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindRule {
    pub field: FindField,
    /// Not used for a number, which is always a range.
    pub op: FindOp,
    /// What to look for, or the least number. Empty for no least.
    pub value: String,
    /// The greatest number. Empty for no greatest.
    pub to: String,
}

impl FindRule {
    /// Whether the numbers of a range can be read, and are the right way round.
    pub fn is_valid(&self) -> bool {
        if !self.field.is_number() {
            return true;
        }
        let read = |text: &str| match text.trim() {
            "" => Ok(None),
            text => self.field.parse(text).map(Some).ok_or(()),
        };
        match (read(&self.value), read(&self.to)) {
            (Ok(Some(from)), Ok(Some(to))) => from <= to,
            (Ok(from), Ok(to)) => from.is_some() || to.is_some(),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindQuery {
    pub rules: Vec<FindRule>,
    pub join: Join,
    pub case_sensitive: bool,
}

fn norm(s: &str, case_sensitive: bool) -> String {
    if case_sensitive {
        s.trim().to_string()
    } else {
        s.trim().to_lowercase()
    }
}

fn text_matches(op: FindOp, have: &str, want: &str, case_sensitive: bool) -> bool {
    let (have, want) = (norm(have, case_sensitive), norm(want, case_sensitive));
    match op {
        FindOp::Equals => have == want,
        FindOp::NotEquals => have != want,
        FindOp::StartsWith => have.starts_with(&want),
        FindOp::Contains => have.contains(&want),
    }
}

/// The names of the elements of `category` on a sheet.
fn names<'a>(s: &'a Schedule, sheet: &Sheet, category: CategoryId) -> Vec<&'a str> {
    sheet
        .all_element_ids()
        .filter_map(|e| s.element(e))
        .filter(|e| e.category == category)
        .map(|e| e.name.as_str())
        .collect()
}

fn rule_matches(s: &Schedule, sheet: &Sheet, rule: &FindRule, case_sensitive: bool) -> bool {
    match rule.field {
        field if field.is_number() => {
            let Some(have) = field.number(sheet).filter(|_| rule.is_valid()) else {
                return false;
            };
            field.parse(&rule.value).is_none_or(|from| have >= from)
                && field.parse(&rule.to).is_none_or(|to| have <= to)
        }
        FindField::Category(cat) => {
            let names = names(s, sheet, cat);
            match rule.op {
                // "Not equal" holds when none of the elements has that name.
                FindOp::NotEquals => names
                    .iter()
                    .all(|n| text_matches(FindOp::Equals, n, &rule.value, case_sensitive).not()),
                op => names
                    .iter()
                    .any(|n| text_matches(op, n, &rule.value, case_sensitive)),
            }
        }
        field => text_matches(
            rule.op,
            field.text(sheet).unwrap_or(""),
            &rule.value,
            case_sensitive,
        ),
    }
}

trait Not {
    fn not(self) -> bool;
}
impl Not for bool {
    fn not(self) -> bool {
        !self
    }
}

/// The sheets matching the query, in sheet order. An empty query matches nothing.
pub fn find_sheets(s: &Schedule, q: &FindQuery) -> Vec<SheetId> {
    if q.rules.is_empty() {
        return Vec::new();
    }
    s.sheets()
        .filter(|sheet| {
            let mut hits = q
                .rules
                .iter()
                .map(|r| rule_matches(s, sheet, r, q.case_sensitive));
            match q.join {
                Join::And => hits.all(|h| h),
                Join::Or => hits.any(|h| h),
            }
        })
        .map(|sh| sh.id)
        .collect()
}

/// Warnings to show before a replace runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceWarning {
    /// A blank replacement on a category field unlinks elements from the sheets.
    BlankUnlinksElements,
    /// A blank replacement on a text field blanks it.
    BlankClearsText,
}

pub fn warnings(q: &FindQuery, chosen: &[usize], replacement: &str) -> Vec<ReplaceWarning> {
    let mut out = Vec::new();
    if replacement.trim().is_empty() {
        for i in chosen {
            let Some(rule) = q.rules.get(*i) else {
                continue;
            };
            let w = match rule.field {
                FindField::Category(_) => ReplaceWarning::BlankUnlinksElements,
                _ => ReplaceWarning::BlankClearsText,
            };
            if !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

/// Replaces in the sheets matching `q`, for the rules at `chosen`.
///
/// - Text fields: occurrences of the rule's value become `replacement`. For *equal* and *not
///   equal* the whole field is replaced. A blank replacement blanks the field.
/// - Category fields: matching elements are swapped for the element named `replacement` (created
///   in the category if needed, at the same place on the sheet). A blank replacement only
///   unlinks them.
pub fn replace(
    s: &mut Schedule,
    q: &FindQuery,
    chosen: &[usize],
    replacement: &str,
) -> Result<Command, CommandError> {
    let replacement = replacement.trim();
    let matched = find_sheets(s, q);
    let mut commands: Vec<Command> = Vec::new();
    // New elements are created once, at the start, and shared by every sheet.
    let mut created: Vec<(CategoryId, ElementId)> = Vec::new();
    let mut updates: Vec<Sheet> = Vec::new();

    for id in matched {
        let Some(original) = s.sheet(id).cloned() else {
            continue;
        };
        let mut sheet = original.clone();
        for i in chosen {
            let Some(rule) = q.rules.get(*i) else {
                continue;
            };
            // With OR a sheet may match through another rule: a rule only changes the sheets it
            // matched itself.
            if !rule_matches(s, &original, rule, q.case_sensitive) {
                continue;
            }
            match rule.field {
                FindField::Category(cat) => {
                    let hits: Vec<ElementId> = sheet
                        .element_ids()
                        .filter(|e| {
                            s.element(*e).is_some_and(|el| {
                                el.category == cat
                                    && match rule.op {
                                        FindOp::NotEquals => true,
                                        op => text_matches(
                                            op,
                                            &el.name,
                                            &rule.value,
                                            q.case_sensitive,
                                        ),
                                    }
                            })
                        })
                        .collect();
                    if hits.is_empty() {
                        continue;
                    }
                    let target = if replacement.is_empty() {
                        None
                    } else {
                        let existing = s
                            .elements()
                            .find(|e| e.category == cat && e.name.eq_ignore_ascii_case(replacement))
                            .map(|e| e.id)
                            .or_else(|| created.iter().find(|(c, _)| *c == cat).map(|(_, e)| *e));
                        Some(match existing {
                            Some(e) => e,
                            None => {
                                let element = ops::new_element(s, cat, replacement, None)?;
                                let new = element.id;
                                commands.push(Command::InsertElement(element));
                                created.push((cat, new));
                                new
                            }
                        })
                    };
                    let first = sheet
                        .elements
                        .iter()
                        .position(|a| hits.contains(&a.element))
                        .unwrap_or(0);
                    sheet.elements.retain(|a| !hits.contains(&a.element));
                    if let Some(t) = target
                        && !sheet.has(t)
                    {
                        sheet
                            .elements
                            .insert(first.min(sheet.elements.len()), t.into());
                    }
                }
                field => {
                    let Some(text) = field.text_mut(&mut sheet) else {
                        continue;
                    };
                    *text = if replacement.is_empty() {
                        String::new()
                    } else if matches!(rule.op, FindOp::Equals | FindOp::NotEquals) {
                        replacement.to_string()
                    } else {
                        replace_in(text, &rule.value, replacement, q.case_sensitive)
                    };
                }
            }
        }
        if sheet != original {
            updates.push(sheet);
        }
    }
    commands.extend(updates.into_iter().map(Command::UpdateSheet));
    Ok(Command::Compound(commands))
}

/// One text a replace would change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub sheet: SheetId,
    pub field: FindField,
    pub from: String,
    pub to: String,
}

/// What [`replace`] would do, without doing it.
pub fn preview(s: &Schedule, q: &FindQuery, chosen: &[usize], replacement: &str) -> Vec<Change> {
    let mut after = s.clone();
    let done = replace(&mut after, q, chosen, replacement).and_then(|c| c.apply(&mut after));
    if done.is_err() {
        return Vec::new();
    }
    let mut fields: Vec<FindField> = Vec::new();
    for rule in chosen.iter().filter_map(|i| q.rules.get(*i)) {
        if !fields.contains(&rule.field) {
            fields.push(rule.field);
        }
    }
    let text = |s: &Schedule, sheet: &Sheet, field: FindField| match field {
        FindField::Category(c) => names(s, sheet, c).join(", "),
        field => field.text(sheet).unwrap_or_default().to_string(),
    };
    let mut out = Vec::new();
    for old in s.sheets() {
        let Some(new) = after.sheet(old.id) else {
            continue;
        };
        for field in &fields {
            let (from, to) = (text(s, old, *field), text(&after, new, *field));
            if from != to {
                out.push(Change {
                    sheet: old.id,
                    field: *field,
                    from,
                    to,
                });
            }
        }
    }
    out
}

/// Replaces every occurrence of `find` in `text` (optionally ignoring case).
fn replace_in(text: &str, find: &str, with: &str, case_sensitive: bool) -> String {
    let find = find.trim();
    if find.is_empty() {
        return text.to_string();
    }
    if case_sensitive {
        return text.replace(find, with);
    }
    let (lower, needle) = (text.to_lowercase(), find.to_lowercase());
    // Lowercasing can change byte lengths for some letters: fall back to a simple scan.
    if lower.len() != text.len() {
        return text.replace(find, with);
    }
    let mut out = String::new();
    let mut at = 0;
    while let Some(pos) = lower[at..].find(&needle) {
        out.push_str(&text[at..at + pos]);
        out.push_str(with);
        at += pos + needle.len();
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::History;

    fn world() -> (History, CategoryId, Vec<SheetId>, Vec<ElementId>) {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let cast = h.schedule().categories().next().unwrap().id;
        let mut els = Vec::new();
        for n in ["ANA", "ANNA", "BEN"] {
            let e = ops::new_element(h.schedule_mut_for_ids(), cast, n, None).unwrap();
            els.push(e.id);
            h.execute(Command::InsertElement(e)).unwrap();
        }
        let rows = [
            (
                "KITCHEN",
                "DAY",
                "Ana cooks in the Kitchen.",
                "EP1",
                vec![els[0], els[2]],
            ),
            ("kitchen garden", "NIGHT", "Ben waits.", "EP2", vec![els[1]]),
            ("ROOF", "DAY", "", "EP1", vec![els[2]]),
        ];
        let mut sheets = Vec::new();
        for (set, tod, syn, ep, elements) in rows {
            let id = h.schedule_mut_for_ids().new_sheet_id();
            h.execute(Command::InsertSheet(Sheet {
                id,
                set: set.into(),
                time_of_day: tod.into(),
                description: syn.into(),
                episode: ep.into(),
                elements: elements.into_iter().map(Into::into).collect(),
                ..Default::default()
            }))
            .unwrap();
            sheets.push(id);
        }
        (h, cast, sheets, els)
    }

    fn rule(field: FindField, op: FindOp, value: &str) -> FindRule {
        FindRule {
            field,
            op,
            value: value.into(),
            to: String::new(),
        }
    }

    #[test]
    fn pages_and_screen_time_are_found_by_range() {
        let (mut h, _, sheets, _) = world();
        for (id, eighths, seconds) in [(0, 3, Some(45)), (1, 12, Some(90)), (2, 20, None)] {
            let mut sheet = h.schedule().sheet(sheets[id]).unwrap().clone();
            sheet.pages = PageCount::from_eighths(eighths);
            sheet.screen_time = seconds.map(ScreenTime::from_seconds);
            h.execute(Command::UpdateSheet(sheet)).unwrap();
        }
        let found = |field, from: &str, to: &str| {
            let rule = FindRule {
                to: to.into(),
                ..rule(field, FindOp::Equals, from)
            };
            find_sheets(h.schedule(), &query(vec![rule], Join::And))
        };
        assert_eq!(found(FindField::Pages, "1", "2 4/8"), sheets[1..]);
        assert_eq!(found(FindField::Pages, "", "1 4/8"), sheets[..2]);
        assert_eq!(found(FindField::Pages, "2", ""), sheets[2..]);
        assert_eq!(found(FindField::ScreenTime, "1:00", ""), [sheets[1]]);
        assert_eq!(
            found(FindField::ScreenTime, "", "9:00"),
            sheets[..2],
            "a scene without a time is not a short one"
        );
        for (from, to) in [("", ""), ("2", "1"), ("two", "")] {
            assert!(found(FindField::Pages, from, to).is_empty(), "{from}-{to}");
        }
    }

    #[test]
    fn a_preview_says_what_would_change_and_changes_nothing() {
        let (mut h, cast, sheets, _) = world();
        let q = query(
            vec![
                rule(FindField::Set, FindOp::Contains, "kitchen"),
                rule(FindField::Category(cast), FindOp::Equals, "ana"),
            ],
            Join::Or,
        );
        let before = h.schedule().clone();
        let changes = preview(h.schedule(), &q, &[0, 1], "PANTRY");
        assert_eq!(h.schedule(), &before);
        let texts: Vec<_> = changes
            .iter()
            .map(|c| (c.sheet, c.from.as_str(), c.to.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                (sheets[0], "KITCHEN", "PANTRY"),
                (sheets[0], "ANA, BEN", "PANTRY, BEN"),
                (sheets[1], "kitchen garden", "PANTRY garden"),
            ]
        );
        let cmd = replace(h.schedule_mut_for_ids(), &q, &[0, 1], "PANTRY").unwrap();
        h.execute(cmd).unwrap();
        let set = |i: usize| h.schedule().sheet(sheets[i]).unwrap().set.clone();
        assert_eq!([set(0), set(1)], ["PANTRY", "PANTRY garden"]);
    }

    fn query(rules: Vec<FindRule>, join: Join) -> FindQuery {
        FindQuery {
            rules,
            join,
            case_sensitive: false,
        }
    }

    #[test]
    fn rules_match_with_each_operator_and_ignore_case_by_default() {
        let (h, cast, sheets, _) = world();
        let s = h.schedule();
        let f = |r| find_sheets(s, &query(vec![r], Join::And));
        assert_eq!(
            f(rule(FindField::Set, FindOp::Equals, "kitchen")),
            [sheets[0]]
        );
        assert_eq!(
            f(rule(FindField::Set, FindOp::StartsWith, "KITCHEN")),
            [sheets[0], sheets[1]]
        );
        assert_eq!(
            f(rule(FindField::Set, FindOp::Contains, "garden")),
            [sheets[1]]
        );
        assert_eq!(
            f(rule(FindField::DayNight, FindOp::NotEquals, "day")),
            [sheets[1]]
        );
        assert_eq!(
            f(rule(FindField::Episode, FindOp::Equals, "EP1")),
            [sheets[0], sheets[2]]
        );
        assert_eq!(
            f(rule(FindField::Category(cast), FindOp::Equals, "ben")),
            [sheets[0], sheets[2]]
        );
        assert_eq!(
            f(rule(FindField::Category(cast), FindOp::Contains, "ann")),
            [sheets[1]]
        );
        assert_eq!(
            f(rule(FindField::Category(cast), FindOp::NotEquals, "BEN")),
            [sheets[1]]
        );
        assert!(find_sheets(s, &query(vec![], Join::And)).is_empty());
        let sensitive = FindQuery {
            rules: vec![rule(FindField::Set, FindOp::Equals, "kitchen")],
            case_sensitive: true,
            ..Default::default()
        };
        assert!(
            find_sheets(s, &sensitive).is_empty(),
            "the set is KITCHEN in capitals"
        );
    }

    #[test]
    fn and_needs_every_rule_and_or_any() {
        let (h, cast, sheets, _) = world();
        let rules = vec![
            rule(FindField::Episode, FindOp::Equals, "EP1"),
            rule(FindField::Category(cast), FindOp::Equals, "BEN"),
        ];
        assert_eq!(
            find_sheets(h.schedule(), &query(rules.clone(), Join::And)),
            [sheets[0], sheets[2]]
        );
        let rules = vec![
            rule(FindField::Set, FindOp::Equals, "ROOF"),
            rule(FindField::Episode, FindOp::Equals, "EP2"),
        ];
        assert_eq!(
            find_sheets(h.schedule(), &query(rules, Join::Or)),
            [sheets[1], sheets[2]]
        );
    }

    #[test]
    fn replacing_text_changes_only_matches_and_undoes_in_one_step() {
        let (mut h, _, sheets, _) = world();
        let q = query(
            vec![rule(FindField::Synopsis, FindOp::Contains, "kitchen")],
            Join::And,
        );
        let before = h.schedule().clone();
        let cmd = replace(h.schedule_mut_for_ids(), &q, &[0], "Pantry").unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(
            h.schedule().sheet(sheets[0]).unwrap().description,
            "Ana cooks in the Pantry."
        );
        assert_eq!(
            h.schedule().sheet(sheets[1]).unwrap().description,
            "Ben waits."
        );
        h.undo();
        assert_eq!(h.schedule(), &before);

        // Equals replaces the whole field.
        let q = query(
            vec![rule(FindField::Set, FindOp::Equals, "roof")],
            Join::And,
        );
        let cmd = replace(h.schedule_mut_for_ids(), &q, &[0], "ROOFTOP").unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(h.schedule().sheet(sheets[2]).unwrap().set, "ROOFTOP");
    }

    #[test]
    fn a_blank_replacement_blanks_text_and_unlinks_elements_with_warnings() {
        let (mut h, cast, sheets, els) = world();
        let q = query(
            vec![
                rule(FindField::Set, FindOp::Contains, "kitchen"),
                rule(FindField::Category(cast), FindOp::Equals, "ben"),
            ],
            Join::Or,
        );
        assert_eq!(warnings(&q, &[0], ""), [ReplaceWarning::BlankClearsText]);
        assert_eq!(
            warnings(&q, &[0, 1], "  "),
            [
                ReplaceWarning::BlankClearsText,
                ReplaceWarning::BlankUnlinksElements
            ]
        );
        assert!(warnings(&q, &[0, 1], "x").is_empty());

        let cmd = replace(h.schedule_mut_for_ids(), &q, &[0], "").unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(h.schedule().sheet(sheets[0]).unwrap().set, "");
        assert_eq!(h.schedule().sheet(sheets[1]).unwrap().set, "");
        assert_eq!(
            h.schedule().sheet(sheets[2]).unwrap().set,
            "ROOF",
            "ROOF has BEN but only the Set rule was chosen"
        );

        let cmd = replace(h.schedule_mut_for_ids(), &q, &[1], "").unwrap();
        h.execute(cmd).unwrap();
        assert!(
            !h.schedule()
                .sheet(sheets[0])
                .unwrap()
                .elements
                .contains(&els[2].into()),
            "BEN unlinked"
        );
        assert!(
            h.schedule().element(els[2]).is_some(),
            "but BEN still exists"
        );
    }

    #[test]
    fn replacing_an_element_swaps_it_in_place_and_creates_missing_ones_once() {
        let (mut h, cast, sheets, els) = world();
        let q = query(
            vec![rule(FindField::Category(cast), FindOp::Equals, "ben")],
            Join::And,
        );
        let before = h.schedule().clone();
        let cmd = replace(h.schedule_mut_for_ids(), &q, &[0], "BENJAMIN").unwrap();
        h.execute(cmd).unwrap();
        let new = h
            .schedule()
            .elements()
            .find(|e| e.name == "BENJAMIN")
            .unwrap()
            .id;
        assert_eq!(
            h.schedule()
                .elements()
                .filter(|e| e.name == "BENJAMIN")
                .count(),
            1,
            "created once for both sheets"
        );
        assert_eq!(
            h.schedule().sheet(sheets[0]).unwrap().elements,
            [els[0].into(), new.into()],
            "same place on the sheet"
        );
        assert_eq!(
            h.schedule().sheet(sheets[2]).unwrap().elements,
            [new.into()]
        );
        h.undo();
        assert_eq!(h.schedule(), &before);

        // An existing element is reused, whatever its case.
        let cmd = replace(h.schedule_mut_for_ids(), &q, &[0], "anna").unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(h.schedule().panel_elements().count(), 3);
        assert_eq!(
            h.schedule().sheet(sheets[2]).unwrap().elements,
            [els[1].into()]
        );
    }

    #[test]
    fn case_insensitive_text_replacement_keeps_the_rest() {
        assert_eq!(
            replace_in("Kitchen, KITCHEN and kitchen", "kitchen", "Pantry", false),
            "Pantry, Pantry and Pantry"
        );
        assert_eq!(
            replace_in("Kitchen and kitchen", "kitchen", "P", true),
            "Kitchen and P"
        );
        assert_eq!(replace_in("abc", "", "x", false), "abc");
    }
}

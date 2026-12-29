//! The header fields that are elements: Set, Location, Unit and the rest.
//!
//! Each has a built-in category, and a sheet holds at most one element of each. `Sheet::header` is
//! what counts. The text beside it (`sheet.set`, `sheet.location`...) is the name of that element,
//! kept there so that screens and reports can read it directly.
//!
//! Text goes in, elements come out: a command that changes the text finds the element with that
//! name, ignoring case, or makes one. Only [`Command::apply`](crate::Command::apply) and file
//! loading do this, so the two cannot disagree.

use serde::{Deserialize, Serialize};

use crate::ids::{CategoryId, ElementId};
use crate::model::{Category, Element, Schedule, Sheet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderKey {
    IntExt,
    Set,
    TimeOfDay,
    Location,
    Unit,
    ScriptDay,
    Sequence,
    Episode,
}

impl HeaderKey {
    pub const ALL: [HeaderKey; 8] = [
        HeaderKey::IntExt,
        HeaderKey::Set,
        HeaderKey::TimeOfDay,
        HeaderKey::Location,
        HeaderKey::Unit,
        HeaderKey::ScriptDay,
        HeaderKey::Sequence,
        HeaderKey::Episode,
    ];

    /// The built-in key of its category, also the key under `[categories]` in the locale files.
    pub fn key(self) -> &'static str {
        match self {
            HeaderKey::IntExt => "int_ext",
            HeaderKey::Set => "set",
            HeaderKey::TimeOfDay => "time_of_day",
            HeaderKey::Location => "location",
            HeaderKey::Unit => "unit",
            HeaderKey::ScriptDay => "script_day",
            HeaderKey::Sequence => "sequence",
            HeaderKey::Episode => "episode",
        }
    }

    pub fn english(self) -> &'static str {
        match self {
            HeaderKey::IntExt => "Int/Ext",
            HeaderKey::Set => "Set",
            HeaderKey::TimeOfDay => "Day/Night",
            HeaderKey::Location => "Location",
            HeaderKey::Unit => "Unit",
            HeaderKey::ScriptDay => "Script Day",
            HeaderKey::Sequence => "Sequence",
            HeaderKey::Episode => "Episode",
        }
    }

    /// Two units may well share these on one day, so they never cause a conflict. A Set or a
    /// Location is a real place, and does (manual, 10.16).
    pub fn can_conflict(self) -> bool {
        matches!(self, HeaderKey::Set | HeaderKey::Location)
    }
}

impl Category {
    /// The header field this category belongs to, if it is one of the header categories.
    pub fn header(&self) -> Option<HeaderKey> {
        let key = self.builtin.as_deref()?;
        HeaderKey::ALL.into_iter().find(|h| h.key() == key)
    }
}

impl Sheet {
    pub fn header_text(&self, key: HeaderKey) -> &str {
        match key {
            HeaderKey::IntExt => &self.int_ext,
            HeaderKey::Set => &self.set,
            HeaderKey::TimeOfDay => &self.time_of_day,
            HeaderKey::Location => &self.location,
            HeaderKey::Unit => &self.unit,
            HeaderKey::ScriptDay => &self.script_day,
            HeaderKey::Sequence => &self.sequence,
            HeaderKey::Episode => &self.episode,
        }
    }

    pub fn header_text_mut(&mut self, key: HeaderKey) -> &mut String {
        match key {
            HeaderKey::IntExt => &mut self.int_ext,
            HeaderKey::Set => &mut self.set,
            HeaderKey::TimeOfDay => &mut self.time_of_day,
            HeaderKey::Location => &mut self.location,
            HeaderKey::Unit => &mut self.unit,
            HeaderKey::ScriptDay => &mut self.script_day,
            HeaderKey::Sequence => &mut self.sequence,
            HeaderKey::Episode => &mut self.episode,
        }
    }
}

/// Names compare without case, for every alphabet.
pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a.chars()
        .flat_map(char::to_lowercase)
        .eq(b.chars().flat_map(char::to_lowercase))
}

impl Schedule {
    pub fn header_category(&self, key: HeaderKey) -> Option<&Category> {
        self.categories.values().find(|c| c.header() == Some(key))
    }

    /// The header field an element belongs to.
    pub fn header_of(&self, element: ElementId) -> Option<HeaderKey> {
        self.category(self.element(element)?.category)?.header()
    }

    pub(crate) fn is_header(&self, category: CategoryId) -> bool {
        self.category(category)
            .is_some_and(|c| c.header().is_some())
    }

    pub(crate) fn add_header_categories(&mut self) {
        for key in HeaderKey::ALL {
            if self.header_category(key).is_none() {
                let id = self.new_category_id();
                self.categories.insert(
                    id,
                    Category {
                        id,
                        name: key.english().into(),
                        builtin: Some(key.key().into()),
                        use_in_daily_quantity: false,
                        ..Default::default()
                    },
                );
            }
        }
    }

    /// Makes `sheet.header` match its texts. Elements that do not exist yet are added; their IDs
    /// are returned so that the command can take them away again on undo.
    pub(crate) fn resolve_header(&mut self, sheet: &mut Sheet) -> Vec<ElementId> {
        let mut created = Vec::new();
        for key in HeaderKey::ALL {
            let Some(category) = self.header_category(key).map(|c| c.id) else {
                sheet.header.remove(&key);
                continue;
            };
            let text = sheet.header_text(key).trim().to_string();
            if text.is_empty() {
                sheet.header.remove(&key);
                sheet.header_text_mut(key).clear();
                continue;
            }
            let found = self
                .elements
                .values()
                .find(|e| e.category == category && same_name(&e.name, &text))
                .map(|e| (e.id, e.name.clone()));
            let (id, name) = found.unwrap_or_else(|| {
                let id = self.new_element_id();
                self.elements.insert(
                    id,
                    Element {
                        id,
                        category,
                        name: text.clone(),
                        ..Default::default()
                    },
                );
                created.push(id);
                (id, text)
            });
            sheet.header.insert(key, id);
            *sheet.header_text_mut(key) = name;
        }
        created
    }

    /// Writes the names of the header elements into the sheets (after loading, or a rename).
    pub(crate) fn fill_header_text(&mut self, only: Option<ElementId>) {
        for sheet in self.sheets.values_mut() {
            let ids: Vec<(HeaderKey, ElementId)> = sheet
                .header
                .iter()
                .filter(|(_, id)| only.is_none_or(|o| o == **id))
                .map(|(k, id)| (*k, *id))
                .collect();
            for (key, id) in ids {
                *sheet.header_text_mut(key) = self
                    .elements
                    .get(&id)
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
            }
        }
    }

    /// Turns the header texts of a version 1 file into elements. Spellings that differ only in case
    /// become one element, with the spelling of the first sheet.
    pub fn upgrade_from_v1(&mut self) {
        self.add_header_categories();
        for id in self.sheets.keys().copied().collect::<Vec<_>>() {
            if let Some(mut sheet) = self.sheets.remove(&id) {
                self.resolve_header(&mut sheet);
                self.sheets.insert(id, sheet);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, CommandError, History, SheetField};
    use crate::ids::SheetId;
    use crate::ops;

    fn add(h: &mut History, set: &str, unit: &str) -> SheetId {
        let id = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id,
            set: set.into(),
            unit: unit.into(),
            ..Default::default()
        }))
        .unwrap();
        id
    }

    fn names(h: &History, key: HeaderKey) -> Vec<String> {
        let cat = h.schedule().header_category(key).unwrap().id;
        h.schedule()
            .elements()
            .filter(|e| e.category == cat)
            .map(|e| e.name.clone())
            .collect()
    }

    #[test]
    fn text_becomes_one_element_whatever_the_case_and_undo_takes_it_away() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let empty = h.schedule().clone();
        let a = add(&mut h, "KITCHEN", "1st Unit");
        let b = add(&mut h, " kitchen ", "");
        assert_eq!(names(&h, HeaderKey::Set), ["KITCHEN"]);
        let s = h.schedule();
        assert_eq!(s.sheet(b).unwrap().set, "KITCHEN");
        assert_eq!(
            s.sheet(a).unwrap().header[&HeaderKey::Set],
            s.sheet(b).unwrap().header[&HeaderKey::Set]
        );
        assert!(!s.sheet(b).unwrap().header.contains_key(&HeaderKey::Unit));
        s.check_invariants().unwrap();
        let full = s.clone();
        assert!(h.undo() && h.undo());
        assert_eq!(h.schedule(), &empty);
        assert!(h.redo() && h.redo());
        assert_eq!(h.schedule(), &full, "redo uses the same IDs");
    }

    #[test]
    fn renaming_or_deleting_the_element_reaches_every_sheet() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (a, b) = (add(&mut h, "KITCHEN", ""), add(&mut h, "KITCHEN", ""));
        let kitchen = h.schedule().sheet(a).unwrap().header[&HeaderKey::Set];
        let before = h.schedule().clone();
        h.execute(Command::RenameElement {
            id: kitchen,
            name: "GALLEY".into(),
        })
        .unwrap();
        for id in [a, b] {
            assert_eq!(h.schedule().sheet(id).unwrap().set, "GALLEY");
        }
        h.schedule().check_invariants().unwrap();
        h.undo();
        assert_eq!(h.schedule(), &before);
        h.execute(Command::RemoveElement(kitchen)).unwrap();
        assert_eq!(h.schedule().sheet(b).unwrap().set, "");
        h.schedule().check_invariants().unwrap();
        h.undo();
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn merging_two_sets_moves_the_scenes_over() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let (a, b) = (add(&mut h, "KITCHEN", ""), add(&mut h, "THE KITCHEN", ""));
        let id = |h: &History, s| h.schedule().sheet(s).unwrap().header[&HeaderKey::Set];
        let before = h.schedule().clone();
        let cmd = ops::merge_elements(h.schedule(), id(&h, a), id(&h, b)).unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(h.schedule().sheet(b).unwrap().set, "KITCHEN");
        assert_eq!(names(&h, HeaderKey::Set), ["KITCHEN"]);
        h.schedule().check_invariants().unwrap();
        h.undo();
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn a_sheet_cannot_hold_two_sets_and_two_sets_cannot_share_a_name() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let a = add(&mut h, "KITCHEN", "");
        let b = add(&mut h, "ROOF", "");
        let roof = h.schedule().sheet(b).unwrap().header[&HeaderKey::Set];
        assert_eq!(
            h.execute(Command::AttachElement {
                sheet: a,
                element: roof.into(),
                index: 0
            }),
            Err(CommandError::HeaderElement)
        );
        assert_eq!(
            h.execute(Command::RenameElement {
                id: roof,
                name: "Kitchen".into()
            }),
            Err(CommandError::Duplicate)
        );
        h.execute(Command::SetSheetText {
            id: a,
            field: SheetField::Set,
            value: "roof".into(),
        })
        .unwrap();
        assert_eq!(h.schedule().sheet(a).unwrap().header[&HeaderKey::Set], roof);
    }
}

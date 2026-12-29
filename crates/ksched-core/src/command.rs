//! Commands and undo/redo (plan §3.5).
//!
//! [`Command::apply`] changes the schedule and returns its inverse, itself a command. A
//! [`History`] keeps the inverses, so undo and redo are the same operation in opposite
//! directions.

use thiserror::Error;

use crate::board_cmds::BoardCommand;
use crate::ids::{CategoryId, ElementId, SheetId};
use crate::model::{Assignment, Category, Element, Schedule, Sheet};
use crate::values::PageCount;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CommandError {
    #[error("no such category")]
    NoCategory,
    #[error("no such element")]
    NoElement,
    #[error("no such sheet")]
    NoSheet,
    #[error("id already in use")]
    Duplicate,
    #[error("built-in categories cannot be renamed or deleted")]
    Builtin,
    #[error("the category still has elements")]
    CategoryNotEmpty,
    #[error("no such board")]
    NoBoard,
    #[error("no such sub-board")]
    NoSubBoard,
    #[error("no such layout")]
    NoLayout,
    #[error("no such strip, banner or day break")]
    NoItem,
    #[error("a schedule needs at least one board")]
    LastBoard,
    #[error("a board needs at least one sub-board besides the Boneyard")]
    LastSubBoard,
    #[error("the Boneyard cannot be removed or duplicated")]
    BoneyardFixed,
    #[error("the layout is in use or is the last one")]
    LayoutInUse,
    #[error("the board does not satisfy the board rules")]
    InvalidBoard,
    #[error("a header element belongs in the sheet header, one of each kind")]
    HeaderElement,
    #[error("an omitted scene stays in the Boneyard")]
    Omitted,
    #[error("the parts of a scene must add up to its pages")]
    InvalidSplit,
}

/// The free-text fields of a sheet header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetField {
    IntExt,
    TimeOfDay,
    Set,
    Description,
}

impl Sheet {
    fn text_mut(&mut self, field: SheetField) -> &mut String {
        match field {
            SheetField::IntExt => &mut self.int_ext,
            SheetField::TimeOfDay => &mut self.time_of_day,
            SheetField::Set => &mut self.set,
            SheetField::Description => &mut self.description,
        }
    }

    pub fn text(&self, field: SheetField) -> &str {
        match field {
            SheetField::IntExt => &self.int_ext,
            SheetField::TimeOfDay => &self.time_of_day,
            SheetField::Set => &self.set,
            SheetField::Description => &self.description,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    InsertCategory(Category),
    RemoveCategory(CategoryId),
    InsertElement(Element),
    /// Also detaches the element from every sheet (the inverse puts it all back).
    RemoveElement(ElementId),
    RenameElement {
        id: ElementId,
        name: String,
    },
    /// Replaces a category's settings. Name and built-in key of built-ins cannot change.
    UpdateCategory(Category),
    /// Replaces an element (rename, Board ID, lock, properties, move to another category).
    UpdateElement(Element),
    /// Replaces a sheet's header fields and element list.
    UpdateSheet(Sheet),
    InsertSheet(Sheet),
    RemoveSheet(SheetId),
    SetSheetNumber {
        id: SheetId,
        scene_number: String,
    },
    SetSheetText {
        id: SheetId,
        field: SheetField,
        value: String,
    },
    SetSheetPages {
        id: SheetId,
        pages: PageCount,
    },
    AttachElement {
        sheet: SheetId,
        element: Assignment,
        index: usize,
    },
    DetachElement {
        sheet: SheetId,
        element: ElementId,
    },
    /// Production Info for report headers.
    SetProduction(crate::model::ProductionInfo),
    /// Boards, Sub-Boards, banners, day breaks, layouts.
    Board(BoardCommand),
    /// Several commands that undo as one.
    Compound(Vec<Command>),
}

impl Schedule {
    /// What must hold before a sheet goes in.
    fn check_sheet(&self, sheet: &Sheet) -> Result<(), CommandError> {
        if sheet.images.iter().any(|h| !self.images.contains_key(h)) {
            return Err(CommandError::NoItem);
        }
        for id in sheet.element_ids() {
            if !self.elements.contains_key(&id) {
                return Err(CommandError::NoElement);
            }
            if self.header_of(id).is_some() {
                return Err(CommandError::HeaderElement);
            }
        }
        Ok(())
    }

    /// Two elements of a header category cannot share a name: a sheet finds its element by it.
    fn check_header_name(&self, e: &Element) -> Result<(), CommandError> {
        if !self.is_header(e.category) {
            return Ok(());
        }
        if e.name.trim().is_empty()
            || self.elements.values().any(|o| {
                o.id != e.id
                    && o.category == e.category
                    && crate::header::same_name(&o.name, e.name.trim())
            })
        {
            return Err(CommandError::Duplicate);
        }
        Ok(())
    }

    /// Puts a changed element in place, and its new name on the sheets that show it.
    fn replace_element(&mut self, mut new: Element) -> Result<Element, CommandError> {
        self.check_header_name(&new)?;
        let header = self.is_header(new.category);
        if header {
            new.name = new.name.trim().to_string();
        }
        let id = new.id;
        let old = self.elements.get(&id).ok_or(CommandError::NoElement)?;
        if old.category != new.category && (header || self.is_header(old.category)) {
            return Err(CommandError::HeaderElement);
        }
        let slot = self.elements.get_mut(&id).ok_or(CommandError::NoElement)?;
        let old = std::mem::replace(slot, new);
        if header {
            self.fill_header_text(Some(id));
        }
        Ok(old)
    }
}

/// `undo`, and then the elements the command had to create are removed again.
fn undo_created(undo: Command, created: Vec<ElementId>) -> Command {
    if created.is_empty() {
        return undo;
    }
    let mut all = vec![undo];
    all.extend(created.into_iter().map(Command::RemoveElement));
    Command::Compound(all)
}

impl Command {
    /// Applies the command and returns the command that undoes it. On error the schedule is
    /// unchanged.
    pub fn apply(self, s: &mut Schedule) -> Result<Command, CommandError> {
        use Command::*;
        Ok(match self {
            InsertCategory(c) => {
                if s.categories.contains_key(&c.id) {
                    return Err(CommandError::Duplicate);
                }
                let id = c.id;
                s.categories.insert(id, c);
                RemoveCategory(id)
            }
            RemoveCategory(id) => {
                if s.elements.values().any(|e| e.category == id) {
                    return Err(CommandError::CategoryNotEmpty);
                }
                InsertCategory(s.categories.remove(&id).ok_or(CommandError::NoCategory)?)
            }
            InsertElement(e) => {
                if e.images.iter().any(|h| !s.images.contains_key(h)) {
                    return Err(CommandError::NoItem);
                }
                if s.elements.contains_key(&e.id) {
                    return Err(CommandError::Duplicate);
                }
                if !s.categories.contains_key(&e.category) {
                    return Err(CommandError::NoCategory);
                }
                s.check_header_name(&e)?;
                let id = e.id;
                s.elements.insert(id, e);
                RemoveElement(id)
            }
            RemoveElement(id) => {
                let element = s.elements.remove(&id).ok_or(CommandError::NoElement)?;
                let mut undo = vec![InsertElement(element)];
                // Its red flags go with it (undo brings them back).
                let flags: Vec<_> = s
                    .red_flags
                    .values()
                    .filter(|f| f.element == id)
                    .cloned()
                    .collect();
                for flag in flags {
                    s.red_flags.remove(&flag.id);
                    undo.push(Board(BoardCommand::InsertRedFlag(flag)));
                }
                for board in &mut s.boards {
                    for banner in board.banners.values_mut() {
                        if banner.unit == Some(id) {
                            undo.push(Board(BoardCommand::UpdateBanner {
                                board: board.id,
                                banner: banner.clone(),
                            }));
                            banner.unit = None;
                        }
                    }
                }
                for sheet in s.sheets.values_mut() {
                    if let Some(index) = sheet.elements.iter().position(|a| a.element == id) {
                        let element = sheet.elements.remove(index);
                        undo.push(AttachElement {
                            sheet: sheet.id,
                            element,
                            index,
                        });
                    }
                    let key = sheet
                        .header
                        .iter()
                        .find(|(_, e)| **e == id)
                        .map(|(k, _)| *k);
                    if let Some(key) = key {
                        undo.push(UpdateSheet(sheet.clone()));
                        sheet.header.remove(&key);
                        sheet.header_text_mut(key).clear();
                    }
                }
                Compound(undo)
            }
            RenameElement { id, name } => {
                let mut e = s.elements.get(&id).ok_or(CommandError::NoElement)?.clone();
                e.name = name;
                let old = s.replace_element(e)?;
                RenameElement { id, name: old.name }
            }
            UpdateCategory(new) => {
                let old = s
                    .categories
                    .get_mut(&new.id)
                    .ok_or(CommandError::NoCategory)?;
                if old.builtin != new.builtin || (old.builtin.is_some() && old.name != new.name) {
                    return Err(CommandError::Builtin);
                }
                UpdateCategory(std::mem::replace(old, new))
            }
            UpdateElement(new) => {
                if new.images.iter().any(|h| !s.images.contains_key(h)) {
                    return Err(CommandError::NoItem);
                }
                if !s.categories.contains_key(&new.category) {
                    return Err(CommandError::NoCategory);
                }
                UpdateElement(s.replace_element(new)?)
            }
            UpdateSheet(mut new) => {
                s.check_sheet(&new)?;
                if !s.sheets.contains_key(&new.id) {
                    return Err(CommandError::NoSheet);
                }
                let item = crate::board::Item::Strip(new.id);
                if new.is_omitted()
                    && s.boards
                        .iter()
                        .any(|b| b.boneyard().is_none_or(|y| !y.items.contains(&item)))
                {
                    return Err(CommandError::Omitted);
                }
                let created = s.resolve_header(&mut new);
                let old = s.sheets.insert(new.id, new).ok_or(CommandError::NoSheet)?;
                undo_created(UpdateSheet(old), created)
            }
            InsertSheet(mut sheet) => {
                s.check_sheet(&sheet)?;
                if s.sheets.contains_key(&sheet.id) {
                    return Err(CommandError::Duplicate);
                }
                if s.boards.iter().any(|b| b.boneyard().is_none()) {
                    return Err(CommandError::NoSubBoard);
                }
                let id = sheet.id;
                let created = s.resolve_header(&mut sheet);
                s.sheets.insert(id, sheet);
                // A new strip goes to the end of the Boneyard of every Board.
                for board in &mut s.boards {
                    if let Some(yard) = board.sub_boards.iter_mut().find(|x| x.boneyard) {
                        yard.items.push(crate::board::Item::Strip(id));
                    }
                }
                undo_created(RemoveSheet(id), created)
            }
            RemoveSheet(id) => {
                let sheet = s.sheets.remove(&id).ok_or(CommandError::NoSheet)?;
                // Undo: insert (Boneyard end of every Board), then move back to each old place.
                let mut undo = vec![InsertSheet(sheet)];
                let item = crate::board::Item::Strip(id);
                for board in &mut s.boards {
                    if let Some((sub, index)) = board.locate(item) {
                        if let Some(sb) = board.sub_boards.iter_mut().find(|x| x.id == sub) {
                            sb.items.remove(index);
                        }
                        undo.push(Board(BoardCommand::MoveItem {
                            board: board.id,
                            item,
                            sub,
                            index,
                        }));
                    }
                }
                Compound(undo)
            }
            SetSheetNumber { id, scene_number } => {
                let sheet = s.sheets.get_mut(&id).ok_or(CommandError::NoSheet)?;
                let old = std::mem::replace(&mut sheet.scene_number, scene_number);
                SetSheetNumber {
                    id,
                    scene_number: old,
                }
            }
            SetSheetText { id, field, value } => {
                let mut sheet = s.sheets.get(&id).ok_or(CommandError::NoSheet)?.clone();
                *sheet.text_mut(field) = value;
                return UpdateSheet(sheet).apply(s);
            }
            SetSheetPages { id, pages } => {
                let sheet = s.sheets.get_mut(&id).ok_or(CommandError::NoSheet)?;
                let old = std::mem::replace(&mut sheet.pages, pages);
                SetSheetPages { id, pages: old }
            }
            AttachElement {
                sheet,
                element,
                index,
            } => {
                let id = element.element;
                if !s.elements.contains_key(&id) {
                    return Err(CommandError::NoElement);
                }
                if s.header_of(id).is_some() {
                    return Err(CommandError::HeaderElement);
                }
                let sh = s.sheets.get_mut(&sheet).ok_or(CommandError::NoSheet)?;
                if sh.assignment(id).is_some() {
                    return Err(CommandError::Duplicate);
                }
                sh.elements.insert(index.min(sh.elements.len()), element);
                DetachElement { sheet, element: id }
            }
            DetachElement { sheet, element } => {
                let sh = s.sheets.get_mut(&sheet).ok_or(CommandError::NoSheet)?;
                let index = sh
                    .elements
                    .iter()
                    .position(|a| a.element == element)
                    .ok_or(CommandError::NoElement)?;
                let element = sh.elements.remove(index);
                AttachElement {
                    sheet,
                    element,
                    index,
                }
            }
            SetProduction(info) => SetProduction(std::mem::replace(&mut s.production, info)),
            Board(b) => b.apply(s)?,
            Compound(commands) => {
                // Roll back what was done if a later step fails.
                let mut undo = Vec::with_capacity(commands.len());
                for c in commands {
                    match c.apply(s) {
                        Ok(inverse) => undo.push(inverse),
                        Err(e) => {
                            for inverse in undo.into_iter().rev() {
                                let _ = inverse.apply(s);
                            }
                            return Err(e);
                        }
                    }
                }
                undo.reverse();
                Compound(undo)
            }
        })
    }
}

/// The schedule plus its undo/redo stacks. All edits go through [`History::execute`].
#[derive(Debug)]
pub struct History {
    schedule: Schedule,
    undo: Vec<Command>,
    redo: Vec<Command>,
    /// Length of the undo stack when last saved; `None` if that state is no longer reachable.
    saved_at: Option<usize>,
    /// Counts every change to the document (execute, undo, redo).
    revision: u64,
    /// What the last command was part of, if more of it may follow (see [`History::extend`]).
    open_step: Option<String>,
}

impl History {
    pub fn new(schedule: Schedule) -> Self {
        History {
            schedule,
            undo: Vec::new(),
            redo: Vec::new(),
            saved_at: Some(0),
            revision: 0,
            open_step: None,
        }
    }

    pub fn schedule(&self) -> &Schedule {
        &self.schedule
    }

    /// Changes whenever the document does. Screens use it to know when to recompute.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Allocates IDs (not undoable: IDs are never reused).
    pub fn schedule_mut_for_ids(&mut self) -> &mut Schedule {
        &mut self.schedule
    }

    pub fn execute(&mut self, command: Command) -> Result<(), CommandError> {
        let inverse = command.apply(&mut self.schedule)?;
        self.open_step = None;
        self.undo.push(inverse);
        self.redo.clear();
        self.revision += 1;
        if self.saved_at.is_some_and(|n| n >= self.undo.len()) {
            self.saved_at = None;
        }
        Ok(())
    }

    /// Like [`History::execute`], but commands that follow each other with the same `step` undo
    /// together. For changes that go into the document while the user is still typing.
    pub fn extend(&mut self, step: &str, command: Command) -> Result<(), CommandError> {
        // What was saved must stay reachable, so a step never grows across a save.
        let grows = self.open_step.as_deref() == Some(step)
            && self.saved_at != Some(self.undo.len())
            && self.redo.is_empty();
        self.execute(command)?;
        if grows && let (Some(new), Some(old)) = (self.undo.pop(), self.undo.pop()) {
            let mut all = vec![new];
            match old {
                Command::Compound(more) => all.extend(more),
                one => all.push(one),
            }
            self.undo.push(Command::Compound(all));
        }
        self.open_step = Some(step.to_string());
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(inverse) = self.undo.pop() else {
            return false;
        };
        self.open_step = None;
        match inverse.apply(&mut self.schedule) {
            Ok(redo) => {
                self.redo.push(redo);
                self.revision += 1;
                true
            }
            Err(_) => unreachable_inverse(),
        }
    }

    pub fn redo(&mut self) -> bool {
        let Some(command) = self.redo.pop() else {
            return false;
        };
        match command.apply(&mut self.schedule) {
            Ok(inverse) => {
                self.undo.push(inverse);
                self.revision += 1;
                true
            }
            Err(_) => unreachable_inverse(),
        }
    }

    pub fn mark_saved(&mut self) {
        self.saved_at = Some(self.undo.len());
    }

    /// The document is not in any file as it is now (it was recovered, or comes from a backup).
    pub fn mark_unsaved(&mut self) {
        self.saved_at = None;
    }

    pub fn is_dirty(&self) -> bool {
        self.saved_at != Some(self.undo.len())
    }
}

/// An inverse that fails means the framework has a bug; the document would be corrupt.
fn unreachable_inverse() -> ! {
    panic!("undo/redo inverse failed to apply: command framework bug")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (History, CategoryId, ElementId, SheetId) {
        let mut h = History::new(Schedule::new("Test"));
        let cat = h.schedule_mut_for_ids().new_category_id();
        let el = h.schedule_mut_for_ids().new_element_id();
        let sh = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertCategory(Category {
            id: cat,
            name: "Cast Members".into(),
            builtin: None,
            ..Default::default()
        }))
        .unwrap();
        h.execute(Command::InsertElement(Element {
            id: el,
            category: cat,
            name: "ANA".into(),
            ..Default::default()
        }))
        .unwrap();
        h.execute(Command::InsertSheet(Sheet {
            id: sh,
            scene_number: "1".into(),
            set: "KITCHEN".into(),
            pages: PageCount::new(1, 2),
            elements: vec![el.into()],
            ..Default::default()
        }))
        .unwrap();
        (h, cat, el, sh)
    }

    #[test]
    fn removing_an_element_detaches_it_and_undo_restores_the_position() {
        let (mut h, _, el, sh) = sample();
        let before = h.schedule().clone();
        h.execute(Command::RemoveElement(el)).unwrap();
        assert!(h.schedule().sheet(sh).unwrap().elements.is_empty());
        assert!(h.undo());
        assert_eq!(h.schedule(), &before);
        assert!(h.redo());
        assert!(h.schedule().element(el).is_none());
    }

    #[test]
    fn failed_compound_leaves_the_schedule_untouched() {
        let (mut h, cat, _, _) = sample();
        let before = h.schedule().clone();
        let new = h.schedule_mut_for_ids().new_element_id();
        let r = h.execute(Command::Compound(vec![
            Command::InsertElement(Element {
                id: new,
                category: cat,
                name: "BEN".into(),
                ..Default::default()
            }),
            Command::RemoveSheet(SheetId(999)),
        ]));
        assert_eq!(r, Err(CommandError::NoSheet));
        assert_eq!(h.schedule().elements().count(), before.elements().count());
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn a_step_that_grows_undoes_at_once_but_never_across_a_save() {
        let (mut h, _, el, _) = sample();
        let before = h.schedule().clone();
        let name = |n: &str| Command::RenameElement {
            id: el,
            name: n.into(),
        };
        for n in ["A", "AN", "ANN"] {
            h.extend("typing", name(n)).unwrap();
        }
        h.mark_saved();
        h.extend("typing", name("ANNA")).unwrap();
        assert!(h.is_dirty());
        assert!(h.undo());
        assert_eq!(h.schedule().element(el).unwrap().name, "ANN");
        assert!(!h.is_dirty(), "back at what was saved");
        assert!(h.undo());
        assert_eq!(h.schedule(), &before, "all three at once");
        assert!(h.redo());
        assert_eq!(h.schedule().element(el).unwrap().name, "ANN");
        h.extend("typing", name("B")).unwrap();
        h.extend("other", name("C")).unwrap();
        assert!(h.undo());
        assert_eq!(h.schedule().element(el).unwrap().name, "B");
    }

    #[test]
    fn dirty_tracks_the_save_point() {
        let (mut h, _, el, _) = sample();
        h.mark_saved();
        assert!(!h.is_dirty());
        h.execute(Command::RenameElement {
            id: el,
            name: "ANNA".into(),
        })
        .unwrap();
        assert!(h.is_dirty());
        h.undo();
        assert!(!h.is_dirty());
        h.redo();
        h.mark_saved();
        h.undo();
        assert!(h.is_dirty());
    }

    #[test]
    fn schedule_round_trips_through_json() {
        let (h, ..) = sample();
        let json = serde_json::to_string(h.schedule()).unwrap();
        assert_eq!(
            serde_json::from_str::<Schedule>(&json).unwrap(),
            *h.schedule()
        );
    }
}

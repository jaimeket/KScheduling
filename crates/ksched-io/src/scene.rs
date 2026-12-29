//! What every importer reads a file into, and how that becomes sheets.
//!
//! `.fdx`, `.sex` and CSV each give a list of [`ScriptScene`]. From there on they are the same.

use std::collections::HashMap;

use ksched_core::command::{Command, CommandError};
use ksched_core::{
    Assignment, Category, CategoryId, ClockTime, Element, ElementId, HeaderKey, History, PageCount,
    Schedule, ScreenTime, Sheet, SheetStatus, ops,
};

/// The name of the category that speaking characters go to.
pub const CAST: &str = "Cast Members";

/// Something tagged in a scene.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tagged {
    /// The category as the file calls it.
    pub category: String,
    pub name: String,
    pub quantity: Option<u32>,
    /// Used if the element is new.
    pub board_id: Option<String>,
}

impl Tagged {
    pub fn new(category: &str, name: &str) -> Self {
        Tagged {
            category: category.trim().into(),
            name: name.trim().into(),
            ..Default::default()
        }
    }
}

/// A scene of a script. An empty text, or `None`, is something the file does not say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptScene {
    pub number: Option<String>,
    /// The script says `OMITTED` where the scene was.
    pub omitted: bool,
    pub int_ext: String,
    pub set: String,
    pub time_of_day: String,
    pub location: String,
    pub unit: String,
    pub script_day: String,
    pub sequence: String,
    pub episode: String,
    pub synopsis: String,
    pub comments: String,
    pub script_pages: String,
    pub pages: Option<PageCount>,
    pub shoot_time: Option<ClockTime>,
    pub screen_time: Option<ScreenTime>,
    pub elements: Vec<Tagged>,
    /// Some of its text is marked as changed in the script's current revision.
    pub marked: bool,
}

impl ScriptScene {
    pub fn header(&self, key: HeaderKey) -> &str {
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

    pub fn header_mut(&mut self, key: HeaderKey) -> &mut String {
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

    /// Adds an element, once. A Set or Location is part of the header: it fills in what the heading
    /// does not say.
    pub fn tag(&mut self, tag: Tagged) {
        if tag.name.trim().is_empty() || tag.category.trim().is_empty() {
            return;
        }
        if let Some(key) = header_named(&tag.category) {
            let text = self.header_mut(key);
            if text.is_empty() {
                *text = tag.name;
            }
            return;
        }
        let category = known(&tag.category);
        let same = |t: &&mut Tagged| {
            known(&t.category) == category && t.name.to_lowercase() == tag.name.to_lowercase()
        };
        match self.elements.iter_mut().find(same) {
            Some(there) => there.quantity = there.quantity.or(tag.quantity),
            None => self.elements.push(tag),
        }
    }

    pub fn heading(&self) -> String {
        let mut text = format!("{} {}", self.int_ext, self.set).trim().to_string();
        if !self.time_of_day.is_empty() {
            text = format!("{text} - {}", self.time_of_day);
        }
        text
    }
}

/// Other names that programs give to our built-in categories.
const ALIASES: [(&str, &str); 42] = [
    ("cast", "cast_members"),
    ("cast member", "cast_members"),
    ("character", "cast_members"),
    ("characters", "cast_members"),
    ("extra", "extras"),
    ("background", "background_actors"),
    ("background actor", "background_actors"),
    ("atmosphere", "background_actors"),
    ("stunt", "stunts"),
    ("greens", "greenery"),
    ("vehicle", "vehicles"),
    ("picture vehicles", "vehicles"),
    ("prop", "props"),
    ("camera", "cameras"),
    ("special effect", "special_effects"),
    ("costume", "wardrobe"),
    ("costumes", "wardrobe"),
    ("makeup", "makeup_hair"),
    ("make-up", "makeup_hair"),
    ("hair", "makeup_hair"),
    ("hair/makeup", "makeup_hair"),
    ("makeup & hair", "makeup_hair"),
    ("hair & makeup", "makeup_hair"),
    ("animal", "animals"),
    ("livestock", "animals"),
    ("animal handler", "animal_wrangler"),
    ("animal handlers", "animal_wrangler"),
    ("art dept", "art_department"),
    ("art dept.", "art_department"),
    ("set dress", "set_dressing"),
    ("equipment", "special_equipment"),
    ("equip", "special_equipment"),
    ("additional labour", "additional_labor"),
    ("sfx", "special_effects"),
    ("mfx", "mechanical_effects"),
    ("vfx", "visual_effects"),
    ("visual effect", "visual_effects"),
    ("optical fx", "visual_effects"),
    ("mechanical fx", "mechanical_effects"),
    ("misc", "miscellaneous"),
    ("note", "notes"),
    ("production notes", "notes"),
];

const HEADERS: [(&str, HeaderKey); 13] = [
    ("int/ext", HeaderKey::IntExt),
    ("i/e", HeaderKey::IntExt),
    ("set", HeaderKey::Set),
    ("day/night", HeaderKey::TimeOfDay),
    ("d/n", HeaderKey::TimeOfDay),
    ("time of day", HeaderKey::TimeOfDay),
    ("location", HeaderKey::Location),
    ("locations", HeaderKey::Location),
    ("unit", HeaderKey::Unit),
    ("script day", HeaderKey::ScriptDay),
    ("story day", HeaderKey::ScriptDay),
    ("sequence", HeaderKey::Sequence),
    ("episode", HeaderKey::Episode),
];

pub fn header_named(name: &str) -> Option<HeaderKey> {
    let name = name.trim().to_lowercase();
    let found = HEADERS.iter().find(|(n, _)| *n == name);
    found.map(|(_, key)| *key)
}

/// A category name in one form: the built-in key if we know it, else in lower case.
fn known(name: &str) -> String {
    let name = name.trim().to_lowercase();
    if let Some((_, key)) = ALIASES.iter().find(|(n, _)| *n == name) {
        return (*key).into();
    }
    let builtin = ksched_core::BUILTIN_CATEGORIES;
    let builtin = builtin.iter().find(|(_, n)| n.to_lowercase() == name);
    builtin.map_or(name, |(key, _)| (*key).into())
}

/// The category a name from a file means. The schedule's own names come before our list.
pub fn find_category<'a>(s: &'a Schedule, name: &str) -> Option<&'a Category> {
    let lower = name.trim().to_lowercase();
    let key = known(name);
    let own = s.categories().find(|c| c.name.to_lowercase() == lower);
    own.or_else(|| {
        s.categories()
            .find(|c| c.builtin.as_deref() == Some(key.as_str()))
    })
}

/// Splits `15 Commuters` into a number and a name, but only where people are counted: `1988 Dodge` is
/// one car.
pub fn counted(category: &str, name: &str) -> (Option<u32>, String) {
    let name = name.trim();
    let crowd = matches!(known(category).as_str(), "extras" | "background_actors");
    if crowd
        && let Some((n, rest)) = name.split_once(char::is_whitespace)
        && let Ok(n) = n.parse::<u32>()
        && n > 0
        && !rest.trim().is_empty()
    {
        return (Some(n), rest.trim().into());
    }
    (None, name.into())
}

/// Splits a list at its commas, leaving alone those in brackets.
pub fn split_list(text: &str, at: char) -> Vec<String> {
    let mut depth = 0i32;
    let mut parts = vec![String::new()];
    for c in text.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ => {}
        }
        if c == at && depth == 0 {
            parts.push(String::new());
        } else if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    let parts = parts.into_iter().map(|p| p.trim().to_string());
    parts.filter(|p| !p.is_empty()).collect()
}

/// What an import added.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub scenes: usize,
    pub new_elements: usize,
    pub new_categories: usize,
}

/// Turns scenes into commands, finding the elements and categories that exist and making the rest.
pub(crate) struct Builder<'a> {
    pub history: &'a mut History,
    pub commands: Vec<Command>,
    pub summary: ImportSummary,
    elements: HashMap<(CategoryId, String), ElementId>,
    categories: HashMap<String, CategoryId>,
    numbers: HashMap<CategoryId, u64>,
}

impl<'a> Builder<'a> {
    pub fn new(history: &'a mut History) -> Self {
        let mut elements = HashMap::new();
        for e in history.schedule().elements() {
            let key = (e.category, e.name.trim().to_lowercase());
            // Two of the same name: the first one made.
            elements.entry(key).or_insert(e.id);
        }
        Builder {
            history,
            commands: Vec::new(),
            summary: ImportSummary::default(),
            elements,
            categories: HashMap::new(),
            numbers: HashMap::new(),
        }
    }

    fn category(&mut self, name: &str) -> CategoryId {
        if let Some(c) = find_category(self.history.schedule(), name) {
            return c.id;
        }
        let key = known(name);
        if let Some(id) = self.categories.get(&key) {
            return *id;
        }
        let order = self.history.schedule().categories().map(|c| c.order).max();
        let id = self.history.schedule_mut_for_ids().new_category_id();
        self.commands.push(Command::InsertCategory(Category {
            id,
            name: name.trim().into(),
            order: order.unwrap_or(0),
            use_in_daily_quantity: true,
            ..Default::default()
        }));
        self.categories.insert(key, id);
        self.summary.new_categories += 1;
        id
    }

    pub fn assignment(&mut self, tag: &Tagged) -> Result<Assignment, CommandError> {
        let category = self.category(&tag.category);
        let key = (category, tag.name.trim().to_lowercase());
        let element = match self.elements.get(&key) {
            Some(id) => *id,
            None => {
                let s = self.history.schedule_mut_for_ids();
                let mut element = if s.category(category).is_some() {
                    let first = ops::next_board_number(s, category);
                    let next = self.numbers.entry(category).or_insert(first);
                    let own = tag.board_id.as_deref().map(str::trim);
                    let own = own.filter(|id| !id.is_empty());
                    let mut e = ops::new_element(s, category, tag.name.trim(), Some(*next))?;
                    match own {
                        Some(id) => {
                            e.board_id = id.into();
                            // The next automatic number stays clear of it.
                            if let Ok(n) = id.parse::<u64>() {
                                *next = (*next).max(n.saturating_add(1));
                            }
                        }
                        None => *next += 1,
                    }
                    e
                } else {
                    // Its category is one of the commands above.
                    Element {
                        id: s.new_element_id(),
                        category,
                        name: tag.name.trim().into(),
                        ..Default::default()
                    }
                };
                element.name = tag.name.trim().into();
                let id = element.id;
                self.commands.push(Command::InsertElement(element));
                self.elements.insert(key, id);
                self.summary.new_elements += 1;
                id
            }
        };
        Ok(Assignment {
            quantity: tag.quantity,
            ..element.into()
        })
    }

    /// A new sheet for the scene. It goes to the Boneyards.
    pub fn sheet(&mut self, scene: &ScriptScene, number: String) -> Result<Sheet, CommandError> {
        let mut elements: Vec<Assignment> = Vec::new();
        for tag in &scene.elements {
            let new = self.assignment(tag)?;
            if !elements.iter().any(|a| a.element == new.element) {
                elements.push(new);
            }
        }
        let mut sheet = Sheet {
            id: self.history.schedule_mut_for_ids().new_sheet_id(),
            scene_number: number,
            status: match scene.omitted {
                true => SheetStatus::Omitted,
                false => SheetStatus::Active,
            },
            description: scene.synopsis.clone(),
            comments: scene.comments.clone(),
            script_pages: scene.script_pages.clone(),
            pages: scene.pages.unwrap_or(PageCount::ZERO),
            shoot_time: scene.shoot_time,
            screen_time: scene.screen_time,
            elements,
            ..Default::default()
        };
        for key in HeaderKey::ALL {
            *sheet.header_text_mut(key) = scene.header(key).to_string();
        }
        self.summary.scenes += 1;
        Ok(sheet)
    }

    pub fn finish(self) -> Result<ImportSummary, CommandError> {
        self.history.execute(Command::Compound(self.commands))?;
        Ok(self.summary)
    }
}

/// Adds the scenes to the schedule as one undoable step, after the ones that are there.
pub fn add_scenes(
    scenes: &[ScriptScene],
    history: &mut History,
) -> Result<ImportSummary, CommandError> {
    let existing = history.schedule().sheets().count();
    let mut b = Builder::new(history);
    for (i, scene) in scenes.iter().enumerate() {
        let number = scene.number.clone();
        let number = number.unwrap_or_else(|| (existing + i + 1).to_string());
        let sheet = b.sheet(scene, number)?;
        b.commands.push(Command::InsertSheet(sheet));
    }
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_are_found_by_name_alias_or_made() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let name = |h: &History, n: &str| find_category(h.schedule(), n).map(|c| c.name.clone());
        assert_eq!(name(&h, "PROPS").as_deref(), Some("Props"));
        assert_eq!(name(&h, " costumes ").as_deref(), Some("Wardrobe"));
        assert_eq!(name(&h, "Watches"), None);
        let mut scene = ScriptScene::default();
        for (c, n) in [
            ("Watches", "Gold watch"),
            ("WATCHES", "gold WATCH"),
            ("Prop", "Gun"),
            ("Location", "Pier 9"),
            ("Cast", "Ana"),
        ] {
            scene.tag(Tagged::new(c, n));
        }
        assert_eq!(
            (scene.elements.len(), scene.location.as_str()),
            (3, "Pier 9")
        );
        let done = add_scenes(&[scene.clone(), scene], &mut h).unwrap();
        assert_eq!(
            (done.scenes, done.new_elements, done.new_categories),
            (2, 3, 1)
        );
        assert_eq!(name(&h, "Watches").as_deref(), Some("Watches"));
        h.schedule().check_invariants().unwrap();
        let empty = Schedule::with_builtin_categories("T");
        assert!(h.undo());
        assert_eq!(h.schedule(), &empty);
    }

    #[test]
    fn only_crowds_are_counted_and_brackets_keep_their_commas() {
        assert_eq!(
            counted("Background", "15 Commuters"),
            (Some(15), "Commuters".into())
        );
        assert_eq!(
            counted("Vehicles", "1988 Dodge"),
            (None, "1988 Dodge".into())
        );
        assert_eq!(counted("Extras", "Crowd"), (None, "Crowd".into()));
        assert_eq!(
            split_list("Coat (torn, wet), , Hat", ','),
            ["Coat (torn, wet)", "Hat"]
        );
    }

    #[test]
    fn board_ids_from_the_file_are_kept_and_the_next_numbers_follow() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let mut scene = ScriptScene::default();
        scene.tag(Tagged {
            board_id: Some("7".into()),
            ..Tagged::new(CAST, "ANA")
        });
        scene.tag(Tagged::new(CAST, "BEN"));
        add_scenes(&[scene], &mut h).unwrap();
        let ids: Vec<_> = h
            .schedule()
            .panel_elements()
            .map(|e| e.board_id.as_str())
            .collect();
        assert_eq!(ids, ["7", "8"]);
    }
}

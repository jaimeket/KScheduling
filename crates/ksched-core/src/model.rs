//! Entities. Fields are `pub(crate)`: the UI reads through accessors and changes the document
//! only via [`Command`](crate::Command).

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;

use serde::{Deserialize, Serialize};

use crate::board::{Board, Item, SubBoard};
use crate::design::{ColorRule, StripLayout, default_color_rules, default_layout};
use crate::ids::{
    BannerId, BoardId, CategoryId, DayBreakId, ElementId, EventId, LayoutId, RedFlagId,
    RedFlagTypeId, SheetId, SubBoardId,
};
use crate::values::{ClockTime, PageCount, ScreenTime};

/// A kind of red flag. The built-in "DOOD" kind cannot be renamed or deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedFlagType {
    pub id: RedFlagTypeId,
    pub name: String,
    pub color: [u8; 3],
    #[serde(default)]
    pub builtin: bool,
}

/// An element that is unavailable on a date (on hold, travelling, on leave...). Several flags
/// may share an element and a date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedFlag {
    pub id: RedFlagId,
    pub element: ElementId,
    pub date: Date,
    pub kind: RedFlagTypeId,
    #[serde(default)]
    pub note: String,
}

/// Which episodes a link applies to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EpisodeScope {
    #[default]
    All,
    Only(Vec<String>),
}

impl EpisodeScope {
    /// Whether a sheet of `episode` is covered. An empty episode matches only `All`.
    pub fn covers(&self, episode: &str) -> bool {
        match self {
            EpisodeScope::All => true,
            EpisodeScope::Only(list) => list
                .iter()
                .any(|e| e.trim().eq_ignore_ascii_case(episode.trim())),
        }
    }
}

/// "Adding this element to a sheet also adds `target`."
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementLink {
    pub target: ElementId,
    #[serde(default)]
    pub scope: EpisodeScope,
}

/// A picture stored once in the schedule and referred to by its content hash.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Image {
    /// blake3 of the bytes, in hex.
    pub hash: String,
    /// The file name it came from.
    pub name: String,
    /// `png` or `jpg`.
    pub ext: String,
    /// The file's bytes. They live in the `.ksched` ZIP as `images/<hash>.<ext>`, not in the JSON.
    #[serde(skip)]
    pub data: std::sync::Arc<Vec<u8>>,
}

impl Image {
    /// An image from file bytes; the hash is computed here.
    pub fn new(name: impl Into<String>, ext: impl Into<String>, data: Vec<u8>) -> Self {
        Image {
            hash: blake3::hash(&data).to_hex().to_string(),
            name: name.into(),
            ext: ext.into(),
            data: std::sync::Arc::new(data),
        }
    }
}

/// Production Info: appears in report headers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionInfo {
    pub title: String,
    pub company: String,
    pub producer: String,
    pub director: String,
    pub first_ad: String,
    pub prepared_by: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: CategoryId,
    /// English name; the UI shows the translation of `builtin` when it is set.
    pub name: String,
    /// Key under `[categories]` in the locale files for built-in categories. Built-ins cannot be
    /// reordered, renamed or deleted.
    #[serde(default)]
    pub builtin: Option<String>,
    /// New elements get the next whole number as their Board ID.
    #[serde(default)]
    pub auto_board_id: bool,
    #[serde(default)]
    pub exclude_from_board: bool,
    /// Default for new elements: may be dropped and picked up (DOOD).
    #[serde(default)]
    pub allow_drop_pickup: bool,
    #[serde(default)]
    pub min_days_drop_pickup: u32,
    #[serde(default = "yes")]
    pub use_in_daily_quantity: bool,
    /// User-defined element properties: names of the fields every element of the category has.
    #[serde(default)]
    pub property_schema: Vec<String>,
}

fn yes() -> bool {
    true
}

impl Default for Category {
    fn default() -> Self {
        Category {
            id: CategoryId::default(),
            name: String::new(),
            builtin: None,
            auto_board_id: false,
            exclude_from_board: false,
            allow_drop_pickup: false,
            min_days_drop_pickup: 0,
            use_in_daily_quantity: true,
            property_schema: Vec::new(),
        }
    }
}

/// The built-in categories of a new schedule, in order: `(locale key, English name)`.
pub const BUILTIN_CATEGORIES: [(&str, &str); 24] = [
    ("cast_members", "Cast Members"),
    ("extras", "Extras"),
    ("background_actors", "Background Actors"),
    ("stunts", "Stunts"),
    ("greenery", "Greenery"),
    ("vehicles", "Vehicles"),
    ("props", "Props"),
    ("cameras", "Cameras"),
    ("special_effects", "Special Effects"),
    ("wardrobe", "Wardrobe"),
    ("makeup_hair", "Makeup/Hair"),
    ("animals", "Animals"),
    ("animal_wrangler", "Animal Wrangler"),
    ("sound", "Sound"),
    ("art_department", "Art Department"),
    ("set_dressing", "Set Dressing"),
    ("special_equipment", "Special Equipment"),
    ("security", "Security"),
    ("additional_labor", "Additional Labor"),
    ("visual_effects", "Visual Effects"),
    ("mechanical_effects", "Mechanical Effects"),
    ("miscellaneous", "Miscellaneous"),
    ("notes", "Notes"),
    ("music", "Music"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Element {
    pub id: ElementId,
    pub category: CategoryId,
    pub name: String,
    /// Editable and lockable; may be alphanumeric (`1A`, `3(m)`).
    #[serde(default)]
    pub board_id: String,
    #[serde(default)]
    pub id_locked: bool,
    #[serde(default)]
    pub exclude_from_board: bool,
    /// DOOD: holds may be tallied between this element's first and last days.
    #[serde(default)]
    pub allow_hold_days: bool,
    /// Values for the category's `property_schema`, by property name.
    #[serde(default)]
    pub properties: BTreeMap<String, String>,
    /// Elements added automatically whenever this one is added to a sheet.
    #[serde(default)]
    pub links: Vec<ElementLink>,
    /// Hashes of the element's pictures (costume, location photo, headshot).
    #[serde(default)]
    pub images: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    pub id: SheetId,
    pub scene_number: String,
    /// Interior/exterior as written in the script (`INT`, `EXT`, `INT/EXT`).
    #[serde(default)]
    pub int_ext: String,
    #[serde(default)]
    pub time_of_day: String,
    #[serde(default)]
    pub description: String,
    pub set: String,
    pub pages: PageCount,
    #[serde(default)]
    pub sunrise: Option<ClockTime>,
    #[serde(default)]
    pub sunset: Option<ClockTime>,
    #[serde(default)]
    pub shoot_time: Option<ClockTime>,
    #[serde(default)]
    pub screen_time: Option<ScreenTime>,
    #[serde(default)]
    pub location: String,
    /// The script's own page numbers for the scene (`12-13`).
    #[serde(default)]
    pub script_pages: String,
    #[serde(default)]
    pub script_day: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub sequence: String,
    #[serde(default)]
    pub episode: String,
    #[serde(default)]
    pub comments: String,
    /// Elements in breakdown order.
    pub elements: Vec<ElementId>,
    /// Hashes of the scene's pictures (storyboard, reference).
    #[serde(default)]
    pub images: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Schedule {
    pub(crate) name: String,
    pub(crate) next_id: u64,
    pub(crate) categories: BTreeMap<CategoryId, Category>,
    pub(crate) elements: BTreeMap<ElementId, Element>,
    pub(crate) sheets: BTreeMap<SheetId, Sheet>,
    #[serde(default)]
    pub(crate) boards: Vec<Board>,
    /// Company-wide holidays: not working days on any Sub-Board.
    #[serde(default)]
    pub(crate) holidays: BTreeSet<Date>,
    /// Company move days: not working days, shown as `M` in the Day-Out-of-Days.
    #[serde(default)]
    pub(crate) move_days: BTreeSet<Date>,
    #[serde(default)]
    pub(crate) production: ProductionInfo,
    #[serde(default)]
    pub(crate) images: BTreeMap<String, Image>,
    #[serde(default)]
    pub(crate) red_flag_types: Vec<RedFlagType>,
    #[serde(default)]
    pub(crate) red_flags: BTreeMap<RedFlagId, RedFlag>,
    #[serde(default)]
    pub(crate) layouts: Vec<StripLayout>,
    #[serde(default)]
    pub(crate) color_rules: Vec<ColorRule>,
}

/// Equality compares the content. The ID counter is bookkeeping that undo deliberately does
/// not rewind (IDs are never reused), so it is ignored.
impl PartialEq for Schedule {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.categories == other.categories
            && self.elements == other.elements
            && self.sheets == other.sheets
            && self.boards == other.boards
            && self.holidays == other.holidays
            && self.move_days == other.move_days
            && self.production == other.production
            && self.images == other.images
            && self.red_flag_types == other.red_flag_types
            && self.red_flags == other.red_flags
            && self.layouts == other.layouts
            && self.color_rules == other.color_rules
    }
}

impl Eq for Schedule {}

impl Schedule {
    pub fn new(name: impl Into<String>) -> Self {
        Schedule {
            name: name.into(),
            next_id: 1,
            ..Default::default()
        }
    }

    /// A new schedule with the built-in categories.
    pub fn with_builtin_categories(name: impl Into<String>) -> Self {
        let mut s = Schedule::new(name);
        for (key, english) in BUILTIN_CATEGORIES {
            let id = s.new_category_id();
            s.categories.insert(
                id,
                Category {
                    id,
                    name: english.into(),
                    builtin: Some(key.into()),
                    // Cast Members: numbered, droppable, and no headcount in Daily Quantity.
                    auto_board_id: key == "cast_members",
                    allow_drop_pickup: key == "cast_members",
                    use_in_daily_quantity: key != "cast_members",
                    ..Default::default()
                },
            );
        }
        s.add_default_production();
        s
    }

    /// The layout, strip colours and first Board a new schedule starts with.
    fn add_default_production(&mut self) {
        let cast = self.categories.keys().next().copied();
        let layout = self.new_layout_id();
        self.layouts.push(default_layout(layout, "Default", cast));
        self.color_rules = default_color_rules();
        for (i, (name, color, builtin)) in [
            ("DOOD", [0xE8, 0x66, 0x4F], true),
            ("Unavailable", [0xC0, 0x39, 0x2B], false),
            ("On hold", [0xF0, 0xA9, 0x3B], false),
            ("Travel", [0x4F, 0x8F, 0xD6], false),
        ]
        .into_iter()
        .enumerate()
        {
            let id = RedFlagTypeId(self.alloc());
            let _ = i;
            self.red_flag_types.push(RedFlagType {
                id,
                name: name.into(),
                color,
                builtin,
            });
        }
        let (board, main, boneyard) = (
            self.new_board_id(),
            self.new_sub_board_id(),
            self.new_sub_board_id(),
        );
        let sub = |id, name: &str, boneyard| SubBoard {
            id,
            name: name.into(),
            boneyard,
            items: Vec::new(),
            settings: Default::default(),
            ..Default::default()
        };
        self.boards.push(Board {
            id: board,
            name: "Stripboard".into(),
            sub_boards: vec![
                sub(main, "Sub-Board 1", false),
                sub(boneyard, "Boneyard", true),
            ],
            banners: BTreeMap::new(),
            day_breaks: BTreeMap::new(),
            layout,
        });
    }

    /// The same schedule with scenes and elements removed and categories kept (plan §3.3).
    pub fn into_template(mut self) -> Self {
        self.sheets.clear();
        self.elements.clear();
        self.red_flags.clear();
        self.images.clear();
        // Boards keep their names and dates but lose their strips, banners and day breaks.
        for board in &mut self.boards {
            board.banners.clear();
            board.day_breaks.clear();
            for sub in &mut board.sub_boards {
                sub.items.clear();
                sub.events.clear();
                sub.dood_rules.clear();
            }
        }
        self
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn alloc(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// IDs are never reused, so undo/redo and saved commands stay unambiguous.
    pub fn new_category_id(&mut self) -> CategoryId {
        CategoryId(self.alloc())
    }

    pub fn new_element_id(&mut self) -> ElementId {
        ElementId(self.alloc())
    }

    pub fn new_sheet_id(&mut self) -> SheetId {
        SheetId(self.alloc())
    }

    pub fn new_board_id(&mut self) -> BoardId {
        BoardId(self.alloc())
    }

    pub fn new_sub_board_id(&mut self) -> SubBoardId {
        SubBoardId(self.alloc())
    }

    pub fn new_banner_id(&mut self) -> BannerId {
        BannerId(self.alloc())
    }

    pub fn new_day_break_id(&mut self) -> DayBreakId {
        DayBreakId(self.alloc())
    }

    pub fn new_event_id(&mut self) -> EventId {
        EventId(self.alloc())
    }

    pub fn new_layout_id(&mut self) -> LayoutId {
        LayoutId(self.alloc())
    }

    pub fn category(&self, id: CategoryId) -> Option<&Category> {
        self.categories.get(&id)
    }

    pub fn categories(&self) -> impl Iterator<Item = &Category> {
        self.categories.values()
    }

    pub fn element(&self, id: ElementId) -> Option<&Element> {
        self.elements.get(&id)
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.elements.values()
    }

    pub fn sheet(&self, id: SheetId) -> Option<&Sheet> {
        self.sheets.get(&id)
    }

    pub fn sheets(&self) -> impl Iterator<Item = &Sheet> {
        self.sheets.values()
    }

    pub fn boards(&self) -> &[Board] {
        &self.boards
    }

    pub fn board(&self, id: BoardId) -> Option<&Board> {
        self.boards.iter().find(|b| b.id == id)
    }

    pub fn holidays(&self) -> &BTreeSet<Date> {
        &self.holidays
    }

    pub fn production(&self) -> &ProductionInfo {
        &self.production
    }

    /// Gives a loaded picture its bytes (file loading only: not undoable).
    pub fn restore_image_data(&mut self, hash: &str, data: Vec<u8>) {
        if let Some(image) = self.images.get_mut(hash) {
            image.data = std::sync::Arc::new(data);
        }
    }

    #[doc(hidden)]
    pub fn insert_image_for_test(&mut self, image: Image) {
        self.images.insert(image.hash.clone(), image);
    }

    pub fn image(&self, hash: &str) -> Option<&Image> {
        self.images.get(hash)
    }

    pub fn images(&self) -> impl Iterator<Item = &Image> {
        self.images.values()
    }

    /// Whether any element or sheet shows the picture.
    pub fn image_in_use(&self, hash: &str) -> bool {
        self.elements
            .values()
            .any(|e| e.images.iter().any(|h| h == hash))
            || self
                .sheets
                .values()
                .any(|s| s.images.iter().any(|h| h == hash))
    }

    pub fn red_flag_types(&self) -> &[RedFlagType] {
        &self.red_flag_types
    }

    pub fn red_flag_type(&self, id: RedFlagTypeId) -> Option<&RedFlagType> {
        self.red_flag_types.iter().find(|t| t.id == id)
    }

    pub fn red_flags(&self) -> impl Iterator<Item = &RedFlag> {
        self.red_flags.values()
    }

    pub fn red_flag(&self, id: RedFlagId) -> Option<&RedFlag> {
        self.red_flags.get(&id)
    }

    pub fn new_red_flag_id(&mut self) -> RedFlagId {
        RedFlagId(self.alloc())
    }

    pub fn new_red_flag_type_id(&mut self) -> RedFlagTypeId {
        RedFlagTypeId(self.alloc())
    }

    pub fn move_days(&self) -> &BTreeSet<Date> {
        &self.move_days
    }

    pub fn layouts(&self) -> &[StripLayout] {
        &self.layouts
    }

    pub fn layout(&self, id: LayoutId) -> Option<&StripLayout> {
        self.layouts.iter().find(|l| l.id == id)
    }

    pub fn color_rules(&self) -> &[ColorRule] {
        &self.color_rules
    }

    /// Checks the rules every Board must satisfy (program.md §2). Used by tests and after
    /// loading a file.
    pub fn check_invariants(&self) -> Result<(), String> {
        for board in &self.boards {
            self.check_board(board)?;
        }
        for e in self.elements.values() {
            if let Some(h) = e.images.iter().find(|h| !self.images.contains_key(*h)) {
                return Err(format!("element {:?} shows a missing image {h}", e.id));
            }
        }
        for sh in self.sheets.values() {
            if let Some(h) = sh.images.iter().find(|h| !self.images.contains_key(*h)) {
                return Err(format!("sheet {:?} shows a missing image {h}", sh.id));
            }
        }
        let mut names = BTreeSet::new();
        for board in &self.boards {
            if !names.insert(board.name.trim().to_lowercase()) {
                return Err(format!("duplicate board name `{}`", board.name));
            }
        }
        Ok(())
    }

    /// One Board: exactly one Boneyard, every sheet once, every banner and day break once.
    pub(crate) fn check_board(&self, board: &Board) -> Result<(), String> {
        let name = &board.name;
        if board.sub_boards.iter().filter(|s| s.boneyard).count() != 1 {
            return Err(format!("board `{name}` needs exactly one Boneyard"));
        }
        if board.sub_boards.iter().all(|s| s.boneyard) {
            return Err(format!(
                "board `{name}` needs a Sub-Board besides the Boneyard"
            ));
        }
        let mut seen = BTreeSet::new();
        let (mut banners, mut breaks) = (BTreeSet::new(), BTreeSet::new());
        for item in board.sub_boards.iter().flat_map(|s| &s.items) {
            if !seen.insert(*item) {
                return Err(format!("board `{name}`: {item:?} appears twice"));
            }
            match item {
                Item::Strip(id) if !self.sheets.contains_key(id) => {
                    return Err(format!("board `{name}`: strip of missing sheet {id:?}"));
                }
                Item::Banner(id) => {
                    banners.insert(*id);
                }
                Item::DayBreak(id) => {
                    breaks.insert(*id);
                }
                Item::Strip(_) => {}
            }
        }
        if let Some(missing) = self
            .sheets
            .keys()
            .find(|id| !seen.contains(&Item::Strip(**id)))
        {
            return Err(format!("board `{name}`: sheet {missing:?} has no strip"));
        }
        if banners != board.banners.keys().copied().collect() {
            return Err(format!("board `{name}`: banners and items disagree"));
        }
        if breaks != board.day_breaks.keys().copied().collect() {
            return Err(format!("board `{name}`: day breaks and items disagree"));
        }
        if self.layout(board.layout).is_none() {
            return Err(format!("board `{name}`: missing layout"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_match_the_locale_file() {
        let s = Schedule::with_builtin_categories("X");
        assert_eq!(s.categories().count(), 24);
        let en = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../locales/en.toml"
        ))
        .unwrap();
        let table: toml_free::Check = toml_free::Check(en);
        for (key, english) in BUILTIN_CATEGORIES {
            assert!(table.has_line(key, english), "{key} = {english}");
        }
    }

    /// Minimal line check so ksched-core needs no TOML dependency.
    mod toml_free {
        pub struct Check(pub String);
        impl Check {
            pub fn has_line(&self, key: &str, value: &str) -> bool {
                self.0
                    .lines()
                    .any(|l| l.trim() == format!("{key} = \"{value}\""))
            }
        }
    }

    #[test]
    fn template_keeps_categories_only() {
        let t = Schedule::with_builtin_categories("X").into_template();
        assert_eq!(t.categories().count(), 24);
        assert_eq!(t.sheets().count() + t.elements().count(), 0);
    }
}

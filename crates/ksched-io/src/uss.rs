//! Universal Schedule Standard (`.uss`): a whole schedule as JSON, for other scheduling programs.
//!
//! The standard is at <https://github.com/UniversalScheduleStandard>, version 1.0.0. What it has no
//! place for (quantities, looks, layouts, reports, red flag colours) stays behind; [`Lost`] counts what
//! a user would miss. The reader is lenient: files in circulation differ from the text of the standard.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiff::civil::Date;
use ksched_core::command::{Command, CommandError};
use ksched_core::{
    Assignment, Banner, Board, BoardCommand, Category, CategoryId, ClockTime, DayBreak, DoodRule,
    Element, ElementId, ElementLink, Event, EventKind, HeaderKey, History, Item, PageCount,
    ProductionInfo, RedFlag, Schedule, Sheet, SheetId, SubBoard, SubBoardSettings, ops,
};
use serde::Deserialize;
use serde_json::{Value, json};
use thiserror::Error;

use crate::fdx::int_ext;
use crate::scene::{find_category, header_named};

pub const EXT: &str = "uss";

pub fn is_uss(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

#[derive(Debug, Error)]
pub enum UssError {
    #[error("this is not a Universal Schedule Standard file ({0})")]
    NotUss(String),
    #[error("the file has no scenes")]
    Empty,
    #[error(transparent)]
    Command(#[from] CommandError),
    #[error("the schedule in the file does not hold together ({0})")]
    Broken(String),
}

/// Our built-in categories and their numbers in the Universal Category Identification.
const NUMBERS: [(&str, u32); 32] = [
    ("set", 0),
    ("int_ext", 1),
    ("day_night", 2),
    ("script_day", 3),
    ("unit", 4),
    ("sequence", 5),
    ("location", 6),
    // The standard has none for episodes: 50 to 99 are free to use.
    ("episode", 60),
    ("cast_members", 100),
    ("background_actors", 101),
    ("extras", 101),
    ("stunts", 102),
    ("vehicles", 103),
    ("props", 104),
    ("special_effects", 105),
    ("wardrobe", 106),
    ("makeup_hair", 107),
    ("animals", 108),
    ("animal_wrangler", 109),
    ("cameras", 110),
    ("sound", 113),
    ("music", 114),
    ("art_department", 115),
    ("set_dressing", 116),
    ("greenery", 117),
    ("security", 118),
    ("special_equipment", 119),
    ("additional_labor", 120),
    ("visual_effects", 121),
    ("mechanical_effects", 122),
    ("notes", 123),
    ("miscellaneous", 125),
];

/// Categories for the fields of a sheet, which some programs list although nothing is in them.
const FIELDS: std::ops::RangeInclusive<u32> = 51..=56;
/// The first number free for a category of the user's own.
const OWN: u32 = 500;

// ---------------------------------------------------------------- dates

/// Midday in London is the same date from Hawaii to Japan.
fn stamp(date: Date) -> String {
    format!("{date}T12:00:00.000Z")
}

/// The date meant by a time stamp. Programs write midnight where they are, in UTC: 07:00 in Los
/// Angeles, but 22:00 of the day before in Madrid.
fn date_of(stamp: &str) -> Option<Date> {
    let date: Date = stamp.get(..10)?.parse().ok()?;
    let time = stamp.get(10..).unwrap_or_default();
    let hour = time.get(1..3).and_then(|h| h.parse::<u32>().ok());
    let zone = time.rfind(['+', '-']).map(|at| &time[at + 1..]);
    let utc = zone.is_none_or(|z| z.chars().all(|c| matches!(c, '0' | ':')));
    match hour {
        Some(13..) if utc => date.tomorrow().ok(),
        _ => Some(date),
    }
}

// ---------------------------------------------------------------- the file

/// `null` is as good as nothing.
fn or_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// A text, also where a program wrote a number.
fn words<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(text) => text.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    })
}

#[derive(Deserialize)]
struct File {
    #[serde(rename = "universalScheduleStandard")]
    uss: Uss,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Uss {
    #[serde(default, deserialize_with = "words")]
    name: String,
    #[serde(default, deserialize_with = "words")]
    project: String,
    #[serde(default, deserialize_with = "words")]
    company: String,
    #[serde(default, deserialize_with = "words")]
    author: String,
    breakdowns: Vec<UssBreakdown>,
    #[serde(default, deserialize_with = "or_default")]
    categories: Vec<UssCategory>,
    #[serde(default, deserialize_with = "or_default")]
    elements: Vec<UssElement>,
    #[serde(default, deserialize_with = "or_default")]
    stripboards: Vec<UssStripboard>,
    #[serde(default, deserialize_with = "or_default")]
    calendars: Vec<UssCalendar>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UssBreakdown {
    id: String,
    #[serde(default, deserialize_with = "words")]
    banner_text: String,
    #[serde(default, deserialize_with = "words")]
    comments: String,
    #[serde(default, deserialize_with = "words")]
    description: String,
    #[serde(default, deserialize_with = "or_default")]
    elements: Vec<String>,
    #[serde(default)]
    pages: Option<f64>,
    #[serde(default, deserialize_with = "words")]
    scene: String,
    #[serde(default, deserialize_with = "words")]
    script_page: String,
    /// Milliseconds.
    #[serde(default)]
    duration: Option<f64>,
    /// `scene` or `banner`; older files say `strip` for a scene.
    #[serde(default, rename = "type", deserialize_with = "words")]
    kind: String,
}

impl UssBreakdown {
    fn is_banner(&self) -> bool {
        self.kind == "banner"
    }

    fn minutes(&self) -> u32 {
        // `as` stops at the ends of the range, and a number that is none is 0.
        (self.duration.unwrap_or(0.0) / 60_000.0).round() as u32
    }
}

#[derive(Deserialize)]
struct UssCategory {
    id: String,
    #[serde(default, deserialize_with = "words")]
    name: String,
    #[serde(default)]
    ucid: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UssElement {
    id: String,
    category: String,
    #[serde(default, deserialize_with = "words")]
    name: String,
    #[serde(default, deserialize_with = "words")]
    element_id: String,
    #[serde(default, deserialize_with = "or_default")]
    is_id_lock: bool,
    #[serde(default, deserialize_with = "or_default")]
    is_hold: bool,
    #[serde(default, deserialize_with = "or_default")]
    is_drop: bool,
    /// Older files call it `doodDayCount`.
    #[serde(default, alias = "doodDayCount", deserialize_with = "or_default")]
    drop_day_count: u32,
    #[serde(default, deserialize_with = "or_default")]
    linked_elements: Vec<String>,
    #[serde(default, deserialize_with = "or_default")]
    events: Vec<UssEvent>,
}

#[derive(Deserialize)]
struct UssEvent {
    #[serde(default, deserialize_with = "words")]
    date: String,
    /// `start`, `dayOff` or `event`.
    #[serde(default, rename = "type", deserialize_with = "words")]
    kind: String,
    #[serde(default, deserialize_with = "words")]
    name: String,
}

#[derive(Deserialize)]
struct UssStripboard {
    #[serde(default, deserialize_with = "words")]
    name: String,
    #[serde(default, deserialize_with = "words")]
    calendar: String,
    #[serde(default, deserialize_with = "or_default")]
    boards: Vec<UssBoard>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UssBoard {
    #[serde(default, deserialize_with = "words")]
    name: String,
    /// The samples of the standard itself call it `breakdownArrays`.
    #[serde(default, alias = "breakdownArrays", deserialize_with = "or_default")]
    breakdown_ids: Vec<Place>,
}

impl UssBoard {
    fn is_boneyard(&self) -> bool {
        self.name.eq_ignore_ascii_case("boneyard")
    }
}

/// A strip, or the strips of a day.
#[derive(Deserialize)]
#[serde(untagged)]
enum Place {
    Strip(String),
    Day(Vec<String>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UssCalendar {
    id: String,
    /// 0 is Sunday.
    #[serde(default, deserialize_with = "or_default")]
    days_off: Vec<u32>,
    #[serde(default, deserialize_with = "or_default")]
    events: Vec<UssEvent>,
}

impl UssCalendar {
    /// Dates of one sort: `holiday`, or `travel`.
    fn days(&self, wanted: impl Fn(&UssEvent) -> bool) -> BTreeSet<Date> {
        let events = self.events.iter().filter(|e| wanted(e));
        events.filter_map(|e| date_of(&e.date)).collect()
    }
}

/// Some programs mark a holiday as an `event`; nobody shoots on it either way.
fn is_holiday(e: &UssEvent) -> bool {
    e.kind != "start" && e.name.eq_ignore_ascii_case("holiday")
}

fn is_move(e: &UssEvent) -> bool {
    e.kind == "dayOff" && e.name.eq_ignore_ascii_case("travel")
}

// ---------------------------------------------------------------- reading

const EVENT_NAMES: [(&str, EventKind); 5] = [
    ("travel", EventKind::Travel),
    ("doodtravel", EventKind::Travel),
    ("fitting", EventKind::Fitting),
    ("rehearsal", EventKind::Rehearsal),
    ("cameratest", EventKind::CameraTest),
];

const EVENT_COLOR: [u8; 3] = [0x8A, 0x8F, 0x98];

/// What an element of the file is here.
enum Known {
    Header(HeaderKey, String),
    Panel(ElementId),
}

struct Reader {
    history: History,
    commands: Vec<Command>,
    known: HashMap<String, Known>,
    /// Holds and drops as the category of an element has them.
    usual: HashMap<ElementId, DoodRule>,
    /// Header elements that something other than a sheet refers to.
    headers: HashMap<(HeaderKey, String), ElementId>,
}

impl Reader {
    fn ids(&mut self) -> &mut Schedule {
        self.history.schedule_mut_for_ids()
    }

    /// The element itself. A header one is made here if only its name was known.
    fn element(&mut self, id: &str) -> Result<Option<ElementId>, CommandError> {
        let (key, name) = match self.known.get(id) {
            None => return Ok(None),
            Some(Known::Panel(id)) => return Ok(Some(*id)),
            Some(Known::Header(key, name)) => (*key, name.clone()),
        };
        let at = (key, name.to_lowercase());
        if let Some(id) = self.headers.get(&at) {
            return Ok(Some(*id));
        }
        let (id, new) = ops::header_element(self.ids(), key, &name)?;
        self.commands.extend(new);
        self.headers.insert(at, id);
        Ok(Some(id))
    }

    /// Finds each category of the file here, or makes it.
    fn categories(&mut self, uss: &Uss) -> HashMap<String, Result<HeaderKey, CategoryId>> {
        let used: BTreeSet<&str> = uss.elements.iter().map(|e| e.category.as_str()).collect();
        let mut found = HashMap::new();
        for c in &uss.categories {
            let number = c.ucid.unwrap_or(u32::MAX);
            let by_number = NUMBERS.iter().find(|(_, n)| *n == number);
            let by_number = by_number.map(|(key, _)| *key);
            let header = header_named(&c.name).or_else(|| {
                let mut all = HeaderKey::ALL.into_iter();
                all.find(|k| Some(k.key()) == by_number)
            });
            if let Some(key) = header {
                found.insert(c.id.clone(), Ok(key));
                continue;
            }
            let s = self.history.schedule();
            let here = find_category(s, &c.name).or_else(|| {
                let mut all = s.categories();
                all.find(|x| by_number.is_some() && x.builtin.as_deref() == by_number)
            });
            if let Some(here) = here {
                found.insert(c.id.clone(), Err(here.id));
            } else if used.contains(c.id.as_str()) && !FIELDS.contains(&number) {
                let name = match c.name.is_empty() {
                    true => format!("Category {number}"),
                    false => c.name.clone(),
                };
                let id = self.ids().new_category_id();
                self.commands.push(Command::InsertCategory(Category {
                    id,
                    name,
                    ..Default::default()
                }));
                found.insert(c.id.clone(), Err(id));
            }
        }
        found
    }

    fn elements(&mut self, uss: &Uss) {
        let categories = self.categories(uss);
        let mut made: Vec<(Element, &UssElement)> = Vec::new();
        for e in uss.elements.iter().filter(|e| !e.name.is_empty()) {
            let known = match categories.get(&e.category) {
                None => continue,
                Some(Ok(HeaderKey::IntExt)) => Known::Header(HeaderKey::IntExt, int_ext(&e.name)),
                Some(Ok(key)) => Known::Header(*key, e.name.clone()),
                Some(Err(category)) => {
                    let id = self.ids().new_element_id();
                    let element = Element {
                        id,
                        category: *category,
                        name: e.name.clone(),
                        board_id: e.element_id.clone(),
                        id_locked: e.is_id_lock,
                        allow_hold_days: e.is_hold,
                        ..Default::default()
                    };
                    made.push((element, e));
                    let category = self.history.schedule().category(*category);
                    let usual = DoodRule {
                        allow_hold: e.is_hold,
                        allow_drop: category.is_some_and(|c| c.allow_drop_pickup),
                        min_days: category.map_or(0, |c| c.min_days_drop_pickup),
                    };
                    self.usual.insert(id, usual);
                    Known::Panel(id)
                }
            };
            self.known.insert(e.id.clone(), known);
        }
        let mut linked = Vec::new();
        for (mut element, from) in made {
            self.commands.push(Command::InsertElement(element.clone()));
            for other in &from.linked_elements {
                if let Some(Known::Panel(target)) = self.known.get(other)
                    && *target != element.id
                {
                    element.links.push(ElementLink {
                        target: *target,
                        scope: Default::default(),
                    });
                }
            }
            if !element.links.is_empty() {
                linked.push(Command::UpdateElement(element));
            }
        }
        self.commands.extend(linked);
    }

    fn sheets(&mut self, uss: &Uss) -> HashMap<String, SheetId> {
        let mut sheets = HashMap::new();
        for b in uss.breakdowns.iter().filter(|b| !b.is_banner()) {
            let mut sheet = Sheet {
                id: self.ids().new_sheet_id(),
                scene_number: b.scene.clone(),
                description: b.description.clone(),
                comments: b.comments.clone(),
                script_pages: b.script_page.clone(),
                pages: PageCount::from_eighths((b.pages.unwrap_or(0.0) * 8.0).round() as u32),
                ..Default::default()
            };
            let minutes = b.minutes().min(24 * 60 - 1);
            if let (true, Ok(minutes)) = (minutes > 0, u16::try_from(minutes)) {
                sheet.shoot_time = ClockTime::new(minutes / 60, minutes % 60).ok();
            }
            for id in &b.elements {
                match self.known.get(id) {
                    Some(Known::Header(key, name)) => {
                        let text = sheet.header_text_mut(*key);
                        if text.is_empty() {
                            text.clone_from(name);
                        }
                    }
                    Some(Known::Panel(id)) if sheet.assignment(*id).is_none() => {
                        sheet.elements.push(Assignment::from(*id));
                    }
                    _ => {}
                }
            }
            sheets.insert(b.id.clone(), sheet.id);
            self.commands.push(Command::InsertSheet(sheet));
        }
        sheets
    }

    /// Travel, fittings and days off of the elements, days in a row as one event. Days off with the
    /// name of a red flag become flags.
    fn events(&mut self, uss: &Uss) -> Result<Vec<Event>, CommandError> {
        type Days = BTreeMap<(String, String), BTreeSet<Date>>;
        let mut spans: BTreeMap<(u8, String, Date, Date), Vec<ElementId>> = BTreeMap::new();
        let mut kinds: HashMap<u8, EventKind> = HashMap::new();
        for e in uss.elements.iter().filter(|e| !e.events.is_empty()) {
            let Some(element) = self.element(&e.id)? else {
                continue;
            };
            let mut days = Days::new();
            for event in &e.events {
                if let Some(date) = date_of(&event.date) {
                    let of = (event.kind.clone(), event.name.clone());
                    days.entry(of).or_default().insert(date);
                }
            }
            for ((kind, name), dates) in days {
                let types = self.history.schedule().red_flag_types();
                let flag = types.iter().find(|t| t.name.eq_ignore_ascii_case(&name));
                if let (true, Some(flag)) = (kind == "dayOff", flag.map(|f| f.id)) {
                    for date in dates {
                        let flag = RedFlag {
                            id: self.ids().new_red_flag_id(),
                            element,
                            date,
                            kind: flag,
                            note: String::new(),
                        };
                        let flag = BoardCommand::InsertRedFlag(flag);
                        self.commands.push(Command::Board(flag));
                    }
                    continue;
                }
                let lower = name.to_lowercase();
                let usual = EVENT_NAMES.iter().find(|(n, _)| *n == lower);
                let what = match usual {
                    _ if kind == "dayOff" => EventKind::Unavailable,
                    Some((_, what)) => *what,
                    None => EventKind::None,
                };
                let name = match what {
                    EventKind::None => name,
                    EventKind::Unavailable if lower != "dayoff" => name,
                    _ => String::new(),
                };
                let place = EventKind::ALL.iter().position(|k| *k == what);
                let place = place.and_then(|p| u8::try_from(p).ok()).unwrap_or(0);
                kinds.insert(place, what);
                for (from, to) in runs(&dates) {
                    let span = spans.entry((place, name.clone(), from, to));
                    span.or_default().push(element);
                }
            }
        }
        let events = spans.into_iter();
        let events = events.map(|((place, name, start, end), elements)| Event {
            kind: kinds.get(&place).copied().unwrap_or_default(),
            name,
            start,
            end,
            color: EVENT_COLOR,
            elements,
            ..Default::default()
        });
        Ok(events.collect())
    }

    /// A Board for each stripboard, with a Sub-Board for each of its boards.
    fn board(
        &mut self,
        uss: &Uss,
        from: &UssStripboard,
        name: String,
        sheets: &HashMap<String, SheetId>,
        events: &[Event],
        company: &BTreeSet<Date>,
    ) -> Result<Board, CommandError> {
        let mut board = ops::new_board(self.ids(), &name)?;
        let calendar = uss.calendars.iter().find(|c| c.id == from.calendar);
        let settings = calendar.map_or_else(SubBoardSettings::default, |c| settings(c, company));
        let breakdowns: HashMap<&str, &UssBreakdown> =
            uss.breakdowns.iter().map(|b| (b.id.as_str(), b)).collect();
        // Every stripboard lists all banners, so its Boneyard has those of the other ones too. The
        // few that are used nowhere wait on the first Board.
        let used: BTreeSet<&str> = uss
            .stripboards
            .iter()
            .flat_map(|b| b.boards.iter().filter(|b| !b.is_boneyard()))
            .flat_map(|b| &b.breakdown_ids)
            .flat_map(|place| match place {
                Place::Strip(id) => std::slice::from_ref(id),
                Place::Day(ids) => ids,
            })
            .map(String::as_str)
            .collect();
        let mut waiting: BTreeSet<SheetId> = sheets.values().copied().collect();
        let mut boneyard = Vec::new();
        board.sub_boards.retain(|x| x.boneyard);
        for part in &from.boards {
            let mut items = Vec::new();
            for place in &part.breakdown_ids {
                let (ids, day) = match place {
                    Place::Strip(id) => (std::slice::from_ref(id), false),
                    Place::Day(ids) => (ids.as_slice(), !part.is_boneyard()),
                };
                for id in ids {
                    if let Some(sheet) = sheets.get(id) {
                        // A strip is in one place only.
                        if waiting.remove(sheet) {
                            items.push(Item::Strip(*sheet));
                        }
                        continue;
                    }
                    let banner = breakdowns.get(id.as_str()).filter(|b| b.is_banner());
                    let Some(from) = banner else { continue };
                    if part.is_boneyard() {
                        continue;
                    }
                    let banner = self.banner(from)?;
                    items.push(Item::Banner(banner.id));
                    board.banners.insert(banner.id, banner);
                }
                if day {
                    let id = self.ids().new_day_break_id();
                    items.push(Item::DayBreak(id));
                    let label = String::new();
                    board.day_breaks.insert(id, DayBreak { id, label });
                }
            }
            if part.is_boneyard() {
                boneyard.extend(items);
                continue;
            }
            let main = board.sub_boards.len();
            let name = match part.name.as_str() {
                "" => format!("Sub-Board {main}"),
                name if name.eq_ignore_ascii_case("stripboard") => format!("Sub-Board {main}"),
                name => name.to_string(),
            };
            let sub = self.sub_board(name, items, &settings, events);
            board.sub_boards.insert(main - 1, sub);
        }
        if uss
            .stripboards
            .first()
            .is_some_and(|x| std::ptr::eq(x, from))
        {
            let unused = uss.breakdowns.iter();
            let unused = unused.filter(|b| b.is_banner() && !used.contains(b.id.as_str()));
            for from in unused {
                let banner = self.banner(from)?;
                boneyard.push(Item::Banner(banner.id));
                board.banners.insert(banner.id, banner);
            }
        }
        if board.sub_boards.len() < 2 {
            let sub = self.sub_board("Sub-Board 1".into(), Vec::new(), &settings, events);
            board.sub_boards.insert(0, sub);
        }
        if let Some(last) = board.sub_boards.last_mut() {
            boneyard.extend(waiting.into_iter().map(Item::Strip));
            last.items = boneyard;
        }
        // Holds and drops, where they are not what the category says anyway.
        for e in uss.elements.iter().filter(|e| e.is_hold) {
            let Some(Known::Panel(id)) = self.known.get(&e.id) else {
                continue;
            };
            let rule = DoodRule {
                allow_hold: true,
                allow_drop: e.is_drop,
                min_days: e.drop_day_count,
            };
            if self.usual.get(id) == Some(&rule) {
                continue;
            }
            for sub in board.sub_boards.iter_mut().filter(|x| !x.boneyard) {
                sub.dood_rules.insert(*id, rule);
            }
        }
        Ok(board)
    }

    fn sub_board(
        &mut self,
        name: String,
        items: Vec<Item>,
        settings: &SubBoardSettings,
        events: &[Event],
    ) -> SubBoard {
        let ids = self.ids();
        let events = events.iter().map(|e| {
            let id = ids.new_event_id();
            (id, Event { id, ..e.clone() })
        });
        let events = events.collect();
        SubBoard {
            id: ids.new_sub_board_id(),
            name,
            items,
            settings: settings.clone(),
            events,
            ..Default::default()
        }
    }

    /// A banner that names a unit is a Unit Banner.
    fn banner(&mut self, from: &UssBreakdown) -> Result<Banner, CommandError> {
        let is_unit =
            |id: &&String| matches!(self.known.get(*id), Some(Known::Header(HeaderKey::Unit, _)));
        let unit = from.elements.iter().find(is_unit).cloned();
        let unit = match unit {
            Some(id) => self.element(&id)?,
            None => None,
        };
        Ok(Banner {
            id: self.ids().new_banner_id(),
            text: from.banner_text.clone(),
            duration_minutes: from.minutes(),
            unit,
            ..Default::default()
        })
    }
}

/// Dates in a row, as first and last.
fn runs(dates: &BTreeSet<Date>) -> Vec<(Date, Date)> {
    let mut runs: Vec<(Date, Date)> = Vec::new();
    for date in dates {
        match runs.last_mut() {
            Some((_, last)) if last.tomorrow().ok() == Some(*date) => *last = *date,
            _ => runs.push((*date, *date)),
        }
    }
    runs
}

/// `company`: the holidays and moves of the whole schedule, which are not repeated.
fn settings(c: &UssCalendar, company: &BTreeSet<Date>) -> SubBoardSettings {
    let mut working_week = [true; 7];
    for day in &c.days_off {
        // Theirs begins on Sunday, ours on Monday.
        let at = usize::try_from(*day).unwrap_or(7);
        if at < 7 {
            working_week[(at + 6) % 7] = false;
        }
    }
    if working_week == [false; 7] {
        working_week = SubBoardSettings::default().working_week;
    }
    let off = c.days(|e| e.kind == "dayOff" || is_holiday(e));
    SubBoardSettings {
        start_date: c.days(|e| e.kind == "start").first().copied(),
        working_week,
        off_days: off.difference(company).copied().collect(),
    }
}

/// Reads a file into a schedule of its own.
pub fn read(bytes: &[u8]) -> Result<Schedule, UssError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let file: File = serde_json::from_slice(bytes).map_err(|e| UssError::NotUss(e.to_string()))?;
    let uss = file.uss;
    if uss.breakdowns.iter().all(UssBreakdown::is_banner) {
        return Err(UssError::Empty);
    }
    let name = [&uss.name, &uss.project]
        .into_iter()
        .find(|n| !n.is_empty());
    let schedule = Schedule::with_builtin_categories(name.map_or("Schedule", String::as_str));
    let first = schedule.boards().first().map(|b| b.id);
    let mut r = Reader {
        history: History::new(schedule),
        commands: Vec::new(),
        known: HashMap::new(),
        usual: HashMap::new(),
        headers: HashMap::new(),
    };
    r.elements(&uss);
    let mut events = r.events(&uss)?;
    let sheets = r.sheets(&uss);

    // A holiday or a move that every calendar has is the company's.
    let shared = |wanted: fn(&UssEvent) -> bool| {
        let mut all = uss.calendars.iter().map(|c| c.days(wanted));
        let first = all.next().unwrap_or_default();
        all.fold(first, |a, b| a.intersection(&b).copied().collect())
    };
    let (holidays, moves) = (shared(is_holiday), shared(is_move));
    let company = holidays.union(&moves).copied().collect();
    r.commands.extend([
        Command::Board(BoardCommand::SetHolidays(holidays)),
        Command::Board(BoardCommand::SetMoveDays(moves)),
        Command::SetProduction(ProductionInfo {
            title: uss.project.clone(),
            company: uss.company.clone(),
            prepared_by: uss.author.clone(),
            ..Default::default()
        }),
    ]);

    let mut names: BTreeSet<String> = BTreeSet::new();
    let of_elements = events.len();
    for (at, from) in uss.stripboards.iter().enumerate() {
        let base = match from.name.is_empty() {
            true => format!("Board {}", at + 1),
            false => from.name.clone(),
        };
        let mut name = base.clone();
        let mut n = 2;
        while !names.insert(name.to_lowercase()) {
            name = format!("{base} {n}");
            n += 1;
        }
        events.truncate(of_elements);
        let calendar = uss.calendars.iter().find(|c| c.id == from.calendar);
        events.extend(calendar.into_iter().flat_map(company_events));
        let board = r.board(&uss, from, name, &sheets, &events, &company)?;
        r.commands.push(Command::Board(BoardCommand::InsertBoard {
            index: usize::MAX,
            board,
        }));
    }
    let Reader {
        mut history,
        commands,
        ..
    } = r;
    // The Board a new schedule starts with gives way, and its name with it.
    if let (Some(id), false) = (first, uss.stripboards.is_empty()) {
        let rename = BoardCommand::RenameBoard {
            id,
            name: format!("{} (new)", history.schedule().boards()[0].name),
        };
        let mut all = vec![Command::Board(rename)];
        all.extend(commands);
        all.push(Command::Board(BoardCommand::RemoveBoard(id)));
        history.execute(Command::Compound(all))?;
    } else {
        history.execute(Command::Compound(commands))?;
    }
    let schedule = history.schedule().clone();
    schedule.check_invariants().map_err(UssError::Broken)?;
    Ok(schedule)
}

/// Rehearsals and other dates of the whole production, which nobody has off.
fn company_events(c: &UssCalendar) -> Vec<Event> {
    let other = c.events.iter();
    let other = other.filter(|e| !matches!(e.kind.as_str(), "start" | "dayOff") && !is_holiday(e));
    let mut days: BTreeMap<String, BTreeSet<Date>> = BTreeMap::new();
    for e in other {
        if let Some(date) = date_of(&e.date) {
            days.entry(e.name.clone()).or_default().insert(date);
        }
    }
    let mut events = Vec::new();
    for (name, dates) in days {
        let lower = name.to_lowercase();
        let kind = EVENT_NAMES.iter().find(|(n, _)| *n == lower);
        for (start, end) in runs(&dates) {
            events.push(Event {
                kind: kind.map_or(EventKind::None, |(_, k)| *k),
                name: name.clone(),
                start,
                end,
                color: EVENT_COLOR,
                ..Default::default()
            });
        }
    }
    events
}

// ---------------------------------------------------------------- writing

/// What a file has no place for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lost {
    /// Omitted scenes: nothing in the standard marks one.
    pub omitted: usize,
    /// Numbers of people or things on a sheet.
    pub quantities: usize,
    /// Sub-Boards with dates that are not those of the first one of their Board.
    pub calendars: usize,
}

/// The same thing has the same ID each time it is exported.
fn id(s: &Schedule, of: &str, n: u64) -> String {
    let hash = blake3::hash(format!("{}/{of}/{n}", s.name()).as_bytes());
    hash.to_hex()[..24].to_string()
}

fn text(text: &str) -> Value {
    match text.trim() {
        "" => Value::Null,
        text => text.into(),
    }
}

fn event(s: &Schedule, of: &str, date: Date, kind: &str, name: Option<&str>) -> Value {
    let what = format!("event/{of}/{date}/{kind}/{}", name.unwrap_or_default());
    json!({ "id": id(s, &what, 0), "date": stamp(date), "type": kind, "name": name })
}

/// The name of an event, and its type.
fn event_name(e: &Event) -> (&'static str, &str) {
    match e.kind {
        EventKind::Travel => ("event", "travel"),
        EventKind::Fitting => ("event", "fitting"),
        EventKind::Rehearsal => ("event", "rehearsal"),
        EventKind::CameraTest => ("event", "cameraTest"),
        EventKind::Unavailable => ("dayOff", "dayOff"),
        EventKind::None => ("event", e.name.trim()),
    }
}

fn dates(start: Date, end: Date) -> impl Iterator<Item = Date> {
    let next = |d: &Date| d.tomorrow().ok();
    std::iter::successors(Some(start), next).take_while(move |d| *d <= end)
}

/// Writes the schedule. `None` if it has no scenes to write.
pub fn write(s: &Schedule, today: Date) -> Option<(Vec<u8>, Lost)> {
    let mut lost = Lost::default();
    let created = stamp(today);
    let live = |x: &&Sheet| !x.is_omitted();
    let sheet_id = |x: SheetId| id(s, "sheet", x.0);
    let element_id = |x: ElementId| id(s, "element", x.0);
    let category_id = |x: CategoryId| id(s, "category", x.0);

    let mut breakdowns = Vec::new();
    for x in s.sheets().filter(live) {
        let elements: Vec<String> = x.all_element_ids().map(element_id).collect();
        lost.quantities += x.elements.iter().filter(|a| a.count() > 1).count();
        let minutes = x
            .shoot_time
            .map(|t| u64::from(t.hour()) * 60 + u64::from(t.minute()));
        breakdowns.push(json!({
            "id": sheet_id(x.id),
            "bannerText": null,
            "comments": text(&x.comments),
            "created": created,
            "description": text(&x.description),
            "elements": elements,
            "pages": f64::from(x.pages.eighths()) / 8.0,
            "scene": text(&x.scene_number),
            "scriptPage": text(&x.script_pages),
            "duration": minutes.map(|m| m * 60_000),
            "type": "scene",
        }));
    }
    if breakdowns.is_empty() {
        return None;
    }
    lost.omitted = s.sheets().filter(|x| x.is_omitted()).count();
    let banners = s.boards().iter().flat_map(|b| b.banners.values());
    for b in banners.clone() {
        let unit = b.unit.and_then(|u| s.element(u));
        let words = match (b.text.trim(), unit) {
            ("", Some(unit)) => unit.name.as_str(),
            (words, _) => words,
        };
        let minutes = u64::from(b.duration_minutes);
        breakdowns.push(json!({
            "id": id(s, "banner", b.id.0),
            "bannerText": words,
            "comments": null,
            "created": created,
            "description": null,
            "elements": b.unit.map(element_id).into_iter().collect::<Vec<_>>(),
            "pages": null,
            "scene": null,
            "scriptPage": null,
            "duration": (minutes > 0).then_some(minutes * 60_000),
            "type": "banner",
        }));
    }

    // Our own two for a crowd have one number between them.
    let filled = |c: &Category| s.elements().any(|e| e.category == c.id);
    let crowd = s
        .categories()
        .any(|c| c.builtin.as_deref() == Some("background_actors") && filled(c));
    let mut own = OWN;
    let mut categories = Vec::new();
    for c in s.all_categories() {
        let builtin = c.builtin.as_deref();
        if builtin.is_some() && c.header().is_none() && !filled(c) {
            continue;
        }
        let number = NUMBERS.iter().find(|(key, _)| Some(*key) == builtin);
        let number = match number {
            Some((key, n)) if !(*key == "extras" && crowd) => *n,
            _ => {
                own += 1;
                own - 1
            }
        };
        categories.push(json!({
            "id": category_id(c.id), "created": created, "name": c.name, "ucid": number,
        }));
    }

    let subs = || {
        let boards = s.boards().iter();
        boards.flat_map(|b| b.sub_boards.iter().filter(|x| !x.boneyard))
    };
    let mut elements = Vec::new();
    for e in s.elements() {
        let mut days: BTreeSet<(Date, &str, &str)> = BTreeSet::new();
        for event in subs().flat_map(|x| x.events.values()) {
            if event.elements.contains(&e.id) {
                let (kind, name) = event_name(event);
                days.extend(dates(event.start, event.end).map(|d| (d, kind, name)));
            }
        }
        for flag in s.red_flags().filter(|f| f.element == e.id) {
            let name = s.red_flag_type(flag.kind).map_or("dayOff", |t| &t.name);
            days.insert((flag.date, "dayOff", name));
        }
        let of = element_id(e.id);
        let events = days.into_iter();
        let events: Vec<Value> = events
            .map(|(date, kind, name)| event(s, &of, date, kind, Some(name)))
            .collect();
        let category = s.category(e.category);
        let rule = subs().find_map(|x| x.dood_rules.get(&e.id)).copied();
        let rule = rule.unwrap_or(DoodRule {
            allow_hold: e.allow_hold_days,
            allow_drop: category.is_some_and(|c| c.allow_drop_pickup),
            min_days: category.map_or(0, |c| c.min_days_drop_pickup),
        });
        let name = match s.header_of(e.id) {
            // As the standard asks for it.
            Some(HeaderKey::IntExt) if e.name.contains('/') => "I/E",
            _ => &e.name,
        };
        let links: Vec<String> = e.links.iter().map(|l| element_id(l.target)).collect();
        elements.push(json!({
            "id": of,
            "category": category_id(e.category),
            "created": created,
            "daysOff": [],
            "dropDayCount": rule.min_days,
            "elementId": text(&e.board_id),
            "events": events,
            "isDood": true,
            "isDrop": rule.allow_drop && rule.allow_hold,
            "isHold": rule.allow_hold,
            "isIdLock": e.id_locked,
            "linkedElements": links,
            "name": name,
        }));
    }

    let mut stripboards = Vec::new();
    let mut calendars = Vec::new();
    for b in s.boards() {
        let main = || b.sub_boards.iter().filter(|x| !x.boneyard);
        let Some(first) = main().next() else { continue };
        lost.calendars += main().filter(|x| x.settings != first.settings).count();
        let calendar = id(s, "calendar", b.id.0);
        let off = &first.settings.off_days;
        let mut events = Vec::new();
        if let Some(start) = first.settings.start_date {
            events.push(event(s, &calendar, start, "start", None));
        }
        for (days, name) in [
            (off, "dayOff"),
            (s.holidays(), "holiday"),
            (s.move_days(), "travel"),
        ] {
            let days = days.iter();
            events.extend(days.map(|d| event(s, &calendar, *d, "dayOff", Some(name))));
        }
        for e in first.events.values().filter(|e| e.elements.is_empty()) {
            let (_, name) = event_name(e);
            let days = dates(e.start, e.end);
            events.extend(days.map(|d| event(s, &calendar, d, "event", Some(name))));
        }
        let week = first.settings.working_week.iter().enumerate();
        let days_off: Vec<usize> = week
            .filter(|(_, works)| !**works)
            .map(|(at, _)| (at + 1) % 7)
            .collect();
        calendars.push(json!({
            "id": calendar, "daysOff": days_off, "events": events, "name": b.name,
        }));

        let place = |item: &Item| match item {
            Item::Strip(x) if s.sheet(*x).is_some_and(Sheet::is_omitted) => None,
            Item::Strip(x) => Some(sheet_id(*x)),
            Item::Banner(x) => Some(id(s, "banner", x.0)),
            Item::DayBreak(_) => None,
        };
        let mut boards = Vec::new();
        for sub in &b.sub_boards {
            // Each day is a list of its own; what is below the last Day Break is not.
            let mut places: Vec<Value> = Vec::new();
            let mut day: Vec<String> = Vec::new();
            for item in &sub.items {
                match item {
                    Item::DayBreak(_) if !sub.boneyard => {
                        places.push(std::mem::take(&mut day).into())
                    }
                    item => day.extend(place(item)),
                }
            }
            places.extend(day.into_iter().map(Value::from));
            if sub.boneyard {
                // The standard wants every breakdown in every stripboard.
                let others = banners.clone().filter(|x| b.banner(x.id).is_none());
                places.extend(others.map(|x| Value::from(id(s, "banner", x.id.0))));
            }
            let name = match sub.name.as_str() {
                _ if sub.boneyard => "boneyard",
                "Sub-Board 1" => "stripboard",
                name => name,
            };
            boards.push(json!({
                "id": id(s, "sub-board", sub.id.0), "name": name, "breakdownIds": places,
            }));
        }
        stripboards.push(json!({
            "id": id(s, "board", b.id.0), "boards": boards, "calendar": calendar, "name": b.name,
        }));
    }

    let p = s.production();
    let revision = s.revisions().last();
    let file = json!({ "universalScheduleStandard": {
        "id": id(s, "schedule", 0),
        "author": text(&p.prepared_by),
        "company": text(&p.company),
        "created": created,
        "episode": null,
        "episodeName": null,
        "description": null,
        "name": s.name(),
        "project": text(&p.title),
        "schedColor": null,
        "schedDate": null,
        "scriptColor": revision.map(|r| r.name.as_str()),
        "scriptDate": revision.and_then(|r| r.date).map(stamp),
        "season": null,
        "source": "KScheduling",
        "ussVersion": "1.0.0",
        "breakdowns": breakdowns,
        "categories": categories,
        "elements": elements,
        "stripboards": stripboards,
        "calendars": calendars,
    }});
    let mut bytes = serde_json::to_vec_pretty(&file).ok()?;
    bytes.push(b'\n');
    Some((bytes, lost))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    /// Written the way the samples of the standard are, which is not quite the way it says.
    const FILE: &str = r##"{"universalScheduleStandard": {
      "id": "x", "name": "Low Tide", "project": "Low Tide", "company": "Pier Films", "author": null,
      "ussVersion": "1.0.0",
      "categories": [
        {"id": "c0", "name": "Set", "ucid": 50}, {"id": "c1", "name": "I/E", "ucid": 1},
        {"id": "c4", "name": "Unit", "ucid": 4}, {"id": "c51", "name": "Scene Number", "ucid": 51},
        {"id": "c100", "name": "Cast", "ucid": 100}, {"id": "c500", "name": "Drones", "ucid": 500},
        {"id": "c119", "name": "Special Equipment", "ucid": 119}],
      "elements": [
        {"id": "e1", "category": "c0", "name": "PIER"},
        {"id": "e2", "category": "c1", "name": "I/E"},
        {"id": "e3", "category": "c4", "name": "2nd Unit"},
        {"id": "e4", "category": "c100", "name": "NOOR", "elementId": 1, "isIdLock": true,
         "isHold": true, "isDrop": true, "doodDayCount": 4, "linkedElements": ["e5", "gone"],
         "events": [
           {"date": "2027-03-01T12:00:00.000Z", "type": "event", "name": "travel"},
           {"date": "2027-03-02T12:00:00.000Z", "type": "event", "name": "travel"},
           {"date": "2027-03-05T12:00:00.000Z", "type": "dayOff", "name": "dayOff"}]},
        {"id": "e5", "category": "c500", "name": "Small drone", "events": null}],
      "breakdowns": [
        {"id": "b1", "type": "strip", "scene": "1", "scriptPage": 3, "pages": 1.375,
         "description": "She waits.", "duration": 5400000, "elements": ["e1", "e2", "e4", "e4", "gone"]},
        {"id": "b2", "type": "scene", "scene": "2", "pages": null, "elements": ["e1", "e5"]},
        {"id": "b3", "type": "scene", "scene": "3", "elements": []},
        {"id": "b4", "type": "banner", "bannerText": "Move to the pier", "duration": 1800000, "elements": []},
        {"id": "b5", "type": "banner", "bannerText": "Second", "elements": ["e3"]}],
      "stripboards": [
        {"id": "s1", "name": "First", "calendar": "k", "boards": [
          {"id": "p1", "name": "stripboard", "breakdownArrays": [["b1", "b4"], [], "b5", "b1"]},
          {"id": "p2", "name": "Boneyard", "breakdownArrays": [["b2"], "b4"]}]},
        {"id": "s2", "name": "First", "calendar": null, "boards": []}],
      "calendars": [{"id": "k", "name": "K", "daysOff": [0, 6], "events": [
        {"date": "2027-03-01T07:00:00.000Z", "type": "start", "name": null},
        {"date": "2027-03-03T12:00:00.000Z", "type": "dayOff", "name": "holiday"},
        {"date": "2027-03-04T12:00:00.000Z", "type": "dayOff", "name": "travel"},
        {"date": "2027-03-08T12:00:00.000Z", "type": "event", "name": "Read-through"}]}]
    }}"##;

    #[test]
    fn a_file_becomes_a_schedule() {
        let s = read(FILE.as_bytes()).unwrap();
        assert_eq!(
            (s.name(), s.production().company.as_str()),
            ("Low Tide", "Pier Films")
        );
        let sheets: Vec<&Sheet> = s.sheets().collect();
        assert_eq!(sheets.len(), 3);
        let one = sheets[0];
        let head = (one.set.as_str(), one.int_ext.as_str(), one.pages);
        assert_eq!(head, ("PIER", "INT/EXT", PageCount::new(1, 3)));
        assert_eq!(one.script_pages, "3");
        assert_eq!(
            one.shoot_time.map(|t| (t.hour(), t.minute())),
            Some((1, 30))
        );
        assert_eq!(
            one.elements.len(),
            1,
            "an element named twice is there once"
        );

        let noor = s.panel_elements().find(|e| e.name == "NOOR").unwrap();
        assert!(noor.id_locked && noor.allow_hold_days && noor.links.len() == 1);
        assert_eq!(noor.board_id, "1");
        let custom = |c: &&Category| c.builtin.is_none();
        let custom: Vec<_> = s.categories().filter(custom).map(|c| &c.name).collect();
        assert_eq!(custom, ["Drones"], "none for the field of a sheet");

        let names: Vec<_> = s.boards().iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["First", "First 2"]);
        let board = &s.boards()[0];
        let main = &board.sub_boards[0];
        assert_eq!(main.name, "Sub-Board 1");
        // Two days, one of them empty, and a banner after them. A repeated scene stays once.
        assert_eq!((main.items.len(), board.day_breaks.len()), (5, 2));
        let last = &board.sub_boards[1];
        assert!(last.boneyard);
        assert_eq!(
            last.items.len(),
            2,
            "scenes 2 and 3, not the banner used above"
        );
        assert!(board.banners.values().any(|b| b.unit.is_some()));
        assert_eq!(s.boards()[1].sub_boards.last().unwrap().items.len(), 3);

        let settings = &main.settings;
        assert_eq!(settings.start_date, Some(date(2027, 3, 1)));
        let week = [true, true, true, true, true, false, false];
        assert_eq!(settings.working_week, week);
        assert!(s.holidays().contains(&date(2027, 3, 3)) && settings.off_days.is_empty());
        assert!(s.move_days().contains(&date(2027, 3, 4)));
        let mut events: Vec<_> = main
            .events
            .values()
            .map(|e| (e.start, e.end, e.kind, e.elements.len()))
            .collect();
        events.sort_by_key(|e| e.0);
        let day = |d| date(2027, 3, d);
        assert_eq!(
            events,
            [
                (day(1), day(2), EventKind::Travel, 1),
                (day(5), day(5), EventKind::Unavailable, 1),
                (day(8), day(8), EventKind::None, 0),
            ]
        );
        let rule = main.dood_rules.get(&noor.id).unwrap();
        assert_eq!((rule.allow_drop, rule.min_days), (true, 4));
    }

    #[test]
    fn what_is_written_reads_back_and_is_the_same_twice() {
        let s = read(FILE.as_bytes()).unwrap();
        let today = date(2027, 1, 5);
        let (bytes, lost) = write(&s, today).unwrap();
        assert_eq!(lost, Lost::default());
        assert_eq!(write(&s, today).unwrap().0, bytes);
        let again = read(&bytes).unwrap();
        assert_eq!(again.boards().len(), 2);
        // Once more: whatever could be lost would be by now.
        assert_eq!(write(&again, today).unwrap().0.len(), bytes.len());
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("\"I/E\"") && text.contains("2027-03-01T12:00:00.000Z"));
    }

    /// Each Board's Boneyard names the banners of all: they must not multiply.
    #[test]
    fn a_banner_used_nowhere_is_kept_once() {
        let nowhere = FILE.replace(r#"["b1", "b4"]"#, r#"["b1"]"#);
        let mut s = read(nowhere.as_bytes()).unwrap();
        for _ in 0..3 {
            let banners: Vec<_> = s.boards().iter().map(|b| b.banners.len()).collect();
            assert_eq!(banners, [2, 0]);
            assert_eq!(s.boards()[0].sub_boards[1].items.len(), 3);
            s = read(&write(&s, date(2027, 1, 5)).unwrap().0).unwrap();
        }
    }

    #[test]
    fn midnight_somewhere_is_the_date_it_was_there() {
        for (text, day) in [
            ("2027-03-05", 5),
            ("2027-03-05T00:00:00.000Z", 5),
            ("2027-03-05T07:00:00.000Z", 5),
            ("2027-03-04T22:00:00.000Z", 5),
            ("2027-03-05T00:00:00+01:00", 5),
            ("2027-03-05T20:00:00-08:00", 5),
            ("2027-03-04T23:00:00+00:00", 5),
        ] {
            assert_eq!(date_of(text), Some(date(2027, 3, day)), "{text}");
        }
        for bad in ["", "soon", "2027-13-01T00:00:00Z", "2027-03-0é"] {
            assert_eq!(date_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_is_not_a_schedule_is_refused() {
        for bad in ["", "{}", "[]", r#"{"universalScheduleStandard": {}}"#] {
            assert!(matches!(read(bad.as_bytes()), Err(UssError::NotUss(_))));
        }
        let empty = r#"{"universalScheduleStandard": {"breakdowns": []}}"#;
        assert!(matches!(read(empty.as_bytes()), Err(UssError::Empty)));
        for end in (0..FILE.len()).step_by(7) {
            assert!(read(&FILE.as_bytes()[..end]).is_err());
        }
        assert!(write(&Schedule::with_builtin_categories("T"), date(2027, 1, 5)).is_none());
    }

    #[test]
    fn scenes_alone_are_enough() {
        let least = r#"{"universalScheduleStandard": {"breakdowns": [{"id": "a", "scene": "1",
            "pages": -2, "duration": 1e300}]}}"#;
        let s = read(least.as_bytes()).unwrap();
        assert_eq!((s.sheets().count(), s.boards().len()), (1, 1));
        assert_eq!(s.boards()[0].sub_boards.last().unwrap().items.len(), 1);
    }
}

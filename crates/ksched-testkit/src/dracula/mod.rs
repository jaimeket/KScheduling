//! *Dracula*: the full-size sample production, a feature of 58 scenes with a second unit.
//!
//! The screenplay is our own, after the novel of 1897 (public domain). It goes the way of a real
//! production: the script is written as Final Draft with tags, imported, and then scheduled as an
//! assistant director would. The user guide and its pictures are made with it.

use jiff::ToSpan;
use jiff::civil::{Date, Weekday, date};
use ksched_core::command::Command;
use ksched_core::design::{Align, Cell, FieldKind};
use ksched_core::ops::{ImageOwner, ScenePart};
use ksched_core::{
    Banner, BannerSize, BoardCommand, BoardId, ClockTime, DayBreak, ElementId, ElementLink, Event,
    EventKind, HeaderKey, History, Image, Item, PageCount, ProductionInfo, Schedule, ScreenTime,
    SheetId, SubBoard, SubBoardId, SubBoardSettings, ops,
};
use ksched_report::defs::{ReportDef, ReportKind};

const SCRIPT: &str = include_str!("script.txt");

/// What the letters of a tag mean.
const CATEGORIES: [(&str, &str); 18] = [
    ("C", "Cast Members"),
    ("X", "Extras"),
    ("S", "Stunts"),
    ("G", "Greenery"),
    ("V", "Vehicles"),
    ("P", "Props"),
    ("SE", "Special Effects"),
    ("W", "Wardrobe"),
    ("M", "Makeup/Hair"),
    ("A", "Animals"),
    ("SND", "Sound"),
    ("SD", "Set Dressing"),
    ("EQ", "Special Equipment"),
    ("SEC", "Security"),
    ("VFX", "Visual Effects"),
    ("MFX", "Mechanical Effects"),
    ("MISC", "Miscellaneous"),
    ("MU", "Music"),
];

/// Cast in the order of their Board IDs.
const CAST: [&str; 19] = [
    "JONATHAN HARKER",
    "COUNT DRACULA",
    "MINA MURRAY",
    "LUCY WESTENRA",
    "VAN HELSING",
    "DR. SEWARD",
    "ARTHUR HOLMWOOD",
    "QUINCEY MORRIS",
    "RENFIELD",
    "MRS. WESTENRA",
    "FIRST BRIDE",
    "SECOND BRIDE",
    "THIRD BRIDE",
    "CAPTAIN OF THE DEMETER",
    "FIRST MATE",
    "MR. SWALES",
    "ATTENDANT SIMMONS",
    "MR. HAWKINS",
    "INNKEEPER",
];

/// A picture of a scene or an element: the file, and what it belongs to.
pub const PICTURES: [(&str, Owner); 6] = [
    ("castle.png", Owner::Scene("7")),
    ("borgo-pass.png", Owner::Scene("5")),
    ("demeter.png", Owner::Scene("24")),
    ("abbey.png", Owner::Scene("27")),
    ("seal-ring.png", Owner::Element("DRACULA SEAL RING")),
    ("journal.png", Owner::Element("TRAVEL JOURNAL")),
];

#[derive(Clone, Copy, Debug)]
pub enum Owner {
    Scene(&'static str),
    Element(&'static str),
}

#[derive(Clone, Debug)]
struct Scene {
    number: String,
    heading: String,
    pages: PageCount,
    /// Where it starts in the script. A revision keeps it, as a locked script does.
    page: String,
    script_day: String,
    minutes: u16,
    location: String,
    /// `M12`: day 12 of the main unit. `S`: the second unit.
    day: String,
    synopsis: String,
    /// Action, and dialogue as `NAME: words`.
    lines: Vec<String>,
}

fn scenes() -> Vec<Scene> {
    let mut out: Vec<Scene> = Vec::new();
    let mut eighths = 0;
    for line in SCRIPT
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if let Some(head) = line.strip_prefix("= ") {
            let f: Vec<&str> = head.split('|').map(str::trim).collect();
            let pages: PageCount = f[2].parse().expect("pages");
            let page = (eighths / 8 + 1).to_string();
            eighths += pages.eighths();
            out.push(Scene {
                number: f[0].into(),
                heading: f[1].into(),
                pages,
                page,
                script_day: f[3].into(),
                minutes: f[4].parse().expect("minutes"),
                location: f[5].into(),
                day: f[6].into(),
                synopsis: String::new(),
                lines: Vec::new(),
            });
        } else {
            let scene = out.last_mut().expect("a heading comes first");
            match line.strip_prefix("> ") {
                Some(text) => scene.synopsis = text.into(),
                None => scene.lines.push(line.into()),
            }
        }
    }
    out
}

fn sequence(number: &str) -> &'static str {
    let digits = number.trim_end_matches(|c: char| c.is_alphabetic());
    match digits.parse::<u32>().unwrap_or(0) {
        0..=16 => "Transylvania",
        17..=27 => "Whitby",
        28..=43 => "London",
        44..=51 => "The Hunt",
        _ => "The Return",
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Collects what a script tags, and writes its `TagData`.
#[derive(Default)]
struct Tags {
    categories: Vec<String>,
    /// Category number and name.
    definitions: Vec<(usize, String)>,
    tags: String,
    count: usize,
}

impl Tags {
    fn definition(&mut self, category: &str, name: &str) -> usize {
        let at = |list: &mut Vec<String>, what: &str| {
            list.iter().position(|c| c == what).unwrap_or_else(|| {
                list.push(what.into());
                list.len() - 1
            })
        };
        let category = at(&mut self.categories, category);
        let definition = (category, name.to_string());
        let found = self.definitions.iter().position(|d| *d == definition);
        found.unwrap_or_else(|| {
            self.definitions.push(definition);
            self.definitions.len() - 1
        })
    }

    /// The number to put on the text.
    fn add(&mut self, quantity: Option<u32>, what: &[(&str, &str)]) -> usize {
        self.count += 1;
        let quantity = quantity.map_or(String::new(), |q| format!(" Quantity=\"{q}\""));
        let ids: String = what
            .iter()
            .filter(|(_, name)| !name.is_empty())
            .map(|(category, name)| {
                format!("<DefId>{}</DefId>", self.definition(category, name) + 1)
            })
            .collect();
        self.tags.push_str(&format!(
            "      <Tag Number=\"{}\"{quantity}>{ids}</Tag>\n",
            self.count
        ));
        self.count
    }

    fn xml(&self) -> String {
        let mut out = String::from("  <TagData>\n    <TagCategories>\n");
        for (n, name) in self.categories.iter().enumerate() {
            let (id, name) = (n + 1, escaped(name));
            out.push_str(&format!(
                "      <TagCategory Id=\"{id}\" Name=\"{name}\"/>\n"
            ));
        }
        out.push_str("    </TagCategories>\n    <TagDefinitions>\n");
        for (n, (category, name)) in self.definitions.iter().enumerate() {
            let (id, category, name) = (n + 1, category + 1, escaped(name));
            out.push_str(&format!(
                "      <TagDefinition Id=\"{id}\" CatId=\"{category}\" Label=\"{name}\"/>\n"
            ));
        }
        let tags = &self.tags;
        out.push_str(&format!(
            "    </TagDefinitions>\n    <Tags>\n{tags}    </Tags>\n  </TagData>\n"
        ));
        out
    }
}

/// `{P:silver crucifix}` and `{X:20 villagers}` become tagged text.
fn action(line: &str, tags: &mut Tags) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('{') {
        let (tag, after) = after.split_once('}').expect("a closed tag");
        let (letters, text) = tag.split_once(':').expect("a category");
        let category = CATEGORIES.iter().find(|(l, _)| *l == letters);
        let category = category
            .unwrap_or_else(|| panic!("no category {letters}"))
            .1;
        let counted = text
            .split_once(' ')
            .and_then(|(n, name)| Some((n.parse().ok()?, name)));
        let (quantity, name) = match counted {
            Some((n, name)) => (Some(n), name),
            None => (None, text),
        };
        let number = tags.add(quantity, &[(category, &name.to_uppercase())]);
        if !before.is_empty() {
            out.push_str(&format!("<Text>{}</Text>", escaped(before)));
        }
        let text = escaped(text);
        out.push_str(&format!("<Text TagNumber=\"{number}\">{text}</Text>"));
        rest = after;
    }
    if !rest.is_empty() {
        out.push_str(&format!("<Text>{}</Text>", escaped(rest)));
    }
    out
}

fn fdx(scenes: &[Scene], revision: Option<&str>) -> String {
    let mut tags = Tags::default();
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n\
         <FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n  <Content>\n",
    );
    for s in scenes {
        if s.heading == "OMITTED" {
            out.push_str(&format!(
                "    <Paragraph Number=\"{}\" Type=\"Scene Heading\"><Text>OMITTED</Text></Paragraph>\n",
                s.number
            ));
            continue;
        }
        let number = tags.add(
            None,
            &[
                ("Location", s.location.as_str()),
                ("Script Day", s.script_day.as_str()),
                ("Sequence", sequence(&s.number)),
            ],
        );
        out.push_str(&format!(
            "    <Paragraph Number=\"{}\" Type=\"Scene Heading\">\n      \
             <SceneProperties Length=\"{}\" Page=\"{}\" Title=\"\"><Summary><Paragraph><Text>{}</Text>\
             </Paragraph></Summary></SceneProperties>\n      \
             <Text TagNumber=\"{number}\">{}</Text>\n    </Paragraph>\n",
            s.number,
            s.pages,
            s.page,
            escaped(&s.synopsis),
            escaped(&s.heading)
        ));
        for line in &s.lines {
            let cue = line
                .split_once(": ")
                .filter(|(name, _)| CAST.contains(name));
            out.push_str(&match cue {
                Some((name, words)) => format!(
                    "    <Paragraph Type=\"Character\"><Text>{name}</Text></Paragraph>\n    \
                     <Paragraph Type=\"Dialogue\"><Text>{}</Text></Paragraph>\n",
                    escaped(words)
                ),
                None => format!(
                    "    <Paragraph Type=\"Action\">{}</Paragraph>\n",
                    action(line, &mut tags)
                ),
            });
        }
    }
    out.push_str("  </Content>\n");
    if let Some(name) = revision {
        out.push_str(&format!(
            "  <Revisions ActiveSet=\"1\"><Revision ID=\"1\" Name=\"{name}\"/></Revisions>\n"
        ));
    }
    out.push_str(&tags.xml());
    out.push_str("</FinalDraft>\n");
    out
}

/// The script as a tagged Final Draft file.
pub fn script_fdx() -> String {
    fdx(&scenes(), None)
}

/// The blue revision: one scene longer, one moved to dusk, one new and one cut.
pub fn blue_script_fdx() -> String {
    let mut list = scenes();
    let at = |list: &[Scene], n: &str| list.iter().position(|s| s.number == n).expect("scene");
    let harbour = at(&list, "24");
    list[harbour].pages = PageCount::new(2, 4);
    list[harbour]
        .lines
        .push("LUCY WESTENRA: The dog, Mina. Look at the dog.".into());
    let grounds = at(&list, "29");
    list[grounds].heading = "EXT. ASYLUM - GROUNDS - DUSK".into();
    let docks = at(&list, "51");
    list[docks].heading = "OMITTED".into();
    let zoo = at(&list, "34");
    let mut new = list[zoo].clone();
    new.number = "34A".into();
    new.page.push('A');
    new.heading = "INT. KEEPER'S LODGE - DAY".into();
    new.pages = PageCount::from_eighths(6);
    new.synopsis = "The keeper tells a newspaper man about his missing wolf.".into();
    new.lines = vec![
        "A {P:bowl of tea}, a {P:notebook}, a very large {A:grey wolf} asleep at his feet.".into(),
    ];
    list.insert(zoo + 1, new);
    fdx(&list, Some("Blue"))
}

/// Insert shots as a table, for File > Import Table (CSV).
pub const PICKUPS_CSV: &str = "\
Scene,I/E,Set,D/N,Pages,Location,Cast,Props,Synopsis
901,INT,INSERT - JOURNAL PAGE,DAY,1/8,\"Stage A, Castle\",,TRAVEL JOURNAL,The pen stops in the middle of a word.
902,INT,INSERT - SHAVING MIRROR,DAWN,1/8,\"Stage A, Castle\",JONATHAN HARKER,SHAVING MIRROR,One face in the glass where there should be two.
903,INT,INSERT - SEAL RING IN WAX,NIGHT,1/8,\"Stage A, Castle\",,\"DRACULA SEAL RING, CARFAX DEEDS\",The dragon sinks into the wax.
904,EXT,INSERT - ANCHOR CHAIN,NIGHT,1/8,\"Stage C, Water Tank\",,,The chain runs out into black water.
905,INT,INSERT - POCKET WATCH,DAWN,1/8,\"Stage B, Asylum\",VAN HELSING,POCKET WATCH,It swings between them.
906,EXT,INSERT - SETTING SUN,DUSK,1/8,\"Borgo Pass, Romania\",,,The last edge of it.
";

fn run(h: &mut History, command: Command) {
    h.execute(command).expect("the sample production is valid");
}

fn board(h: &mut History, command: BoardCommand) {
    run(h, Command::Board(command));
}

fn element(h: &History, name: &str) -> ElementId {
    let found = h.schedule().panel_elements().find(|e| e.name == name);
    found.unwrap_or_else(|| panic!("no element {name}")).id
}

fn category(h: &History, name: &str) -> ksched_core::CategoryId {
    let found = h.schedule().categories().find(|c| c.name == name);
    found.unwrap_or_else(|| panic!("no category {name}")).id
}

fn scene(h: &History, number: &str) -> SheetId {
    let found = h.schedule().sheets().find(|s| s.scene_number == number);
    found.unwrap_or_else(|| panic!("no scene {number}")).id
}

/// Weekdays from `from` to `to`.
fn weekdays(from: Date, to: Date) -> impl Iterator<Item = Date> {
    from.series(1.day())
        .take_while(move |d| *d <= to)
        .filter(|d| !matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday))
}

/// Pictures are given by file name (see [`PICTURES`]); those not given are left out.
pub fn production(pictures: &[(&str, Vec<u8>)]) -> History {
    let mut h = History::new(Schedule::with_builtin_categories("Dracula"));
    let main_board = h.schedule().boards()[0].id;
    let main = h.schedule().boards()[0].sub_boards[0].id;
    ksched_io::fdx::import(&script_fdx(), &mut h).expect("the script imports");
    run(
        &mut h,
        Command::SetProduction(ProductionInfo {
            title: "Dracula".into(),
            company: "Ketcom Films".into(),
            director: "A. Director".into(),
            first_ad: "B. Assistant".into(),
            producer: "C. Producer".into(),
            prepared_by: "KScheduling sample".into(),
        }),
    );
    breakdown(&mut h);
    let second = second_unit(&mut h, main_board, main);
    schedule_days(&mut h, main_board, main, "M");
    schedule_days(&mut h, main_board, second, "S");
    banners(&mut h, main_board);
    split_finale(&mut h, main_board);
    calendar(&mut h, main_board, main, second);
    flags(&mut h);
    layout_and_reports(&mut h);
    plan_b(&mut h, main_board);
    for (file, owner) in PICTURES {
        let Some((_, data)) = pictures.iter().find(|(name, _)| *name == file) else {
            continue;
        };
        let owner = match owner {
            Owner::Scene(number) => ImageOwner::Sheet(scene(&h, number)),
            Owner::Element(name) => ImageOwner::Element(element(&h, name)),
        };
        let image = Image::new(file, "png", data.clone());
        let command = ops::add_image(h.schedule(), owner, image).expect("a picture");
        run(&mut h, command);
    }
    h
}

/// What the script does not say: times, units, Board IDs, wranglers.
fn breakdown(h: &mut History) {
    for s in scenes() {
        let mut sheet = h
            .schedule()
            .sheet(scene(h, &s.number))
            .expect("sheet")
            .clone();
        sheet.shoot_time = ClockTime::new(s.minutes / 60, s.minutes % 60).ok();
        sheet.screen_time = Some(ScreenTime::from_seconds(s.pages.eighths() * 15 / 2));
        sheet.unit = if s.day.starts_with('S') {
            "Second Unit"
        } else {
            "Main Unit"
        }
        .into();
        if s.heading.starts_with("EXT") {
            let clock = |hour, minute| ClockTime::new(hour, minute).ok();
            (sheet.sunrise, sheet.sunset) = if s.location.ends_with("Romania") {
                (clock(5, 50), clock(20, 40))
            } else {
                (clock(5, 40), clock(20, 25))
            };
        }
        sheet.comments = match s.number.as_str() {
            "24" => "Tide table: high water 21:40. Harbour master on site from 16:00.",
            "39" => "Street closed 06:00 to 14:00. No generators before 07:00.",
            "41" => "Child licence: wrapped by 21:00. Shoot the child first.",
            "57" => "Sun behind the west tower from 19:10. Two cameras, one chance per evening.",
            _ => "",
        }
        .into();
        run(h, Command::UpdateSheet(sheet));
    }
    for (n, name) in CAST.iter().enumerate() {
        let mut e = h
            .schedule()
            .element(element(h, name))
            .expect("cast")
            .clone();
        e.board_id = (n + 1).to_string();
        e.allow_hold_days = true;
        run(h, Command::UpdateElement(e));
    }
    let mut cast = h
        .schedule()
        .categories()
        .next()
        .expect("Cast Members")
        .clone();
    cast.property_schema = vec!["Coach".into(), "Prosthetics".into(), "Fittings".into()];
    run(h, Command::UpdateCategory(cast));
    for (name, properties) in [
        (
            "COUNT DRACULA",
            [
                ("Coach", "Dialect, Romanian"),
                ("Prosthetics", "3 h, old age"),
                ("Fittings", "4"),
            ],
        ),
        (
            "LUCY WESTENRA",
            [
                ("Coach", "Movement"),
                ("Prosthetics", "1 h 30, vampire"),
                ("Fittings", "3"),
            ],
        ),
    ] {
        let mut e = h
            .schedule()
            .element(element(h, name))
            .expect("cast")
            .clone();
        e.properties = properties
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .into();
        run(h, Command::UpdateElement(e));
    }
    // An animal brings its handler, also to the scenes that already have it.
    let wranglers = category(h, "Animal Wrangler");
    for (handler, animals) in [
        ("WOLF WRANGLER", &["WOLVES", "GREY WOLF"][..]),
        ("RAT WRANGLER", &["RATS"]),
        (
            "HORSE MASTER",
            &[
                "COACH HORSES",
                "BLACK HORSES",
                "CART HORSES",
                "CAB HORSES",
                "RIDING HORSES",
                "PLUMED HORSES",
            ],
        ),
        ("DOG HANDLER", &["BLACK DOG", "TERRIERS"]),
    ] {
        let e = ops::new_element(h.schedule_mut_for_ids(), wranglers, handler, None);
        let e = e.expect("a wrangler");
        let target = e.id;
        run(h, Command::InsertElement(e));
        for animal in animals {
            let link = ElementLink {
                target,
                scope: Default::default(),
            };
            let command = ops::add_link(h.schedule(), element(h, animal), link, true);
            run(h, command.expect("a link"));
        }
    }
}

fn second_unit(h: &mut History, id: BoardId, main: SubBoardId) -> SubBoardId {
    let name = "Main Unit".into();
    board(
        h,
        BoardCommand::RenameSubBoard {
            board: id,
            id: main,
            name,
        },
    );
    let second = h.schedule_mut_for_ids().new_sub_board_id();
    let sub = SubBoard {
        id: second,
        name: "Second Unit".into(),
        ..Default::default()
    };
    board(
        h,
        BoardCommand::InsertSubBoard {
            board: id,
            index: 1,
            sub,
        },
    );
    second
}

/// Puts the scenes of a unit on its Sub-Board in shooting order, a day break after each day.
fn schedule_days(h: &mut History, id: BoardId, sub: SubBoardId, unit: &str) {
    let list = scenes();
    for day in 1.. {
        let today = format!("{unit}{day}");
        let strips = list.iter().filter(|s| s.day == today);
        let strips: Vec<Item> = strips.map(|s| Item::Strip(scene(h, &s.number))).collect();
        if strips.is_empty() {
            break;
        }
        let command = ops::place_before(h.schedule(), id, sub, &strips, None).expect("strips move");
        run(h, command);
        let day_break = DayBreak {
            id: h.schedule_mut_for_ids().new_day_break_id(),
            label: String::new(),
        };
        let index = items(h, id, sub).len();
        board(
            h,
            BoardCommand::InsertDayBreak {
                board: id,
                sub,
                index,
                day_break,
            },
        );
    }
}

fn items(h: &History, id: BoardId, sub: SubBoardId) -> Vec<Item> {
    let sub = h.schedule().board(id).and_then(|b| b.sub_board(sub));
    sub.expect("a Sub-Board").items.clone()
}

fn banners(h: &mut History, id: BoardId) {
    let splinter = ops::header_element(h.schedule_mut_for_ids(), HeaderKey::Unit, "Splinter Unit");
    let (splinter, command) = splinter.expect("a unit");
    run(h, command.expect("it is new"));
    for (before, text, minutes, size, unit) in [
        (
            "18",
            "COMPANY MOVE TO STAGE B",
            0,
            BannerSize::Standard,
            None,
        ),
        (
            "20",
            "ON LOCATION: HILLINGHAM HOUSE",
            0,
            BannerSize::Standard,
            None,
        ),
        (
            "17",
            "WHITBY. Unit hotel from Sunday night",
            0,
            BannerSize::Standard,
            None,
        ),
        (
            "24",
            "NIGHT SHOOT: call 17:00, first shot at sunset 20:25",
            60,
            BannerSize::Standard,
            None,
        ),
        (
            "41",
            "NIGHT SHOOT: call 17:00",
            45,
            BannerSize::Standard,
            None,
        ),
        (
            "29",
            "NIGHT SHOOT: call 17:00",
            45,
            BannerSize::Standard,
            None,
        ),
        (
            "4",
            "ROMANIA. Splinter crew joins at Borgo Pass",
            0,
            BannerSize::Standard,
            None,
        ),
        (
            "44",
            "Rehearse the council with everyone, 30 minutes",
            30,
            BannerSize::Thin,
            None,
        ),
        (
            "16",
            "SPLINTER UNIT: castle wall, stunts and crane",
            0,
            BannerSize::Standard,
            Some(splinter),
        ),
    ] {
        let place = h
            .schedule()
            .board(id)
            .and_then(|b| b.locate(Item::Strip(scene(h, before))));
        let (sub, index) = place.expect("the scene is on the Board");
        let banner = Banner {
            id: h.schedule_mut_for_ids().new_banner_id(),
            text: text.into(),
            size,
            duration_minutes: minutes,
            unit,
            style: Default::default(),
        };
        board(
            h,
            BoardCommand::InsertBanner {
                board: id,
                sub,
                index,
                banner,
            },
        );
    }
}

/// The last scene needs two evenings: its second half goes to the top of the next day.
fn split_finale(h: &mut History, id: BoardId) {
    let parts = [("57 pt1", 13), ("57 pt2", 13)].map(|(number, eighths)| ScenePart {
        scene_number: number.into(),
        pages: PageCount::from_eighths(eighths),
    });
    let finale = scene(h, "57");
    let command = ops::split_sheet(h.schedule_mut_for_ids(), finale, &parts).expect("a split");
    run(h, command);
    let next_day = Item::Strip(scene(h, "58"));
    let second = Item::Strip(scene(h, "57 pt2"));
    let place = h.schedule().board(id).and_then(|b| b.locate(next_day));
    let sub = place.expect("the epilogue is on the Board").0;
    let command = ops::place_before(h.schedule(), id, sub, &[second], Some(next_day));
    run(h, command.expect("the strip moves"));
}

fn calendar(h: &mut History, id: BoardId, main: SubBoardId, second: SubBoardId) {
    let settings = |start, off: Vec<Date>| SubBoardSettings {
        start_date: Some(start),
        off_days: off.into_iter().collect(),
        ..Default::default()
    };
    // A move day is only a mark: the shoot days go around it because it is also an off day.
    let moves = [date(2027, 5, 10), date(2027, 5, 11)];
    let start = settings(date(2027, 4, 5), moves.to_vec());
    board(
        h,
        BoardCommand::SetSubBoardSettings {
            board: id,
            id: main,
            settings: start,
        },
    );
    // The second unit rests between the tank and Romania.
    let mut rest: Vec<Date> = weekdays(date(2027, 4, 22), date(2027, 5, 11)).collect();
    rest.extend(weekdays(date(2027, 5, 13), date(2027, 5, 14)));
    let start = settings(date(2027, 4, 19), rest);
    board(
        h,
        BoardCommand::SetSubBoardSettings {
            board: id,
            id: second,
            settings: start,
        },
    );
    board(h, BoardCommand::SetHolidays([date(2027, 5, 3)].into()));
    board(h, BoardCommand::SetMoveDays(moves.into()));
    let (blue, green, plum) = ([0x7C, 0x8F, 0xB8], [0x6F, 0xA8, 0x86], [0xA8, 0x7F, 0xB5]);
    for (kind, name, from, to, color, who) in [
        (
            EventKind::CameraTest,
            "Prosthetics camera test",
            date(2027, 3, 30),
            date(2027, 3, 30),
            plum,
            &["COUNT DRACULA"][..],
        ),
        (
            EventKind::Fitting,
            "Wardrobe fitting",
            date(2027, 3, 31),
            date(2027, 3, 31),
            blue,
            &["JONATHAN HARKER", "MINA MURRAY"],
        ),
        (
            EventKind::Fitting,
            "Bride gowns fitting",
            date(2027, 4, 1),
            date(2027, 4, 1),
            blue,
            &["FIRST BRIDE", "SECOND BRIDE", "THIRD BRIDE"],
        ),
        (
            EventKind::Rehearsal,
            "Wire rehearsal",
            date(2027, 4, 2),
            date(2027, 4, 2),
            green,
            &["COUNT DRACULA", "HARKER DOUBLE"],
        ),
        (
            EventKind::Fitting,
            "Vampire Lucy fitting",
            date(2027, 4, 9),
            date(2027, 4, 9),
            blue,
            &["LUCY WESTENRA"],
        ),
        (
            EventKind::Travel,
            "Flight to Cluj",
            date(2027, 5, 10),
            date(2027, 5, 10),
            green,
            &[
                "JONATHAN HARKER",
                "COUNT DRACULA",
                "MINA MURRAY",
                "VAN HELSING",
                "DR. SEWARD",
                "ARTHUR HOLMWOOD",
                "QUINCEY MORRIS",
            ],
        ),
        (
            EventKind::Rehearsal,
            "Knife fight rehearsal",
            date(2027, 5, 11),
            date(2027, 5, 11),
            green,
            &["JONATHAN HARKER", "QUINCEY MORRIS", "COUNT DRACULA"],
        ),
        (
            EventKind::Travel,
            "Flight home",
            date(2027, 5, 19),
            date(2027, 5, 19),
            green,
            &[
                "MINA MURRAY",
                "VAN HELSING",
                "FIRST BRIDE",
                "SECOND BRIDE",
                "THIRD BRIDE",
            ],
        ),
    ] {
        let event = Event {
            id: h.schedule_mut_for_ids().new_event_id(),
            kind,
            name: name.into(),
            start: from,
            end: to,
            color,
            elements: who.iter().map(|n| element(h, n)).collect(),
        };
        board(
            h,
            BoardCommand::InsertEvent {
                board: id,
                sub: main,
                event,
            },
        );
    }
}

/// Some of these fall on a day the element works, for the guide to solve.
fn flags(h: &mut History) {
    for (who, kind, from, to, note) in [
        (
            "ARTHUR HOLMWOOD",
            "Unavailable",
            date(2027, 4, 30),
            date(2027, 4, 30),
            "Theatre: evening performance",
        ),
        (
            "QUINCEY MORRIS",
            "Travel",
            date(2027, 4, 14),
            date(2027, 4, 15),
            "Flying in from Texas",
        ),
        (
            "GREY WOLF",
            "On hold",
            date(2027, 4, 22),
            date(2027, 4, 23),
            "Rest days after two nights",
        ),
        (
            "COUNT DRACULA",
            "Unavailable",
            date(2027, 5, 7),
            date(2027, 5, 7),
            "Press day for another film",
        ),
        (
            "LUCY WESTENRA",
            "Unavailable",
            date(2027, 5, 4),
            date(2027, 5, 7),
            "Contract ends",
        ),
    ] {
        let kind = h
            .schedule()
            .red_flag_types()
            .iter()
            .find(|t| t.name == kind);
        let kind = kind.expect("a red flag type").id;
        let who = element(h, who);
        let command = ops::add_red_flags(h.schedule_mut_for_ids(), who, kind, from, to, note);
        run(h, command.expect("red flags"));
    }
}

/// A second look for the strips, and two reports for departments.
fn layout_and_reports(h: &mut History) {
    let mut layout = h.schedule().layouts()[0].clone();
    layout.id = h.schedule_mut_for_ids().new_layout_id();
    layout.name = "Locations and Times".into();
    let right = |field, weight| Cell {
        align: Align::Right,
        ..Cell::new(field, weight)
    };
    layout.rows.push(vec![
        Cell::new(FieldKind::Location, 40),
        Cell::new(FieldKind::ScriptDay, 15),
        Cell::new(FieldKind::Sequence, 30),
        right(FieldKind::ShootTime, 15),
    ]);
    board(h, BoardCommand::InsertLayout { index: 1, layout });
    let mut saved = Vec::new();
    for (name, wanted) in [
        (
            "For Wardrobe and Makeup",
            &["Cast Members", "Extras", "Wardrobe", "Makeup/Hair"][..],
        ),
        (
            "For Stunts and Effects",
            &[
                "Stunts",
                "Special Effects",
                "Mechanical Effects",
                "Visual Effects",
                "Special Equipment",
            ],
        ),
    ] {
        let mut def = ReportDef::new(ReportKind::ShootingSchedule);
        def.categories = wanted.iter().map(|c| category(h, c)).collect();
        def.look.title = name.into();
        saved.push(def.save_as(name));
    }
    board(h, BoardCommand::SetSavedReports(saved));
}

/// Another arrangement of the same strips: Whitby and the cemetery first.
fn plan_b(h: &mut History, id: BoardId) {
    let index = h.schedule().boards().len();
    let copy = ops::duplicate_board(h.schedule_mut_for_ids(), id, "Plan B: Whitby first");
    let copy = copy.expect("a copy");
    let (plan, sub) = (copy.id, copy.sub_boards[0].id);
    board(h, BoardCommand::InsertBoard { index, board: copy });
    let all = items(h, plan, sub);
    let mut days = all
        .split_inclusive(|i| matches!(i, Item::DayBreak(_)))
        .collect::<Vec<_>>();
    days.rotate_left(15);
    // Whitby and Highgate, then the first fifteen days, then the rest.
    let rest = days.len() - 15;
    days[5..].rotate_left(rest - 5);
    let items = days.concat();
    board(
        h,
        BoardCommand::SetItems {
            board: plan,
            sub,
            items,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_engine::conflicts::{conflicts, red_flag_hits};

    #[test]
    fn the_scripts_are_read_with_their_tags() {
        let script = ksched_io::fdx::read(&script_fdx()).unwrap();
        assert_eq!((script.scenes.len(), script.unread_tags), (58, false));
        let inn = &script.scenes[3];
        assert_eq!(inn.location, "Borgo Pass, Romania");
        let villagers = inn.elements.iter().find(|t| t.name == "VILLAGERS").unwrap();
        assert_eq!(
            (villagers.category.as_str(), villagers.quantity),
            ("Extras", Some(25))
        );
        let blue = ksched_io::fdx::read(&blue_script_fdx()).unwrap();
        assert_eq!(
            (blue.scenes.len(), blue.revision.as_deref()),
            (59, Some("Blue"))
        );
        assert_eq!(blue.scenes.iter().filter(|s| s.omitted).count(), 1);
    }

    #[test]
    fn the_production_is_scheduled_over_two_units() {
        let h = production(&[]);
        let s = h.schedule();
        s.check_invariants().unwrap();
        assert_eq!(s.sheets().count(), 59, "58 scenes, one split in two");
        let board = &s.boards()[0];
        let calendar =
            |n: usize| ksched_engine::shoot_calendar(s, board.id, board.sub_boards[n].id).unwrap();
        let (main, second) = (calendar(0), calendar(1));
        assert_eq!((main.days.len(), second.days.len()), (29, 5));
        assert_eq!(main.days[28].date, Some(date(2027, 5, 18)));
        assert_eq!(second.days[4].date, Some(date(2027, 5, 17)));
        assert_eq!(
            board.boneyard().unwrap().items.len(),
            1,
            "the docks have no location yet"
        );
        for d in &main.days {
            assert!(d.totals.pages.eighths() <= 44, "{:?}", d.date);
        }
    }

    #[test]
    fn there_are_a_few_conflicts_and_red_flags_to_solve() {
        let h = production(&[]);
        let s = h.schedule();
        let board = &s.boards()[0];
        let found = conflicts(s, board.id);
        let hits = red_flag_hits(s, board.id, board.sub_boards[0].id);
        let names: Vec<_> = found
            .iter()
            .map(|c| (c.date, s.element(c.element).unwrap().name.as_str()))
            .collect();
        assert!((3..=8).contains(&found.len()), "{names:#?}");
        let who = hits
            .iter()
            .map(|x| s.element(x.element).unwrap().name.as_str());
        let who: Vec<_> = who.collect();
        assert_eq!(who, ["QUINCEY MORRIS", "ARTHUR HOLMWOOD", "COUNT DRACULA"]);
    }

    /// Chapter 9 of the user guide does this by hand, and promises that nothing is left.
    #[test]
    fn the_guide_solves_them_all() {
        let mut h = production(&[]);
        let id = h.schedule().boards()[0].id;
        let subs = &h.schedule().boards()[0].sub_boards;
        let (main, second) = (subs[0].id, subs[1].id);
        for (sub, numbers, day) in [
            (main, &["44"][..], 10),
            (main, &["26", "47"], 8),
            (main, &["41"], 19),
            (main, &["29"], 20),
            (main, &["39"], 22),
            (second, &["53"], 5),
        ] {
            let strips: Vec<Item> = numbers.iter().map(|n| Item::Strip(scene(&h, n))).collect();
            let breaks = items(&h, id, sub).into_iter();
            let mut breaks = breaks.filter(|i| matches!(i, Item::DayBreak(_)));
            let end = breaks.nth(day - 1);
            let command = ops::place_before(h.schedule(), id, sub, &strips, end);
            run(&mut h, command.expect("strips move"));
        }
        let mut settings = h.schedule().boards()[0].sub_boards[1].settings.clone();
        settings
            .off_days
            .extend([date(2027, 4, 21), date(2027, 5, 17), date(2027, 5, 18)]);
        settings.off_days.remove(&date(2027, 4, 26));
        let settings = BoardCommand::SetSubBoardSettings {
            board: id,
            id: second,
            settings,
        };
        board(&mut h, settings);

        let s = h.schedule();
        let left: Vec<_> = conflicts(s, id)
            .iter()
            .map(|c| (c.date, s.element(c.element).unwrap().name.clone()))
            .collect();
        assert!(left.is_empty(), "{left:?}");
        assert!(red_flag_hits(s, id, main).is_empty());
        assert!(red_flag_hits(s, id, second).is_empty());
        let main = ksched_engine::shoot_calendar(s, id, main).unwrap();
        assert_eq!(main.days.len(), 29);
        assert_eq!(main.days[28].date, Some(date(2027, 5, 18)));
    }

    /// Chapters 4 and 7 of the user guide say what Plan B solves and what a drop changes.
    #[test]
    fn plan_b_and_the_drop_are_as_the_guide_says() {
        let mut h = production(&[]);
        let s = h.schedule();
        let (a, b) = (&s.boards()[0], &s.boards()[1]);
        assert_eq!(
            [a, b].map(|x| (
                red_flag_hits(s, x.id, x.sub_boards[0].id).len(),
                conflicts(s, x.id).len()
            )),
            [(3, 5), (1, 3)]
        );
        let (id, sub) = (a.id, a.sub_boards[0].id);
        let harker = element(&h, "JONATHAN HARKER");
        let codes = |h: &History| {
            let cast = category(h, "Cast Members");
            let dood =
                ksched_engine::dood::compute(h.schedule(), id, sub, cast, Weekday::Sunday).unwrap();
            let row = dood.rows.iter().find(|r| r.element == harker).unwrap();
            let on = |d| row.codes[dood.dates.iter().position(|x| *x == d).unwrap()].text();
            [date(2027, 4, 23), date(2027, 4, 26), date(2027, 5, 4)].map(on)
        };
        assert_eq!(codes(&h), ["WD", "", "PW"]);
        let rule = Some(ksched_core::DoodRule {
            allow_hold: true,
            allow_drop: true,
            min_days: 11,
        });
        let rule = BoardCommand::SetDoodRule {
            board: id,
            sub,
            element: harker,
            rule,
        };
        board(&mut h, rule);
        assert_eq!(codes(&h), ["W", "H", "W"]);
    }
}

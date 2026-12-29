//! Scenes from a table (CSV): any columns, once the user has said what each one is.

use ksched_core::{ClockTime, HeaderKey, PageCount, Schedule};

use crate::fdx::int_ext;
use crate::scene::{CAST, ScriptScene, Tagged, counted, find_category, split_list};

/// What a column holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Column {
    Ignore,
    SceneNumber,
    Header(HeaderKey),
    /// `2 3/8`.
    Pages,
    /// The page count as a number of eighths.
    Eighths,
    ScriptPages,
    Synopsis,
    Comments,
    ShootTime,
    ScreenTime,
    /// `Omitted`, or anything else.
    Status,
    /// The Board IDs of the cast, in the order of the cast column.
    CastIds,
    /// `Props: Gun, Key; Wardrobe: Coat`.
    Grouped,
    /// The elements of a category.
    Elements(String),
}

/// A table with the names of its columns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub names: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Reads a table. The separator is the one of comma, semicolon and tab that the first line has most of.
/// `None` if there is no row under the names.
pub fn read(text: &str) -> Option<Table> {
    let first = text.lines().next().unwrap_or_default();
    let count = |c: &char| {
        let mut quoted = false;
        let outside = first.chars().filter(|x| {
            quoted ^= *x == '"';
            !quoted && x == c
        });
        outside.count()
    };
    // The comma is last: it wins a tie.
    let separator = ['\t', ';', ','].into_iter().max_by_key(count)?;
    let mut rows = vec![vec![String::new()]];
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let row = rows.last_mut()?;
        let cell = row.last_mut()?;
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            c if quoted => cell.push(c),
            c if c == separator => row.push(String::new()),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => rows.push(vec![String::new()]),
            c => cell.push(c),
        }
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    let mut rows = rows.into_iter();
    let table = Table {
        names: rows.next()?.iter().map(|n| n.trim().to_string()).collect(),
        rows: rows.collect(),
    };
    (!table.rows.is_empty()).then_some(table)
}

/// The likely meaning of each column, from its name.
pub fn guess(s: &Schedule, names: &[String]) -> Vec<Column> {
    let mut columns: Vec<Column> = Vec::new();
    for name in names {
        let column = guess_one(s, name);
        // Only elements can come from several columns.
        let again = columns.contains(&column) && !matches!(column, Column::Elements(_));
        columns.push(if again { Column::Ignore } else { column });
    }
    if columns.contains(&Column::Pages) {
        for c in columns.iter_mut().filter(|c| **c == Column::Eighths) {
            *c = Column::Ignore;
        }
    }
    columns
}

fn guess_one(s: &Schedule, name: &str) -> Column {
    let plain = name.trim().to_lowercase().replace('_', " ");
    match plain.as_str() {
        "scene" | "scene #" | "scene number" | "scene no" | "scene no." | "sc" | "#" => {
            Column::SceneNumber
        }
        "ie" | "i/e" | "int/ext" | "int ext" => Column::Header(HeaderKey::IntExt),
        "set" | "set name" => Column::Header(HeaderKey::Set),
        "tod" | "d/n" | "dn" | "day/night" | "time of day" | "time" => {
            Column::Header(HeaderKey::TimeOfDay)
        }
        "location" => Column::Header(HeaderKey::Location),
        "unit" => Column::Header(HeaderKey::Unit),
        "script day" | "story day" => Column::Header(HeaderKey::ScriptDay),
        "sequence" | "seq" => Column::Header(HeaderKey::Sequence),
        "episode" | "ep" => Column::Header(HeaderKey::Episode),
        "pages" | "pages str" | "page count" | "pgs" | "pg(s)" => Column::Pages,
        "eighths" | "page eighths" => Column::Eighths,
        "script pages" | "script page" | "script pgs" => Column::ScriptPages,
        "synopsis" | "description" | "summary" => Column::Synopsis,
        "comments" | "comment" => Column::Comments,
        "shoot time" | "est time" | "estimated time" | "duration" => Column::ShootTime,
        "screen time" => Column::ScreenTime,
        "status" => Column::Status,
        "cast ids" | "cast id" | "cast #" => Column::CastIds,
        "cast" | "cast names" => Column::Elements(CAST.into()),
        "elements" | "breakdown" => Column::Grouped,
        _ => find_category(s, name).map_or(Column::Ignore, |c| Column::Elements(c.name.clone())),
    }
}

/// `3h 30m`, `3:30`, `45m` or a number of minutes.
fn minutes(text: &str) -> Option<ClockTime> {
    let text = text.trim().to_lowercase();
    if let Ok(time) = text.parse() {
        return Some(time);
    }
    let plain = text
        .replace("hours", "h")
        .replace("hour", "h")
        .replace("hrs", "h");
    let plain = plain
        .replace("minutes", "m")
        .replace("min", "m")
        .replace(' ', "");
    let (hours, rest) = plain.split_once('h').unwrap_or(("0", &plain));
    let rest = rest.trim_end_matches('m');
    let rest: u16 = if rest.is_empty() {
        0
    } else {
        rest.parse().ok()?
    };
    let all = hours
        .parse::<u16>()
        .ok()?
        .checked_mul(60)?
        .checked_add(rest)?;
    ClockTime::new(all / 60, all % 60).ok()
}

/// The names in a cell. `;` separates names that have commas; `35 x Passengers` is a quantity.
fn elements(category: &str, cell: &str) -> Vec<Tagged> {
    let separator = if cell.contains(';') { ';' } else { ',' };
    let tag = |name: String| {
        let times = name.split_once(" x ").and_then(|(n, rest)| {
            let n = n.trim().parse::<u32>().ok()?;
            Some((Some(n), rest.trim().to_string()))
        });
        let (quantity, name) = times.unwrap_or_else(|| counted(category, &name));
        Tagged {
            quantity,
            ..Tagged::new(category, &name)
        }
    };
    split_list(cell, separator).into_iter().map(tag).collect()
}

/// The scenes of the table, and how many cells could not be read as what their column holds.
pub fn scenes(table: &Table, columns: &[Column]) -> (Vec<ScriptScene>, usize) {
    let mut unread = 0;
    let scenes = table.rows.iter().map(|row| {
        let mut scene = ScriptScene::default();
        let mut ids = Vec::new();
        for (cell, column) in row.iter().zip(columns) {
            let text = cell.trim();
            if text.is_empty() {
                continue;
            }
            let mut fits = true;
            match column {
                Column::Ignore => {}
                Column::SceneNumber => scene.number = Some(text.into()),
                Column::Header(HeaderKey::IntExt) => scene.int_ext = int_ext(text),
                Column::Header(key) => *scene.header_mut(*key) = text.into(),
                Column::Pages => {
                    scene.pages = text.parse().ok();
                    fits = scene.pages.is_some();
                }
                Column::Eighths => {
                    scene.pages = text.parse().ok().map(PageCount::from_eighths);
                    fits = scene.pages.is_some();
                }
                Column::ScriptPages => scene.script_pages = text.into(),
                Column::Synopsis => scene.synopsis = text.into(),
                Column::Comments => scene.comments = text.into(),
                Column::ShootTime => {
                    scene.shoot_time = minutes(text);
                    fits = scene.shoot_time.is_some();
                }
                Column::ScreenTime => {
                    scene.screen_time = text.parse().ok();
                    fits = scene.screen_time.is_some();
                }
                Column::Status => scene.omitted = text.eq_ignore_ascii_case("omitted"),
                Column::CastIds => ids = text.split([',', ';']).map(|i| i.trim()).collect(),
                Column::Grouped => {
                    for group in split_list(text, ';') {
                        match group.split_once(':') {
                            Some((category, names)) => elements(category, names)
                                .into_iter()
                                .for_each(|tag| scene.tag(tag)),
                            None => fits = false,
                        }
                    }
                }
                Column::Elements(category) => elements(category, text)
                    .into_iter()
                    .for_each(|tag| scene.tag(tag)),
            }
            unread += usize::from(!fits);
        }
        let cast = scene.elements.iter_mut().filter(|t| t.category == CAST);
        let cast: Vec<&mut Tagged> = cast.collect();
        // Of no use if they are not one for one.
        if cast.len() == ids.len() {
            for (tag, id) in cast.into_iter().zip(ids) {
                tag.board_id = Some(id.into());
            }
        }
        scene
    });
    let scenes = scenes.collect();
    (scenes, unread)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::add_scenes;
    use ksched_core::History;

    /// The columns of the sample in our reference folder, with invented rows.
    const TEXT: &str = "shoot_day,scene,ie,set,tod,eighths,pages_str,shoot_time,cast_ids,cast_names,elements\n\
1,3,INT.,ANA'S FLAT,DAY,14,1 6/8,3h 30m,\"4, 2\",\"Ana, Ben\",\"Props: Case, UV Lamp; Wardrobe: Coat\"\n\
2,4,EXT,\"PIER, \"\"9\"\"\",DUSK,10,x,45m,4,Ana,Vehicles: 1988 Dodge\n";

    #[test]
    fn columns_are_guessed_and_rows_become_scenes() {
        let table = read(TEXT).unwrap();
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let columns = guess(h.schedule(), &table.names);
        assert_eq!(columns[0], Column::Ignore, "days are made on the Board");
        assert_eq!(columns[5], Column::Ignore, "the pages are there already");
        assert_eq!(columns[9], Column::Elements(CAST.into()));
        let (found, unread) = scenes(&table, &columns);
        assert_eq!(
            (found.len(), unread),
            (2, 1),
            "one page count makes no sense"
        );
        assert_eq!(found[1].set, "PIER, \"9\"");
        assert_eq!(found[0].shoot_time, ClockTime::new(3, 30).ok());
        let done = add_scenes(&found, &mut h).unwrap();
        assert_eq!((done.new_elements, done.new_categories), (6, 0));
        let ana = h
            .schedule()
            .panel_elements()
            .find(|e| e.name == "Ana")
            .unwrap();
        assert_eq!(ana.board_id, "4");
    }

    #[test]
    fn separators_line_ends_and_empty_tables() {
        for text in [
            "a;\"b, c\"\n1;2",
            "a\t\"b, c\"\r\n1\t2\r\n\r\n",
            "\"a\",\"b, c\"\r1,2",
        ] {
            let table = read(text).unwrap();
            assert_eq!(table.names, ["a", "b, c"], "{text:?}");
            assert_eq!(table.rows, [["1", "2"]]);
        }
        assert!(read("").is_none() && read("only,names\n").is_none());
    }

    #[test]
    fn times_and_quantities() {
        for (text, h, m) in [
            ("3h 30m", 3, 30),
            ("3:30", 3, 30),
            ("45 min", 0, 45),
            ("90", 1, 30),
            ("2h", 2, 0),
        ] {
            assert_eq!(minutes(text), ClockTime::new(h, m).ok(), "{text}");
        }
        assert!(minutes("soon").is_none() && minutes("30h").is_none());
        let tags = elements("Extras", "35 x Passengers; Coat, red");
        assert_eq!(
            (tags[0].quantity, tags[1].name.as_str()),
            (Some(35), "Coat, red")
        );
    }
}

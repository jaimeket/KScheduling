//! Scheduling Export (`.sex`) as Screenwriter and Filmustage write it: records of bytes that begin with `SSI*`.
//!
//! There is no published description. The layout was worked out by OpenDraft from public sample files,
//! and checked here against the same files (see `ATTRIBUTION.md`). Numbers are big-endian. After the
//! four bytes `SSI*` each record is:
//!
//! ```text
//! u16 0x0023, u32 length of the rest, u16 kind, u16 scene (from 1), data
//! kind 0   the category names, each ended by a zero byte. Filmustage leaves out the scene here
//! kind 1   number TAB page TAB heading, ended by a zero byte
//! kind 2   u16 category (from 0), then the name of an element
//! kind 3   u16 whole pages, u16 eighths
//! ```
//!
//! The public samples have no scene of a page or more, so they left open whether kind 3 is one number. An
//! export of 146 scenes from Filmustage settled it. Eighths above 7 are read too: we wrote them once.
//!
//! Text is in Mac Roman. No file of ours has been opened in Movie Magic Scheduling yet.

use ksched_core::{Category, HeaderKey, PageCount, Schedule, Sheet, ops};

use crate::fdx::parse_heading;
use crate::scene::{ScriptScene, Tagged, counted, header_named};
use crate::script::Script;
use crate::sex::{MAC_ROMAN, decode};

pub const MAGIC: &[u8; 4] = b"SSI*";

const CATEGORIES: u16 = 0;
const HEADING: u16 = 1;
const ELEMENT: u16 = 2;
const LENGTH: u16 = 3;

/// Takes `N` bytes from the front.
fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*head)
}

fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    decode(&bytes[..end]).trim().to_string()
}

/// Reads a file, or `None` if it is damaged or has no scenes.
pub fn read(bytes: &[u8]) -> Option<Script> {
    let mut rest = bytes.strip_prefix(MAGIC)?;
    let mut categories: Vec<String> = Vec::new();
    let mut scenes: Vec<(u16, ScriptScene)> = Vec::new();
    while !rest.is_empty() {
        if u16::from_be_bytes(take(&mut rest)?) != 0x0023 {
            return None;
        }
        let length = usize::try_from(u32::from_be_bytes(take(&mut rest)?)).ok()?;
        let (mut record, after) = rest.split_at_checked(length)?;
        rest = after;
        let kind = u16::from_be_bytes(take(&mut record)?);
        if kind == CATEGORIES {
            // The scene, always zero, or already the first name.
            record = record.strip_prefix(&[0, 0]).unwrap_or(record);
            let names = record.strip_suffix(&[0]).unwrap_or(record);
            categories = names.split(|b| *b == 0).map(text).collect();
            continue;
        }
        let index = u16::from_be_bytes(take(&mut record)?);
        if kind == HEADING {
            let line = text(record);
            let mut parts = line.splitn(3, '\t').map(str::trim);
            let (number, page) = (parts.next()?, parts.next()?);
            let words = parts.next().unwrap_or_default();
            let bare = words.trim_end_matches('.');
            let heading = parse_heading(words);
            let mut scene = ScriptScene {
                number: Some(number.to_string()).filter(|n| !n.is_empty()),
                script_pages: page.into(),
                omitted: bare.eq_ignore_ascii_case("omitted"),
                ..Default::default()
            };
            if !scene.omitted {
                scene.int_ext = heading.int_ext;
                scene.set = heading.set;
                scene.time_of_day = heading.time_of_day;
            }
            scenes.push((index, scene));
            continue;
        }
        // A scene's records follow its heading.
        let mut found = scenes.iter_mut().rev();
        let Some((_, scene)) = found.find(|(i, _)| *i == index) else {
            continue;
        };
        if kind == LENGTH {
            let pages = u32::from(u16::from_be_bytes(take(&mut record)?));
            let eighths = pages * 8 + u32::from(u16::from_be_bytes(take(&mut record)?));
            scene.pages = (eighths > 0).then(|| PageCount::from_eighths(eighths));
        } else if kind == ELEMENT {
            let at = usize::from(u16::from_be_bytes(take(&mut record)?));
            if let Some(category) = categories.get(at) {
                add(scene, &categories, category, text(record));
            }
        }
    }
    let (scenes, repeated) = once(scenes.into_iter().map(|s| s.1).collect());
    (!scenes.is_empty()).then(|| Script {
        scenes,
        repeated,
        ..Default::default()
    })
}

/// Filmustage can write the whole list of scenes twice. If every scene is there the same number of times,
/// one of each stays, and the others are counted. A single repeated scene is left alone.
fn once(scenes: Vec<ScriptScene>) -> (Vec<ScriptScene>, usize) {
    let mut kept: Vec<(ScriptScene, usize)> = Vec::new();
    for scene in &scenes {
        match kept.iter_mut().find(|(k, _)| k == scene) {
            Some((_, times)) => *times += 1,
            None => kept.push((scene.clone(), 1)),
        }
    }
    let times = kept.first().map_or(1, |k| k.1);
    if kept.len() < 2 || times < 2 || kept.iter().any(|k| k.1 != times) {
        return (scenes, 0);
    }
    let repeated = scenes.len() - kept.len();
    (kept.into_iter().map(|k| k.0).collect(), repeated)
}

/// `0 2 0`: Filmustage sends three numbers for each element as its notes. What they mean is not known.
fn only_numbers(note: &str) -> bool {
    let mut parts = note.split_whitespace();
    parts.clone().count() == 3 && parts.all(|p| p.bytes().all(|b| b.is_ascii_digit()))
}

/// Some programs send the synopsis and notes on a category as if they were elements.
fn add(scene: &mut ScriptScene, categories: &[String], category: &str, name: String) {
    let lower = category.to_lowercase();
    let about = lower.strip_suffix(" notes");
    let notes_on = |of: &str| {
        let mut all = categories.iter();
        header_named(of).is_some() || all.any(|c| c.to_lowercase() == of)
    };
    let noted = about.is_some_and(notes_on);
    if name.is_empty() || (noted && only_numbers(&name)) {
    } else if lower == "synopsis" && scene.synopsis.is_empty() {
        scene.synopsis = name;
    } else if lower == "location details" || noted {
        let line = format!("{category}: {name}");
        match scene.comments.is_empty() {
            true => scene.comments = line,
            false => scene.comments = format!("{}\n{line}", scene.comments),
        }
    } else {
        let (quantity, name) = counted(category, &name);
        scene.tag(Tagged {
            quantity,
            ..Tagged::new(category, &name)
        });
    }
}

/// A file, and what could not go into it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Export {
    pub bytes: Vec<u8>,
    pub scenes: usize,
    /// Omitted scenes, which the format has no way to mark.
    pub omitted: usize,
    /// Numbers of people or things, for which it has no place.
    pub quantities: usize,
    /// Some letters are not in Mac Roman and were written without their accent, or as `?`.
    pub letters_changed: bool,
}

/// Letters that are not in Mac Roman, and the nearest that are.
const PLAIN: [(&str, char); 38] = [
    ("ĀĂĄ", 'A'),
    ("āăą", 'a'),
    ("ĆČĊ", 'C'),
    ("ćčċ", 'c'),
    ("ĎĐÐ", 'D'),
    ("ďđð", 'd'),
    ("ĒĖĘĚ", 'E'),
    ("ēėęě", 'e'),
    ("ĞĠĢ", 'G'),
    ("ğġģ", 'g'),
    ("Ħ", 'H'),
    ("ħ", 'h'),
    ("ĪĮİ", 'I'),
    ("īį", 'i'),
    ("Ķ", 'K'),
    ("ķ", 'k'),
    ("ĹĻĽŁ", 'L'),
    ("ĺļľł", 'l'),
    ("ŃŅŇ", 'N'),
    ("ńņň", 'n'),
    ("ŌŐ", 'O'),
    ("ōő", 'o'),
    ("ŔŘ", 'R'),
    ("ŕř", 'r'),
    ("ŚŞŠȘ", 'S'),
    ("śşšș", 's'),
    ("ŢŤȚ", 'T'),
    ("ţťț", 't'),
    ("ŪŮŰŲ", 'U'),
    ("ūůűų", 'u'),
    ("Ŵ", 'W'),
    ("ŵ", 'w'),
    ("ÝŶ", 'Y'),
    ("ýŷ", 'y'),
    ("ŹŻŽ", 'Z'),
    ("źżž", 'z'),
    ("‑", '-'),
    ("\u{2009}\u{202f}", ' '),
];

impl Export {
    fn text(&mut self, text: &str) -> Vec<u8> {
        // A tab or a zero byte would end the field.
        let clean = |c: char| if c.is_control() { ' ' } else { c };
        let mut byte = |c: char| {
            if c.is_ascii() {
                return u8::try_from(c).unwrap_or(b'?');
            }
            if let Some(at) = MAC_ROMAN.chars().position(|m| m == c) {
                return u8::try_from(128 + at).unwrap_or(b'?');
            }
            self.letters_changed = true;
            let plain = PLAIN.iter().find(|(all, _)| all.contains(c));
            plain.map_or(b'?', |(_, p)| u8::try_from(*p).unwrap_or(b'?'))
        };
        text.trim().chars().map(clean).map(&mut byte).collect()
    }

    fn record(&mut self, kind: u16, scene: u16, data: &[u8]) {
        let length = u32::try_from(data.len() + 4).unwrap_or(u32::MAX);
        self.bytes.extend(0x0023u16.to_be_bytes());
        self.bytes.extend(length.to_be_bytes());
        self.bytes.extend(kind.to_be_bytes());
        self.bytes.extend(scene.to_be_bytes());
        self.bytes.extend(data);
    }
}

/// `INT. KITCHEN - DAY`.
fn heading(sheet: &Sheet) -> String {
    let int_ext = match sheet.int_ext.as_str() {
        "" => String::new(),
        "INT/EXT" => "INT./EXT. ".into(),
        "EXT/INT" => "EXT./INT. ".into(),
        other => format!("{}. ", other.trim_end_matches('.')),
    };
    let mut text = format!("{int_ext}{}", sheet.set);
    if !sheet.time_of_day.is_empty() {
        text = format!("{text} - {}", sheet.time_of_day);
    }
    text
}

/// Every scene but the omitted ones, by scene number, with its elements.
pub fn write(s: &Schedule) -> Export {
    let mut out = Export {
        bytes: MAGIC.to_vec(),
        ..Default::default()
    };
    let categories: Vec<&Category> = s.categories().collect();
    let mut names = Vec::new();
    for category in &categories {
        names.extend(out.text(&category.name));
        names.push(0);
    }
    out.record(CATEGORIES, 0, &names);
    let mut sheets: Vec<&Sheet> = s.sheets().collect();
    sheets.sort_by(|a, b| {
        let episode = |x: &Sheet| x.header_text(HeaderKey::Episode).to_string();
        ops::natural_cmp(&episode(a), &episode(b))
            .then_with(|| ops::natural_cmp(&a.scene_number, &b.scene_number))
    });
    for sheet in sheets {
        if sheet.is_omitted() {
            out.omitted += 1;
            continue;
        }
        // The scene's index has two bytes.
        let Ok(index) = u16::try_from(out.scenes + 1) else {
            break;
        };
        out.scenes += 1;
        // Where the scene starts: `12-13` is page 12.
        let page = sheet.script_pages.split(['-', ',', '–']).next();
        let mut line = out.text(&sheet.scene_number);
        line.push(b'\t');
        line.extend(out.text(page.unwrap_or_default()));
        line.push(b'\t');
        line.extend(out.text(&heading(sheet)));
        line.push(0);
        out.record(HEADING, index, &line);
        let eighths = sheet.pages.eighths();
        let length = (eighths / 8) << 16 | (eighths % 8);
        out.record(LENGTH, index, &length.to_be_bytes());
        for assigned in &sheet.elements {
            let Some(element) = s.element(assigned.element) else {
                continue;
            };
            let at = categories.iter().position(|c| c.id == element.category);
            let Some(at) = at.and_then(|at| u16::try_from(at).ok()) else {
                continue;
            };
            out.quantities += usize::from(assigned.count() > 1);
            let mut data = at.to_be_bytes().to_vec();
            data.extend(out.text(&element.name));
            out.record(ELEMENT, index, &data);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::add_scenes;
    use crate::script::import_script;
    use ksched_core::History;

    /// A file put together by hand, byte for byte as the public samples are.
    fn by_hand() -> Vec<u8> {
        let mut f = b"SSI*".to_vec();
        f.extend(b"\x00\x23\x00\x00\x00\x17\x00\x00\x00\x00Cast Members\0Props\0");
        f.extend(b"\x00\x23\x00\x00\x00\x19\x00\x01\x00\x011A\t7\tINT. PIER - DAY\0");
        f.extend(b"\x00\x23\x00\x00\x00\x08\x00\x03\x00\x01\x00\x00\x00\x0b");
        f.extend(b"\x00\x23\x00\x00\x00\x09\x00\x02\x00\x01\x00\x00Zo\x91");
        f.extend(b"\x00\x23\x00\x00\x00\x09\x00\x02\x00\x01\x00\x01Gun");
        f
    }

    #[test]
    fn records_become_scenes() {
        let script = read(&by_hand()).unwrap();
        let scene = &script.scenes[0];
        assert_eq!(scene.number.as_deref(), Some("1A"));
        assert_eq!(scene.heading(), "INT PIER - DAY");
        assert_eq!(
            (scene.script_pages.as_str(), scene.pages),
            ("7", Some(PageCount::new(1, 3)))
        );
        let names: Vec<_> = scene.elements.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Zoë", "Gun"]);
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let done = import_script("SEX", &by_hand(), &mut h).unwrap();
        assert_eq!((done.summary.scenes, done.summary.new_categories), (1, 0));
    }

    /// As Filmustage writes it: no scene in the first record, whole pages apart, numbers as notes, and
    /// the list of scenes twice.
    #[test]
    fn an_export_from_filmustage_is_read() {
        fn record(f: &mut Vec<u8>, data: &[u8]) {
            f.extend(b"\x00\x23");
            f.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
            f.extend(data);
        }
        let mut f = MAGIC.to_vec();
        record(&mut f, b"\x00\x00Cast Members\0Props\0Props notes\0");
        // The second list has the even numbers.
        for scene in [1u8, 3, 2, 4] {
            let mut add = |kind: u8, data: &[u8]| {
                let mut all = vec![0, kind, 0, scene];
                all.extend(data);
                record(&mut f, &all);
            };
            // Two scenes of the same number are still two scenes.
            let heading: &[u8] = match scene {
                1 | 2 => b"6\t5\tINT PIER - DAY\0",
                _ => b"6\t5\tINT BOAT - DAY\0",
            };
            add(1, heading);
            add(3, &[0, 2, 0, 3]);
            add(2, b"\x00\x00ANA");
            add(2, b"\x00\x01GUN");
            add(2, b"\x00\x020 2 0");
        }
        let script = read(&f).unwrap();
        assert_eq!((script.scenes.len(), script.repeated), (2, 2));
        let scene = &script.scenes[0];
        assert_eq!(scene.pages, Some(PageCount::new(2, 3)));
        assert_eq!(scene.comments, "");
        let names: Vec<_> = scene.elements.iter().map(|e| &*e.category).collect();
        assert_eq!(names, ["Cast Members", "Props"]);
    }

    #[test]
    fn a_scene_is_only_left_out_if_all_are_repeated() {
        let scene = |set: &str| ScriptScene {
            set: set.into(),
            ..Default::default()
        };
        let (a, b) = (scene("A"), scene("B"));
        let all = vec![a.clone(), a.clone(), b.clone()];
        assert_eq!(once(all.clone()), (all, 0));
        let twice = vec![a.clone(), b.clone(), a.clone(), b.clone()];
        assert_eq!(once(twice), (vec![a, b], 2));
    }

    #[test]
    fn whole_pages_are_written_apart_from_the_eighths() {
        let scene = ScriptScene {
            pages: Some(PageCount::new(2, 3)),
            ..Default::default()
        };
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        add_scenes(&[scene], &mut h).unwrap();
        let bytes = write(h.schedule()).bytes;
        let length = b"\x00\x03\x00\x01\x00\x02\x00\x03";
        assert!(bytes.windows(length.len()).any(|w| w == length));
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let good = by_hand();
        for end in 0..good.len() {
            // Cut anywhere: between two records it is a shorter file, elsewhere damaged.
            let _ = read(&good[..end]);
        }
        assert!(read(&good[..good.len() - 1]).is_none());
        assert!(read(b"SSI*").is_none());
        let mut long = good.clone();
        long[6] = 0xFF;
        assert!(read(&long).is_none());
    }

    #[test]
    fn a_synopsis_and_notes_sent_as_elements_go_where_they_belong() {
        let all = ["Props", "Synopsis", "Props notes", "Production notes"].map(String::from);
        let mut scene = ScriptScene::default();
        for (at, name) in ["Gun", "They meet.", "Two copies", "Call the bank"]
            .into_iter()
            .enumerate()
        {
            add(&mut scene, &all, &all[at], name.into());
        }
        assert_eq!(scene.synopsis, "They meet.");
        assert_eq!(scene.comments, "Props notes: Two copies");
        assert_eq!(scene.elements.len(), 2);
    }

    #[test]
    fn what_is_written_reads_back_and_what_is_lost_is_counted() {
        let mut scene = ScriptScene {
            number: Some("10".into()),
            int_ext: "INT/EXT".into(),
            set: "CAFÉ ŁÓDŹ".into(),
            time_of_day: "NIGHT".into(),
            script_pages: "12-13".into(),
            pages: Some(PageCount::new(2, 3)),
            ..Default::default()
        };
        scene.tag(Tagged::new("Cast Members", "ANA"));
        scene.tag(Tagged {
            quantity: Some(35),
            ..Tagged::new("Extras", "PASSENGERS")
        });
        let second = ScriptScene {
            number: Some("9".into()),
            set: "ROOF".into(),
            ..Default::default()
        };
        let cut = ScriptScene {
            number: Some("11".into()),
            omitted: true,
            ..Default::default()
        };
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        add_scenes(&[scene, second, cut], &mut h).unwrap();
        let out = write(h.schedule());
        assert_eq!((out.scenes, out.omitted, out.quantities), (2, 1, 1));
        assert!(out.letters_changed);
        let back = read(&out.bytes).unwrap().scenes;
        assert_eq!(back[0].number.as_deref(), Some("9"), "by scene number");
        assert_eq!(back[1].heading(), "INT/EXT CAFÉ LÓDZ - NIGHT");
        assert_eq!(
            (back[1].script_pages.as_str(), back[1].pages),
            ("12", Some(PageCount::new(2, 3)))
        );
        let names: Vec<_> = back[1]
            .elements
            .iter()
            .map(|e| (e.category.as_str(), e.name.as_str()))
            .collect();
        assert_eq!(names, [("Cast Members", "ANA"), ("Extras", "PASSENGERS")]);
    }
}

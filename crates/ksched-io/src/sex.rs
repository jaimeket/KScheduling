//! Scheduling Export (`.sex`) as labelled text.
//!
//! The format is closed. This reads the form of the samples we have: a `KEY: value` line for each
//! field, a `SCENE:` line at the start of each scene, and every other key a category with its elements
//! between commas. Not yet checked against a file that Final Draft or Movie Magic made.

use crate::fdx::int_ext;
use crate::scene::{CAST, ScriptScene, Tagged, counted, header_named, split_list};
use crate::script::Script;

/// The upper half of the Mac Roman character set. The gap before `Ò` is the Apple logo.
const MAC_ROMAN: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø\
¿¡¬√ƒ≈∆«»…\u{a0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{f8ff}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";

/// The text of a file in UTF-8, or in Mac Roman, which old Mac programs wrote.
pub fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.into();
    }
    let high: Vec<char> = MAC_ROMAN.chars().collect();
    let char_of = |b: &u8| match b.checked_sub(128) {
        Some(at) => high[usize::from(at)],
        None => char::from(*b),
    };
    bytes.iter().map(char_of).collect()
}

/// `KEY: value`, where the key is in capitals. A sentence with a colon in it is not a field.
fn field(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    let key = key.trim();
    let capitals = key.chars().any(char::is_uppercase) && !key.chars().any(char::is_lowercase);
    (capitals && key.chars().count() <= 40).then_some((key, value.trim()))
}

/// Reads the scenes, or `None` if there is no `SCENE:` line.
pub fn read(text: &str) -> Option<Script> {
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in text.replace("\r\n", "\n").split(['\n', '\r']) {
        match field(line) {
            Some((key, value)) => fields.push((key.into(), value.into())),
            // A long value goes on in the next line.
            None if !line.trim().is_empty() && !line.starts_with("**") => {
                if let Some((_, value)) = fields.last_mut() {
                    *value = format!("{value} {}", line.trim()).trim().into();
                }
            }
            None => {}
        }
    }
    let mut scenes: Vec<ScriptScene> = Vec::new();
    for (key, value) in fields {
        if key == "SCENE" {
            scenes.push(ScriptScene {
                number: Some(value).filter(|v| !v.is_empty()),
                ..Default::default()
            });
            continue;
        }
        // What comes before the first scene describes the file.
        let Some(scene) = scenes.last_mut() else {
            continue;
        };
        match key.as_str() {
            "INT/EXT" => scene.int_ext = int_ext(&value),
            "SET" if value.eq_ignore_ascii_case("omitted") => scene.omitted = true,
            "TIME" => scene.time_of_day = value,
            "PAGES" => scene.pages = value.parse().ok(),
            "SYNOPSIS" => scene.synopsis = value,
            "COMMENTS" => scene.comments = value,
            _ => match header_named(&key) {
                Some(header) => *scene.header_mut(header) = value,
                None => {
                    for name in split_list(&value, ',') {
                        let (quantity, name) = counted(&key, &name);
                        scene.tag(Tagged {
                            quantity,
                            ..Tagged::new(&category(&key), &name)
                        });
                    }
                }
            },
        }
    }
    (!scenes.is_empty()).then_some(Script {
        scenes,
        ..Default::default()
    })
}

/// A key as the name of a category, should it have to be made: `CAMERA/GRIP` is `Camera/Grip`.
fn category(key: &str) -> String {
    if key == "CAST" {
        return CAST.into();
    }
    let mut start = true;
    let mut name = String::new();
    for c in key.chars() {
        if start {
            name.push(c);
        } else {
            name.extend(c.to_lowercase());
        }
        start = !c.is_alphanumeric();
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::add_scenes;
    use ksched_core::{History, PageCount, Schedule};

    const TEXT: &str = "** SCHEDULING EXPORT FILE **\nPROJECT: A FILM\n\nSCENE: 1\nINT/EXT: INT.\n\
SET: CAFÉ\nTIME: NIGHT\nPAGES: 1 4/8\nSCRIPT DAY: NIGHT 1\nSYNOPSIS: Ana says: run.\nThey run.\n\
CAST: ANA, BEN\nPROPS: Coat (torn, wet), Key\n\nSCENE: 2\nINT/EXT: EXT.\nSET: PIER\nTIME: DUSK\n\
PAGES: 3 0/8\nCAST: ANA\nBACKGROUND ACTORS: 15 Commuters\nVEHICLES: 1988 Dodge\nCAMERA/GRIP: Crane\n";

    #[test]
    fn labelled_text_becomes_scenes_and_elements() {
        for text in [
            TEXT.to_string(),
            TEXT.replace('\n', "\r\n"),
            TEXT.replace('\n', "\r"),
        ] {
            let script = read(&text).unwrap();
            let mut h = History::new(Schedule::with_builtin_categories("T"));
            let done = add_scenes(&script.scenes, &mut h).unwrap();
            assert_eq!(
                (done.scenes, done.new_elements, done.new_categories),
                (2, 7, 1)
            );
            let s = h.schedule();
            let first = s.sheets().next().unwrap();
            assert_eq!(
                (first.int_ext.as_str(), first.set.as_str()),
                ("INT", "CAFÉ")
            );
            assert_eq!(first.description, "Ana says: run. They run.");
            assert_eq!(
                (first.script_day.as_str(), first.pages),
                ("NIGHT 1", PageCount::new(1, 4))
            );
            let second = s.sheets().nth(1).unwrap();
            assert_eq!(second.pages, PageCount::new(3, 0));
            assert_eq!(second.elements[1].quantity, Some(15));
            assert!(s.categories().any(|c| c.name == "Camera/Grip"));
        }
        assert!(read("Just a note: nothing here.").is_none());
    }

    #[test]
    fn mac_roman_text_is_read() {
        assert_eq!(MAC_ROMAN.chars().count(), 128);
        let mac = b"SCENE: 1\rSET: CAF\x83 \xD2X\xD3\r";
        assert_eq!(read(&decode(mac)).unwrap().scenes[0].set, "CAFÉ “X”");
        assert_eq!(decode("CAFÉ".as_bytes()), "CAFÉ");
    }
}

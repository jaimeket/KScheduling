//! Version 1 files open with nothing lost. The files in `tests/data` were written by the version 1
//! app. Each is read here as plain JSON and compared, field by field, with what loading gives, so
//! the check does not trust the code it is checking.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;

use ksched_core::{HeaderKey, Schedule};
use ksched_io::{FORMAT_VERSION, from_bytes, load, new_from_template, save, to_bytes};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const HEADER: [(&str, HeaderKey); 8] = [
    ("int_ext", HeaderKey::IntExt),
    ("set", HeaderKey::Set),
    ("time_of_day", HeaderKey::TimeOfDay),
    ("location", HeaderKey::Location),
    ("unit", HeaderKey::Unit),
    ("script_day", HeaderKey::ScriptDay),
    ("sequence", HeaderKey::Sequence),
    ("episode", HeaderKey::Episode),
];

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name)
}

fn entries(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            (f.name().unwrap().to_string(), data)
        })
        .collect()
}

fn json_of(bytes: &[u8], entry: &str) -> Value {
    serde_json::from_slice(&entries(bytes)[entry]).unwrap()
}

fn version_of(bytes: &[u8]) -> u64 {
    json_of(bytes, "meta.json")["format_version"]
        .as_u64()
        .unwrap()
}

/// Everything in `old` is in `new`, with the same value. `new` may have more.
fn assert_kept(old: &Value, new: &Value, at: &str) {
    match (old, new) {
        (Value::Object(o), Value::Object(n)) => {
            for (key, value) in o {
                let at = format!("{at}.{key}");
                let found = n.get(key).unwrap_or_else(|| panic!("{at} is lost"));
                assert_kept(value, found, &at);
            }
        }
        (Value::Array(o), Value::Array(n)) => {
            assert_eq!(o.len(), n.len(), "{at}");
            for (i, (a, b)) in o.iter().zip(n).enumerate() {
                assert_kept(a, b, &format!("{at}[{i}]"));
            }
        }
        _ => assert_eq!(old, new, "{at}"),
    }
}

/// Compares a version 1 file with the schedule it loads as, and returns that schedule.
fn check(bytes: &[u8]) -> Schedule {
    assert_eq!(version_of(bytes), 1);
    let mut old = json_of(bytes, "schedule.json");
    let schedule = from_bytes(bytes).unwrap();
    schedule.check_invariants().unwrap();
    let v2 = to_bytes(&schedule).unwrap();
    let new = json_of(&v2, "schedule.json");

    let mut distinct: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let texts: Vec<Value> = old["sheets"]
        .as_object()
        .unwrap()
        .values()
        .cloned()
        .collect();
    for sheet in old["sheets"].as_object_mut().unwrap().values_mut() {
        let sheet = sheet.as_object_mut().unwrap();
        let id = sheet["id"].to_string();
        for (field, key) in HEADER {
            // The eight header texts are now elements: the sheet names one, or none if it was blank.
            let text = sheet.remove(field).unwrap();
            let text = text.as_str().unwrap().trim().to_lowercase();
            let element = new["sheets"][&id]["header"]
                .get(serde_json::to_value(key).unwrap().as_str().unwrap());
            if text.is_empty() {
                assert!(element.is_none(), "sheet {id} {field}");
                continue;
            }
            let element = &new["elements"][element.unwrap().to_string()];
            assert_eq!(
                element["name"].as_str().unwrap().to_lowercase(),
                text,
                "sheet {id} {field}"
            );
            let category = &new["categories"][element["category"].to_string()];
            assert_eq!(category["builtin"], key.key());
            let names = distinct.entry(field).or_default();
            if !names.contains(&text) {
                names.push(text);
            }
        }
        // Element IDs are now assignments, in the same order, each counting as one.
        let ids = sheet["elements"].as_array().unwrap().clone();
        sheet["elements"] = ids
            .iter()
            .map(|id| json!({"element": id, "in_daily_qty": true}))
            .collect();
        for a in new["sheets"][&id]["elements"].as_array().unwrap() {
            assert_eq!(a.get("quantity"), None);
        }
    }
    // What the screens read is the same text too.
    for (old, now) in texts.iter().zip(schedule.sheets()) {
        for (field, key) in HEADER {
            assert_eq!(
                old[field].as_str().unwrap().trim().to_lowercase(),
                now.header_text(key).to_lowercase()
            );
        }
    }
    // The counter moves on, since there are more elements.
    let next = old.as_object_mut().unwrap().remove("next_id").unwrap();
    assert!(new["next_id"].as_u64() >= next.as_u64());
    assert_kept(&old, &new, "schedule");

    // Nothing appeared out of nowhere: 8 categories, and one element for each distinct text.
    let count = |v: &Value, key: &str| v[key].as_object().unwrap().len();
    assert_eq!(count(&new, "categories"), count(&old, "categories") + 8);
    assert_eq!(
        count(&new, "elements"),
        count(&old, "elements") + distinct.values().map(Vec::len).sum::<usize>()
    );
    assert_eq!(count(&new, "sheets"), count(&old, "sheets"));

    // Pictures are the same bytes.
    let (before, after) = (entries(bytes), entries(&v2));
    for (name, picture) in before.iter().filter(|(n, _)| n.starts_with("images/")) {
        assert_eq!(after.get(name), Some(picture), "{name}");
    }

    // From here on the file is version 2, and what is saved is exactly what is read.
    assert_eq!(version_of(&v2), u64::from(FORMAT_VERSION));
    let again = from_bytes(&v2).unwrap();
    assert_eq!(again, schedule);
    assert_eq!(to_bytes(&again).unwrap(), v2);
    schedule
}

#[test]
fn a_version_1_file_opens_with_every_field() {
    let s = check(&fs::read(data("every-field-v1.ksched")).unwrap());
    // `Stage 1` and `STAGE 1` are one place, and so are `Old Station ` and `Old station`.
    let location = s.header_category(HeaderKey::Location).unwrap().id;
    let mut names: Vec<&str> = s
        .elements()
        .filter(|e| e.category == location)
        .map(|e| e.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Old Station", "Stage 1"]);
}

/// The rest of what version 1 could hold: banners, events, links, rules, pictures and dates.
#[test]
fn a_version_1_file_with_every_other_part_filled_opens_too() {
    let original = fs::read(data("every-field-v1.ksched")).unwrap();
    let mut s = json_of(&original, "schedule.json");
    let ids: Vec<Value> = s["elements"]
        .as_object()
        .unwrap()
        .values()
        .map(|e| e["id"].clone())
        .collect();
    let (a, b) = (ids[0].to_string(), ids[1].clone());
    let picture = b"the bytes of a picture".to_vec();
    let hash = blake3::hash(&picture).to_hex().to_string();

    s["holidays"] = json!(["2027-03-19"]);
    s["move_days"] = json!(["2027-03-08"]);
    s["production"] = json!({"title": "T", "company": "C", "producer": "P", "director": "D",
        "first_ad": "A", "prepared_by": "B"});
    s["images"] = json!({&hash: {"hash": hash, "name": "still.png", "ext": "png"}});
    let element = &mut s["elements"][&a];
    element["board_id"] = json!("3(m)");
    element["id_locked"] = json!(true);
    element["exclude_from_board"] = json!(true);
    element["allow_hold_days"] = json!(true);
    element["properties"] = json!({"Agent": "ACME"});
    element["images"] = json!([hash]);
    element["links"] = json!([{"target": b, "scope": {"Only": ["101"]}}]);
    let category = s["categories"].as_object_mut().unwrap();
    let category = category.values_mut().next().unwrap();
    category["property_schema"] = json!(["Agent"]);
    category["min_days_drop_pickup"] = json!(4);
    let sheet = s["sheets"].as_object_mut().unwrap();
    sheet.values_mut().next().unwrap()["images"] = json!([hash]);
    let next = s["next_id"].as_u64().unwrap();
    s["next_id"] = json!(next + 1);
    let board = &mut s["boards"][0];
    board["banners"] = json!({next.to_string():
        {"id": next, "text": "LUNCH", "size": "Thin", "duration_minutes": 45}});
    let days = board["day_breaks"].as_object_mut().unwrap();
    days.values_mut().next().unwrap()["label"] = json!("First day");
    let sub = &mut board["sub_boards"][0];
    sub["items"]
        .as_array_mut()
        .unwrap()
        .insert(1, json!({"Banner": next}));
    sub["settings"]["off_days"] = json!(["2027-03-05"]);
    sub["dood_rules"] = json!({&a: {"allow_hold": true, "allow_drop": true, "min_days": 2}});

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in [
        (
            "meta.json".to_string(),
            entries(&original)["meta.json"].clone(),
        ),
        ("schedule.json".into(), serde_json::to_vec(&s).unwrap()),
        (format!("images/{hash}.png"), picture),
    ] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&content).unwrap();
    }
    check(&zip.finish().unwrap().into_inner());
}

#[test]
fn a_version_1_template_opens() {
    let path = data("template-v1.kstemplate");
    check(&fs::read(&path).unwrap());
    let s = new_from_template(&path, "Next").unwrap();
    s.check_invariants().unwrap();
    assert_eq!((s.name(), s.sheets().count()), ("Next", 0));
    assert_eq!(s.header_categories().count(), 8);
}

#[test]
fn the_first_save_over_a_version_1_file_keeps_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Film.ksched");
    let original = fs::read(data("every-field-v1.ksched")).unwrap();
    fs::write(&file, &original).unwrap();
    // Not ours: it only happens to have the name we want.
    let taken = dir.path().join("Film (format 1).ksched");
    fs::write(&taken, b"something else").unwrap();

    let s = load(&file).unwrap();
    save(&file, &s).unwrap();
    let copy = dir.path().join("Film (format 1) 2.ksched");
    assert_eq!(fs::read(&copy).unwrap(), original);
    assert_eq!(fs::read(&taken).unwrap(), b"something else");
    assert_eq!(version_of(&fs::read(&file).unwrap()), 2);
    assert_eq!(load(&file).unwrap(), s);

    // Later saves, and the same old file again, make no more copies.
    save(&file, &s).unwrap();
    fs::write(&file, &original).unwrap();
    save(&file, &s).unwrap();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
}

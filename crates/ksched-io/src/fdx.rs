//! Final Draft `.fdx` import (plan M2).
//!
//! Each scene heading becomes a sheet (I/E, set, time of day, scene number, page length);
//! each speaking character in the scene becomes a Cast Members element on that sheet. New
//! characters are matched to existing elements by name, ignoring case.
//!
//! Tags are read from `TagData`: categories, definitions (a name in a category) and tags, whose
//! numbers are on the pieces of text. Final Draft does not document this. It was worked out from how
//! other open programs read it, and not yet checked against a file with tags.
//!
//! The whole import is one compound command, so a single undo removes it.

use std::collections::HashMap;

use ksched_core::History;
use ksched_core::command::CommandError;
use thiserror::Error;

pub use crate::scene::ImportSummary;
use crate::scene::{CAST, ScriptScene, Tagged, add_scenes};
use crate::script::Script;

#[derive(Debug, Error)]
pub enum FdxError {
    #[error("not a Final Draft file: {0}")]
    Xml(#[from] roxmltree::Error),
    #[error("not a Final Draft file (no <FinalDraft> root)")]
    NotFdx,
    #[error(transparent)]
    Command(#[from] CommandError),
}

/// A scene heading split into its parts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heading {
    pub int_ext: String,
    pub set: String,
    pub time_of_day: String,
}

const PREFIXES: [(&str, &str); 6] = [
    ("INT./EXT.", "INT/EXT"),
    ("INT/EXT", "INT/EXT"),
    ("I/E", "INT/EXT"),
    ("INT.", "INT"),
    ("EXT.", "EXT"),
    ("INT ", "INT"),
];

/// `INT.` -> `INT`, `I/E` -> `INT/EXT`. Anything else is only put in capitals.
pub(crate) fn int_ext(text: &str) -> String {
    let upper = text.trim().trim_end_matches('.').to_uppercase();
    let known = PREFIXES
        .iter()
        .find(|(p, _)| p.trim_end_matches('.') == upper);
    known.map_or(upper, |(_, value)| (*value).into())
}

/// `INT. KITCHEN - DAY` -> INT / KITCHEN / DAY. The time of day is the text after the last
/// ` - `; a heading without one keeps everything as the set.
pub fn parse_heading(text: &str) -> Heading {
    let text = text.trim();
    let upper = text.to_uppercase();
    let mut rest = text;
    let mut int_ext = String::new();
    for (prefix, value) in PREFIXES.iter().chain([("EXT ", "EXT")].iter()) {
        if upper.starts_with(prefix) {
            int_ext = (*value).to_string();
            rest = text[prefix.len()..].trim();
            break;
        }
    }
    let (set, tod) = match rest.rsplit_once(" - ") {
        Some((set, tod)) => (set.trim(), tod.trim()),
        None => (rest, ""),
    };
    Heading {
        int_ext,
        set: set.to_uppercase(),
        time_of_day: tod.to_uppercase(),
    }
}

/// `ANA (V.O.)` -> `ANA`.
fn character_name(cue: &str) -> String {
    let base = cue.split('(').next().unwrap_or(cue);
    base.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

fn paragraph_text(p: roxmltree::Node) -> String {
    p.children()
        .filter(|n| n.has_tag_name("Text"))
        .filter_map(|n| n.text())
        .collect::<String>()
        .trim()
        .to_string()
}

fn attribute(n: roxmltree::Node, name: &str) -> String {
    n.attribute(name).unwrap_or_default().trim().to_string()
}

/// What each tag number stands for: a category and a name, one or more.
fn read_tags(doc: &roxmltree::Document) -> HashMap<String, Vec<Tagged>> {
    let all = |name| doc.descendants().filter(move |n| n.has_tag_name(name));
    let categories: HashMap<_, _> = all("TagCategory")
        .map(|n| (attribute(n, "Id"), attribute(n, "Name")))
        .collect();
    let definitions: HashMap<_, _> = all("TagDefinition")
        .filter_map(|n| {
            let category = categories.get(&attribute(n, "CatId"))?;
            let tag = Tagged::new(category, &attribute(n, "Label"));
            Some((attribute(n, "Id"), tag))
        })
        .collect();
    all("Tag")
        .map(|n| {
            let quantity = n.attribute("Quantity").and_then(|q| q.trim().parse().ok());
            let ids = n.children().filter(|c| c.has_tag_name("DefId"));
            let tags = ids.filter_map(|c| definitions.get(c.text()?.trim()));
            let tags = tags.map(|t| Tagged {
                quantity,
                ..t.clone()
            });
            (attribute(n, "Number"), tags.collect())
        })
        .collect()
}

/// The revision the script is in: its ID (what changed text is marked with) and name.
fn active_revision(doc: &roxmltree::Document) -> Option<(String, String)> {
    let set = doc.descendants().find(|n| n.has_tag_name("Revisions"))?;
    let id = attribute(set, "ActiveSet");
    let of_id = |n: &roxmltree::Node| n.has_tag_name("Revision") && attribute(*n, "ID") == id;
    let revision = set.children().find(of_id)?;
    Some((id, attribute(revision, "Name")))
}

/// Reads a Final Draft script.
pub fn read(xml: &str) -> Result<Script, FdxError> {
    let doc = roxmltree::Document::parse(xml)?;
    if !doc.root_element().has_tag_name("FinalDraft") {
        return Err(FdxError::NotFdx);
    }
    let tags = read_tags(&doc);
    let revision = active_revision(&doc);
    let mut used_tags = false;
    let mut scenes: Vec<ScriptScene> = Vec::new();
    for p in doc.descendants().filter(|n| n.has_tag_name("Paragraph")) {
        let kind = p.attribute("Type");
        if kind == Some("Scene Heading") {
            scenes.push(read_heading(p));
        }
        let Some(scene) = scenes.last_mut() else {
            continue;
        };
        if kind == Some("Character") {
            scene.tag(Tagged::new(CAST, &character_name(&paragraph_text(p))));
        }
        for text in p.children().filter(|n| n.has_tag_name("Text")) {
            let number = text.attribute("TagNumber").map(str::trim);
            for tag in number.and_then(|n| tags.get(n)).into_iter().flatten() {
                scene.tag(tag.clone());
                used_tags = true;
            }
            // Only the script itself: page headers and settings have no `Type` that we know.
            let mark = text.attribute("RevisionID").map(str::trim);
            scene.marked |= kind.is_some()
                && mark.is_some_and(|m| revision.as_ref().is_some_and(|(id, _)| id == m))
                && text.text().is_some_and(|t| !t.trim().is_empty());
        }
    }
    let has_tags = doc.descendants().any(|n| n.has_tag_name("Tag"));
    Ok(Script {
        repeated: 0,
        scenes,
        revision: revision.map(|(_, name)| name).filter(|n| !n.is_empty()),
        unread_tags: has_tags && !used_tags,
    })
}

fn read_heading(p: roxmltree::Node) -> ScriptScene {
    let text = paragraph_text(p);
    let number = Some(attribute(p, "Number")).filter(|n| !n.is_empty());
    let bare = text.trim_matches(|c: char| !c.is_alphanumeric());
    if bare.eq_ignore_ascii_case("omitted") || bare.eq_ignore_ascii_case("omit") {
        return ScriptScene {
            number,
            omitted: true,
            ..Default::default()
        };
    }
    let heading = parse_heading(&text);
    let props = p.children().find(|n| n.has_tag_name("SceneProperties"));
    let summary = props.and_then(|n| n.children().find(|c| c.has_tag_name("Summary")));
    let lines = summary.into_iter().flat_map(|n| n.descendants());
    let lines = lines.filter(|n| n.has_tag_name("Paragraph"));
    let lines: Vec<String> = lines.map(paragraph_text).collect();
    let length = props.and_then(|n| n.attribute("Length"));
    ScriptScene {
        number,
        int_ext: heading.int_ext,
        set: heading.set,
        time_of_day: heading.time_of_day,
        pages: length.and_then(|l| l.parse().ok()),
        script_pages: props.map(|n| attribute(n, "Page")).unwrap_or_default(),
        synopsis: lines.join("\n").trim().to_string(),
        ..Default::default()
    }
}

/// Imports `xml` into the schedule as one undoable step. New sheets go after the existing ones.
pub fn import(xml: &str, history: &mut History) -> Result<ImportSummary, FdxError> {
    Ok(add_scenes(&read(xml)?.scenes, history)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::{PageCount, Schedule};

    const FDX: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<FinalDraft DocumentType="Script" Template="No" Version="5">
  <Content>
    <Paragraph Type="Scene Heading" Number="1">
      <SceneProperties Length="1 2/8" Page="1" Title=""/>
      <Text>INT. KITCHEN - DAY</Text>
    </Paragraph>
    <Paragraph Type="Action"><Text>Ana cooks.</Text></Paragraph>
    <Paragraph Type="Character"><Text>ANA</Text></Paragraph>
    <Paragraph Type="Dialogue"><Text>Hello &amp; welcome.</Text></Paragraph>
    <Paragraph Type="Character"><Text>Ben (V.O.)</Text></Paragraph>
    <Paragraph Type="Character"><Text>ANA (CONT'D)</Text></Paragraph>
    <Paragraph Type="Scene Heading">
      <SceneProperties Length="3/8" Page="2" Title=""/>
      <Text>EXT. GARDEN - NIGHT</Text>
    </Paragraph>
    <Paragraph Type="Character"><Text>Ben</Text></Paragraph>
    <Paragraph Type="Character"><Text>CARLA</Text></Paragraph>
  </Content>
</FinalDraft>"#;

    fn history() -> History {
        History::new(Schedule::with_builtin_categories("Film"))
    }

    #[test]
    fn headings_are_split() {
        let h = parse_heading("INT./EXT. CAR - MOVING - DUSK");
        assert_eq!(
            (h.int_ext.as_str(), h.set.as_str(), h.time_of_day.as_str()),
            ("INT/EXT", "CAR - MOVING", "DUSK")
        );
        let h = parse_heading("ext. beach");
        assert_eq!(
            (h.int_ext.as_str(), h.set.as_str(), h.time_of_day.as_str()),
            ("EXT", "BEACH", "")
        );
        assert_eq!(character_name("Ben (V.O.)"), "BEN");
        // From a script in Spanish to the blue of a night interior.
        let h = parse_heading("Int. Cocina - Noche");
        assert_eq!(h.set, "COCINA");
        let rules = ksched_core::design::default_color_rules();
        let color = ksched_core::design::strip_color(&rules, &h.int_ext, &h.time_of_day);
        assert_eq!(color, [0x6F, 0xA3, 0xE0]);
    }

    #[test]
    fn imports_scenes_and_cast() {
        let mut h = history();
        let summary = import(FDX, &mut h).unwrap();
        assert_eq!(
            summary,
            ImportSummary {
                scenes: 2,
                new_elements: 3,
                ..Default::default()
            }
        );
        let sheets: Vec<_> = h.schedule().sheets().collect();
        assert_eq!(sheets[0].scene_number, "1");
        assert_eq!(sheets[0].set, "KITCHEN");
        assert_eq!(sheets[0].int_ext, "INT");
        assert_eq!(sheets[0].time_of_day, "DAY");
        assert_eq!(sheets[0].pages, PageCount::new(1, 2));
        assert_eq!(sheets[0].elements.len(), 2, "ANA once, BEN once");
        assert_eq!(
            sheets[1].scene_number, "2",
            "numbered when the script has no number"
        );
        assert_eq!(sheets[1].pages, PageCount::from_eighths(3));
        // BEN is the same element in both scenes.
        assert!(sheets[1].elements.contains(&sheets[0].elements[1]));
    }

    #[test]
    fn reimport_matches_existing_elements_and_undo_removes_everything() {
        let mut h = history();
        let empty = h.schedule().clone();
        import(FDX, &mut h).unwrap();
        let again = import(FDX, &mut h).unwrap();
        assert_eq!(
            again,
            ImportSummary {
                scenes: 2,
                new_elements: 0,
                ..Default::default()
            }
        );
        assert_eq!(h.schedule().panel_elements().count(), 3);
        let mut ids: Vec<_> = h
            .schedule()
            .panel_elements()
            .map(|e| e.board_id.clone())
            .collect();
        ids.sort();
        assert_eq!(ids, ["1", "2", "3"], "cast gets automatic Board IDs");
        assert_eq!(h.schedule().sheets().nth(2).unwrap().scene_number, "1");
        h.undo();
        h.undo();
        assert_eq!(h.schedule(), &empty);
    }

    #[test]
    fn rejects_other_xml() {
        let mut h = history();
        assert!(matches!(import("<html/>", &mut h), Err(FdxError::NotFdx)));
        assert!(matches!(import("nope", &mut h), Err(FdxError::Xml(_))));
    }

    const TAGGED: &str = r#"<FinalDraft><Content>
<Paragraph Type="Scene Heading" Number="1A"><SceneProperties Length="1" Page="3"><Summary>
<Paragraph><Text>Ana hides the key.</Text></Paragraph></Summary></SceneProperties>
<Text TagNumber="1">INT. DINER</Text><Text> - NIGHT</Text></Paragraph>
<Paragraph Type="Action"><Text TagNumber="2">Ana</Text><Text> hides a </Text>
<Text TagNumber="3" RevisionID="2">key</Text></Paragraph>
<Paragraph Type="Character"><Text>ANA</Text></Paragraph>
<Paragraph Type="Scene Heading" Number="2"><Text>OMITTED</Text></Paragraph>
<Paragraph Type="Scene Heading" Number="3"><Text>EXT. ROAD - DAY</Text></Paragraph>
<Paragraph Type="Action"><Text RevisionID="1">Old change.</Text></Paragraph></Content>
<Revisions ActiveSet="2"><Revision ID="1" Name="Blue"/><Revision ID="2" Name="Pink"/></Revisions>
<TagData><TagCategories><TagCategory Id="a" Name="Cast Members"/><TagCategory Id="b" Name="Props"/>
<TagCategory Id="c" Name="Keys"/><TagCategory Id="d" Name="Location"/></TagCategories>
<TagDefinitions><TagDefinition Id="1" CatId="a" Label="Ana"/><TagDefinition Id="2" CatId="b" Label="Silver Key"/>
<TagDefinition Id="3" CatId="c" Label="Old Key"/><TagDefinition Id="4" CatId="d" Label="Route 9"/></TagDefinitions>
<Tags><Tag Number="1"><DefId>4</DefId></Tag><Tag Number="2"><DefId>1</DefId></Tag>
<Tag Number="3" Quantity="2"><DefId>2</DefId><DefId>3</DefId></Tag></Tags></TagData></FinalDraft>"#;

    #[test]
    fn tags_revision_marks_and_omitted_scenes_are_read() {
        let script = read(TAGGED).unwrap();
        assert_eq!(
            (script.revision.as_deref(), script.unread_tags),
            (Some("Pink"), false)
        );
        let [first, cut, last] = &script.scenes[..] else {
            panic!("three scenes")
        };
        assert_eq!(first.heading(), "INT DINER - NIGHT");
        assert_eq!(first.location, "Route 9");
        assert_eq!(
            (first.synopsis.as_str(), first.script_pages.as_str()),
            ("Ana hides the key.", "3")
        );
        let tags: Vec<_> = first
            .elements
            .iter()
            .map(|t| (t.category.as_str(), t.name.as_str(), t.quantity))
            .collect();
        assert_eq!(
            tags,
            [
                ("Cast Members", "Ana", None),
                ("Props", "Silver Key", Some(2)),
                ("Keys", "Old Key", Some(2))
            ]
        );
        assert!(
            first.marked && !last.marked,
            "only the marks of the current revision"
        );
        assert!(cut.omitted && cut.number.as_deref() == Some("2"));

        let mut h = history();
        let done = import(TAGGED, &mut h).unwrap();
        assert_eq!(
            (done.scenes, done.new_elements, done.new_categories),
            (3, 3, 1)
        );
        let s = h.schedule();
        s.check_invariants().unwrap();
        assert!(s.sheets().nth(1).unwrap().is_omitted());
        // Tags that point nowhere are said, not swallowed.
        let lost = TAGGED.replace("TagNumber", "Nothing");
        assert!(read(&lost).unwrap().unread_tags);
    }
}

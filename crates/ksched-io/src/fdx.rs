//! Final Draft `.fdx` import (plan M2).
//!
//! Each scene heading becomes a sheet (I/E, set, time of day, scene number, page length);
//! each speaking character in the scene becomes a Cast Members element on that sheet. New
//! characters are matched to existing elements by name, ignoring case.
//!
//! The whole import is one compound command, so a single undo removes it.

use std::collections::HashMap;

use ksched_core::command::{Command, CommandError};
use ksched_core::{ElementId, History, PageCount, Sheet, ops};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FdxError {
    #[error("not a Final Draft file: {0}")]
    Xml(#[from] roxmltree::Error),
    #[error("not a Final Draft file (no <FinalDraft> root)")]
    NotFdx,
    #[error("the schedule has no Cast Members category")]
    NoCastCategory,
    #[error(transparent)]
    Command(#[from] CommandError),
}

/// What an import added.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub scenes: usize,
    pub new_elements: usize,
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

/// Reads `1 4/8`, `3/8` or `2`. Anything else counts as zero.
fn parse_length(s: &str) -> PageCount {
    s.parse().unwrap_or(PageCount::ZERO)
}

fn paragraph_text(p: roxmltree::Node) -> String {
    p.children()
        .filter(|n| n.has_tag_name("Text"))
        .filter_map(|n| n.text())
        .collect::<String>()
        .trim()
        .to_string()
}

struct Scene {
    number: Option<String>,
    length: PageCount,
    heading: Heading,
    characters: Vec<String>,
}

fn read_scenes(xml: &str) -> Result<Vec<Scene>, FdxError> {
    let doc = roxmltree::Document::parse(xml)?;
    if !doc.root_element().has_tag_name("FinalDraft") {
        return Err(FdxError::NotFdx);
    }
    let mut scenes: Vec<Scene> = Vec::new();
    for p in doc.descendants().filter(|n| n.has_tag_name("Paragraph")) {
        match p.attribute("Type") {
            Some("Scene Heading") => {
                let props = p.children().find(|n| n.has_tag_name("SceneProperties"));
                scenes.push(Scene {
                    number: p
                        .attribute("Number")
                        .map(str::to_string)
                        .filter(|n| !n.is_empty()),
                    length: props
                        .and_then(|n| n.attribute("Length"))
                        .map(parse_length)
                        .unwrap_or(PageCount::ZERO),
                    heading: parse_heading(&paragraph_text(p)),
                    characters: Vec::new(),
                });
            }
            Some("Character") => {
                let name = character_name(&paragraph_text(p));
                if let Some(scene) = scenes.last_mut()
                    && !name.is_empty()
                    && !scene.characters.contains(&name)
                {
                    scene.characters.push(name);
                }
            }
            _ => {}
        }
    }
    Ok(scenes)
}

/// Imports `xml` into the schedule as one undoable step. New sheets go after the existing ones.
pub fn import(xml: &str, history: &mut History) -> Result<ImportSummary, FdxError> {
    let scenes = read_scenes(xml)?;
    let cast = history
        .schedule()
        .categories()
        .find(|c| c.builtin.as_deref() == Some("cast_members"))
        .map(|c| c.id)
        .ok_or(FdxError::NoCastCategory)?;

    let mut by_name: HashMap<String, ElementId> = history
        .schedule()
        .elements()
        .filter(|e| e.category == cast)
        .map(|e| (e.name.to_lowercase(), e.id))
        .collect();
    let existing_sheets = history.schedule().sheets().count();
    let mut next_number = ops::next_board_number(history.schedule(), cast);

    let mut commands = Vec::new();
    let mut summary = ImportSummary::default();
    for (i, scene) in scenes.iter().enumerate() {
        let mut elements = Vec::new();
        for name in &scene.characters {
            let id = match by_name.get(&name.to_lowercase()) {
                Some(id) => *id,
                None => {
                    let element = ops::new_element(
                        history.schedule_mut_for_ids(),
                        cast,
                        name,
                        Some(next_number),
                    )?;
                    let id = element.id;
                    next_number += 1;
                    commands.push(Command::InsertElement(element));
                    by_name.insert(name.to_lowercase(), id);
                    summary.new_elements += 1;
                    id
                }
            };
            elements.push(id.into());
        }
        commands.push(Command::InsertSheet(Sheet {
            id: history.schedule_mut_for_ids().new_sheet_id(),
            scene_number: scene
                .number
                .clone()
                .unwrap_or_else(|| (existing_sheets + i + 1).to_string()),
            int_ext: scene.heading.int_ext.clone(),
            time_of_day: scene.heading.time_of_day.clone(),
            set: scene.heading.set.clone(),
            pages: scene.length,
            elements,
            ..Default::default()
        }));
        summary.scenes += 1;
    }
    history.execute(Command::Compound(commands))?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::Schedule;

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
    }

    #[test]
    fn imports_scenes_and_cast() {
        let mut h = history();
        let summary = import(FDX, &mut h).unwrap();
        assert_eq!(
            summary,
            ImportSummary {
                scenes: 2,
                new_elements: 3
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
                new_elements: 0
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
}

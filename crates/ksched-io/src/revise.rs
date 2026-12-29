//! Import Revisions: a new version of the script against the schedule.
//!
//! [`compare`] matches scenes by number and lists what is different. The user unticks what they do not
//! want, and [`apply`] does the rest in one undoable step: new scenes go to the Boneyard, changed ones
//! keep their place on the Board, and cut ones become Omitted.

use jiff::civil::Date;
use ksched_core::command::{Command, CommandError};
use ksched_core::{
    BoardCommand, ElementId, HeaderKey, History, PageCount, Schedule, ScriptRevision, Sheet,
    SheetId, SheetStatus, ops,
};

use crate::scene::{Builder, CAST, ImportSummary, ScriptScene, Tagged, find_category};
use crate::script::Script;

/// The usual order of the colours of script pages, in English, with the colour of the paper.
pub const COLORS: [(&str, [u8; 3]); 9] = [
    ("white", [0xFF, 0xFF, 0xFF]),
    ("blue", [0xA9, 0xCB, 0xEE]),
    ("pink", [0xF6, 0xB9, 0xC9]),
    ("yellow", [0xFA, 0xEE, 0x9A]),
    ("green", [0xB5, 0xDD, 0xAE]),
    ("goldenrod", [0xE5, 0xBE, 0x55]),
    ("buff", [0xEE, 0xDC, 0xB8]),
    ("salmon", [0xF7, 0xB2, 0x9A]),
    ("cherry", [0xDE, 0x7C, 0x87]),
];

/// The colour after the last one the schedule has. After Cherry it starts again at Blue.
pub fn next_color(s: &Schedule) -> usize {
    let last = s.revisions().last();
    let at = last.and_then(|r| COLORS.iter().position(|(_, c)| *c == r.color));
    match at {
        Some(at) if at + 1 < COLORS.len() => at + 1,
        _ => 1,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Header(HeaderKey, String, String),
    Pages(PageCount, PageCount),
    /// The new count of a scene that is several strips: the user divides it.
    PagesByHand(PageCount, PageCount),
    ScriptPages(String, String),
    Synopsis(String, String),
    Add(Tagged),
    /// A cast member with no lines in the scene any more. They may still be in it.
    Remove(ElementId, String),
    /// The scene was omitted and is in the script again.
    Restore,
    /// The script marks some of its text as changed. Nothing else shows it.
    Text,
}

impl Edit {
    /// Something to know, which `apply` cannot do.
    pub fn is_note(&self) -> bool {
        matches!(self, Edit::PagesByHand(..))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Added,
    Changed,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub kind: Kind,
    pub number: String,
    pub heading: String,
    /// Several if the scene is split into parts, or is on more than one strip.
    pub sheets: Vec<SheetId>,
    /// Where it is in the script. `None`: it is not there.
    pub scene: Option<usize>,
    /// What changed, and whether to take it.
    pub edits: Vec<(Edit, bool)>,
    pub accept: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    pub changes: Vec<Change>,
    /// Scenes that are the same.
    pub same: usize,
    /// The script has no scene numbers: scenes were matched by their headings.
    pub by_heading: bool,
}

fn plain(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// `12 pt2` -> `12`.
fn without_part(number: &str) -> Option<&str> {
    let (scene, part) = number.trim().rsplit_once(" pt")?;
    let digits = !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    digits.then_some(scene.trim())
}

/// `14` -> `14A`, `14A` -> `14B`: the first that no scene has.
fn free_number(after: &str, taken: &[String]) -> String {
    let base = after.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let base = if base.is_empty() { after } else { base };
    let mut options = ('A'..='Z').map(|c| format!("{base}{c}"));
    let free = |n: &String| !taken.contains(&plain(n));
    options.find(free).unwrap_or_else(|| after.to_string())
}

/// What the script would change. With an `episode`, only the scenes of that episode are looked at.
pub fn compare(s: &Schedule, script: &Script, episode: Option<&str>) -> Comparison {
    let of_episode = |x: &&Sheet| episode.is_none_or(|e| plain(&x.episode) == plain(e));
    let sheets: Vec<&Sheet> = s.sheets().filter(of_episode).collect();
    let by_heading = script.scenes.iter().all(|x| x.number.is_none());
    let mut left: Vec<&Sheet> = sheets.clone();
    let mut taken: Vec<String> = sheets.iter().map(|x| plain(&x.scene_number)).collect();
    let numbers = script.scenes.iter().filter_map(|x| x.number.as_deref());
    taken.extend(numbers.map(plain));

    // Numbers first, so that a scene without one cannot take the sheet of another.
    let mut matches: Vec<Vec<&Sheet>> = Vec::new();
    for scene in &script.scenes {
        let found = scene.number.as_deref().map(|n| take(&mut left, plain(n)));
        matches.push(found.unwrap_or_default());
    }
    for (scene, found) in script.scenes.iter().zip(&mut matches) {
        if scene.number.is_none() && !scene.omitted {
            let heading = plain(&scene.heading());
            let at = left.iter().position(|x| plain(&heading_of(x)) == heading);
            found.extend(at.map(|at| left.remove(at)));
        }
    }

    let mut out = Comparison {
        by_heading,
        ..Default::default()
    };
    let mut previous = String::new();
    for (at, (scene, found)) in script.scenes.iter().zip(&matches).enumerate() {
        let number = match (&scene.number, found.first()) {
            (Some(n), _) => n.clone(),
            (None, Some(sheet)) => sheet.scene_number.clone(),
            (None, None) => {
                let number = free_number(&previous, &taken);
                taken.push(plain(&number));
                number
            }
        };
        previous = number.clone();
        let change = Change {
            kind: Kind::Changed,
            number,
            heading: scene.heading(),
            sheets: found.iter().map(|x| x.id).collect(),
            scene: Some(at),
            edits: Vec::new(),
            accept: true,
        };
        let cut = found.iter().all(|x| x.is_omitted());
        if scene.omitted {
            match (found.first(), cut) {
                (Some(sheet), false) => out.changes.push(Change {
                    kind: Kind::Removed,
                    heading: heading_of(sheet),
                    ..change
                }),
                // Cut before we ever had it, or cut already.
                _ => out.same += 1,
            }
        } else if found.is_empty() {
            out.changes.push(Change {
                kind: Kind::Added,
                ..change
            });
        } else {
            let edits = edits(s, scene, found);
            if edits.is_empty() {
                out.same += 1;
            } else {
                out.changes.push(Change { edits, ..change });
            }
        }
    }
    for sheet in left.into_iter().filter(|x| !x.is_omitted()) {
        out.changes.push(Change {
            kind: Kind::Removed,
            number: sheet.scene_number.clone(),
            heading: heading_of(sheet),
            sheets: vec![sheet.id],
            scene: None,
            edits: Vec::new(),
            accept: true,
        });
    }
    out
}

fn heading_of(sheet: &Sheet) -> String {
    ScriptScene {
        int_ext: sheet.int_ext.clone(),
        set: sheet.set.clone(),
        time_of_day: sheet.time_of_day.clone(),
        ..Default::default()
    }
    .heading()
}

/// The strips of a scene: those with its number, or the parts it was split into.
fn take<'a>(left: &mut Vec<&'a Sheet>, number: String) -> Vec<&'a Sheet> {
    let exact = left.iter().any(|x| plain(&x.scene_number) == number);
    let its = |x: &Sheet| match exact {
        true => plain(&x.scene_number) == number,
        false => without_part(&x.scene_number).is_some_and(|n| plain(n) == number),
    };
    let (found, rest) = left.iter().partition(|x| its(x));
    *left = rest;
    found
}

fn edits(s: &Schedule, scene: &ScriptScene, found: &[&Sheet]) -> Vec<(Edit, bool)> {
    let first = found[0];
    let mut edits = Vec::new();
    if found.iter().all(|x| x.is_omitted()) {
        edits.push((Edit::Restore, true));
    }
    let differs = |old: &str, new: &str| !new.trim().is_empty() && plain(old) != plain(new);
    for key in HeaderKey::ALL {
        let (old, new) = (first.header_text(key), scene.header(key));
        if differs(old, new) {
            edits.push((Edit::Header(key, old.into(), new.into()), true));
        }
    }
    let pages: PageCount = found.iter().map(|x| x.pages).sum();
    if let Some(new) = scene.pages.filter(|p| *p != PageCount::ZERO && *p != pages) {
        edits.push(match found.len() {
            1 => (Edit::Pages(pages, new), true),
            _ => (Edit::PagesByHand(pages, new), false),
        });
    }
    if differs(&first.script_pages, &scene.script_pages) {
        let edit = Edit::ScriptPages(first.script_pages.clone(), scene.script_pages.clone());
        edits.push((edit, true));
    }
    if differs(&first.description, &scene.synopsis) {
        let edit = Edit::Synopsis(first.description.clone(), scene.synopsis.clone());
        edits.push((edit, true));
    }
    let names = |id: ElementId| s.element(id).map(|e| (e.category, plain(&e.name)));
    let there: Vec<_> = found.iter().flat_map(|x| x.element_ids()).collect();
    for tag in &scene.elements {
        let category = find_category(s, &tag.category).map(|c| c.id);
        let same = |id: &ElementId| {
            names(*id).is_some_and(|(c, n)| Some(c) == category && n == plain(&tag.name))
        };
        if !there.iter().any(same) {
            edits.push((Edit::Add(tag.clone()), true));
        }
    }
    if let Some(cast) = find_category(s, CAST).map(|c| c.id) {
        let is_cast = |t: &&Tagged| find_category(s, &t.category).map(|c| c.id) == Some(cast);
        let speak: Vec<String> = scene
            .elements
            .iter()
            .filter(is_cast)
            .map(|t| plain(&t.name))
            .collect();
        let mut gone: Vec<ElementId> = Vec::new();
        for id in there {
            if names(id).is_some_and(|(c, n)| c == cast && !speak.contains(&n))
                && !gone.contains(&id)
            {
                gone.push(id);
                let name = s.element(id).map_or(String::new(), |e| e.name.clone());
                edits.push((Edit::Remove(id, name), false));
            }
        }
    }
    // Somebody without lines is no news by itself: it was so when the scene was broken down.
    if edits.iter().all(|(e, _)| matches!(e, Edit::Remove(..))) {
        if !scene.marked {
            return Vec::new();
        }
        edits.insert(0, (Edit::Text, true));
    }
    edits
}

/// Makes the accepted changes, in one undoable step. The scenes get the revision.
pub fn apply(
    history: &mut History,
    script: &Script,
    comparison: &Comparison,
    revision: (&str, [u8; 3], Option<Date>),
    episode: Option<&str>,
) -> Result<ImportSummary, CommandError> {
    let changes: Vec<&Change> = comparison.changes.iter().filter(|c| c.accept).collect();
    if changes.is_empty() {
        return Ok(ImportSummary::default());
    }
    let (name, color, date) = revision;
    let mut all = history.schedule().revisions().to_vec();
    let id = history.schedule_mut_for_ids().new_revision_id();
    all.push(ScriptRevision {
        id,
        name: name.trim().into(),
        color,
        date,
    });
    let mut b = Builder::new(history);
    b.commands
        .push(Command::Board(BoardCommand::SetRevisions(all)));
    for change in changes {
        match (
            change.kind,
            change.scene.and_then(|at| script.scenes.get(at)),
        ) {
            (Kind::Added, Some(scene)) => {
                let mut sheet = b.sheet(scene, change.number.clone())?;
                sheet.revision = Some(id);
                if let Some(episode) = episode.filter(|_| sheet.episode.is_empty()) {
                    sheet.episode = episode.into();
                }
                b.commands.push(Command::InsertSheet(sheet));
            }
            (Kind::Added, None) => {}
            (Kind::Removed, _) => {
                for sheet in &change.sheets {
                    let cut = ops::set_omitted(b.history.schedule(), *sheet, true)?;
                    let Command::Compound(steps) = cut else {
                        continue;
                    };
                    for step in steps {
                        b.commands.push(match step {
                            Command::UpdateSheet(sheet) => Command::UpdateSheet(Sheet {
                                revision: Some(id),
                                ..sheet
                            }),
                            other => other,
                        });
                    }
                }
            }
            (Kind::Changed, _) => {
                for (at, sheet) in change.sheets.iter().enumerate() {
                    let sheet = b.history.schedule().sheet(*sheet);
                    let mut sheet = sheet.ok_or(CommandError::NoSheet)?.clone();
                    sheet.revision = Some(id);
                    for (edit, _) in change.edits.iter().filter(|(_, accept)| *accept) {
                        make(&mut b, &mut sheet, edit, at == 0)?;
                    }
                    b.commands.push(Command::UpdateSheet(sheet));
                }
            }
        }
    }
    b.finish()
}

fn make(b: &mut Builder, sheet: &mut Sheet, edit: &Edit, first: bool) -> Result<(), CommandError> {
    match edit {
        // A part may have a set of its own: only what was the same as in the first one changes.
        Edit::Header(key, old, new) => {
            if plain(sheet.header_text(*key)) == plain(old) {
                *sheet.header_text_mut(*key) = new.clone();
            }
        }
        Edit::Pages(_, new) => sheet.pages = *new,
        Edit::ScriptPages(_, new) => sheet.script_pages = new.clone(),
        Edit::Synopsis(old, new) => {
            if plain(&sheet.description) == plain(old) {
                sheet.description = new.clone();
            }
        }
        // Which part they are in, only the user knows.
        Edit::Add(tag) if first => {
            let new = b.assignment(tag)?;
            if !sheet.has(new.element) {
                sheet.elements.push(new);
            }
        }
        Edit::Add(_) => {}
        Edit::Remove(id, _) => sheet.elements.retain(|a| a.element != *id),
        Edit::Restore => sheet.status = SheetStatus::Active,
        Edit::Text | Edit::PagesByHand(..) => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::add_scenes;
    use jiff::civil::date;
    use ksched_core::Item;

    fn scene(number: &str, set: &str, eighths: u32, cast: &[&str]) -> ScriptScene {
        let mut scene = ScriptScene {
            number: Some(number.into()).filter(|n: &String| !n.is_empty()),
            int_ext: "INT".into(),
            set: set.into(),
            time_of_day: "DAY".into(),
            pages: Some(PageCount::from_eighths(eighths)),
            ..Default::default()
        };
        cast.iter().for_each(|c| scene.tag(Tagged::new(CAST, c)));
        scene
    }

    fn script(scenes: Vec<ScriptScene>) -> Script {
        Script {
            scenes,
            ..Default::default()
        }
    }

    fn first_draft() -> Vec<ScriptScene> {
        vec![
            scene("1", "KITCHEN", 8, &["ANA", "BEN"]),
            scene("2", "ROOF", 4, &["ANA"]),
            scene("3", "GARDEN", 6, &["BEN"]),
        ]
    }

    /// The first draft, with all its strips on the Sub-Board.
    fn world() -> History {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        add_scenes(&first_draft(), &mut h).unwrap();
        let (board, sub) = place(&h);
        let ids: Vec<SheetId> = h.schedule().sheets().map(|s| s.id).collect();
        for (index, id) in ids.into_iter().enumerate() {
            let item = Item::Strip(id);
            let to = BoardCommand::MoveItem {
                board,
                item,
                sub,
                index,
            };
            h.execute(Command::Board(to)).unwrap();
        }
        h
    }

    fn place(h: &History) -> (ksched_core::BoardId, ksched_core::SubBoardId) {
        let board = &h.schedule().boards()[0];
        (board.id, board.sub_boards[0].id)
    }

    const BLUE: (&str, [u8; 3], Option<Date>) = ("Blue", COLORS[1].1, Some(date(2027, 1, 5)));

    fn kinds(c: &Comparison) -> Vec<(Kind, &str)> {
        c.changes
            .iter()
            .map(|c| (c.kind, c.number.as_str()))
            .collect()
    }

    #[test]
    fn the_same_script_changes_nothing() {
        let h = world();
        let c = compare(h.schedule(), &script(first_draft()), None);
        assert_eq!((c.changes.len(), c.same, c.by_heading), (0, 3, false));
    }

    #[test]
    fn added_changed_and_removed_scenes_in_one_undo_step() {
        let mut h = world();
        let before = h.schedule().clone();
        let new = script(vec![
            scene("1", "KITCHEN", 10, &["ANA", "CARLA"]),
            scene("1A", "HALL", 2, &["DIEGO"]),
            scene("2", "Roof", 4, &["ANA"]),
        ]);
        let c = compare(h.schedule(), &new, None);
        use Kind::{Added, Changed, Removed};
        assert_eq!(kinds(&c), [(Changed, "1"), (Added, "1A"), (Removed, "3")]);
        assert_eq!(c.same, 1, "case is not a change");
        let ticks: Vec<bool> = c.changes[0].edits.iter().map(|e| e.1).collect();
        assert_eq!(
            ticks,
            [true, true, false],
            "pages, Carla, and Ben who may just be silent"
        );

        let done = apply(&mut h, &new, &c, BLUE, None).unwrap();
        assert_eq!((done.scenes, done.new_elements), (1, 2));
        let s = h.schedule();
        s.check_invariants().unwrap();
        let (board, sub) = place(&h);
        let on_board = &s.board(board).unwrap().sub_board(sub).unwrap().items;
        assert_eq!(on_board.len(), 2, "1 and 2 keep their place");
        let sheet = |n: &str| s.sheets().find(|x| x.scene_number == n).unwrap();
        assert_eq!(
            (sheet("1").pages.eighths(), sheet("1").elements.len()),
            (10, 3)
        );
        assert!(sheet("3").is_omitted() && !sheet("1A").is_omitted());
        assert_eq!(on_board[0], Item::Strip(sheet("1").id));
        assert!(sheet("1A").revision.is_some() && sheet("2").revision.is_none());
        assert_eq!(s.revisions()[0].name, "Blue");
        assert_eq!(COLORS[next_color(s)].0, "pink");
        // A second look finds nothing new.
        assert_eq!(compare(s, &new, None).changes, []);
        assert!(h.undo());
        assert_eq!(h.schedule(), &before);
    }

    #[test]
    fn only_what_is_ticked_is_done() {
        let mut h = world();
        let new = script(vec![
            scene("1", "PANTRY", 10, &["ANA", "BEN"]),
            scene("2", "ROOF", 4, &["ANA"]),
        ]);
        let mut c = compare(h.schedule(), &new, None);
        c.changes[0].edits[0].1 = false;
        c.changes[1].accept = false;
        apply(&mut h, &new, &c, BLUE, None).unwrap();
        let first = h.schedule().sheets().next().unwrap();
        assert_eq!((first.set.as_str(), first.pages.eighths()), ("KITCHEN", 10));
        assert!(h.schedule().sheets().all(|s| !s.is_omitted()));
        c.changes.iter_mut().for_each(|c| c.accept = false);
        let before = h.schedule().clone();
        apply(&mut h, &new, &c, BLUE, None).unwrap();
        assert_eq!(h.schedule(), &before, "nothing taken, no revision made");
    }

    #[test]
    fn an_omitted_scene_stays_cut_and_can_come_back() {
        let mut h = world();
        let mut cut = first_draft();
        cut[1] = ScriptScene {
            number: Some("2".into()),
            omitted: true,
            ..Default::default()
        };
        let cut = script(cut);
        let c = compare(h.schedule(), &cut, None);
        assert_eq!(kinds(&c), [(Kind::Removed, "2")]);
        assert_eq!(c.changes[0].heading, "INT ROOF - DAY");
        apply(&mut h, &cut, &c, BLUE, None).unwrap();
        assert_eq!(compare(h.schedule(), &cut, None).changes, []);
        let back = script(first_draft());
        let c = compare(h.schedule(), &back, None);
        assert_eq!(c.changes[0].edits, [(Edit::Restore, true)]);
        apply(&mut h, &back, &c, BLUE, None).unwrap();
        assert!(h.schedule().sheets().all(|s| !s.is_omitted()));
    }

    #[test]
    fn a_split_scene_is_one_scene() {
        let mut h = world();
        let id = h.schedule().sheets().next().unwrap().id;
        let part = |n: &str, e| ops::ScenePart {
            scene_number: n.into(),
            pages: PageCount::from_eighths(e),
        };
        let parts = [part("1 pt1", 5), part("1 pt2", 3)];
        let cmd = ops::split_sheet(h.schedule_mut_for_ids(), id, &parts).unwrap();
        h.execute(cmd).unwrap();
        assert_eq!(
            compare(h.schedule(), &script(first_draft()), None).changes,
            []
        );
        let mut longer = first_draft();
        longer[0] = scene("1", "PANTRY", 12, &["ANA", "BEN", "CARLA"]);
        let longer = script(longer);
        let c = compare(h.schedule(), &longer, None);
        assert_eq!(c.changes[0].sheets.len(), 2);
        assert!(c.changes[0].edits.iter().any(|(e, on)| e.is_note() && !on));
        apply(&mut h, &longer, &c, BLUE, None).unwrap();
        let parts = h
            .schedule()
            .sheets()
            .filter(|s| s.scene_number.starts_with("1 "));
        let parts: Vec<_> = parts
            .map(|s| (s.set.as_str(), s.pages.eighths(), s.elements.len()))
            .collect();
        assert_eq!(parts, [("PANTRY", 5, 3), ("PANTRY", 3, 2)]);
    }

    #[test]
    fn a_script_without_numbers_is_matched_by_heading() {
        let h = world();
        let mut new = first_draft();
        new.insert(1, scene("", "HALL", 2, &[]));
        new.iter_mut().for_each(|s| s.number = None);
        let c = compare(h.schedule(), &script(new), None);
        assert!(c.by_heading);
        assert_eq!(kinds(&c), [(Kind::Added, "1A")]);
        assert_eq!(free_number("14A", &["14a".into(), "14b".into()]), "14C");
    }

    #[test]
    fn an_episode_is_compared_on_its_own() {
        let mut h = world();
        let mut other = scene("1", "STATION", 8, &[]);
        other.episode = "EP2".into();
        add_scenes(&[other.clone()], &mut h).unwrap();
        other.episode.clear();
        let new = script(vec![other, scene("2", "TRAIN", 3, &[])]);
        let c = compare(h.schedule(), &new, Some("ep2"));
        assert_eq!(
            kinds(&c),
            [(Kind::Added, "2")],
            "the other episodes are left alone"
        );
        apply(&mut h, &new, &c, BLUE, Some("EP2")).unwrap();
        let last = h.schedule().sheets().last().unwrap();
        assert_eq!((last.set.as_str(), last.episode.as_str()), ("TRAIN", "EP2"));
    }

    #[test]
    fn marked_text_counts_as_a_change_by_itself() {
        let h = world();
        let mut new = first_draft();
        new[2].marked = true;
        let c = compare(h.schedule(), &script(new), None);
        assert_eq!(c.changes[0].edits, [(Edit::Text, true)]);
    }
}

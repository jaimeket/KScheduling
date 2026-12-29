//! Plain tables for other programs: the breakdown and the Day-Out-of-Days.
//!
//! The column names are always in English, so that `ksched_io::csv` knows them again in any language.

use std::collections::HashMap;

use jiff::civil::{Date, Weekday};
use ksched_core::{BoardId, ClockTime, Schedule, SheetId, SubBoardId, ops};
use ksched_engine::{dood, shoot_calendar};

/// One line, with quotes where a cell needs them.
fn line(out: &mut String, cells: &[String]) {
    for (i, cell) in cells.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let padded = cell.trim() != cell;
        if padded || cell.contains([',', '"', '\n', '\r', ';']) {
            out.push('"');
            out.push_str(&cell.replace('"', "\"\""));
            out.push('"');
        } else {
            out.push_str(cell);
        }
    }
    // As the CSV standard and Excel have it.
    out.push_str("\r\n");
}

/// Excel takes the file for the old Windows character set without this mark.
const BOM: &str = "\u{feff}";

/// Several names in one cell. A single name with a comma gets a `;` too, to say that it is one.
fn list(names: &[String]) -> String {
    match names {
        [one] if one.contains(',') => format!("{one};"),
        _ => names.join("; "),
    }
}

/// One row for each scene, with a column for each category in use. Days and dates are those of the
/// Sub-Board of `board` the scene is on.
pub fn breakdown(s: &Schedule, board: Option<BoardId>) -> String {
    let mut days: HashMap<SheetId, (u32, Option<Date>, &str)> = HashMap::new();
    let board = board.and_then(|b| s.board(b));
    let subs = board.iter().flat_map(|b| &b.sub_boards);
    for sub in subs.filter(|x| !x.boneyard) {
        let board = board.map(|b| b.id).unwrap_or_default();
        let calendar = shoot_calendar(s, board, sub.id);
        for day in calendar.iter().flat_map(|c| &c.days) {
            for id in &day.strips {
                days.insert(*id, (day.number, day.date, &sub.name));
            }
        }
    }
    let used = |c: &&ksched_core::Category| {
        let mut on_sheets = s.sheets().flat_map(|x| x.element_ids());
        on_sheets.any(|e| s.element(e).is_some_and(|e| e.category == c.id))
    };
    let categories: Vec<_> = s.categories().filter(used).collect();
    let cast = categories
        .iter()
        .position(|c| c.builtin.as_deref() == Some("cast_members"));

    let mut out = String::from(BOM);
    let fixed = [
        "Scene",
        "Int/Ext",
        "Set",
        "Day/Night",
        "Pages",
        "Synopsis",
        "Location",
        "Script Day",
        "Sequence",
        "Episode",
        "Unit",
        "Script Pages",
        "Shoot Time",
        "Screen Time",
        "Comments",
        "Status",
        "Sub-Board",
        "Shoot Day",
        "Date",
    ];
    let mut names: Vec<String> = fixed.map(String::from).to_vec();
    if cast.is_some() {
        names.push("Cast IDs".into());
    }
    names.extend(categories.iter().map(|c| c.name.clone()));
    line(&mut out, &names);

    let mut sheets: Vec<_> = s.sheets().collect();
    sheets.sort_by(|a, b| {
        ops::natural_cmp(&a.episode, &b.episode)
            .then_with(|| ops::natural_cmp(&a.scene_number, &b.scene_number))
    });
    let time = |t: Option<ClockTime>| t.map(|t| t.to_string()).unwrap_or_default();
    for x in sheets {
        let day = days.get(&x.id);
        let status = if x.is_omitted() { "Omitted" } else { "Active" };
        let mut row = vec![
            x.scene_number.clone(),
            x.int_ext.clone(),
            x.set.clone(),
            x.time_of_day.clone(),
            x.pages.to_string(),
            x.description.clone(),
            x.location.clone(),
            x.script_day.clone(),
            x.sequence.clone(),
            x.episode.clone(),
            x.unit.clone(),
            x.script_pages.clone(),
            time(x.shoot_time),
            x.screen_time.map(|t| t.to_string()).unwrap_or_default(),
            x.comments.clone(),
            status.into(),
            day.map(|d| d.2.to_string()).unwrap_or_default(),
            day.map(|d| d.0.to_string()).unwrap_or_default(),
            day.and_then(|d| d.1)
                .map(|d| d.to_string())
                .unwrap_or_default(),
        ];
        let mut cells = Vec::new();
        for (at, c) in categories.iter().enumerate() {
            let its = x.elements.iter().filter_map(|a| {
                let e = s.element(a.element).filter(|e| e.category == c.id)?;
                let name = match a.quantity {
                    Some(n) => format!("{n} x {}", e.name),
                    None => e.name.clone(),
                };
                Some((e.board_id.clone(), name))
            });
            let (ids, names): (Vec<String>, Vec<String>) = its.unzip();
            if Some(at) == cast {
                cells.push(ids.join(", "));
            }
            cells.push(list(&names));
        }
        row.append(&mut cells);
        line(&mut out, &row);
    }
    out
}

/// One row for each element that works or has an event, with its totals and a column for each date.
/// `None` without a start date.
pub fn day_out_of_days(
    s: &Schedule,
    board: BoardId,
    sub: SubBoardId,
    week_start: Weekday,
) -> Option<String> {
    let grid = dood::compute_all(s, board, sub, week_start)?;
    if grid.needs_start_date || grid.dates.is_empty() {
        return None;
    }
    let mut out = String::from(BOM);
    let fixed = [
        "Category",
        "Board ID",
        "Element",
        "Start",
        "Finish",
        "Worked",
        "Held",
        "Total",
        "Travel",
        "Fitting",
        "Rehearsal",
    ];
    let mut names: Vec<String> = fixed.map(String::from).to_vec();
    names.extend(grid.dates.iter().map(Date::to_string));
    line(&mut out, &names);
    for row in &grid.rows {
        let Some(e) = s.element(row.element) else {
            continue;
        };
        let t = &row.tally;
        let date = |d: Option<Date>| d.map(|d| d.to_string()).unwrap_or_default();
        let category = s.category(e.category).map(|c| c.name.clone());
        let mut cells = vec![
            category.unwrap_or_default(),
            e.board_id.clone(),
            e.name.clone(),
            date(t.first),
            date(t.last),
        ];
        let totals = [
            t.worked,
            t.held,
            t.worked + t.held,
            t.travel,
            t.fitting,
            t.rehearsal,
        ];
        cells.extend(totals.map(|n| n.to_string()));
        cells.extend(row.codes.iter().map(|c| c.label(s.labels())));
        line(&mut out, &cells);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::production;
    use ksched_core::Command;

    #[test]
    fn the_breakdown_has_a_row_for_each_scene_and_its_shooting_day() {
        let f = production();
        let s = f.history.schedule();
        let text = breakdown(s, Some(s.boards()[0].id));
        let lines: Vec<&str> = text.trim_start_matches(BOM).split("\r\n").collect();
        assert!(lines[0].starts_with("Scene,Int/Ext,Set,"), "{}", lines[0]);
        assert_eq!(
            lines.len(),
            s.sheets().count() + 2,
            "names, scenes, the end"
        );
        assert!(
            lines[1].contains("KITCHEN") && lines[1].contains("2026-10-16"),
            "{}",
            lines[1]
        );
    }

    #[test]
    fn cells_are_quoted_when_they_must_be() {
        let mut out = String::new();
        line(
            &mut out,
            &[
                "a, b".into(),
                "say \"x\"".into(),
                "plain".into(),
                " p".into(),
            ],
        );
        assert_eq!(out, "\"a, b\",\"say \"\"x\"\"\",plain,\" p\"\r\n");
        assert_eq!(list(&["Coat, red".into()]), "Coat, red;");
        assert_eq!(list(&["A".into(), "B".into()]), "A; B");
    }

    #[test]
    fn the_day_out_of_days_has_codes_by_date() {
        let mut f = production();
        let (board, sub) = {
            let b = &f.history.schedule().boards()[0];
            (b.id, b.sub_boards[0].id)
        };
        let text = day_out_of_days(f.history.schedule(), board, sub, Weekday::Sunday).unwrap();
        let ana = text.lines().find(|l| l.contains(",ANA,")).unwrap();
        assert!(
            ana.starts_with("Cast Members,1,ANA,2026-10-16,2026-10-20,"),
            "{ana}"
        );
        assert!(ana.contains(",SW,") && text.lines().next().unwrap().contains("2026-10-16"));
        let mut settings = f.history.schedule().boards()[0].sub_boards[0]
            .settings
            .clone();
        settings.start_date = None;
        let id = sub;
        let set = ksched_core::BoardCommand::SetSubBoardSettings {
            board,
            id,
            settings,
        };
        f.history.execute(Command::Board(set)).unwrap();
        assert!(day_out_of_days(f.history.schedule(), board, sub, Weekday::Sunday).is_none());
    }
}

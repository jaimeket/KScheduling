//! The list of reports: the twelve of ours and those the user made, in the user's order. It is kept in
//! the schedule, and so in its templates.

use ksched_core::command::Command;
use ksched_core::{BoardCommand, History, SavedReport, Schedule};
use ksched_i18n::t;
use ksched_report::{ReportDef, ReportKind, kind_title};

/// Which report of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    BuiltIn(ReportKind),
    /// By its name, which no other has.
    Own(String),
}

impl Which {
    pub fn title(&self) -> String {
        match self {
            Which::BuiltIn(kind) => kind_title(*kind),
            Which::Own(name) => name.clone(),
        }
    }
}

/// One of ours is kept without a name, for its place in the list and its settings.
fn which(saved: &SavedReport) -> Option<Which> {
    if !saved.name.is_empty() {
        return Some(Which::Own(saved.name.clone()));
    }
    let kind = saved.settings.get("kind")?.as_str()?;
    let mut all = ReportKind::ALL.into_iter();
    all.find(|k| format!("{k:?}") == kind).map(Which::BuiltIn)
}

/// The whole list. Those of ours that are not kept yet come first.
pub fn list(s: &Schedule) -> Vec<(Which, SavedReport)> {
    let kept = s.saved_reports().iter();
    let kept: Vec<_> = kept.filter_map(|r| Some((which(r)?, r.clone()))).collect();
    let is_kept = |w: &Which| kept.iter().any(|(k, _)| k == w);
    let ours = ReportKind::ALL.map(Which::BuiltIn);
    let missing = ours.into_iter().filter(|w| !is_kept(w)).map(|w| {
        let kind = match &w {
            Which::BuiltIn(kind) => format!("{kind:?}"),
            Which::Own(_) => String::new(),
        };
        let place = SavedReport {
            name: String::new(),
            settings: serde_json::json!({ "kind": kind }),
        };
        (w, place)
    });
    missing.chain(kept.iter().cloned()).collect()
}

/// What a report looks like before anyone changes it.
pub fn usual(s: &Schedule, kind: ReportKind) -> ReportDef {
    let mut def = ReportDef::new(kind);
    if matches!(kind, ReportKind::Dood | ReportKind::DoodSummary) {
        // As in the manual: the cast, unless another category is chosen.
        let mut all = s.categories();
        let cast = all.find(|c| c.builtin.as_deref() == Some("cast_members"));
        def.categories.extend(cast.map(|c| c.id));
    }
    def
}

/// The settings a report was last saved with. `None` if it never was.
pub fn stored(s: &Schedule, which: &Which) -> Option<ReportDef> {
    let list = list(s);
    let (_, saved) = list.iter().find(|(w, _)| w == which)?;
    ReportDef::from_saved(saved)
}

/// A name no other report has.
pub fn free_name(s: &Schedule, wanted: &str) -> String {
    let wanted = match wanted.trim() {
        "" => t!("reports_screen.title"),
        name => name.to_string(),
    };
    let taken = |n: &str| name_taken(s, n, None);
    let mut numbered = (2..).map(|i| format!("{wanted} {i}"));
    match taken(&wanted) {
        true => numbered.find(|n| !taken(n)).unwrap_or(wanted),
        false => wanted,
    }
}

pub fn name_taken(s: &Schedule, name: &str, except: Option<&str>) -> bool {
    let mut names = s.saved_reports().iter().map(|r| r.name.as_str());
    names.any(|n| Some(n) != except && !n.is_empty() && n.eq_ignore_ascii_case(name.trim()))
}

/// Writes the list, changed by `change`, in one undo step.
pub fn edit(
    history: &mut History,
    change: impl FnOnce(&mut Vec<(Which, SavedReport)>),
) -> Result<(), String> {
    let mut all = list(history.schedule());
    change(&mut all);
    let reports = all.into_iter().map(|(_, r)| r).collect();
    let command = Command::Board(BoardCommand::SetSavedReports(reports));
    let done = history.execute(command);
    done.map(|_| ()).map_err(|e| e.to_string())
}

/// The name a report is kept under.
fn key(which: &Which) -> &str {
    match which {
        Which::BuiltIn(_) => "",
        Which::Own(name) => name,
    }
}

/// Keeps the settings of a report. A new one goes after `after`.
pub fn save(
    history: &mut History,
    which: &Which,
    def: &ReportDef,
    after: Option<&Which>,
) -> Result<(), String> {
    let report = def.save_as(key(which));
    edit(history, |all| {
        if let Some(own) = all.iter_mut().find(|(w, _)| w == which) {
            own.1 = report;
            return;
        }
        let at = all.iter().position(|(w, _)| Some(w) == after);
        let at = at.map_or(all.len(), |i| i + 1);
        all.insert(at, (which.clone(), report));
    })
}

/// Puts a report of ours back to its usual settings, or deletes one of the user's.
pub fn remove(history: &mut History, which: &Which) -> Result<(), String> {
    edit(history, |all| match which {
        Which::Own(_) => all.retain(|(w, _)| w != which),
        Which::BuiltIn(kind) => {
            let own = all.iter_mut().find(|(w, _)| w == which);
            if let Some((_, report)) = own {
                report.settings = serde_json::json!({ "kind": format!("{kind:?}") });
            }
        }
    })
}

pub fn rename(history: &mut History, old: &str, new: &str) -> Result<(), String> {
    edit(history, |all| {
        for (_, report) in all.iter_mut().filter(|(_, r)| r.name == old) {
            report.name = new.trim().into();
        }
    })
}

/// Moves a report to where another one is.
pub fn reorder(history: &mut History, from: &Which, to: &Which) -> Result<(), String> {
    edit(history, |all| {
        let place = |w: &Which| all.iter().position(|(x, _)| x == w);
        if let (Some(a), Some(b)) = (place(from), place(to)) {
            let moved = all.remove(a);
            all.insert(b, moved);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_keeps_order_names_and_settings_and_undoes_in_steps() {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let one = Which::BuiltIn(ReportKind::OneLine);
        let flags = Which::BuiltIn(ReportKind::RedFlag);
        assert_eq!(list(h.schedule()).len(), 12);
        reorder(&mut h, &flags, &one).unwrap();
        assert_eq!(list(h.schedule())[0].0, flags);
        assert_eq!(list(h.schedule())[1].0, one);

        let mut def = usual(h.schedule(), ReportKind::Dood);
        assert_eq!(def.categories.len(), 1);
        def.look.per_episode = true;
        let mine = Which::Own("Cast by episode".into());
        save(&mut h, &mine, &def, Some(&one)).unwrap();
        assert_eq!(list(h.schedule())[2].0, mine);
        assert_eq!(stored(h.schedule(), &mine), Some(def.clone()));
        assert_eq!(
            free_name(h.schedule(), "cast by EPISODE"),
            "cast by EPISODE 2"
        );
        rename(&mut h, "Cast by episode", "Block").unwrap();
        assert!(stored(h.schedule(), &mine).is_none());

        // One of ours goes back to usual, and keeps its place.
        save(&mut h, &one, &ReportDef::new(ReportKind::OneLine), None).unwrap();
        assert!(stored(h.schedule(), &one).is_some());
        remove(&mut h, &one).unwrap();
        assert!(stored(h.schedule(), &one).is_none());
        assert_eq!(list(h.schedule())[1].0, one);
        let block = Which::Own("Block".into());
        remove(&mut h, &block).unwrap();
        assert_eq!(list(h.schedule()).len(), 12);
        assert!(h.undo());
        assert_eq!(list(h.schedule())[2].0, block);
        // A template has the reports too.
        let template = h.schedule().clone().into_template();
        assert_eq!(list(&template).len(), 13);
    }
}

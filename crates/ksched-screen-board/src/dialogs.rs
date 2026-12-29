//! The Board's dialogs: automatic day breaks, sort, confirmations, banner and day label,
//! rename, Sub-Board settings, and the strip designer.

use egui::vec2;
use jiff::civil::Date;
use ksched_core::command::Command;
use ksched_core::ops::{self, SortKey};
use ksched_core::{
    BoardCommand, BoardId, ClockTime, DayBreakId, History, Item, LayoutId, PageCount, Schedule,
    ScreenTime, SheetId, SubBoardId, SubBoardSettings,
};
use ksched_engine::DayLimit;
use ksched_i18n::t;
use ksched_ui::Tokens;
use ksched_ui::widgets::Named as _;

use crate::BoardScreen;
use crate::actions;
use crate::designer::{self, DesignerState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitKind {
    Pages,
    ShootTime,
    ScreenTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameTarget {
    Board(BoardId),
    SubBoard(BoardId, SubBoardId),
}

pub enum Dialog {
    None,
    AutoDays {
        kind: LimitKind,
        text: String,
        error: bool,
    },
    Sort {
        keys: [Option<SortKey>; 3],
    },
    ConfirmDelete(Vec<Item>),
    ConfirmMerge(Vec<SheetId>),
    /// A scene to split: the number and pages of each part, as typed.
    Split {
        sheet: SheetId,
        parts: Vec<(String, String)>,
    },
    /// Something that could not be done.
    Notice(String),
    DayLabel {
        board: BoardId,
        id: DayBreakId,
        text: String,
    },
    Rename {
        target: RenameTarget,
        text: String,
        error: bool,
    },
    SubSettings {
        sub: SubBoardId,
        start: String,
        week: [bool; 7],
        off_days: Vec<Date>,
        new_off: String,
        error: bool,
    },
    Designer(Box<DesignerState>),
}

impl Dialog {
    pub fn auto_days(s: &Schedule, kind: LimitKind) -> Self {
        Dialog::AutoDays {
            kind,
            text: first_limit(s, kind),
            error: false,
        }
    }

    pub fn split(s: &Schedule, sheet: SheetId) -> Self {
        match s.sheet(sheet) {
            Some(found) => Dialog::Split {
                sheet,
                parts: even_parts(&found.scene_number, found.pages, 2),
            },
            None => Dialog::None,
        }
    }

    /// Starts with the order of the template, if it has one.
    pub fn sort(s: &Schedule) -> Self {
        let usual = &s.planning().sort;
        Dialog::Sort {
            keys: match usual.is_empty() {
                true => [Some(SortKey::SceneNumber), None, None],
                false => std::array::from_fn(|i| usual.get(i).copied()),
            },
        }
    }

    pub fn rename_board(board: BoardId, name: &str) -> Self {
        Dialog::Rename {
            target: RenameTarget::Board(board),
            text: name.into(),
            error: false,
        }
    }

    pub fn rename_sub_board(board: BoardId, sub: SubBoardId, name: &str) -> Self {
        Dialog::Rename {
            target: RenameTarget::SubBoard(board, sub),
            text: name.into(),
            error: false,
        }
    }

    pub fn sub_settings(sub: SubBoardId, s: &SubBoardSettings) -> Self {
        Dialog::SubSettings {
            sub,
            start: s.start_date.map(|d| d.to_string()).unwrap_or_default(),
            week: s.working_week,
            off_days: s.off_days.iter().copied().collect(),
            new_off: String::new(),
            error: false,
        }
    }

    pub fn day_label(s: &Schedule, board: BoardId, id: DayBreakId) -> Self {
        match s.board(board).and_then(|b| b.day_break(id)) {
            Some(d) => Dialog::DayLabel {
                board,
                id,
                text: d.label.clone(),
            },
            None => Dialog::None,
        }
    }

    pub fn designer(s: &Schedule, board: BoardId, layout: LayoutId) -> Self {
        Dialog::Designer(Box::new(DesignerState::new(s, board, layout)))
    }
}

/// The limit of the template if it is of this kind, or a common one.
fn first_limit(s: &Schedule, kind: LimitKind) -> String {
    match (kind, s.planning().day_limit) {
        (LimitKind::Pages, Some(DayLimit::PageEighths(n))) => {
            PageCount::from_eighths(n).to_string()
        }
        (LimitKind::ShootTime, Some(DayLimit::ShootMinutes(n))) => {
            format!("{}:{:02}", n / 60, n % 60)
        }
        (LimitKind::ScreenTime, Some(DayLimit::ScreenSeconds(n))) => {
            ScreenTime::from_seconds(n).to_string()
        }
        _ => usual_limit(kind).into(),
    }
}

fn usual_limit(kind: LimitKind) -> &'static str {
    match kind {
        LimitKind::Pages => "4",
        LimitKind::ShootTime => "10:00",
        LimitKind::ScreenTime => "05:00",
    }
}

/// The most parts a scene can be split into at once.
const MAX_PARTS: usize = 8;

/// `count` parts with the pages divided as evenly as eighths allow.
fn even_parts(scene: &str, pages: PageCount, count: usize) -> Vec<(String, String)> {
    let (each, over) = (
        pages.eighths() / count as u32,
        pages.eighths() as usize % count,
    );
    (0..count)
        .map(|n| {
            let eighths = each + u32::from(n < over);
            (
                t!("board_split.part", scene = scene, part = n + 1),
                PageCount::from_eighths(eighths).to_string(),
            )
        })
        .collect()
}

/// `H:MM` or `HH:MM` as minutes; an empty text is zero.
pub fn parse_duration(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        return Some(0);
    }
    let (h, m) = text.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (m < 60).then_some(h * 60 + m)
}

fn limit_from(kind: LimitKind, text: &str) -> Option<DayLimit> {
    Some(match kind {
        LimitKind::Pages => DayLimit::PageEighths(text.parse::<PageCount>().ok()?.eighths()),
        LimitKind::ShootTime => {
            let t = text.parse::<ClockTime>().ok()?;
            DayLimit::ShootMinutes(u32::from(t.hour()) * 60 + u32::from(t.minute()))
        }
        LimitKind::ScreenTime => {
            DayLimit::ScreenSeconds(text.parse::<ScreenTime>().ok()?.seconds())
        }
    })
}

fn window(title: String) -> egui::Window<'static> {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
}

/// Shows the open dialog, if any, and runs what it asks for.
pub fn show(screen: &mut BoardScreen, ctx: &egui::Context, tokens: &Tokens, history: &mut History) {
    let mut dialog = std::mem::replace(&mut screen.dialog, Dialog::None);
    let Some((board, sub)) = screen.current() else {
        return;
    };
    let keep = match &mut dialog {
        Dialog::None => false,
        Dialog::AutoDays { kind, text, error } => {
            auto_days(ctx, history, board, sub, kind, text, error)
        }
        Dialog::Sort { keys } => sort(ctx, history, board, sub, keys),
        Dialog::ConfirmDelete(items) => confirm(
            ctx,
            &t!("board.delete_strips"),
            &t!("board.delete_strips_warning"),
            &t!("board_screen.confirm_delete"),
            || {
                screen.selected.clear();
                let _ = history.execute(actions::delete_items(board, items));
            },
        ),
        Dialog::ConfirmMerge(strips) => confirm(
            ctx,
            &t!("board_screen.merge"),
            &t!("board_screen.merge_warning"),
            &t!("board_screen.merge"),
            || {
                if let Some(cmd) = actions::merge_strips(history.schedule(), strips) {
                    let _ = history.execute(cmd);
                }
                screen.selected.clear();
            },
        ),
        Dialog::Split { sheet, parts } => split(ctx, history, *sheet, parts),
        Dialog::Notice(message) => notice(ctx, message),
        Dialog::DayLabel { board, id, text } => day_label(ctx, history, *board, *id, text),
        Dialog::Rename {
            target,
            text,
            error,
        } => rename(ctx, history, *target, text, error),
        Dialog::SubSettings {
            sub,
            start,
            week,
            off_days,
            new_off,
            error,
        } => sub_settings(
            ctx, history, board, *sub, start, week, off_days, new_off, error,
        ),
        Dialog::Designer(state) => designer::show(state, ctx, tokens, history),
    };
    if keep {
        screen.dialog = dialog;
    }
}

fn confirm(
    ctx: &egui::Context,
    title: &str,
    message: &str,
    action: &str,
    run: impl FnOnce(),
) -> bool {
    let mut answer = None;
    window(title.to_string()).show(ctx, |ui| {
        ui.label(message);
        answer = ksched_ui::widgets::dialog_buttons(ui, true, action);
    });
    match answer {
        Some(true) => {
            run();
            false
        }
        Some(false) => false,
        None => true,
    }
}

fn auto_days(
    ctx: &egui::Context,
    history: &mut History,
    board: BoardId,
    sub: SubBoardId,
    kind: &mut LimitKind,
    text: &mut String,
    error: &mut bool,
) -> bool {
    let mut answer = None;
    window(t!("board_screen.auto_day_breaks")).show(ctx, |ui| {
        ui.label(t!("board_screen.auto_day_breaks_help"));
        ui.horizontal(|ui| {
            for (k, label) in [
                (LimitKind::Pages, t!("board_screen.limit_pages")),
                (LimitKind::ShootTime, t!("board_screen.limit_shoot_time")),
                (LimitKind::ScreenTime, t!("board_screen.limit_screen_time")),
            ] {
                if ui.selectable_label(*kind == k, label).clicked() {
                    *kind = k;
                    *error = false;
                    *text = first_limit(history.schedule(), k);
                }
            }
        });
        ui.add(egui::TextEdit::singleline(text).desired_width(120.0))
            .named(t!("access.day_limit"));
        if *error {
            ui.colored_label(
                ui.visuals().error_fg_color,
                t!("board_screen.invalid_limit"),
            );
        }
        answer = ksched_ui::widgets::dialog_buttons(ui, true, &t!("board_screen.apply"));
    });
    match answer {
        Some(true) => match limit_from(*kind, text.trim()) {
            Some(limit) => {
                if let Ok(cmd) = ksched_engine::auto_day_breaks(history, board, sub, limit) {
                    let _ = history.execute(cmd);
                }
                false
            }
            None => {
                *error = true;
                true
            }
        },
        Some(false) => false,
        None => true,
    }
}

fn sort(
    ctx: &egui::Context,
    history: &mut History,
    board: BoardId,
    sub: SubBoardId,
    keys: &mut [Option<SortKey>; 3],
) -> bool {
    let mut answer = None;
    window(t!("board_screen.sort")).show(ctx, |ui| {
        ui.label(t!("board_screen.sort_help"));
        for (i, key) in keys.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(sort_label(i));
                egui::ComboBox::from_id_salt(("sort-key", i))
                    .selected_text(key.map_or_else(|| t!("board_screen.sort_none"), sort_key_name))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(key, None, t!("board_screen.sort_none"));
                        for k in SortKey::ALL {
                            ui.selectable_value(key, Some(k), sort_key_name(k));
                        }
                    })
                    .response
                    .named(sort_label(i));
            });
        }
        answer = ksched_ui::widgets::dialog_buttons(ui, true, &t!("board_screen.apply"));
    });
    match answer {
        Some(true) => {
            let chosen: Vec<SortKey> = keys.iter().flatten().copied().collect();
            if !chosen.is_empty()
                && let Ok(cmd) = ops::sort_sub_board(history.schedule(), board, sub, &chosen)
            {
                let _ = history.execute(cmd);
            }
            false
        }
        Some(false) => false,
        None => true,
    }
}

fn sort_key_name(k: SortKey) -> String {
    match k {
        SortKey::SceneNumber => t!("strip_fields.scene_number"),
        SortKey::IntExt => t!("scene_header.interior_exterior"),
        SortKey::Set => t!("scene_header.set"),
        SortKey::TimeOfDay => t!("scene_header.time_of_day"),
        SortKey::Location => t!("scene_header.location"),
        SortKey::Unit => t!("scene_header.unit"),
        SortKey::Sequence => t!("scene_header.sequence"),
        SortKey::Episode => t!("scene_header.episode"),
        SortKey::ScriptDay => t!("scene_header.script_day"),
    }
}

fn notice(ctx: &egui::Context, message: &str) -> bool {
    let mut open = true;
    window(t!("board_omit.title")).show(ctx, |ui| {
        ui.set_max_width(340.0);
        ui.label(message);
        ui.add_space(8.0);
        let keys = [egui::Key::Escape, egui::Key::Enter];
        let key = ui.input(|i| keys.iter().any(|k| i.key_pressed(*k)));
        if ui.button(t!("common.ok")).clicked() || key {
            open = false;
        }
    });
    open
}

fn split(
    ctx: &egui::Context,
    history: &mut History,
    sheet: SheetId,
    parts: &mut Vec<(String, String)>,
) -> bool {
    let Some(found) = history.schedule().sheet(sheet) else {
        return false;
    };
    let (scene, total) = (found.scene_number.clone(), found.pages);
    let mut answer = None;
    let mut wanted: Option<Vec<ops::ScenePart>> = None;
    window(t!("board_split.title", scene = scene)).show(ctx, |ui| {
        ui.set_max_width(380.0);
        ui.label(t!("board_split.help"));
        ui.add_space(6.0);
        let mut remove = None;
        egui::Grid::new("split-parts").show(ui, |ui| {
            ui.label(t!("strip_fields.scene_number"));
            ui.label(t!("scene_header.pages"));
            ui.end_row();
            let several = parts.len() > 2;
            for (n, (number, pages)) in parts.iter_mut().enumerate() {
                ui.add(egui::TextEdit::singleline(number).desired_width(130.0))
                    .named(t!("strip_fields.scene_number"));
                ui.add(egui::TextEdit::singleline(pages).desired_width(80.0))
                    .named(t!("scene_header.pages"));
                let icon = ksched_ui::Icon::Close;
                let name = t!("common.remove");
                if several && ksched_ui::widgets::icon_button(ui, icon, &name).clicked() {
                    remove = Some(n);
                }
                ui.end_row();
            }
        });
        if let Some(n) = remove {
            parts.remove(n);
        }
        ui.horizontal(|ui| {
            let more = egui::Button::new(t!("board_split.add_part"));
            if ui.add_enabled(parts.len() < MAX_PARTS, more).clicked() {
                let part = t!("board_split.part", scene = scene, part = parts.len() + 1);
                parts.push((part, "0".into()));
            }
            if ui.button(t!("board_split.even")).clicked() {
                *parts = even_parts(&scene, total, parts.len());
            }
        });
        let parsed: Option<Vec<ops::ScenePart>> = parts
            .iter()
            .map(|(number, pages)| {
                let pages = match pages.trim() {
                    "" => PageCount::ZERO,
                    text => text.parse().ok()?,
                };
                Some(ops::ScenePart {
                    scene_number: number.clone(),
                    pages,
                })
            })
            .collect();
        let sum = parsed.as_ref().map(|p| {
            let eighths = p.iter().map(|p| p.pages.eighths());
            PageCount::from_eighths(eighths.sum())
        });
        let error = ui.visuals().error_fg_color;
        match sum {
            None => {
                ui.colored_label(error, t!("breakdown_nav.invalid_value"));
            }
            Some(sum) if sum != total => {
                ui.colored_label(error, t!("board_split.sum", sum = sum, total = total));
            }
            Some(_) => {
                ui.label(t!("board_split.sum_ok", total = total));
                wanted = parsed;
            }
        }
        let name = t!("board_split.action");
        answer = ksched_ui::widgets::dialog_buttons(ui, wanted.is_some(), &name);
    });
    match (answer, wanted) {
        (Some(true), Some(wanted)) => {
            if let Ok(cmd) = ops::split_sheet(history.schedule_mut_for_ids(), sheet, &wanted) {
                let _ = history.execute(cmd);
            }
            false
        }
        (Some(_), _) => false,
        (None, _) => true,
    }
}

fn day_label(
    ctx: &egui::Context,
    history: &mut History,
    board: BoardId,
    id: DayBreakId,
    text: &mut String,
) -> bool {
    let mut answer = None;
    window(t!("board.day_break")).show(ctx, |ui| {
        ui.label(t!("board_screen.day_label"));
        ui.add(egui::TextEdit::singleline(text).desired_width(240.0))
            .named(t!("board_screen.day_label"));
        answer = ksched_ui::widgets::dialog_buttons(ui, true, &t!("board_screen.apply"));
    });
    match answer {
        Some(true) => {
            let day_break = ksched_core::DayBreak {
                id,
                label: text.trim().to_string(),
            };
            let _ = history.execute(Command::Board(BoardCommand::UpdateDayBreak {
                board,
                day_break,
            }));
            false
        }
        Some(false) => false,
        None => true,
    }
}

fn rename(
    ctx: &egui::Context,
    history: &mut History,
    target: RenameTarget,
    text: &mut String,
    error: &mut bool,
) -> bool {
    let mut answer = None;
    window(t!("board_screen.rename")).show(ctx, |ui| {
        ui.add(egui::TextEdit::singleline(text).desired_width(240.0))
            .named(t!("board_screen.rename"));
        if *error {
            ui.colored_label(
                ui.visuals().error_fg_color,
                t!("breakdown_nav.invalid_value"),
            );
        }
        answer = ksched_ui::widgets::dialog_buttons(ui, true, &t!("board_screen.apply"));
    });
    match answer {
        Some(true) => {
            let name = text.trim().to_string();
            let cmd = match target {
                RenameTarget::Board(id) => BoardCommand::RenameBoard { id, name },
                RenameTarget::SubBoard(board, id) => {
                    BoardCommand::RenameSubBoard { board, id, name }
                }
            };
            if history.execute(Command::Board(cmd)).is_ok() {
                false
            } else {
                *error = true;
                true
            }
        }
        Some(false) => false,
        None => true,
    }
}

#[allow(clippy::too_many_arguments)]
fn sub_settings(
    ctx: &egui::Context,
    history: &mut History,
    board: BoardId,
    sub: SubBoardId,
    start: &mut String,
    week: &mut [bool; 7],
    off_days: &mut Vec<Date>,
    new_off: &mut String,
    error: &mut bool,
) -> bool {
    let mut answer = None;
    window(t!("board_screen.sub_board_settings")).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(t!("board.start_date"));
            ui.add(
                egui::TextEdit::singleline(start)
                    .desired_width(110.0)
                    .hint_text(t!("board_screen.start_date_hint")),
            )
            .named(t!("board.start_date"));
        });
        ui.label(t!("board_screen.working_week"));
        ui.horizontal(|ui| {
            let names = [
                t!("weekdays.mon"),
                t!("weekdays.tue"),
                t!("weekdays.wed"),
                t!("weekdays.thu"),
                t!("weekdays.fri"),
                t!("weekdays.sat"),
                t!("weekdays.sun"),
            ];
            for (day, name) in week.iter_mut().zip(names) {
                ui.checkbox(day, name);
            }
        });
        ui.label(t!("board.off_days"));
        let mut remove = None;
        for (i, d) in off_days.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(d.to_string());
                if ksched_ui::widgets::icon_button(ui, ksched_ui::Icon::Close, &t!("common.remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            off_days.remove(i);
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(new_off)
                    .desired_width(110.0)
                    .hint_text(t!("board_screen.start_date_hint")),
            )
            .named(t!("board_screen.add_off_day"));
            if ui.button(t!("board_screen.add_off_day")).clicked() {
                match new_off.trim().parse::<Date>() {
                    Ok(d) => {
                        if !off_days.contains(&d) {
                            off_days.push(d);
                            off_days.sort();
                        }
                        new_off.clear();
                        *error = false;
                    }
                    Err(_) => *error = true,
                }
            }
        });
        if *error {
            ui.colored_label(
                ui.visuals().error_fg_color,
                t!("breakdown_nav.invalid_value"),
            );
        }
        answer = ksched_ui::widgets::dialog_buttons(ui, true, &t!("board_screen.apply"));
    });
    match answer {
        Some(true) => {
            let start_date = if start.trim().is_empty() {
                Ok(None)
            } else {
                start.trim().parse::<Date>().map(Some)
            };
            match start_date {
                Ok(start_date) => {
                    let settings = SubBoardSettings {
                        start_date,
                        working_week: *week,
                        off_days: off_days.iter().copied().collect(),
                    };
                    let _ = history.execute(Command::Board(BoardCommand::SetSubBoardSettings {
                        board,
                        id: sub,
                        settings,
                    }));
                    false
                }
                Err(_) => {
                    *error = true;
                    true
                }
            }
        }
        Some(false) => false,
        None => true,
    }
}

fn sort_label(i: usize) -> String {
    match i {
        0 => t!("board_screen.sort_by"),
        _ => t!("board_screen.then_by"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_parse() {
        assert_eq!(parse_duration(""), Some(0));
        assert_eq!(parse_duration("1:30"), Some(90));
        assert_eq!(parse_duration("0:45"), Some(45));
        assert_eq!(parse_duration("1:60"), None);
        assert_eq!(parse_duration("x"), None);
    }

    #[test]
    fn limits_parse_per_kind() {
        assert_eq!(
            limit_from(LimitKind::Pages, "4"),
            Some(DayLimit::PageEighths(32))
        );
        assert_eq!(
            limit_from(LimitKind::Pages, "3 4/8"),
            Some(DayLimit::PageEighths(28))
        );
        assert_eq!(
            limit_from(LimitKind::ShootTime, "10:30"),
            Some(DayLimit::ShootMinutes(630))
        );
        assert_eq!(
            limit_from(LimitKind::ScreenTime, "05:00"),
            Some(DayLimit::ScreenSeconds(300))
        );
        assert_eq!(limit_from(LimitKind::ScreenTime, "5:75"), None);
    }
}

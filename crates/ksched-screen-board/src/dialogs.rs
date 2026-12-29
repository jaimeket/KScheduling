//! The Board's dialogs: automatic day breaks, sort, confirmations, banner and day label,
//! rename, Sub-Board settings, and the strip designer.

use egui::vec2;
use jiff::civil::Date;
use ksched_core::command::Command;
use ksched_core::ops::{self, SortKey};
use ksched_core::{
    BannerId, BannerSize, BoardCommand, BoardId, ClockTime, DayBreakId, History, Item, LayoutId,
    PageCount, Schedule, ScreenTime, SheetId, SubBoardId, SubBoardSettings,
};
use ksched_engine::DayLimit;
use ksched_i18n::t;
use ksched_ui::Tokens;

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
    Banner {
        board: BoardId,
        id: BannerId,
        text: String,
        size: BannerSize,
        duration: String,
        error: bool,
    },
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
    pub fn auto_days() -> Self {
        Dialog::AutoDays {
            kind: LimitKind::Pages,
            text: "4".into(),
            error: false,
        }
    }

    pub fn sort() -> Self {
        Dialog::Sort {
            keys: [Some(SortKey::SceneNumber), None, None],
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

    pub fn banner(s: &Schedule, board: BoardId, id: BannerId) -> Self {
        match s.board(board).and_then(|b| b.banner(id)) {
            Some(b) => Dialog::Banner {
                board,
                id,
                text: b.text.clone(),
                size: b.size,
                duration: if b.duration_minutes == 0 {
                    String::new()
                } else {
                    crate::minutes_text(b.duration_minutes)
                },
                error: false,
            },
            None => Dialog::None,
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
        Dialog::Banner {
            board,
            id,
            text,
            size,
            duration,
            error,
        } => banner(ctx, history, *board, *id, text, size, duration, error),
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
                    *text = match k {
                        LimitKind::Pages => "4".into(),
                        LimitKind::ShootTime => "10:00".into(),
                        LimitKind::ScreenTime => "05:00".into(),
                    };
                }
            }
        });
        ui.add(egui::TextEdit::singleline(text).desired_width(120.0));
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
                ui.label(if i == 0 {
                    t!("board_screen.sort_by")
                } else {
                    t!("board_screen.then_by")
                });
                egui::ComboBox::from_id_salt(("sort-key", i))
                    .selected_text(key.map_or_else(|| t!("board_screen.sort_none"), sort_key_name))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(key, None, t!("board_screen.sort_none"));
                        for k in SortKey::ALL {
                            ui.selectable_value(key, Some(k), sort_key_name(k));
                        }
                    });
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

#[allow(clippy::too_many_arguments)]
fn banner(
    ctx: &egui::Context,
    history: &mut History,
    board: BoardId,
    id: BannerId,
    text: &mut String,
    size: &mut BannerSize,
    duration: &mut String,
    error: &mut bool,
) -> bool {
    let mut answer = None;
    window(t!("board.banner")).show(ctx, |ui| {
        ui.label(t!("board_screen.banner_text"));
        ui.add(egui::TextEdit::singleline(text).desired_width(280.0));
        ui.horizontal(|ui| {
            ui.label(t!("board_screen.banner_size"));
            ui.selectable_value(size, BannerSize::Standard, t!("board.banner_standard"));
            ui.selectable_value(size, BannerSize::Thin, t!("board.banner_thin"));
        });
        ui.horizontal(|ui| {
            ui.label(t!("board_screen.banner_duration"));
            ui.add(egui::TextEdit::singleline(duration).desired_width(80.0));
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
        Some(true) => match parse_duration(duration) {
            Some(minutes) => {
                // The dialog edits these three; the unit and the look stay as they are.
                let s = history.schedule();
                if let Some(old) = s.board(board).and_then(|b| b.banner(id)) {
                    let banner = ksched_core::Banner {
                        text: text.clone(),
                        size: *size,
                        duration_minutes: minutes,
                        ..old.clone()
                    };
                    let command = BoardCommand::UpdateBanner { board, banner };
                    let _ = history.execute(Command::Board(command));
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
        ui.add(egui::TextEdit::singleline(text).desired_width(240.0));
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
        ui.add(egui::TextEdit::singleline(text).desired_width(240.0));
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
            );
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
            );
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

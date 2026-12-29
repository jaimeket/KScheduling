//! One table of keyboard shortcuts: it runs them, labels the menus and fills
//! Help > Keyboard Shortcuts.

use egui::{Key, KeyboardShortcut, Modifiers, RichText, vec2};
use ksched_i18n::{t, tr};
use ksched_ui::{Tab, fonts};

use super::{Action, Shell};

const CMD: Modifiers = Modifiers::COMMAND;
const CMD_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

/// Keys, the action, and the translation key of its name.
fn app_shortcuts() -> Vec<(Modifiers, Key, Action, &'static str)> {
    vec![
        (CMD, Key::N, Action::New, "menu.new_schedule"),
        (CMD, Key::O, Action::Open, "menu.open"),
        (CMD, Key::W, Action::Close, "menu.close_schedule"),
        (
            Modifiers::CTRL,
            Key::Tab,
            Action::NextDocument,
            "documents.next",
        ),
        // Shift first: Cmd+S would match it too.
        (CMD_SHIFT, Key::S, Action::SaveAs, "menu.save_as"),
        (CMD, Key::S, Action::Save, "menu.save"),
        (CMD, Key::P, Action::Print, "menu.print"),
        (CMD, Key::Comma, Action::Preferences, "menu.preferences"),
        (CMD_SHIFT, Key::Z, Action::Redo, "menu.redo"),
        (Modifiers::CTRL, Key::Y, Action::Redo, "menu.redo"),
        (CMD, Key::Z, Action::Undo, "menu.undo"),
        (CMD, Key::K, Action::QuickAdd, "breakdown.quick_add"),
        (CMD, Key::F, Action::Find, "menu_split.find_replace"),
        (
            CMD,
            Key::Num1,
            Action::SwitchTab(Tab::Breakdown),
            "tabs.breakdown",
        ),
        (CMD, Key::Num2, Action::SwitchTab(Tab::Board), "tabs.board"),
        (
            CMD,
            Key::Num3,
            Action::SwitchTab(Tab::Calendar),
            "tabs.calendar",
        ),
        (CMD, Key::Num4, Action::SwitchTab(Tab::Dood), "tabs.dood"),
        (
            CMD,
            Key::Num5,
            Action::SwitchTab(Tab::Elements),
            "tabs.elements",
        ),
        (
            CMD,
            Key::Num6,
            Action::SwitchTab(Tab::RedFlags),
            "tabs.red_flags",
        ),
        (
            CMD,
            Key::Num7,
            Action::SwitchTab(Tab::Reports),
            "tabs.reports",
        ),
    ]
}

/// Handled by the Board itself; listed here for the Help window.
const BOARD: [(Modifiers, Key, &str); 11] = [
    (Modifiers::NONE, Key::ArrowDown, "shortcuts.move_selection"),
    (
        Modifiers::SHIFT,
        Key::ArrowDown,
        "shortcuts.extend_selection",
    ),
    (Modifiers::NONE, Key::Enter, "shortcuts.open_strip"),
    (Modifiers::NONE, Key::Escape, "shortcuts.clear_selection"),
    (CMD, Key::A, "shortcuts.select_all"),
    (CMD, Key::X, "board_screen.cut"),
    (CMD, Key::C, "board_screen.copy"),
    (CMD, Key::V, "board_screen.paste"),
    (CMD, Key::B, "board.insert_banner"),
    (CMD_SHIFT, Key::B, "board_banner.insert_unit"),
    (Modifiers::NONE, Key::Delete, "board.delete_strips"),
];

impl Shell {
    /// The action whose keys were pressed, if any.
    pub(super) fn shortcuts(&self, ctx: &egui::Context) -> Option<Action> {
        // Leave Cmd+Z and friends to the text field while one has focus.
        let typing = ctx.egui_wants_keyboard_input();
        ctx.input_mut(|i| {
            app_shortcuts().into_iter().find_map(|(m, k, a, _)| {
                let text_owned = typing && matches!(a, Action::Undo | Action::Redo);
                (!text_owned && i.consume_key(m, k)).then_some(a)
            })
        })
    }

    /// How the keys for `action` are written on this computer (`⌘N`, `Ctrl+N`).
    pub(super) fn keys_for(ctx: &egui::Context, action: &Action) -> String {
        app_shortcuts()
            .into_iter()
            .find(|s| s.2 == *action)
            .map(|(m, k, ..)| ctx.format_shortcut(&KeyboardShortcut::new(m, k)))
            .unwrap_or_default()
    }

    pub(super) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        if !self.help_open {
            return;
        }
        let mut open = true;
        egui::Window::new(t!("shortcuts.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    let group = |ui: &mut egui::Ui, title: String, rows: Vec<(String, String)>| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(title).family(fonts::semibold()));
                            egui::Grid::new(ui.id().with("keys"))
                                .num_columns(2)
                                .spacing([24.0, 4.0])
                                .show(ui, |ui| {
                                    for (keys, name) in rows {
                                        ui.label(RichText::new(keys).color(self.tokens.accent_ink));
                                        ui.label(name);
                                        ui.end_row();
                                    }
                                });
                        });
                    };
                    let keys = |m, k| ctx.format_shortcut(&KeyboardShortcut::new(m, k));
                    group(
                        ui,
                        t!("shortcuts.everywhere"),
                        app_shortcuts()
                            .into_iter()
                            .map(|(m, k, _, name)| (keys(m, k), tr(name)))
                            .collect(),
                    );
                    ui.add_space(24.0);
                    group(
                        ui,
                        t!("tabs.board"),
                        BOARD
                            .iter()
                            .map(|(m, k, name)| (keys(*m, *k), tr(name)))
                            .collect(),
                    );
                });
            });
        self.help_open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shortcut_has_a_translated_name_and_its_own_keys() {
        let mut seen = std::collections::HashSet::new();
        for (m, k, _, name) in app_shortcuts() {
            assert_ne!(tr(name), name, "{name} is not translated");
            assert!(seen.insert((m, k)), "{m:?}+{k:?} is used twice");
        }
        for (m, k, name) in BOARD {
            assert_ne!(tr(name), name, "{name} is not translated");
            assert!(seen.insert((m, k)), "{m:?}+{k:?} is used twice");
        }
    }
}

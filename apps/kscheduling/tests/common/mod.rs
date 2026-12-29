//! Shared by the tests that look at what a screen reader gets.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use kscheduling::shell::Shell;

pub fn is_control(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::CheckBox
            | Role::ComboBox
            | Role::Link
            | Role::RadioButton
            | Role::Slider
            | Role::SpinButton
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::ColorWell
    )
}

/// The controls without a name: what they are, and where.
pub fn nameless(h: &Harness<'_, Shell>) -> Vec<String> {
    let mut out = Vec::new();
    for node in h.root().children_recursive() {
        let n = node.accesskit_node();
        if !is_control(n.role()) || n.is_hidden() {
            continue;
        }
        let named = [
            n.label(),
            n.placeholder().map(str::to_string),
            n.description(),
        ];
        if named.iter().flatten().all(|s| s.trim().is_empty()) {
            out.push(format!("{:?} {:?} {:?}", n.role(), n.value(), node.rect()));
        }
    }
    out
}

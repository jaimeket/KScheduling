//! Small shared widgets, so every screen has the same buttons, menus and dialogs.

use egui::{
    Align, Layout, Response, RichText, Sense, Stroke, Ui, WidgetInfo, WidgetText, WidgetType, vec2,
};
use ksched_i18n::t;

use crate::fonts;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// A button that shows only an icon. `name` is its tooltip and its name for screen readers.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    icon_button_enabled(ui, true, icon, name)
}

pub fn icon_button_enabled(ui: &mut Ui, enabled: bool, icon: Icon, name: &str) -> Response {
    icon_button_sized(ui, enabled, icon, name, 16.0)
}

pub fn icon_button_sized(
    ui: &mut Ui,
    enabled: bool,
    icon: Icon,
    name: &str,
    size: f32,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(size + 8.0, size + 8.0), sense);
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let color = if enabled {
            v.widgets.inactive.fg_stroke.color
        } else {
            v.widgets
                .inactive
                .fg_stroke
                .color
                .gamma_multiply(v.disabled_alpha())
        };
        if enabled && (response.hovered() || response.has_focus()) {
            ui.painter()
                .rect_filled(rect, 4.0, v.widgets.hovered.weak_bg_fill);
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                4.0,
                Stroke::new(1.5, v.hyperlink_color),
                egui::StrokeKind::Inside,
            );
        }
        icons::paint(ui.painter(), rect.shrink(4.0), icon, color);
    }
    let label = name.to_string();
    response.widget_info(move || WidgetInfo::labeled(WidgetType::Button, enabled, label.clone()));
    response.on_hover_text(name)
}

/// The main action of a screen or dialog: yellow, with black text.
pub fn primary_button(ui: &mut Ui, tokens: &Tokens, text: impl Into<String>) -> Response {
    primary_button_enabled(ui, tokens, true, text)
}

pub fn primary_button_enabled(
    ui: &mut Ui,
    tokens: &Tokens,
    enabled: bool,
    text: impl Into<String>,
) -> Response {
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for (state, fill) in [
            (&mut w.inactive, tokens.accent_fill),
            (&mut w.hovered, tokens.accent_hover),
            (&mut w.active, tokens.accent_pressed),
        ] {
            state.weak_bg_fill = fill;
            state.bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, tokens.accent_edge);
            state.fg_stroke = Stroke::new(1.0, tokens.on_accent);
        }
        let text = RichText::new(text.into())
            .family(fonts::semibold())
            .color(tokens.on_accent);
        ui.add_enabled(enabled, egui::Button::new(text))
    })
    .inner
}

/// Text that acts as a button, in the accent colour (`OFF DAYS`, `SORT`).
pub fn link_button(ui: &mut Ui, tokens: &Tokens, enabled: bool, text: &str) -> Response {
    link(ui, tokens, enabled, text, false)
}

fn link(ui: &mut Ui, tokens: &Tokens, enabled: bool, text: &str, caret: bool) -> Response {
    let color = if enabled {
        tokens.accent_ink
    } else {
        tokens.text_faint
    };
    let galley = WidgetText::from(RichText::new(text).family(fonts::semibold()).size(12.5))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        );
    let caret_w = if caret { 14.0 } else { 0.0 };
    let size = vec2(galley.size().x + 12.0 + caret_w, 24.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        if enabled && (response.hovered() || response.has_focus()) {
            ui.painter().rect_filled(rect, 4.0, tokens.hover);
        }
        let at = rect.left_center() + vec2(6.0, -galley.size().y / 2.0);
        ui.painter()
            .galley_with_override_text_color(at, galley, color);
        if caret {
            let r = egui::Rect::from_center_size(
                rect.right_center() - vec2(9.0, 0.0),
                vec2(12.0, 12.0),
            );
            icons::paint(ui.painter(), r, Icon::Caret, color);
        }
    }
    let label = text.to_string();
    response.widget_info(move || WidgetInfo::labeled(WidgetType::Button, enabled, label.clone()));
    response
}

/// A drop-down in the style of [`link_button`] (`VIEW ▾`).
pub fn link_menu<R>(
    ui: &mut Ui,
    tokens: &Tokens,
    enabled: bool,
    text: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> Response {
    let response = link(ui, tokens, enabled, text, true);
    egui::Popup::menu(&response).show(add);
    response
}

/// An icon that opens a menu.
pub fn icon_menu<R>(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> Response {
    let response = icon_button(ui, icon, name);
    egui::Popup::menu(&response).show(add);
    response
}

/// `BOARD:` and the like, in front of a drop-down.
pub fn caption(ui: &mut Ui, tokens: &Tokens, text: &str) -> Response {
    ui.label(
        RichText::new(text)
            .family(fonts::semibold())
            .size(11.5)
            .color(tokens.text_dim),
    )
}

/// A list row: full width, text on the left.
pub fn list_row(ui: &mut Ui, tokens: &Tokens, selected: bool, text: &str) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), tokens.row_h), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            Some(tokens.row_selected)
        } else if response.hovered() || response.has_focus() {
            Some(tokens.hover)
        } else {
            None
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, 0.0, fill);
        }
        if selected {
            let mut bar = rect;
            bar.set_width(3.0);
            ui.painter().rect_filled(bar, 0.0, tokens.accent_ink);
        }
        ui.painter()
            .with_clip_rect(rect.intersect(ui.clip_rect()))
            .text(
                rect.left_center() + vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                text,
                egui::FontId::proportional(13.5),
                if selected {
                    tokens.text_strong
                } else {
                    tokens.text
                },
            );
    }
    let label = text.to_string();
    response.widget_info(move || {
        WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label.clone())
    });
    response
}

/// Says what a control is to a screen reader, for one that has no text of its own.
pub trait Named {
    fn named(self, name: impl Into<String>) -> Self;
}

impl Named for Response {
    fn named(self, name: impl Into<String>) -> Self {
        self.ctx
            .accesskit_node_builder(self.id, |node| node.set_label(name.into()));
        self
    }
}

/// What happened in a [`picker`] this frame.
pub struct Picked {
    pub response: Response,
    /// The option that was clicked.
    pub option: Option<usize>,
    /// Enter was pressed: use the text as it is.
    pub entered: bool,
}

/// A text box with a list of matching `options` under it: pick one with the mouse or with the arrow
/// keys and Enter, or type something new.
pub fn picker(
    ui: &mut Ui,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    width: f32,
    options: &[String],
) -> Picked {
    let open_id = id.with("open");
    let response = ui.add(
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(hint)
            .margin(egui::Margin {
                left: 5,
                right: 16,
                top: 2,
                bottom: 2,
            })
            .desired_width(width),
    );
    let response = match hint {
        "" => response,
        hint => response.named(hint),
    };
    let caret = egui::Rect::from_center_size(
        response.rect.right_center() - vec2(9.0, 0.0),
        vec2(11.0, 11.0),
    );
    let color = ui.visuals().widgets.inactive.fg_stroke.color;
    icons::paint(ui.painter(), caret, Icon::Caret, color);
    let mut out = Picked {
        option: None,
        entered: response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)),
        response,
    };
    if out.response.gained_focus() || out.response.changed() || out.response.clicked() {
        ui.data_mut(|d| d.insert_temp(open_id, true));
    }
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    // A box that a dialog gave the focus to has not opened its list: the down arrow does.
    if !open && out.response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
        open = true;
        ui.data_mut(|d| {
            d.insert_temp(open_id, true);
            d.insert_temp(id.with("at"), None::<usize>);
        });
    }
    // Tab, Enter and Esc leave the box without a click.
    let mouse = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    let by_key = out.response.lost_focus() && !mouse;
    if open {
        let needle = text.trim().to_lowercase();
        // When the box holds exactly one of the options, show them all.
        let exact = options.iter().any(|o| o.to_lowercase() == needle);
        let shown: Vec<(usize, &String)> = options
            .iter()
            .enumerate()
            .filter(|(_, o)| exact || needle.is_empty() || o.to_lowercase().contains(&needle))
            .take(200)
            .collect();
        if !shown.is_empty() {
            let at_id = id.with("at");
            let mut at = ui.data(|d| d.get_temp::<Option<usize>>(at_id)).flatten();
            if out.response.changed() || out.response.gained_focus() {
                at = None;
            }
            let last = shown.len() - 1;
            let here = out.response.has_focus();
            if here && ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                at = Some(at.map_or(0, |a| (a + 1).min(last)));
            } else if here && ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                at = at.and_then(|a| a.checked_sub(1));
            } else if out.entered
                && let Some((option, _)) = at.and_then(|a| shown.get(a))
            {
                out.option = Some(*option);
                out.entered = false;
                at = None;
            }
            ui.data_mut(|d| d.insert_temp(at_id, at));
            let list = egui::Popup::from_response(&out.response)
                .id(id.with("list"))
                // Leaving by key, nothing is drawn: Tab would give the focus to the list as it goes.
                .open(!by_key)
                .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
                .show(|ui| {
                    ui.set_min_width(out.response.rect.width().max(140.0));
                    egui::ScrollArea::vertical()
                        .max_height(240.0)
                        .show(ui, |ui| {
                            for (n, (i, o)) in shown.into_iter().enumerate() {
                                // Not for the Tab key, which goes on to the next box.
                                let row = egui::Button::selectable(at == Some(n), o);
                                let row = ui.add(row.sense(egui::Sense::CLICK));
                                if at == Some(n) && here {
                                    row.scroll_to_me(None);
                                }
                                if row.clicked() {
                                    out.option = Some(i);
                                }
                            }
                        });
                });
            if list.is_some_and(|p| p.response.clicked_elsewhere())
                && !out.response.contains_pointer()
            {
                open = false;
            }
        }
        if out.option.is_some() || out.entered || by_key {
            open = false;
        }
        if !open {
            ui.data_mut(|d| d.insert_temp(open_id, false));
        }
    }
    out
}

/// A handle to drag something by.
pub fn grip(ui: &mut Ui, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
    let color = ui.visuals().weak_text_color();
    icons::paint(ui.painter(), rect, Icon::Grip, color);
    let label = name.to_string();
    response.widget_info(move || WidgetInfo::labeled(WidgetType::Other, true, label.clone()));
    response.on_hover_text(name)
}

/// The bottom of a dialog: Cancel and the main action, at the right. `Some(true)` for the main
/// action, `Some(false)` for Cancel or Esc.
pub fn dialog_buttons(ui: &mut Ui, enabled: bool, main: &str) -> Option<bool> {
    let tokens = Tokens::of(ui.ctx());
    ui.add_space(10.0);
    let mut answer = None;
    let width = ui.min_rect().width().max(220.0);
    ui.allocate_ui_with_layout(
        vec2(width, 28.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            if primary_button_enabled(ui, &tokens, enabled, main).clicked() {
                answer = Some(true);
            }
            if ui.button(t!("common.cancel")).clicked() {
                answer = Some(false);
            }
        },
    );
    if answer.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        answer = Some(false);
    }
    answer
}

/// The buttons at the right end of a bar that wraps (`horizontal_wrapped`), added from right to left.
/// They go on a line of their own when the rest of the bar leaves no room for them.
pub fn bar_end(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let id = ui.id().with("bar-end");
    // How wide they were when last drawn: it is not known before they are.
    let before = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    if ui.available_size_before_wrap().x < before {
        ui.end_row();
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let right = ui.max_rect().right();
        add(ui);
        let width = right - ui.min_rect().left();
        if (width - before).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, width));
            ui.ctx().request_repaint();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn an_icon_button_is_found_by_its_name() {
        let mut clicked = false;
        let mut h = Harness::new_ui(|ui| {
            if icon_button(ui, Icon::Close, "Remove thing").clicked() {
                clicked = true;
            }
        });
        h.run();
        h.get_by_label("Remove thing").click();
        h.run();
        drop(h);
        assert!(clicked);
    }

    #[test]
    fn every_icon_draws_something_inside_its_box() {
        let ctx = egui::Context::default();
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), vec2(16.0, 16.0));
        for icon in Icon::ALL {
            let out = ctx.run_ui(Default::default(), |ui| {
                icons::paint(ui.painter(), rect, icon, egui::Color32::WHITE);
            });
            let mut out = out;
            out.textures_delta.clear();
            assert!(!out.shapes.is_empty(), "{icon:?}");
            for s in &out.shapes {
                let r = s.shape.visual_bounding_rect();
                assert!(rect.expand(1.0).contains_rect(r), "{icon:?}: {r:?}");
            }
        }
    }
}

#[cfg(test)]
mod picker_tests {
    use super::*;
    use egui::Key;
    use egui_kittest::Harness;

    /// The text, what was picked, and whether Enter took the text as it was.
    type State = (String, Option<usize>, bool);

    fn box_with_list() -> Harness<'static, State> {
        let options: Vec<String> = ["ANA", "BEN", "CARLA"].map(String::from).to_vec();
        let mut h = Harness::new_ui_state(
            move |ui, s: &mut State| {
                let id = egui::Id::new("cast");
                let got = picker(ui, id, &mut s.0, "Cast", 200.0, &options);
                s.1 = got.option.or(s.1);
                s.2 |= got.entered;
                let _ = ui.button("After");
            },
            State::default(),
        );
        h.ctx.memory_mut(|m| m.request_focus(egui::Id::new("cast")));
        h.run_steps(3);
        h
    }

    fn press(h: &mut Harness<'_, State>, keys: &[Key]) {
        for key in keys {
            h.key_press(*key);
            h.run_steps(2);
        }
    }

    #[test]
    fn the_arrow_keys_and_enter_pick_from_the_list() {
        let mut h = box_with_list();
        press(&mut h, &[Key::ArrowDown, Key::ArrowDown, Key::Enter]);
        assert_eq!((h.state().1, h.state().2), (Some(1), false));
        // Up again to the text itself: Enter then takes what was typed.
        let mut h = box_with_list();
        press(&mut h, &[Key::ArrowDown, Key::ArrowUp, Key::Enter]);
        assert_eq!((h.state().1, h.state().2), (None, true));
    }

    #[test]
    fn the_tab_key_goes_past_the_list() {
        let mut h = box_with_list();
        press(&mut h, &[Key::Tab]);
        use egui_kittest::kittest::Queryable as _;
        assert!(h.get_by_label("After").is_focused());
        assert_eq!(h.state().1, None);
    }
}

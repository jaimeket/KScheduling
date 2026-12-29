//! Editing a banner where it is. Every change goes into the schedule at once, so nothing typed can be
//! lost; what follows the insertion of the banner undoes together with it.

use egui::{Rect, UiBuilder, vec2};
use ksched_core::command::Command;
use ksched_core::design::Align;
use ksched_core::{
    Banner, BannerId, BannerSize, BoardCommand, BoardId, ElementId, HeaderKey, History, Schedule,
    ops,
};
use ksched_i18n::t;
use ksched_ui::strip_editor::looks;
use ksched_ui::{Tokens, widgets};

use crate::dialogs::parse_duration;

pub struct BannerEdit {
    pub id: BannerId,
    /// The banner these texts are from. When the document has another one (after an undo), they
    /// are read again.
    seen: Option<Banner>,
    text: String,
    duration: String,
    unit: String,
    /// The unit that was made together with this banner: it goes when another is chosen.
    made_unit: Option<ElementId>,
    focus: bool,
    /// The height it took when it was last drawn, and the width of the strip then.
    drawn: Option<(f32, f32)>,
}

/// What the editor asks for.
pub enum BannerChange {
    Banner(Banner),
    Unit(String),
    Close,
}

impl BannerEdit {
    pub fn new(id: BannerId, made_unit: Option<ElementId>) -> Self {
        BannerEdit {
            id,
            seen: None,
            text: String::new(),
            duration: String::new(),
            unit: String::new(),
            made_unit,
            focus: true,
            drawn: None,
        }
    }

    /// Changes with the same step undo together.
    pub fn step(id: BannerId) -> String {
        format!("banner-{}", id.0)
    }

    /// Two lines, or more where they do not fit. A guess until it has been drawn at this width.
    pub fn height(&self, width: f32) -> f32 {
        if let Some((height, at)) = self.drawn
            && (at - width).abs() < 1.0
        {
            return height;
        }
        match width {
            w if w < 520.0 => 118.0,
            w if w < 820.0 => 92.0,
            _ => 66.0,
        }
    }

    fn sync(&mut self, s: &Schedule, banner: &Banner) {
        if self.seen.as_ref() == Some(banner) {
            return;
        }
        self.text = banner.text.clone();
        if parse_duration(&self.duration) != Some(banner.duration_minutes) || self.seen.is_none() {
            self.duration = match banner.duration_minutes {
                0 => String::new(),
                minutes => crate::minutes_text(minutes),
            };
        }
        self.unit = unit_name(s, banner);
        self.seen = Some(banner.clone());
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        s: &Schedule,
        banner: &Banner,
        rect: Rect,
    ) -> Vec<BannerChange> {
        self.sync(s, banner);
        let mut changes = Vec::new();
        let mut new = banner.clone();
        ui.painter().rect_filled(rect, 0.0, tokens.panel_bg);
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            0.0,
            egui::Stroke::new(2.0, tokens.accent_ink),
            egui::StrokeKind::Inside,
        );
        let mut ui = ui.new_child(
            UiBuilder::new()
                .id_salt(("banner-editor", self.id))
                .max_rect(rect.shrink2(vec2(10.0, 7.0))),
        );
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            if banner.is_unit() {
                widgets::caption(ui, tokens, &t!("scene_header.unit"));
                let id = ui.id().with("unit");
                if std::mem::take(&mut self.focus) {
                    ui.memory_mut(|m| m.request_focus(id));
                }
                let names: Vec<String> = s
                    .header_category(HeaderKey::Unit)
                    .map(|c| ops::elements_in_order(s, c.id))
                    .unwrap_or_default()
                    .iter()
                    .map(|e| e.name.clone())
                    .collect();
                let hint = t!("board_banner.unit_hint");
                let picked = widgets::picker(ui, id, &mut self.unit, &hint, 150.0, &names);
                let left = picked.response.lost_focus() && picked.option.is_none();
                if let Some(i) = picked.option {
                    self.unit = names[i].clone();
                    changes.push(BannerChange::Unit(names[i].clone()));
                } else if left && self.unit.trim().is_empty() {
                    self.unit = unit_name(s, banner);
                } else if left && self.unit.trim() != unit_name(s, banner) {
                    changes.push(BannerChange::Unit(self.unit.trim().to_string()));
                }
            }
            let caption = widgets::caption(ui, tokens, &t!("board_screen.banner_text"));
            let left = ui.available_size_before_wrap().x;
            let width = (left - 230.0).clamp(140.0, 620.0);
            let text = ui
                .add(egui::TextEdit::singleline(&mut self.text).desired_width(width))
                .labelled_by(caption.id);
            if std::mem::take(&mut self.focus) {
                text.request_focus();
            }
            if text.changed() {
                new.text = self.text.clone();
            }
            close |= text.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let caption = widgets::caption(ui, tokens, &t!("board_screen.banner_duration"));
            let minutes = parse_duration(&self.duration);
            let mut edit = egui::TextEdit::singleline(&mut self.duration).desired_width(52.0);
            if minutes.is_none() {
                edit = edit.text_color(ui.visuals().error_fg_color);
            }
            let duration = ui.add(edit).labelled_by(caption.id);
            if let Some(minutes) = parse_duration(&self.duration) {
                new.duration_minutes = minutes;
            } else {
                duration.on_hover_text(t!("breakdown_nav.invalid_value"));
            }
        });
        ui.horizontal_wrapped(|ui| {
            looks::size(ui, "banner-size", &mut new.style.size);
            looks::font_style(ui, &mut new.style.bold, &mut new.style.italic);
            ui.add_space(6.0);
            for a in [Align::Left, Align::Center, Align::Right] {
                ui.selectable_value(&mut new.style.align, a, looks::align_name(a));
            }
            ui.add_space(6.0);
            let usual = Banner {
                style: Default::default(),
                ..new.clone()
            };
            looks::color(
                ui,
                &mut new.style.color,
                usual.fill(),
                &t!("designer.background"),
            );
            ui.add_space(6.0);
            widgets::caption(ui, tokens, &t!("board.banner_size"));
            let standard = t!("board.banner_standard");
            ui.selectable_value(&mut new.size, BannerSize::Standard, standard);
            ui.selectable_value(&mut new.size, BannerSize::Thin, t!("board.banner_thin"));
            ui.add_space(6.0);
            close |= widgets::primary_button(ui, tokens, t!("board_banner.done")).clicked();
        });
        self.drawn = Some((ui.min_rect().height().ceil() + 14.0, rect.width()));
        if new != *banner {
            self.seen = Some(new.clone());
            changes.push(BannerChange::Banner(new));
        }
        if close {
            changes.push(BannerChange::Close);
        }
        changes
    }

    /// Runs one change, as part of the step.
    pub fn apply(&mut self, history: &mut History, board: BoardId, change: BannerChange) {
        let mut commands = Vec::new();
        match change {
            BannerChange::Banner(banner) => {
                commands.push(update(board, banner));
            }
            BannerChange::Unit(name) => {
                let old = history.schedule().board(board);
                let Some(mut banner) = old.and_then(|b| b.banner(self.id)).cloned() else {
                    return;
                };
                let ids = history.schedule_mut_for_ids();
                let Ok((unit, new)) = ops::header_element(ids, HeaderKey::Unit, &name) else {
                    return;
                };
                let made = new.is_some().then_some(unit);
                commands.extend(new);
                banner.unit = Some(unit);
                commands.push(update(board, banner));
                // The unit made for this banner is not needed any more, unless something else uses it.
                if let Some(old) = self.made_unit.filter(|old| *old != unit) {
                    if !in_use(history.schedule(), old, self.id) {
                        commands.push(Command::RemoveElement(old));
                    }
                    self.made_unit = None;
                }
                self.made_unit = made.or(self.made_unit);
            }
            BannerChange::Close => return,
        }
        let _ = history.extend(&Self::step(self.id), Command::Compound(commands));
    }
}

fn update(board: BoardId, banner: Banner) -> Command {
    Command::Board(BoardCommand::UpdateBanner { board, banner })
}

fn unit_name(s: &Schedule, banner: &Banner) -> String {
    let unit = banner.unit.and_then(|id| s.element(id));
    unit.map(|e| e.name.clone()).unwrap_or_default()
}

fn in_use(s: &Schedule, unit: ElementId, except: BannerId) -> bool {
    s.sheets().any(|sheet| sheet.has(unit))
        || s.boards()
            .iter()
            .flat_map(|b| b.banners.values())
            .any(|b| b.id != except && b.unit == Some(unit))
}

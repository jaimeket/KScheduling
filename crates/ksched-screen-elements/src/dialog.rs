//! The dialog of an element, with a tab for each side of it.
//!
//! What is typed here is kept with Save & Close. Links, pictures, events and red flags change at once,
//! as they do elsewhere.

use egui::{Align2, RichText, TextEdit, vec2};
use jiff::civil::Date;
use ksched_core::command::{Command, CommandError};
use ksched_core::ops::ImageOwner;
use ksched_core::{
    BoardCommand, DoodRule, Element, ElementId, ElementLink, EpisodeScope, Event, History,
    Schedule, ops,
};
use ksched_engine::dood::{self, Usage};
use ksched_engine::shoot_calendar;
use ksched_i18n::t;
use ksched_layout::{category_name, format_date};
use ksched_screen_calendar::event_kind_name;
use ksched_screen_flags::FlagsUi;
use ksched_screen_images::ImagesUi;
use ksched_ui::widgets::Named as _;
use ksched_ui::{Icon, Tokens, fonts, widgets};

use crate::{Current, refusal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Details,
    Dood,
    Links,
    Properties,
    Images,
    Days,
    Scenes,
    Flags,
}

impl Tab {
    const ALL: [Tab; 8] = [
        Tab::Details,
        Tab::Dood,
        Tab::Links,
        Tab::Properties,
        Tab::Images,
        Tab::Days,
        Tab::Scenes,
        Tab::Flags,
    ];

    fn name(self) -> String {
        match self {
            Tab::Details => t!("elements_screen.tab_details"),
            Tab::Dood => t!("elements_screen.tab_dood"),
            Tab::Links => t!("elements_screen.tab_links"),
            Tab::Properties => t!("elements_screen.properties_values"),
            Tab::Images => t!("common.images"),
            Tab::Days => t!("elements.days_and_dates"),
            Tab::Scenes => t!("elements_screen.used_in_scenes"),
            Tab::Flags => t!("flags_ui.red_flags"),
        }
    }
}

pub struct ElementDialog {
    draft: Element,
    /// The hold and drop rule of the Sub-Board, if it has its own.
    rule: Option<DoodRule>,
    saved_rule: Option<DoodRule>,
    rule_of: Current,
    pub tab: Tab,
    pub link_target: Option<ElementId>,
    link_scope: String,
    link_retroactive: bool,
    refused: Option<CommandError>,
}

pub enum Answer {
    Open,
    Close,
    Delete,
    AddEvent(Date),
    EditEvent(Event),
}

/// What the dialog shares with the screen.
pub struct Parts<'a> {
    pub tokens: &'a Tokens,
    pub current: Current,
    pub images: &'a mut ImagesUi,
    pub flags: &'a mut FlagsUi,
    pub usage: Usage,
}

impl ElementDialog {
    pub fn new(s: &Schedule, element: ElementId, tab: Tab, current: Current) -> Option<Self> {
        let sub = current.and_then(|(board, sub)| s.board(board)?.sub_board(sub));
        let sub = sub.filter(|x| !x.boneyard);
        let rule = sub.and_then(|x| x.dood_rules.get(&element)).copied();
        Some(ElementDialog {
            draft: s.element(element)?.clone(),
            rule,
            saved_rule: rule,
            rule_of: sub.and(current),
            tab,
            link_target: None,
            link_scope: String::new(),
            link_retroactive: true,
            refused: None,
        })
    }

    #[cfg(test)]
    pub fn rename_for_test(&mut self, name: &str) {
        self.draft.name = name.into();
    }

    pub fn element(&self) -> ElementId {
        self.draft.id
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        history: &mut History,
        parts: &mut Parts,
    ) -> Answer {
        let Some(saved) = history.schedule().element(self.draft.id).cloned() else {
            return Answer::Close;
        };
        let tokens = parts.tokens;
        let header = history.schedule().header_of(saved.id).is_some();
        let mut out = Answer::Open;
        let screen = ctx.content_rect().size();
        let size = vec2(
            (screen.x - 60.0).clamp(420.0, 720.0),
            (screen.y - 90.0).clamp(240.0, 460.0),
        );
        egui::Window::new(t!("elements_screen.edit_element"))
            .collapsible(false)
            .resizable(false)
            .fixed_size(size)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let title = RichText::new(&saved.name)
                    .family(fonts::semibold())
                    .size(16.0);
                ui.label(title);
                ui.horizontal_wrapped(|ui| {
                    // A Location is not brought in by another element.
                    for tab in Tab::ALL.into_iter().filter(|t| !header || *t != Tab::Links) {
                        ui.selectable_value(&mut self.tab, tab, tab.name());
                    }
                });
                ui.separator();
                let buttons = ui.spacing().interact_size.y + 22.0;
                egui::ScrollArea::vertical()
                    .id_salt(("element-tab", self.tab.name()))
                    .auto_shrink(false)
                    .max_height((ui.available_height() - buttons).max(80.0))
                    .show(ui, |ui| {
                        let s = history.schedule();
                        match self.tab {
                            Tab::Details => self.details(ui, tokens, s),
                            Tab::Dood => self.dood(ui, tokens, s),
                            Tab::Links => self.links(ui, history, &saved),
                            Tab::Properties => self.properties(ui, tokens, s),
                            Tab::Images => {
                                let owner = ImageOwner::Element(saved.id);
                                parts.images.gallery(ui, tokens, history, owner, 110.0);
                            }
                            Tab::Days => {
                                if let Some(answer) = days(ui, s, &saved, parts) {
                                    out = answer;
                                }
                            }
                            Tab::Scenes => scenes(ui, s, &saved, parts),
                            Tab::Flags => {
                                let id = saved.id;
                                if ksched_screen_flags::element_flags(ui, tokens, history, id) {
                                    parts.flags.open_add(Some(id), None);
                                }
                            }
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(t!("elements.delete_element")).clicked() {
                        out = Answer::Delete;
                    }
                    if let Some(e) = &self.refused {
                        ui.colored_label(tokens.danger, refusal(e));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ready = !self.draft.name.trim().is_empty();
                        let save = t!("common.save_and_close");
                        if widgets::primary_button_enabled(ui, tokens, ready, save).clicked()
                            && self.save(history, &saved)
                        {
                            out = Answer::Close;
                        }
                        if ui.button(t!("common.cancel")).clicked() {
                            out = Answer::Close;
                        }
                    });
                });
            });
        out
    }

    /// Writes what the dialog edits, as one step, and leaves the rest of the element as it is now.
    fn save(&mut self, history: &mut History, saved: &Element) -> bool {
        let draft = &self.draft;
        let new = Element {
            name: draft.name.trim().to_string(),
            board_id: draft.board_id.trim().to_string(),
            id_locked: draft.id_locked,
            exclude_from_board: draft.exclude_from_board,
            allow_hold_days: draft.allow_hold_days,
            properties: draft.properties.clone(),
            ..saved.clone()
        };
        let mut commands = Vec::new();
        if &new != saved {
            commands.push(Command::UpdateElement(new));
        }
        if let Some((board, sub)) = self.rule_of.filter(|_| self.rule != self.saved_rule) {
            commands.push(Command::Board(BoardCommand::SetDoodRule {
                board,
                sub,
                element: saved.id,
                rule: self.rule.map(|r| DoodRule {
                    allow_drop: r.allow_drop && r.allow_hold,
                    ..r
                }),
            }));
        }
        if commands.is_empty() {
            return true;
        }
        self.refused = history.execute(Command::Compound(commands)).err();
        self.refused.is_none()
    }

    fn details(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        let e = &mut self.draft;
        egui::Grid::new("element-details")
            .num_columns(2)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                let name = ui.label(t!("common.name"));
                ui.add(TextEdit::singleline(&mut e.name).desired_width(320.0))
                    .labelled_by(name.id);
                ui.end_row();
                ui.label(t!("elements.category"));
                ui.label(RichText::new(category_name(s, e.category)).color(tokens.text_dim));
                ui.end_row();
                let name = ui.label(t!("elements.board_id"));
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut e.board_id).desired_width(70.0))
                        .labelled_by(name.id);
                    ui.checkbox(&mut e.id_locked, t!("elements_screen.locked"));
                });
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut e.exclude_from_board, t!("elements.exclude_from_board"));
                ui.end_row();
            });
    }

    /// Holds, and the rule of the Sub-Board when it is another.
    fn dood(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        let hold = t!("elements.allow_hold_days");
        ui.checkbox(&mut self.draft.allow_hold_days, hold);
        let help = RichText::new(t!("elements_screen.hold_help"));
        ui.label(help.color(tokens.text_dim));
        let Some((board, sub)) = self.rule_of else {
            return;
        };
        ui.add_space(10.0);
        let name = s.board(board).and_then(|b| b.sub_board(sub));
        let name = name.map_or("", |x| x.name.as_str());
        let mut own = self.rule.is_some();
        let text = t!("elements_screen.own_rule", sub = name);
        if ui.checkbox(&mut own, text).changed() {
            self.rule = own.then(|| dood::rule_for(s, board, sub, self.draft.id));
        }
        if let Some(rule) = &mut self.rule {
            ui.indent("own-rule", |ui| {
                ui.checkbox(&mut rule.allow_hold, t!("elements_screen.hold_here"));
                ui.add_enabled_ui(rule.allow_hold, |ui| {
                    ui.checkbox(&mut rule.allow_drop, t!("elements.allow_drop_pickup"));
                    ui.horizontal(|ui| {
                        ui.label(t!("elements.min_days_between_drop_pickup"));
                        ui.add(egui::DragValue::new(&mut rule.min_days).range(0..=365))
                            .named(t!("elements.min_days_between_drop_pickup"));
                    });
                });
            });
        }
    }

    fn properties(&mut self, ui: &mut egui::Ui, tokens: &Tokens, s: &Schedule) {
        let category = s.category(self.draft.category);
        let names = category.map(|c| c.property_schema.as_slice());
        let names = names.unwrap_or_default();
        if names.is_empty() {
            let text = RichText::new(t!("elements_screen.no_properties"));
            ui.label(text.color(tokens.text_dim));
        }
        egui::Grid::new("element-properties")
            .num_columns(2)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                for name in names {
                    let label = ui.label(name);
                    let value = self.draft.properties.get(name);
                    let mut text = value.cloned().unwrap_or_default();
                    let field = TextEdit::singleline(&mut text).desired_width(360.0);
                    if ui.add(field).labelled_by(label.id).changed() {
                        if text.trim().is_empty() {
                            self.draft.properties.remove(name);
                        } else {
                            self.draft.properties.insert(name.clone(), text);
                        }
                    }
                    ui.end_row();
                }
            });
    }

    /// Elements added automatically with this one.
    fn links(&mut self, ui: &mut egui::Ui, history: &mut History, e: &Element) {
        let s = history.schedule();
        let mut command = None;
        for link in &e.links {
            let name = s.element(link.target).map_or("", |t| t.name.as_str());
            let scope = match &link.scope {
                EpisodeScope::All => t!("elements_links.link_all"),
                EpisodeScope::Only(list) => list.join(", "),
            };
            ui.horizontal(|ui| {
                ui.label(format!("{name}  ({scope})"));
                if widgets::icon_button(ui, Icon::Close, &t!("common.remove")).clicked() {
                    command = ops::remove_link(s, e.id, link.target).ok();
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            let target = self.link_target.and_then(|t| s.element(t));
            let target = target.map(|t| t.name.clone());
            egui::ComboBox::from_id_salt("link-target")
                .width(200.0)
                .selected_text(target.unwrap_or_else(|| t!("elements_links.link_pick")))
                .show_ui(ui, |ui| {
                    let free =
                        |o: &&Element| o.id != e.id && !e.links.iter().any(|l| l.target == o.id);
                    for other in s.panel_elements().filter(free).take(300) {
                        ui.selectable_value(&mut self.link_target, Some(other.id), &other.name);
                    }
                })
                .response
                .named(t!("elements_links.link_pick"));
            ui.add(
                TextEdit::singleline(&mut self.link_scope)
                    .hint_text(t!("elements_links.link_episodes_hint"))
                    .desired_width(150.0),
            )
            .named(t!("elements_links.link_episodes_hint"));
            ui.checkbox(&mut self.link_retroactive, t!("elements.retroactive"));
            let button = egui::Button::new(t!("elements_links.link_add"));
            if ui.add_enabled(self.link_target.is_some(), button).clicked()
                && let Some(target) = self.link_target.take()
            {
                let episodes = self.link_scope.split(',').map(|x| x.trim().to_string());
                let episodes: Vec<String> = episodes.filter(|x| !x.is_empty()).collect();
                let scope = if episodes.is_empty() {
                    EpisodeScope::All
                } else {
                    EpisodeScope::Only(episodes)
                };
                let link = ElementLink { target, scope };
                command = ops::add_link(s, e.id, link, self.link_retroactive).ok();
                self.link_scope.clear();
            }
        });
        if let Some(command) = command {
            self.refused = history.execute(command).err();
        }
    }
}

/// The days it is shot on, over their dates, and its events.
fn days(ui: &mut egui::Ui, s: &Schedule, e: &Element, parts: &Parts) -> Option<Answer> {
    let tokens = parts.tokens;
    let sub = parts.current;
    let sub = sub.and_then(|(board, sub)| s.board(board)?.sub_board(sub));
    let Some(sub) = sub.filter(|x| !x.boneyard) else {
        ui.label(RichText::new(t!("dood_screen.no_sub_board")).color(tokens.text_dim));
        return None;
    };
    ui.label(RichText::new(&sub.name).family(fonts::semibold()));
    let shot = &parts.usage.days;
    if shot.is_empty() {
        ui.label(RichText::new(t!("elements_screen.not_scheduled")).color(tokens.text_dim));
    }
    ui.horizontal_wrapped(|ui| {
        for (number, date) in shot {
            egui::Frame::NONE
                .stroke(egui::Stroke::new(1.0, tokens.field_border))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(t!("calendar_screen.day_number", number = number));
                        let date = date.map(format_date).unwrap_or_default();
                        ui.label(RichText::new(date).color(tokens.text_dim));
                    });
                });
        }
    });
    ui.add_space(10.0);
    let mut out = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(t!("calendar.events")).family(fonts::semibold()));
        let name = t!("calendar_screen.add_event");
        if widgets::link_button(ui, tokens, true, &name).clicked() {
            let day = parts.usage.start().or(sub.settings.start_date);
            let day = day.unwrap_or_else(|| jiff::Zoned::now().date());
            out = Some(Answer::AddEvent(day));
        }
    });
    for event in sub.events.values().filter(|x| x.elements.contains(&e.id)) {
        ui.horizontal(|ui| {
            let kind = event_kind_name(event.kind);
            let name = match event.name.trim() {
                "" => kind,
                name => format!("{name} ({kind})"),
            };
            let dates = if event.start == event.end {
                format_date(event.start)
            } else {
                format!("{} - {}", format_date(event.start), format_date(event.end))
            };
            ui.label(RichText::new(dates).color(tokens.text_dim));
            if ui.button(name).clicked() {
                out = Some(Answer::EditEvent(event.clone()));
            }
        });
    }
    out
}

/// The scenes it is in, and when they are shot.
fn scenes(ui: &mut egui::Ui, s: &Schedule, e: &Element, parts: &Parts) {
    let tokens = parts.tokens;
    let calendar = parts.current;
    let calendar = calendar.and_then(|(board, sub)| shoot_calendar(s, board, sub));
    let list: Vec<_> = s.sheets().filter(|x| x.has(e.id)).collect();
    if list.is_empty() {
        ui.label(RichText::new(t!("elements_screen.no_scenes")).color(tokens.text_dim));
        return;
    }
    egui::Grid::new("element-scenes")
        .num_columns(4)
        .striped(true)
        .spacing([18.0, 5.0])
        .show(ui, |ui| {
            for head in [
                t!("elements.scene"),
                t!("scene_header.set"),
                t!("scene_header.pages"),
                t!("elements_screen.scheduled"),
            ] {
                ui.label(RichText::new(head).color(tokens.text_dim));
            }
            ui.end_row();
            for sheet in list {
                ui.label(&sheet.scene_number);
                ui.label(format!("{} {}", sheet.int_ext, sheet.set).trim());
                ui.label(sheet.pages.to_string());
                let day = calendar.as_ref().and_then(|c| c.day_of(sheet.id));
                ui.label(match day {
                    None => t!("breakdown_bar.not_scheduled"),
                    Some(d) => {
                        let number = t!("calendar_screen.day_number", number = d.number);
                        let date = d.date.map(format_date).unwrap_or_default();
                        format!("{number}  {date}")
                    }
                });
                ui.end_row();
            }
        });
}

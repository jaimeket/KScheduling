//! Pictures on elements and scenes. [`ImagesUi::gallery`] is the widget used by the Elements
//! editor and the Breakdown; [`ImagesUi::pane`] is the split-screen Images pane that shows a sheet
//! and everything on it.

use ksched_ui::widgets::Named as _;
use std::collections::HashMap;
use std::path::Path;

use egui::{Frame, RichText, Sense, Stroke, vec2};
use ksched_core::command::Command;
use ksched_core::ops::{self, ImageOwner};
use ksched_core::{Element, History, SheetId};
use ksched_i18n::t;
use ksched_ui::{Icon, ImageCache, Tokens, fonts, widgets};

#[derive(Default)]
pub struct ImagesUi {
    cache: ImageCache,
    message: String,
    /// Notes being typed, by box.
    notes: HashMap<egui::Id, String>,
}

impl ImagesUi {
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Reads a picture file and adds it to `owner`, as one undo step.
    pub fn add_from_path(&mut self, history: &mut History, owner: ImageOwner, path: &Path) -> bool {
        let result = ksched_io::images::load_file(path)
            .map_err(|e| e.to_string())
            .and_then(|image| {
                let name = image.name.clone();
                let cmd =
                    ops::add_image(history.schedule(), owner, image).map_err(|e| e.to_string())?;
                history.execute(cmd).map_err(|e| e.to_string())?;
                Ok(name)
            });
        match result {
            Ok(name) => {
                self.message = t!("images_ui.added", name = name);
                true
            }
            Err(message) => {
                self.message = t!("images_ui.not_added", message = message);
                false
            }
        }
    }

    /// The pictures of `owner` as thumbnails, the newest first, and an "Add image..." button. Those of
    /// an element have a note, and one of them can be the picture of its report.
    pub fn gallery(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        owner: ImageOwner,
        thumb: f32,
    ) {
        let s = history.schedule();
        let element = match owner {
            ImageOwner::Element(id) => s.element(id).cloned(),
            ImageOwner::Sheet(_) => None,
        };
        let hashes: Vec<String> = match owner {
            ImageOwner::Element(_) => element.as_ref().map(|e| e.images.clone()),
            ImageOwner::Sheet(id) => s.sheet(id).map(|s| s.images.clone()),
        }
        .unwrap_or_default();
        let printed = element.as_ref().and_then(|e| e.printed_image()).cloned();
        let mut edited = element.clone();
        let mut remove: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            for hash in hashes.iter().rev() {
                let Some(image) = history.schedule().image(hash).cloned() else {
                    continue;
                };
                let texture = self.cache.texture(ui.ctx(), hash, &image.data);
                ui.vertical(|ui| {
                    let size = vec2(thumb, thumb);
                    match texture {
                        Some(tex) => {
                            ui.add(
                                egui::Image::new(&tex)
                                    .fit_to_exact_size(size)
                                    .corner_radius(2.0),
                            )
                            .on_hover_text(&image.name);
                        }
                        None => {
                            let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
                            ui.painter().rect_stroke(
                                rect,
                                2.0,
                                Stroke::new(1.0, tokens.text_faint),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "?",
                                egui::FontId::proportional(20.0),
                                tokens.text_faint,
                            );
                            resp.on_hover_text(t!("images_ui.missing"));
                        }
                    }
                    ui.horizontal(|ui| {
                        if widgets::icon_button(ui, Icon::Close, &t!("images_ui.remove")).clicked()
                        {
                            remove = Some(hash.clone());
                        }
                        let Some(e) = &mut edited else { return };
                        // The one that is marked, or that is printed because none is.
                        let marked = e.report_image.as_ref() == Some(hash);
                        let name = t!("elements.report_image");
                        let color = if printed.as_ref() == Some(hash) {
                            tokens.accent_ink
                        } else {
                            tokens.text_faint
                        };
                        let mark = widgets::icon_button_sized(ui, true, Icon::Print, &name, 14.0);
                        ui.painter().circle_filled(
                            mark.rect.right_top() + vec2(-3.0, 4.0),
                            3.0,
                            color,
                        );
                        if mark.clicked() {
                            e.report_image = (!marked).then(|| hash.clone());
                        }
                    });
                    if let Some(e) = &mut edited {
                        self.note(ui, e, hash, thumb.max(96.0));
                    }
                });
            }
        });
        if let Some(new) = edited.filter(|new| element.as_ref() != Some(new)) {
            let _ = history.execute(Command::UpdateElement(new));
        }
        if let Some(hash) = remove
            && let Ok(cmd) = ops::remove_image(history.schedule(), owner, &hash)
        {
            let _ = history.execute(cmd);
        }
        if ui.button(t!("images_ui.add")).clicked() {
            let picked = rfd::FileDialog::new()
                .add_filter(t!("images_ui.filter"), &["png", "jpg", "jpeg"])
                .pick_files();
            for path in picked.unwrap_or_default() {
                self.add_from_path(history, owner, &path);
            }
        }
        if !self.message.is_empty() {
            ui.label(RichText::new(&self.message).color(tokens.text_dim).small());
        }
    }

    /// The note under a picture. It is kept when the box is left.
    fn note(&mut self, ui: &mut egui::Ui, e: &mut Element, hash: &str, width: f32) {
        let id = ui.id().with(("image-note", e.id, hash));
        let kept = e.image_notes.get(hash).cloned().unwrap_or_default();
        let focused = ui.memory(|m| m.has_focus(id));
        let text = self.notes.entry(id).or_default();
        if !focused {
            text.clone_from(&kept);
        }
        let hint = t!("common.note");
        let field = egui::TextEdit::singleline(text).id(id).hint_text(hint);
        let resp = ui.add(field.desired_width(width)).named(t!("common.note"));
        if resp.lost_focus() && text.trim() != kept {
            match text.trim() {
                "" => e.image_notes.remove(hash),
                note => e.image_notes.insert(hash.to_string(), note.to_string()),
            };
        }
    }

    /// The Images pane: the pictures of a sheet, then those of each element on it.
    pub fn pane(
        &mut self,
        ui: &mut egui::Ui,
        tokens: &Tokens,
        history: &mut History,
        sheet: Option<SheetId>,
    ) {
        Frame::NONE
            .fill(tokens.panel_bg)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(t!("images_ui.pane_title"))
                        .family(fonts::semibold())
                        .size(16.0),
                );
                let Some(sheet_id) = sheet.filter(|id| history.schedule().sheet(*id).is_some())
                else {
                    ui.label(RichText::new(t!("images_ui.no_sheet")).color(tokens.text_dim));
                    return;
                };
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let (number, elements) = {
                        let s = history.schedule();
                        let sh = s.sheet(sheet_id).expect("checked above");
                        let els: Vec<(ksched_core::ElementId, String)> = sh
                            .all_element_ids()
                            .filter_map(|e| s.element(e))
                            .map(|e| (e.id, e.name.clone()))
                            .collect();
                        (sh.scene_number.clone(), els)
                    };
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t!("images_ui.scene_images", number = number))
                            .color(tokens.accent_ink),
                    );
                    self.gallery(ui, tokens, history, ImageOwner::Sheet(sheet_id), 140.0);
                    for (id, name) in elements {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.label(RichText::new(name).color(tokens.text_strong));
                        self.gallery(ui, tokens, history, ImageOwner::Element(id), 100.0);
                    }
                });
            });
    }
}

/// Removes every picture nobody shows (used when cleaning up). One undo step.
pub fn remove_unused(history: &mut History) -> usize {
    let unused: Vec<String> = history
        .schedule()
        .images()
        .filter(|i| !history.schedule().image_in_use(&i.hash))
        .map(|i| i.hash.clone())
        .collect();
    let n = unused.len();
    if n > 0 {
        let cmds = unused
            .into_iter()
            .map(|h| Command::Board(ksched_core::BoardCommand::RemoveImage(h)))
            .collect();
        let _ = history.execute(Command::Compound(cmds));
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use ksched_core::{Schedule, Sheet};

    type State = (ImagesUi, History, Option<SheetId>, bool);

    fn world() -> (History, SheetId, ksched_core::ElementId) {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let cast = h.schedule().categories().next().unwrap().id;
        let e = ops::new_element(h.schedule_mut_for_ids(), cast, "ANA", None).unwrap();
        let ana = e.id;
        h.execute(Command::InsertElement(e)).unwrap();
        let sheet = h.schedule_mut_for_ids().new_sheet_id();
        h.execute(Command::InsertSheet(Sheet {
            id: sheet,
            scene_number: "12".into(),
            elements: vec![ana.into()],
            ..Default::default()
        }))
        .unwrap();
        (h, sheet, ana)
    }

    fn harness(history: History, sheet: Option<SheetId>) -> Harness<'static, State> {
        let tokens = Tokens::dark();
        let mut h = Harness::builder()
            .with_size(vec2(700.0, 800.0))
            .build_ui_state(
                move |ui, (images, history, sheet, ready): &mut State| {
                    if !*ready {
                        fonts::install(ui.ctx());
                        *ready = true;
                        return;
                    }
                    images.pane(ui, &tokens, history, *sheet);
                },
                (ImagesUi::default(), history, sheet, false),
            );
        h.run();
        h
    }

    fn picture_file(dir: &Path, name: &str, colour: [u8; 3]) -> std::path::PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, ksched_io::images::test_png(12, 8, colour)).unwrap();
        path
    }

    #[test]
    fn pictures_are_added_to_scenes_and_elements_and_shown_in_the_pane() {
        let (history, sheet, ana) = world();
        let mut h = harness(history, Some(sheet));
        h.get_by_label("Scene 12");
        let dir = std::env::temp_dir().join(format!("ksched-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (images, history, _, _) = h.state_mut();
        assert!(images.add_from_path(
            history,
            ImageOwner::Sheet(sheet),
            &picture_file(&dir, "board.png", [200, 10, 10])
        ));
        assert!(images.add_from_path(
            history,
            ImageOwner::Element(ana),
            &picture_file(&dir, "ana.png", [10, 200, 10])
        ));
        // The same picture on both: stored once.
        assert!(images.add_from_path(
            history,
            ImageOwner::Element(ana),
            &picture_file(&dir, "board-again.png", [200, 10, 10])
        ));
        assert_eq!(history.schedule().images().count(), 2);
        history.schedule().check_invariants().unwrap();
        h.run_steps(3);
        assert_eq!(
            h.state().0.cache.len(),
            2,
            "thumbnails were decoded once each"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_picture_has_a_note_and_one_is_marked_for_the_report() {
        let (history, _, ana) = world();
        let mut h = harness(history, None);
        let dir = std::env::temp_dir().join(format!("ksched-note-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, colour) in [("old.png", [9, 9, 9]), ("new.png", [99, 9, 9])] {
            let path = picture_file(&dir, name, colour);
            let (images, history, _, _) = h.state_mut();
            assert!(images.add_from_path(history, ImageOwner::Element(ana), &path));
        }
        let _ = std::fs::remove_dir_all(&dir);
        let sheet = h.state().1.schedule().sheets().next().unwrap().id;
        h.state_mut().2 = Some(sheet);
        h.run_steps(3);
        let element = |h: &Harness<'_, State>| h.state().1.schedule().element(ana).unwrap().clone();
        let images = element(&h).images;
        assert_eq!(element(&h).printed_image(), images.last(), "the newest");
        // The newest is first, so the second mark is the old one's.
        h.get_all_by_label("Report image").nth(1).unwrap().click();
        h.run_steps(3);
        assert_eq!(element(&h).report_image.as_ref(), images.first());
        let notes = h.get_all_by_role(egui::accesskit::Role::TextInput);
        let first = notes.min_by_key(|n| n.rect().left() as i32).unwrap();
        first.focus();
        h.run_steps(2);
        h.event(egui::Event::Text("at the pier".into()));
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!(element(&h).image_notes[&images[1]], "at the pier");
    }

    #[test]
    fn a_bad_file_is_refused_with_a_message_and_changes_nothing() {
        let (history, sheet, _) = world();
        let mut h = harness(history, Some(sheet));
        let path = std::env::temp_dir().join(format!("ksched-bad-{}.png", std::process::id()));
        std::fs::write(&path, b"not a picture").unwrap();
        let before = h.state().1.schedule().clone();
        let (images, history, _, _) = h.state_mut();
        assert!(!images.add_from_path(history, ImageOwner::Sheet(sheet), &path));
        assert!(
            images.message().starts_with("Could not add the picture"),
            "{}",
            images.message()
        );
        assert_eq!(history.schedule(), &before);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_remove_button_takes_a_picture_off_and_undo_restores_it() {
        let (history, sheet, _) = world();
        let mut h = harness(history, Some(sheet));
        let path = std::env::temp_dir().join(format!("ksched-rm-{}.png", std::process::id()));
        std::fs::write(&path, ksched_io::images::test_png(6, 6, [1, 2, 3])).unwrap();
        let (images, history, _, _) = h.state_mut();
        images.add_from_path(history, ImageOwner::Sheet(sheet), &path);
        h.run_steps(3);
        h.get_by_label("Remove image").click();
        h.run_steps(3);
        assert_eq!(h.state().1.schedule().images().count(), 0);
        assert!(h.state_mut().1.undo());
        assert_eq!(h.state().1.schedule().images().count(), 1);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_pane_asks_for_a_sheet_when_none_is_selected() {
        let (history, _, _) = world();
        let h = harness(history, None);
        h.get_by_label("Select a sheet to see its images.");
    }
}

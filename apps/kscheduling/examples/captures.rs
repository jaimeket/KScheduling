//! Takes the pictures of the user guide: the real window, drawn without a screen at twice its size,
//! with the sample in `samples/dracula`.
//!
//! `cargo run -p kscheduling --example captures -- [--lang es] <folder> [part...]`
//!
//! The parts below name the controls in English. In another language each name is looked up in its
//! translation file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ksched_io::prefs::{Preferences, ThemeChoice};
use kscheduling::shell::{Shell, Split};

const SIZE: egui::Vec2 = vec2(1440.0, 900.0);

type Part = (&'static str, fn(&mut Guide));

const PARTS: [Part; 14] = [
    ("start", start),
    ("import", import),
    ("breakdown", breakdown),
    ("board", board),
    ("calendar", calendar),
    ("dood", dood),
    ("elements", elements),
    ("reports", reports),
    ("strips", strips),
    ("designer", designer),
    ("flags", flags),
    ("panes", panes),
    ("looks", looks),
    ("revisions", revisions),
];

/// No picture may show whose computer it was taken on, and nobody's own preferences may change it.
const HOME: &str = "/Users/you";
const FILMS: &str = "/tmp/Ketcom Films";

fn main() {
    if std::env::var("HOME").as_deref() != Ok(HOME) {
        let again = std::env::current_exe().expect("this program");
        let status = std::process::Command::new(again)
            .args(std::env::args_os().skip(1))
            .env("HOME", HOME)
            .status();
        std::process::exit(status.ok().and_then(|s| s.code()).unwrap_or(1));
    }
    let mut args = std::env::args().skip(1).peekable();
    let mut language = "en".to_owned();
    if args.next_if(|a| a == "--lang").is_some() {
        language = args.next().expect("a language, such as es");
    }
    let dir = PathBuf::from(args.next().expect("a folder for the pictures"));
    std::fs::create_dir_all(&dir).expect("the folder can be made");
    let dir = dir.canonicalize().expect("the folder");
    let wanted: Vec<String> = args.collect();
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).expect("the repo");
    for (name, part) in PARTS {
        if wanted.is_empty() || wanted.iter().any(|w| w == name) {
            let mut guide = Guide::new(&dir, &language);
            part(&mut guide);
        }
    }
}

struct Guide {
    h: Harness<'static, Shell>,
    dir: PathBuf,
    language: String,
    /// Texts in English with the same in the language of the pictures.
    words: Vec<(String, String)>,
}

/// The texts of a translation file by section and key. One text to a line is all these files have.
fn texts(language: &str) -> BTreeMap<String, String> {
    let file = std::fs::read_to_string(format!("locales/{language}.toml")).expect("a language");
    let mut section = "";
    let mut found = BTreeMap::new();
    for line in file.lines() {
        if let Some(name) = line.strip_prefix('[') {
            section = name.trim_end_matches(']');
        } else if let Some((key, text)) = line.split_once(" = ") {
            let text = text.trim_matches(['"', '\'']);
            found.insert(format!("{section}.{key}"), text.to_owned());
        }
    }
    found
}

fn words(language: &str) -> Vec<(String, String)> {
    let (english, mut other) = (texts("en"), texts(language));
    let pairs = english
        .into_iter()
        .filter_map(|(key, text)| Some((text, other.remove(&key)?)));
    pairs.collect()
}

impl Guide {
    fn new(dir: &Path, language: &str) -> Self {
        let mut g = Self::empty(dir, language);
        g.open_sample();
        g
    }

    fn empty(dir: &Path, language: &str) -> Self {
        let mut h = Harness::builder()
            .with_size(SIZE)
            .with_pixels_per_point(2.0)
            .with_step_dt(1.0 / 60.0)
            .with_os(egui::os::OperatingSystem::Mac)
            .build_eframe(|cc| Shell::new(&cc.egui_ctx));
        h.run_steps(4);
        let mut g = Guide {
            h,
            dir: dir.into(),
            language: language.into(),
            words: words(language),
        };
        g.preferences(|p| p.language = language.into());
        g
    }

    fn open_sample(&mut self) {
        let film = ksched_io::load(Path::new("samples/dracula/dracula.ksched"));
        let film = film.expect("samples/dracula: run `cargo xtask sample`");
        self.h.state_mut().load_schedule_for_test(film);
        self.wait();
    }

    fn wait(&mut self) {
        self.h.run_steps(8);
    }

    /// What this may be called in the language of the pictures. The names in the film stay.
    fn names(&self, label: &str) -> Vec<String> {
        let mut names = Vec::new();
        for (english, other) in &self.words {
            if english == label {
                names.push(other.clone());
            } else if let (Some((a, b)), Some((c, d))) = (around(english), around(other))
                && let Some(value) = label.strip_prefix(a).and_then(|l| l.strip_suffix(b))
                && !(a.is_empty() && b.is_empty())
            {
                names.push(format!("{c}{value}{d}"));
            }
        }
        names.push(label.into());
        names
    }

    /// The controls with this name, or with the first of its translations that is on the screen.
    fn all(&self, label: &str) -> Vec<Rect> {
        let named = |name: String| -> Vec<Rect> {
            let nodes = self.h.query_all_by_label(&name);
            nodes.map(|n| n.rect()).collect()
        };
        let mut found = self.names(label).into_iter().map(named);
        found.find(|f| !f.is_empty()).unwrap_or_default()
    }

    fn containing(&self, label: &str) -> Rect {
        let named = |name: String| -> Option<Rect> {
            let mut nodes = self.h.query_all_by_label_contains(&name);
            nodes.next().map(|n| n.rect())
        };
        let found = self.names(label).into_iter().find_map(named);
        found.unwrap_or_else(|| panic!("no {label}"))
    }

    /// The control with this name. The `nth` one, for names that are there more than once.
    fn find(&self, label: &str, nth: usize) -> Rect {
        let all = self.all(label);
        let found = all.get(nth);
        *found.unwrap_or_else(|| panic!("{label} is there {} times", all.len()))
    }

    fn click(&mut self, label: &str) {
        self.click_nth(label, 0);
    }

    fn click_nth(&mut self, label: &str, nth: usize) {
        let at = self.find(label, nth).center();
        self.click_at(at);
    }

    fn click_at(&mut self, at: Pos2) {
        self.press(at, PointerButton::Primary, Modifiers::NONE);
    }

    fn press(&mut self, at: Pos2, button: PointerButton, modifiers: Modifiers) {
        self.h.event(Event::PointerMoved(at));
        self.h.run_steps(2);
        for pressed in [true, false] {
            let event = Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers,
            };
            self.h.event_modifiers(event, modifiers);
            self.h.run_steps(2);
        }
        // Long enough that the next click is not a double click.
        self.h.run_steps(40);
    }

    fn scroll(&mut self, at: Pos2, lines: f32) {
        self.h.event(Event::PointerMoved(at));
        self.h.run_steps(2);
        self.h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -lines),
            phase: egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
        });
        self.h.run_steps(40);
    }

    fn keys(&mut self, modifiers: Modifiers, key: Key) {
        self.h.key_press_modifiers(modifiers, key);
        self.wait();
    }

    /// Types into the box with this name or hint.
    fn write(&mut self, label: &str, text: &str) {
        let names = self.names(label);
        let is = |text: Option<String>| text.is_some_and(|t| names.contains(&t));
        let boxes: Vec<_> = self.h.get_all_by_role(Role::TextInput).collect();
        let node = boxes.iter().find(|n| {
            let n = n.accesskit_node();
            is(n.label()) || is(n.placeholder().map(Into::into))
        });
        let at = node.unwrap_or_else(|| panic!("no box {label}")).rect();
        self.click_at(at.center());
        self.h.event(Event::Text(text.into()));
        self.wait();
    }

    /// The whole window.
    fn shot(&mut self, name: &str) {
        self.shot_of(name, None);
    }

    /// The part of the window from one corner to the other.
    fn part(&mut self, name: &str, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) {
        self.shot_of(name, Some(Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))));
    }

    fn shot_of(&mut self, name: &str, part: Option<Rect>) {
        self.h.remove_cursor();
        self.h.run_steps(12);
        let mut image = self.h.render().expect("the window is drawn");
        if let Some(r) = part {
            let r = r.intersect(Rect::from_min_size(Pos2::ZERO, SIZE));
            let px = |v: f32| (v * 2.0).round() as u32;
            let (w, h) = (px(r.width()), px(r.height()));
            let cut = image::imageops::crop_imm(&image, px(r.min.x), px(r.min.y), w, h);
            image = cut.to_image();
        }
        let image = image::DynamicImage::ImageRgba8(image).to_rgb8();
        let file = std::fs::File::create(self.dir.join(format!("{name}.png"))).expect("a file");
        let png = image::codecs::png::PngEncoder::new_with_quality(
            std::io::BufWriter::new(file),
            image::codecs::png::CompressionType::Best,
            image::codecs::png::FilterType::Adaptive,
        );
        image.write_with_encoder(png).expect("a picture");
        println!("{name}");
    }

    fn preferences(&mut self, change: impl FnOnce(&mut Preferences)) {
        let mut prefs = self.h.state().preferences().clone();
        change(&mut prefs);
        self.h.state_mut().set_preferences(prefs);
        self.wait();
    }

    fn split(&mut self, split: Split) {
        self.h.state_mut().set_split_for_test(split);
        self.wait();
    }
}

/// What is before and after the one value in a text.
fn around(text: &str) -> Option<(&str, &str)> {
    let (before, rest) = text.split_once('{')?;
    let (_, after) = rest.split_once('}')?;
    (!after.contains('{')).then_some((before, after))
}

fn start(g: &mut Guide) {
    let data = std::env::temp_dir().join(format!("kscheduling-captures-{}", std::process::id()));
    let mut home = Guide::empty(&g.dir, &g.language);
    home.h.state_mut().start_safety_for_test(&data);
    let films = Path::new(FILMS);
    std::fs::create_dir(films).expect("a new folder for the films");
    for (film, name) in [
        ("night-train.ksched", "Night Train.ksched"),
        ("dracula/dracula.ksched", "Dracula.ksched"),
    ] {
        let copy = films.join(name);
        std::fs::copy(Path::new("samples").join(film), &copy).expect("a copy of the film");
        home.h.state_mut().open_file(&copy);
        home.wait();
    }
    home.click("View");
    home.click("Home");
    home.shot("01-home");
    let _ = std::fs::remove_dir_all(films);
    let _ = std::fs::remove_dir_all(&data);

    g.click("File");
    g.part("01-file-menu", (0.0, 0.0), (720.0, 610.0));
    g.click("New from Template...");
    g.shot("01-templates");
    g.click("Cancel");
    g.click("Help");
    g.click("Keyboard Shortcuts");
    g.shot("12-shortcuts");
}

fn import(g: &mut Guide) {
    g.h.state_mut().request_new();
    g.wait();
    let script = std::fs::read("samples/dracula/dracula.fdx").expect("the script");
    g.h.state_mut().import_script_bytes("fdx", &script);
    g.wait();
    g.click("Breakdown");
    g.shot("02-imported");
    g.click("Board");
    g.click("Sub-Board 1");
    g.click("Boneyard");
    g.shot("02-boneyard");
    g.keys(Modifiers::COMMAND, Key::A);
    g.click("MOVE TO");
    g.shot("04-move-to");
    g.click_nth("Sub-Board 1", 0);
    g.click("Boneyard");
    g.click("Sub-Board 1");
    g.click("SORT");
    g.click_at(pos2(655.0, 437.0));
    g.click("Location");
    g.click_at(pos2(665.0, 466.0));
    g.click("I/E");
    g.shot("04-sort");
    g.click("Apply");
    g.click("More day break actions");
    g.click("Insert by page 8ths");
    g.shot("04-auto-days");
    g.click("Apply");
    g.shot("04-auto-days-done");
}

/// Opens the sheet that is `row` lines down the scene list.
fn sheet(g: &mut Guide, row: f32) {
    g.click("Scenes");
    g.click_at(pos2(100.0, 156.0 + row * 26.2));
}

fn breakdown(g: &mut Guide) {
    g.click("Breakdown");
    sheet(g, 23.0);
    g.shot("03-scene-list");
    g.click("Scenes");
    g.shot("03-breakdown");
    g.click("Hide Empty");
    g.shot("03-hide-empty");
    g.write("Type an element name, press Enter", "BLACK");
    g.shot("03-quick-add");
}

fn board(g: &mut Guide) {
    g.click("Board");
    g.shot("04-board");
    g.click("Main Unit");
    g.part("04-sub-board-menu", (0.0, 70.0), (720.0, 400.0));
    g.click("Sub-Board Settings");
    g.shot("04-sub-board-settings");
    g.click("Cancel");
    g.click("Stripboard");
    g.part("04-board-menu", (0.0, 70.0), (720.0, 400.0));
    g.click("Plan B: Whitby first");
    g.shot("04-plan-b");
}

fn strips(g: &mut Guide) {
    g.click("Board");
    g.click_at(pos2(600.0, 230.0));
    g.press(
        pos2(600.0, 230.0),
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    g.shot("04-context-menu");
    g.click("Split Scene...");
    g.shot("04-split-scene");
    g.click("Cancel");
    g.click("More day break actions");
    g.part("04-day-break-menu", (720.0, 70.0), (1440.0, 400.0));
    g.keys(Modifiers::NONE, Key::Escape);
    g.scroll(pos2(700.0, 500.0), 1950.0);
    g.shot("04-board-days");
    g.click("Find in this Sub-Board");
    g.h.event(Event::Text("harbour".into()));
    g.wait();
    g.shot("04-find");
}

fn designer(g: &mut Guide) {
    g.click("Board");
    g.click("Default");
    g.click("Locations and Times");
    g.shot("04-layout-locations");
    g.click("Locations and Times");
    g.click("Design");
    g.shot("05-designer");
    g.click("Day Break");
    g.shot("05-designer-day-break");
    g.click("Strip Colors");
    g.shot("05-strip-colors");
}

fn calendar(g: &mut Guide) {
    g.click("Calendar");
    g.shot("06-calendar-april");
    g.click("Next month");
    g.shot("06-calendar-may");
    g.press(
        pos2(1060.0, 580.0),
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    g.shot("06-day-menu");
    g.keys(Modifiers::NONE, Key::Escape);
    g.click_at(pos2(720.0, 485.0));
    g.shot("06-day-details");
    g.click("ADD EVENT");
    g.shot("06-add-event");
    g.click("Cancel");
    g.click("ACTIONS");
    g.shot("06-actions");
}

fn dood(g: &mut Guide) {
    g.click("Day-Out-of-Days");
    g.shot("07-dood");
    g.click("Next week");
    g.click("Next week");
    g.click("Next week");
    g.shot("07-dood-later");
    let at = g.containing("FIRST BRIDE").center();
    g.click_at(at);
    g.shot("07-dood-rules");
    g.click("Cancel");
    g.click("SORT");
    g.shot("07-dood-sort");
    g.click("Cancel");
    g.click("CODES");
    g.shot("07-dood-codes");
    g.click("Cancel");
    g.click("Switch view");
    g.shot("07-dood-by-day");
}

fn elements(g: &mut Guide) {
    g.click("Elements");
    g.shot("08-elements");
    let dialog = ((330.0, 190.0), (1110.0, 700.0));
    g.click("Edit LUCY WESTENRA");
    for (tab, name) in [
        ("Details", "details"),
        ("DOOD", "dood"),
        ("Properties", "properties"),
        ("Days & Dates", "days"),
        ("Scenes", "scenes"),
        ("Red Flags", "flags"),
    ] {
        let last = g.all(tab).len() - 1;
        g.click_nth(tab, last);
        g.part(&format!("08-element-{name}"), dialog.0, dialog.1);
    }
    g.click("Cancel");
    g.click("Edit Category");
    g.shot("08-category");
    g.click("Cancel");
    let at = g.containing("Animals").center();
    g.click_at(at);
    g.click("Edit GREY WOLF");
    g.click("Links");
    g.part("08-element-links", dialog.0, dialog.1);
    g.click("Cancel");
    let at = g.containing("Props").center();
    g.click_at(at);
    g.click("Edit DRACULA SEAL RING");
    g.click("Images");
    g.h.run_steps(60);
    g.part("08-element-images", dialog.0, dialog.1);
}

fn reports(g: &mut Guide) {
    g.click("Reports");
    for (report, name) in [
        ("One-line Schedule", "one-line"),
        ("One-line Vertical", "vertical"),
        ("Shooting Schedule", "shooting"),
        ("DOOD Report", "dood"),
        ("DOOD Summary", "dood-summary"),
        ("Daily Category Total", "daily-total"),
        ("Breakdown Report", "breakdown"),
        ("Calendar Report", "calendar"),
        ("Element List", "element-list"),
        ("Element Detail", "element-detail"),
        ("Conflict Report", "conflicts"),
        ("Red Flag Report", "red-flags"),
        ("For Wardrobe and Makeup", "wardrobe"),
    ] {
        g.click(report);
        if name == "vertical" || name == "dood" {
            // The first page is a list, or the weeks before the shoot.
            g.click("Next");
        }
        g.shot(&format!("10-{name}"));
    }
    g.click("THIS REPORT");
    g.shot("10-this-report");
    g.keys(Modifiers::NONE, Key::Escape);
    g.click("Shooting Schedule");
    g.click("Filter...");
    g.shot("10-filter");
    g.click("Cancel");
    g.click("Print");
    g.shot("10-print");
    g.click("Cancel");
}

fn flags(g: &mut Guide) {
    g.click("Board");
    g.click("Conflicts: 5");
    g.shot("09-conflicts");
    g.click("Conflicts: 5");
    g.click("Red Flags");
    g.shot("09-red-flags");
}

fn panes(g: &mut Guide) {
    g.click("Board");
    g.split(Split::Calendar);
    g.shot("11-split-calendar");
    g.split(Split::Board);
    g.click_nth("Main Unit", 1);
    g.click("Second Unit");
    g.shot("11-split-board");
    g.split(Split::FindReplace);
    g.click("+ Rule");
    g.click_at(pos2(795.0, 249.0));
    g.scroll(pos2(795.0, 380.0), 600.0);
    g.click("Set");
    g.write("Text to find", "CASTLE");
    g.shot("11-find-replace");
    g.split(Split::Off);
    let table = std::fs::read("samples/dracula/dracula-pickups.csv").expect("the table");
    g.h.state_mut().open_table("dracula-pickups.csv", &table);
    g.shot("02-import-table");
}

fn looks(g: &mut Guide) {
    g.click("Preferences");
    g.shot("12-preferences");
    g.click("Close window");
    g.preferences(|p| p.theme = ThemeChoice::LightGrey);
    g.click("Calendar");
    g.shot("12-light-grey");
    let (other, name) = match g.language.as_str() {
        "en" => ("es", "12-spanish"),
        _ => ("en", "12-english"),
    };
    g.preferences(|p| {
        p.theme = ThemeChoice::Dark;
        p.language = other.into();
    });
    g.shot(name);
}

fn revisions(g: &mut Guide) {
    let blue = std::fs::read("samples/dracula/dracula-blue.fdx").expect("the revision");
    g.h.state_mut()
        .open_revision("dracula-blue.fdx", "fdx", &blue);
    g.shot("02-revisions");
    g.click("Accept Changes");
    g.click("Board");
    g.click("Main Unit");
    g.click("Boneyard");
    g.shot("02-revised-boneyard");
}

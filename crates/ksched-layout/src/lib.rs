//! Turns a [`StripLayout`] and a sheet into rows of text cells (plan §3.7). The Board paints
//! these on screen; reports will paint the same cells on paper.

use ksched_core::design::{Align, FieldKind, FontSize, StripLayout, strip_color};
use ksched_core::{CategoryId, Schedule, Sheet};
use ksched_engine::DayInfo;
use ksched_i18n::{t, tr};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedCell {
    pub text: String,
    pub weight: u32,
    pub align: Align,
    pub size: FontSize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedStrip {
    pub fill: [u8; 3],
    pub rows: Vec<Vec<ResolvedCell>>,
}

/// The text of one field for a sheet. `day` is the shooting day the strip is scheduled on.
pub fn field_text(
    field: &FieldKind,
    sheet: &Sheet,
    schedule: &Schedule,
    day: Option<&DayInfo>,
) -> String {
    let in_category = |category: CategoryId| {
        sheet
            .element_ids()
            .filter_map(|e| schedule.element(e))
            .filter(move |e| e.category == category)
    };
    let time = |t: Option<ksched_core::ClockTime>| t.map(|t| t.to_string()).unwrap_or_default();
    match field {
        FieldKind::SceneNumber => sheet.scene_number.clone(),
        FieldKind::IntExt => sheet.int_ext.clone(),
        FieldKind::Set => sheet.set.clone(),
        FieldKind::Element(c) => in_category(*c)
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        FieldKind::IdList(c) => in_category(*c)
            .map(|e| {
                if e.board_id.is_empty() {
                    e.name.as_str()
                } else {
                    e.board_id.as_str()
                }
            })
            .collect::<Vec<_>>()
            .join(", "),
        FieldKind::CustomText(text) => text.clone(),
        FieldKind::ScriptDay => sheet.script_day.clone(),
        FieldKind::Pages => sheet.pages.to_string(),
        FieldKind::ScriptPage => sheet.script_pages.clone(),
        FieldKind::Page8th => sheet.pages.eighths().to_string(),
        FieldKind::Location => sheet.location.clone(),
        FieldKind::Unit => sheet.unit.clone(),
        FieldKind::ShootTime => time(sheet.shoot_time),
        FieldKind::ScreenTime => sheet.screen_time.map(|t| t.to_string()).unwrap_or_default(),
        FieldKind::Space => String::new(),
        FieldKind::Episode => sheet.episode.clone(),
        FieldKind::Sequence => sheet.sequence.clone(),
        FieldKind::ShootingDate => day
            .and_then(|d| d.date)
            .map(format_date)
            .unwrap_or_default(),
        FieldKind::ShootingDay => day.map(|d| d.number.to_string()).unwrap_or_default(),
        FieldKind::DayNight => sheet.time_of_day.clone(),
        FieldKind::ElementQuantity(c) => {
            ksched_engine::quantity::daily(schedule, *c, [sheet]).text()
        }
        FieldKind::Sunrise => time(sheet.sunrise),
        FieldKind::Sunset => time(sheet.sunset),
        FieldKind::Synopsis => sheet.description.clone(),
        FieldKind::Comments => sheet.comments.clone(),
    }
}

pub use ksched_core::DateFormat;

thread_local! {
    static DATE_FORMAT: std::cell::Cell<DateFormat> = const { std::cell::Cell::new(DateFormat::WeekdayMonthDay) };
}

/// Sets the date format used by [`format_date`] on this thread (the UI thread).
pub fn set_date_format(format: DateFormat) {
    DATE_FORMAT.with(|f| f.set(format));
}

pub fn date_format() -> DateFormat {
    DATE_FORMAT.with(std::cell::Cell::get)
}

/// A date in the chosen format (default `Fri Oct 16`).
pub fn format_date(date: jiff::civil::Date) -> String {
    date_format().format(date)
}

/// A sheet laid out for a strip: fill colour and the text of every cell.
pub fn resolve_strip(
    layout: &StripLayout,
    sheet: &Sheet,
    schedule: &Schedule,
    day: Option<&DayInfo>,
) -> ResolvedStrip {
    ResolvedStrip {
        fill: strip_color(schedule.color_rules(), &sheet.int_ext, &sheet.time_of_day),
        rows: layout
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| ResolvedCell {
                        text: field_text(&cell.field, sheet, schedule, day),
                        weight: cell.weight.max(1),
                        align: cell.align,
                        size: cell.size,
                    })
                    .collect()
            })
            .collect(),
    }
}

/// Black or white text, whichever reads better on `fill` (WCAG relative luminance).
pub fn text_color_for(fill: [u8; 3]) -> [u8; 3] {
    fn channel(c: u8) -> f32 {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    let l = 0.2126 * channel(fill[0]) + 0.7152 * channel(fill[1]) + 0.0722 * channel(fill[2]);
    // Contrast with black is (l+0.05)/0.05, with white 1.05/(l+0.05).
    if (l + 0.05) / 0.05 >= 1.05 / (l + 0.05) {
        [0x1A, 0x17, 0x1B]
    } else {
        [0xFF, 0xFF, 0xFF]
    }
}

/// The name of a field for the designer's field list.
pub fn field_label(field: &FieldKind, schedule: &Schedule) -> String {
    let category = |c: &CategoryId| {
        schedule
            .category(*c)
            .map(|c| match &c.builtin {
                Some(key) => tr(&format!("categories.{key}")),
                None => c.name.clone(),
            })
            .unwrap_or_default()
    };
    match field {
        FieldKind::SceneNumber => t!("strip_fields.scene_number"),
        FieldKind::IntExt => t!("scene_header.interior_exterior"),
        FieldKind::Set => t!("scene_header.set"),
        FieldKind::Element(c) => format!("{}: {}", t!("elements.element"), category(c)),
        FieldKind::IdList(c) => format!("{}: {}", t!("strip_fields.id_list"), category(c)),
        FieldKind::CustomText(_) => t!("strip_fields.custom_text"),
        FieldKind::ScriptDay => t!("scene_header.script_day"),
        FieldKind::Pages => t!("scene_header.pages"),
        FieldKind::ScriptPage => t!("scene_header.script_pages"),
        FieldKind::Page8th => t!("strip_fields.page_8th"),
        FieldKind::Location => t!("scene_header.location"),
        FieldKind::Unit => t!("scene_header.unit"),
        FieldKind::ShootTime => t!("scene_header.shoot_time"),
        FieldKind::ScreenTime => t!("scene_header.screen_time"),
        FieldKind::Space => t!("strip_fields.space"),
        FieldKind::Episode => t!("scene_header.episode"),
        FieldKind::Sequence => t!("scene_header.sequence"),
        FieldKind::ShootingDate => t!("strip_fields.shooting_date"),
        FieldKind::ShootingDay => t!("strip_fields.shooting_day"),
        FieldKind::DayNight => t!("strip_fields.day_night"),
        FieldKind::ElementQuantity(c) => {
            format!("{}: {}", t!("strip_fields.element_quantity"), category(c))
        }
        FieldKind::Sunrise => t!("scene_header.sunrise"),
        FieldKind::Sunset => t!("scene_header.sunset"),
        FieldKind::Synopsis => t!("scene_header.synopsis"),
        FieldKind::Comments => t!("scene_header.comments"),
    }
}

/// Every field a designer offers. Category-based fields appear once per category.
pub fn available_fields(schedule: &Schedule) -> Vec<FieldKind> {
    let mut fields = vec![
        FieldKind::SceneNumber,
        FieldKind::IntExt,
        FieldKind::Set,
        FieldKind::DayNight,
        FieldKind::Pages,
        FieldKind::ScriptPage,
        FieldKind::Page8th,
        FieldKind::Location,
        FieldKind::Unit,
        FieldKind::ShootTime,
        FieldKind::ScreenTime,
        FieldKind::Sunrise,
        FieldKind::Sunset,
        FieldKind::ScriptDay,
        FieldKind::Episode,
        FieldKind::Sequence,
        FieldKind::ShootingDate,
        FieldKind::ShootingDay,
        FieldKind::Synopsis,
        FieldKind::Comments,
        FieldKind::CustomText(String::new()),
        FieldKind::Space,
    ];
    for c in schedule.categories() {
        fields.push(FieldKind::Element(c.id));
        fields.push(FieldKind::IdList(c.id));
        fields.push(FieldKind::ElementQuantity(c.id));
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::command::Command;
    use ksched_core::{History, ops};

    fn history() -> (History, Sheet) {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let cast = h.schedule().categories().next().unwrap().id;
        let mut elements = Vec::new();
        for name in ["ANA", "BEN"] {
            let e = ops::new_element(h.schedule_mut_for_ids(), cast, name, None).unwrap();
            elements.push(e.id);
            h.execute(Command::InsertElement(e)).unwrap();
        }
        let sheet = Sheet {
            id: h.schedule_mut_for_ids().new_sheet_id(),
            scene_number: "12A".into(),
            int_ext: "EXT".into(),
            time_of_day: "NIGHT".into(),
            set: "ROOF".into(),
            pages: "1 3/8".parse().unwrap(),
            elements: elements.into_iter().map(Into::into).collect(),
            ..Default::default()
        };
        (h, sheet)
    }

    #[test]
    fn the_default_layout_resolves_to_text_and_colour() {
        let (h, sheet) = history();
        let layout = h.schedule().layouts()[0].clone();
        let strip = resolve_strip(&layout, &sheet, h.schedule(), None);
        assert_eq!(strip.fill, [0x7F, 0xC8, 0x7B], "night exterior is green");
        let first: Vec<_> = strip.rows[0].iter().map(|c| c.text.as_str()).collect();
        assert_eq!(first, ["12A", "EXT", "ROOF", "NIGHT", "1 3/8"]);
        assert_eq!(strip.rows[1][0].text, "1, 2", "cast Board IDs");
    }

    #[test]
    fn category_fields_and_day_fields() {
        let (h, sheet) = history();
        let cast = h.schedule().categories().next().unwrap().id;
        let s = h.schedule();
        assert_eq!(
            field_text(&FieldKind::Element(cast), &sheet, s, None),
            "ANA, BEN"
        );
        assert_eq!(
            field_text(&FieldKind::ElementQuantity(cast), &sheet, s, None),
            "2"
        );
        let mut passengers = sheet.clone();
        passengers.elements[0].quantity = Some(35);
        let extras = FieldKind::ElementQuantity(cast);
        assert_eq!(field_text(&extras, &passengers, s, None), "36");
        assert_eq!(field_text(&FieldKind::Page8th, &sheet, s, None), "11");
        assert_eq!(field_text(&FieldKind::ShootingDay, &sheet, s, None), "");
        let day = DayInfo {
            day_break: Default::default(),
            number: 3,
            date: Some(jiff::civil::Date::new(2026, 10, 16).unwrap()),
            strips: vec![],
            totals: Default::default(),
        };
        assert_eq!(
            field_text(&FieldKind::ShootingDay, &sheet, s, Some(&day)),
            "3"
        );
        assert_eq!(
            field_text(&FieldKind::ShootingDate, &sheet, s, Some(&day)),
            "Fri Oct 16"
        );
    }

    #[test]
    fn text_colour_is_readable_on_every_default_strip_colour() {
        let rules = ksched_core::design::default_color_rules();
        for rule in rules {
            let text = text_color_for(rule.fill);
            // Dark text on these light fills.
            assert_eq!(text, [0x1A, 0x17, 0x1B], "{:?}", rule.fill);
        }
        assert_eq!(text_color_for([0, 0, 0]), [0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn dates_follow_the_chosen_format_on_this_thread() {
        let d = jiff::civil::date(2026, 10, 16);
        let was = date_format();
        for (format, text) in [
            (DateFormat::WeekdayMonthDay, "Fri Oct 16"),
            (DateFormat::Iso, "2026-10-16"),
            (DateFormat::MonthDayYear, "10/16/2026"),
            (DateFormat::DayMonthYear, "16/10/2026"),
            (DateFormat::DayMonthNameYear, "16 Oct 2026"),
        ] {
            set_date_format(format);
            assert_eq!(format_date(d), text);
        }
        set_date_format(was);
    }

    #[test]
    fn every_field_has_a_label() {
        let (h, _) = history();
        for f in available_fields(h.schedule()) {
            assert!(!field_label(&f, h.schedule()).is_empty());
        }
    }
}

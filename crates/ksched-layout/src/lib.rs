//! Turns a [`StripLayout`] and a sheet, a day or a banner into rows of text cells (plan §3.7), and
//! those into a draw list. The Board paints it on screen, the reports on paper.

mod bars;
pub mod draw;
pub mod fonts;

use ksched_core::design::{
    Align, BarDesign, Cell, FieldKind, FontSize, Lines, OMITTED_COLOR, StripKind, StripLayout,
    VAlign, strip_colors,
};
use ksched_core::{CategoryId, Schedule, Sheet};
use ksched_engine::DayInfo;
use ksched_engine::quantity::Quantity;
use ksched_i18n::{t, tr};

pub use bars::{Bar, default_design, resolve_bar};

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedCell {
    pub text: String,
    pub weight: u32,
    pub align: Align,
    pub valign: VAlign,
    /// Text size in points.
    pub pt: f32,
    pub bold: bool,
    pub italic: bool,
    /// How many rows below its own the cell also covers.
    pub merge_down: u8,
    /// Wrap, and make the strip as tall as that needs.
    pub wrap: bool,
    /// `None` is the ink of the strip.
    pub color: Option<[u8; 3]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedStrip {
    pub fill: [u8; 3],
    /// The colour of the text.
    pub ink: [u8; 3],
    pub rows: Vec<Vec<ResolvedCell>>,
    /// The least height of each row.
    pub heights: Vec<f32>,
    pub lines: Lines,
    pub dotted: bool,
    /// Room above and below the text.
    pub pad: f32,
    /// The space at each side of a cell.
    pub pad_x: f32,
    /// The text size an empty row is as tall as.
    pub usual_pt: f32,
    pub conflict: bool,
    /// The colour of a red flag.
    pub flag: Option<[u8; 3]>,
}

/// The usual room above and below a row's text.
const PAD_Y: f32 = 3.8;
const PAD_X: f32 = 6.0;

impl ResolvedStrip {
    fn new(
        design: &BarDesign,
        fill: [u8; 3],
        ink: Option<[u8; 3]>,
        text: impl Fn(&Cell) -> String,
    ) -> Self {
        let cell = |cell: &Cell| ResolvedCell {
            text: text(cell),
            weight: cell.weight.max(1),
            align: cell.align,
            valign: cell.style.valign,
            pt: cell.size.points(),
            bold: cell.style.bold,
            italic: cell.style.italic,
            merge_down: cell.style.merge_down,
            wrap: cell.style.scale_height,
            color: cell.style.color,
        };
        let rows = design.rows.iter();
        let mut rows: Vec<Vec<ResolvedCell>> = rows.map(|r| r.iter().map(cell).collect()).collect();
        if rows.is_empty() {
            rows.push(Vec::new());
        }
        ResolvedStrip {
            fill,
            ink: ink.unwrap_or_else(|| text_color_for(fill)),
            rows,
            heights: design.heights.iter().map(|h| f32::from(*h)).collect(),
            lines: design.lines,
            dotted: design.dotted,
            pad: PAD_Y,
            pad_x: PAD_X,
            usual_pt: 12.0,
            conflict: false,
            flag: None,
        }
    }

    /// A design with other texts in its cells, for the designer.
    pub fn with_texts(design: &BarDesign, text: impl Fn(&Cell) -> String) -> Self {
        ResolvedStrip::new(design, [0xFF; 3], None, text)
    }

    /// The height of a strip of this design when no text of it wraps.
    pub fn usual_height(design: &BarDesign) -> f32 {
        let blank = ResolvedStrip::new(design, [0; 3], None, |_| String::new());
        draw::strip_height(&blank, 10_000.0, 1.0)
    }

    /// Half the height: rows without room above and below, and text to match.
    fn into_thin(mut self) -> Self {
        let thin = |pt: f32| (pt * 1.2 + 2.0 * PAD_Y) / 2.4;
        for cell in self.rows.iter_mut().flatten() {
            cell.pt = thin(cell.pt);
        }
        for h in &mut self.heights {
            *h /= 2.0;
        }
        self.usual_pt = thin(self.usual_pt);
        self.pad = 0.0;
        self
    }
}

/// `H:MM`.
pub fn minutes_text(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// The name of a category in the user's language.
pub fn category_name(schedule: &Schedule, id: CategoryId) -> String {
    schedule
        .category(id)
        .map(|c| match &c.builtin {
            Some(key) => tr(&format!("categories.{key}")),
            None => c.name.clone(),
        })
        .unwrap_or_default()
}

/// `Cast Members (8)`. Nothing for a category that no longer exists.
fn quantity_text(schedule: &Schedule, category: CategoryId, quantity: &Quantity) -> String {
    let name = category_name(schedule, category);
    if name.is_empty() {
        return name;
    }
    format!("{name} ({})", quantity.text())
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
        FieldKind::ElementQuantity(c) => quantity_text(
            schedule,
            *c,
            &ksched_engine::quantity::daily(schedule, *c, [sheet]),
        ),
        FieldKind::ElementFullQuantity(c) => quantity_text(
            schedule,
            *c,
            &ksched_engine::quantity::full(schedule, *c, [sheet]),
        ),
        FieldKind::Sunrise => sheet
            .sunrise
            .map(|t| t!("strip_text.sunrise", time = t))
            .unwrap_or_default(),
        FieldKind::Sunset => sheet
            .sunset
            .map(|t| t!("strip_text.sunset", time = t))
            .unwrap_or_default(),
        FieldKind::Synopsis => sheet.description.clone(),
        FieldKind::Comments => sheet.comments.clone(),
        FieldKind::Revision => {
            revision_of(schedule, sheet).map_or(String::new(), |r| r.name.clone())
        }
        // These belong on the bars.
        FieldKind::DayTitle
        | FieldKind::DayLabel
        | FieldKind::StripCount
        | FieldKind::EstimatedTime
        | FieldKind::BannerText
        | FieldKind::BannerDuration => String::new(),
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
    date_text(date_format(), date)
}

/// A date in a format, with the names and the word order of the language.
pub fn date_text(format: DateFormat, date: jiff::civil::Date) -> String {
    match format {
        DateFormat::WeekdayMonthDay => written("dates.weekday_month_day", date),
        DateFormat::DayMonthNameYear => written("dates.day_month_year", date),
        _ => format.format(date),
    }
}

/// `Oct 16, 2026`: the day a report was made.
pub fn printed_date(date: jiff::civil::Date) -> String {
    written("dates.printed", date)
}

/// `Oct`.
pub fn short_month(date: jiff::civil::Date) -> String {
    let name = tr(&format!("months.m{}", date.month()));
    name.chars().take(3).collect()
}

fn written(key: &str, date: jiff::civil::Date) -> String {
    use jiff::civil::Weekday;
    let weekday = match date.weekday() {
        Weekday::Monday => t!("weekdays.mon"),
        Weekday::Tuesday => t!("weekdays.tue"),
        Weekday::Wednesday => t!("weekdays.wed"),
        Weekday::Thursday => t!("weekdays.thu"),
        Weekday::Friday => t!("weekdays.fri"),
        Weekday::Saturday => t!("weekdays.sat"),
        Weekday::Sunday => t!("weekdays.sun"),
    };
    tr(key)
        .replace("{weekday}", &weekday)
        .replace("{month}", &short_month(date))
        .replace("{day}", &format!("{:02}", date.day()))
        .replace("{year}", &date.year().to_string())
}

/// A sheet laid out for a strip: colours and the text of every cell.
pub fn resolve_strip(
    layout: &StripLayout,
    sheet: &Sheet,
    schedule: &Schedule,
    day: Option<&DayInfo>,
) -> ResolvedStrip {
    let rules = schedule.color_rules();
    let (fill, ink) = match sheet.is_omitted() {
        true => (OMITTED_COLOR, None),
        false => strip_colors(rules, &sheet.int_ext, &sheet.time_of_day),
    };
    let design = layout.design(StripKind::Strip).unwrap_or_default();
    ResolvedStrip::new(&design, fill, ink, |cell| {
        let text = field_text(&cell.field, sheet, schedule, day);
        if sheet.is_omitted() && cell.field == FieldKind::Set {
            return t!("strip_text.omitted", set = text);
        }
        text
    })
}

/// The usual strip of the Calendar: scene, set and cast in one row, without lines.
pub fn default_calendar_strip(schedule: &Schedule) -> BarDesign {
    let small = |field, weight| Cell {
        size: FontSize::Small,
        ..Cell::new(field, weight)
    };
    let mut row = vec![small(FieldKind::SceneNumber, 24), small(FieldKind::Set, 46)];
    let mut all = schedule.categories();
    if let Some(cast) = all.find(|c| c.builtin.as_deref() == Some("cast_members")) {
        row.push(small(FieldKind::IdList(cast.id), 30));
    }
    BarDesign {
        rows: vec![row],
        lines: Lines::None,
        ..Default::default()
    }
}

/// The script revision that last changed a scene.
pub fn revision_of<'a>(s: &'a Schedule, sheet: &Sheet) -> Option<&'a ksched_core::ScriptRevision> {
    let id = sheet.revision?;
    s.revisions().iter().find(|r| r.id == id)
}

/// A strip as the Calendar shows it: on the colours of the day, and with rows close together.
pub fn resolve_calendar_strip(
    design: &BarDesign,
    sheet: &Sheet,
    schedule: &Schedule,
    day: Option<&DayInfo>,
    (fill, ink): ([u8; 3], [u8; 3]),
) -> ResolvedStrip {
    let ink = design.fill.is_none().then_some(ink);
    let fill = design.fill.unwrap_or(fill);
    let text = |cell: &Cell| field_text(&cell.field, sheet, schedule, day);
    ResolvedStrip {
        pad: 1.0,
        pad_x: 3.0,
        usual_pt: 10.0,
        ..ResolvedStrip::new(design, fill, ink, text)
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
    let name = field_name(field);
    match field.category() {
        Some(c) => format!("{name}: {}", category_name(schedule, c)),
        None => name,
    }
}

/// The same, without the category.
pub fn field_name(field: &FieldKind) -> String {
    match field {
        FieldKind::SceneNumber => t!("strip_fields.scene_number"),
        FieldKind::IntExt => t!("scene_header.interior_exterior"),
        FieldKind::Set => t!("scene_header.set"),
        FieldKind::Element(_) => t!("elements.element"),
        FieldKind::IdList(_) => t!("strip_fields.id_list"),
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
        FieldKind::ElementQuantity(_) => t!("strip_fields.element_quantity"),
        FieldKind::ElementFullQuantity(_) => t!("strip_fields.element_full_quantity"),
        FieldKind::DayTitle => t!("strip_fields.day_title"),
        FieldKind::DayLabel => t!("board_screen.day_label"),
        FieldKind::StripCount => t!("board.total_strips"),
        FieldKind::EstimatedTime => t!("board.estimated_time"),
        FieldKind::BannerText => t!("board_screen.banner_text"),
        FieldKind::BannerDuration => t!("board.duration"),
        FieldKind::Sunrise => t!("scene_header.sunrise"),
        FieldKind::Sunset => t!("scene_header.sunset"),
        FieldKind::Synopsis => t!("scene_header.synopsis"),
        FieldKind::Comments => t!("scene_header.comments"),
        FieldKind::Revision => t!("revisions.revision"),
    }
}

/// The fields the designer offers for a kind of strip. Those about a category appear once, with the
/// first category.
pub fn available_fields(kind: StripKind, schedule: &Schedule) -> Vec<FieldKind> {
    use FieldKind::*;
    let first = schedule.categories().next().map(|c| c.id);
    let with = |fields: &[fn(CategoryId) -> FieldKind]| -> Vec<FieldKind> {
        first
            .iter()
            .flat_map(|c| fields.iter().map(|f| f(*c)))
            .collect()
    };
    let quantities = with(&[ElementQuantity, ElementFullQuantity]);
    let totals = vec![
        Pages,
        StripCount,
        EstimatedTime,
        ScreenTime,
        Sunrise,
        Sunset,
    ];
    let texts = vec![CustomText(String::new()), Space];
    match kind {
        StripKind::Strip => {
            let elements = with(&[Element, IdList, ElementQuantity]);
            [strip_fields(), elements, texts].concat()
        }
        StripKind::DayBreak | StripKind::ShootDay => {
            let day = vec![DayTitle, ShootingDate, ShootingDay, DayLabel];
            [day, totals, quantities, texts].concat()
        }
        StripKind::Banner => [vec![BannerText, BannerDuration], texts].concat(),
        StripKind::UnitBanner => {
            let unit = vec![Unit, BannerText, BannerDuration];
            [unit, totals, quantities, texts].concat()
        }
    }
}

fn strip_fields() -> Vec<FieldKind> {
    vec![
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
        FieldKind::Revision,
    ]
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
    fn a_calendar_strip_is_one_low_row_on_the_colour_of_the_day() {
        let (h, sheet) = history();
        let design = default_calendar_strip(h.schedule());
        let colors = ([20; 3], [230; 3]);
        let strip = resolve_calendar_strip(&design, &sheet, h.schedule(), None, colors);
        let texts: Vec<_> = strip.rows[0].iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["12A", "ROOF", "1, 2"]);
        assert_eq!((strip.fill, strip.ink), colors);
        assert!(draw::strip_height(&strip, 200.0, 1.0) < 16.0);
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
            "Cast Members (2)"
        );
        let mut passengers = sheet.clone();
        passengers.elements[0].quantity = Some(35);
        let extras = FieldKind::ElementQuantity(cast);
        assert_eq!(
            field_text(&extras, &passengers, s, None),
            "Cast Members (36)"
        );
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
        for kind in StripKind::ALL {
            for f in available_fields(kind, h.schedule()) {
                assert!(!field_label(&f, h.schedule()).is_empty());
            }
        }
    }
}

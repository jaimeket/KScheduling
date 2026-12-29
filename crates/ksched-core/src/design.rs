//! Strip layouts and strip colours: data stored with the schedule (and with templates).

use serde::{Deserialize, Serialize};

use crate::ids::{CategoryId, LayoutId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontSize {
    Small,
    #[default]
    Default,
    Large,
    ExtraLarge,
}

impl FontSize {
    pub fn points(self) -> f32 {
        match self {
            FontSize::Small => 10.0,
            FontSize::Default => 12.0,
            FontSize::Large => 15.0,
            FontSize::ExtraLarge => 19.0,
        }
    }
}

/// What a cell shows. Fields that depend on a category carry its ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind {
    SceneNumber,
    IntExt,
    Set,
    /// The names of the elements of a category.
    Element(CategoryId),
    /// The Board IDs of the elements of a category.
    IdList(CategoryId),
    CustomText(String),
    ScriptDay,
    Pages,
    ScriptPage,
    /// The page count in eighths, as a number.
    Page8th,
    Location,
    Unit,
    ShootTime,
    ScreenTime,
    Space,
    Episode,
    Sequence,
    ShootingDate,
    ShootingDay,
    /// Time of day (D/N).
    DayNight,
    ElementQuantity(CategoryId),
    Sunrise,
    Sunset,
    Synopsis,
    Comments,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub field: FieldKind,
    /// Relative width within its row.
    pub weight: u32,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub size: FontSize,
    #[serde(default)]
    pub style: CellStyle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineStyle {
    #[default]
    Solid,
    Dotted,
    None,
}

/// The finer look of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CellStyle {
    pub bold: bool,
    pub italic: bool,
    pub valign: VAlign,
    /// How many rows below this one the cell also covers.
    pub merge_down: u8,
    /// The line at its right edge.
    pub line: LineStyle,
    /// Shrink the text until it fits.
    pub scale_to_fit: bool,
    pub color: Option<[u8; 3]>,
}

/// The design of a Day Break, Shoot Day, Banner or Unit Banner.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarDesign {
    pub rows: Vec<Vec<Cell>>,
    pub fill: Option<[u8; 3]>,
}

/// The four bars of a layout. `None` is the usual look.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarDesigns {
    pub day_break: Option<BarDesign>,
    pub shoot_day: Option<BarDesign>,
    pub banner: Option<BarDesign>,
    pub unit_banner: Option<BarDesign>,
}

impl Cell {
    pub fn new(field: FieldKind, weight: u32) -> Self {
        Cell {
            field,
            weight,
            align: Align::Left,
            size: FontSize::Default,
            style: CellStyle::default(),
        }
    }
}

/// A strip design: up to [`MAX_ROWS`] rows of cells.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripLayout {
    pub id: LayoutId,
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
    /// Show the conflict icon on strips drawn with this layout.
    #[serde(default = "yes")]
    pub show_conflicts: bool,
    /// Show the red flag icon on strips drawn with this layout.
    #[serde(default = "yes")]
    pub show_red_flags: bool,
    #[serde(default)]
    pub bars: BarDesigns,
}

fn yes() -> bool {
    true
}

pub const MAX_ROWS: usize = 4;

/// Strip colour for sheets matching an I/E and time-of-day (`None` matches anything). The first
/// matching rule wins. Colours are data: they are not part of the brand theme.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorRule {
    pub int_ext: Option<String>,
    pub time_of_day: Option<String>,
    pub fill: [u8; 3],
}

impl ColorRule {
    pub fn matches(&self, int_ext: &str, time_of_day: &str) -> bool {
        let ok = |want: &Option<String>, have: &str| {
            want.as_deref()
                .is_none_or(|w| w.eq_ignore_ascii_case(have.trim()))
        };
        ok(&self.int_ext, int_ext) && ok(&self.time_of_day, time_of_day)
    }
}

/// The conventional stripboard colours (a general breakdown convention, editable by the user):
/// day exterior yellow, night exterior green, day interior white, night interior blue, and pink to
/// peach between day and night.
pub fn default_color_rules() -> Vec<ColorRule> {
    let rule = |ie: &str, tod: &str, fill: [u8; 3]| ColorRule {
        int_ext: Some(ie.into()),
        time_of_day: Some(tod.into()),
        fill,
    };
    let any = |tod: &str, fill: [u8; 3]| ColorRule {
        int_ext: None,
        time_of_day: Some(tod.into()),
        fill,
    };
    vec![
        rule("EXT", "DAY", [0xF2, 0xD5, 0x5B]),
        rule("EXT", "NIGHT", [0x7F, 0xC8, 0x7B]),
        rule("INT", "DAY", [0xF2, 0xF2, 0xF2]),
        rule("INT", "NIGHT", [0x6F, 0xA3, 0xE0]),
        any("DAWN", [0xF6, 0xC1, 0xCB]),
        any("MORNING", [0xF9, 0xD3, 0xC4]),
        any("MAGIC HOUR", [0xF7, 0xB7, 0x9B]),
        any("DUSK", [0xEE, 0xA3, 0xAE]),
        any("EVENING", [0xE7, 0x9A, 0x8C]),
        ColorRule {
            int_ext: None,
            time_of_day: None,
            fill: [0xD9, 0xD9, 0xD9],
        },
    ]
}

/// The strip fill for a sheet.
pub fn strip_color(rules: &[ColorRule], int_ext: &str, time_of_day: &str) -> [u8; 3] {
    rules
        .iter()
        .find(|r| r.matches(int_ext, time_of_day))
        .map_or([0xD9, 0xD9, 0xD9], |r| r.fill)
}

/// The two-row layout a new schedule starts with.
pub fn default_layout(id: LayoutId, name: &str, cast: Option<CategoryId>) -> StripLayout {
    let mut first = vec![
        Cell::new(FieldKind::SceneNumber, 10),
        Cell::new(FieldKind::IntExt, 10),
        Cell::new(FieldKind::Set, 40),
        Cell::new(FieldKind::DayNight, 15),
        Cell {
            align: Align::Right,
            ..Cell::new(FieldKind::Pages, 12)
        },
    ];
    first[0].size = FontSize::Large;
    let second = match cast {
        Some(c) => vec![
            Cell::new(FieldKind::IdList(c), 40),
            Cell::new(FieldKind::Synopsis, 60),
        ],
        None => vec![Cell::new(FieldKind::Synopsis, 100)],
    };
    StripLayout {
        id,
        name: name.into(),
        rows: vec![first, second],
        show_conflicts: true,
        show_red_flags: true,
        bars: BarDesigns::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_follow_the_convention_and_fall_back() {
        let rules = default_color_rules();
        assert_eq!(strip_color(&rules, "EXT", "DAY"), [0xF2, 0xD5, 0x5B]);
        assert_eq!(strip_color(&rules, "int", " night "), [0x6F, 0xA3, 0xE0]);
        assert_eq!(strip_color(&rules, "INT/EXT", "DAWN"), [0xF6, 0xC1, 0xCB]);
        assert_eq!(strip_color(&rules, "INT/EXT", "DAY"), [0xD9, 0xD9, 0xD9]);
        assert_eq!(strip_color(&[], "EXT", "DAY"), [0xD9, 0xD9, 0xD9]);
    }
}

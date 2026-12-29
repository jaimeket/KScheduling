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
    ExtraSmall,
    Small,
    #[default]
    Default,
    Medium,
    Large,
    ExtraLarge,
}

impl FontSize {
    pub const ALL: [FontSize; 6] = [
        FontSize::ExtraSmall,
        FontSize::Small,
        FontSize::Default,
        FontSize::Medium,
        FontSize::Large,
        FontSize::ExtraLarge,
    ];

    pub fn points(self) -> f32 {
        match self {
            FontSize::ExtraSmall => 8.5,
            FontSize::Small => 10.0,
            FontSize::Default => 12.0,
            FontSize::Medium => 13.5,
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
    /// The name of the last script revision that changed the scene.
    Revision,
    // The rest is for the bars: Day Break, Shoot Day, Banner and Unit Banner.
    /// `End of Day #3` on a Day Break, `Shoot Day #3` on a Shoot Day.
    DayTitle,
    /// The text the user gave the day.
    DayLabel,
    StripCount,
    EstimatedTime,
    /// Everything entered for the category, reuse included.
    ElementFullQuantity(CategoryId),
    BannerText,
    BannerDuration,
}

impl FieldKind {
    /// The category the field is about.
    pub fn category(&self) -> Option<CategoryId> {
        match self {
            FieldKind::Element(c)
            | FieldKind::IdList(c)
            | FieldKind::ElementQuantity(c)
            | FieldKind::ElementFullQuantity(c) => Some(*c),
            _ => None,
        }
    }

    /// The same field, about another category.
    pub fn with_category(&self, c: CategoryId) -> FieldKind {
        match self {
            FieldKind::Element(_) => FieldKind::Element(c),
            FieldKind::IdList(_) => FieldKind::IdList(c),
            FieldKind::ElementQuantity(_) => FieldKind::ElementQuantity(c),
            FieldKind::ElementFullQuantity(_) => FieldKind::ElementFullQuantity(c),
            other => other.clone(),
        }
    }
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
    Top,
    #[default]
    Middle,
    Bottom,
}

/// Which separators a strip type has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lines {
    /// Between cells, between rows and between strips.
    #[default]
    All,
    /// Between cells side by side.
    Vertical,
    /// Only between one strip and the next.
    Horizontal,
    None,
}

impl Lines {
    pub const ALL: [Lines; 4] = [Lines::None, Lines::All, Lines::Vertical, Lines::Horizontal];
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
    /// Wrap the text, and make the strip as tall as it takes to show all of it.
    pub scale_height: bool,
    pub color: Option<[u8; 3]>,
}

/// The five kinds of strip a layout designs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StripKind {
    #[default]
    Strip,
    DayBreak,
    ShootDay,
    Banner,
    UnitBanner,
}

impl StripKind {
    pub const ALL: [StripKind; 5] = [
        StripKind::Strip,
        StripKind::DayBreak,
        StripKind::ShootDay,
        StripKind::Banner,
        StripKind::UnitBanner,
    ];
}

/// The design of a Day Break, Shoot Day, Banner or Unit Banner.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarDesign {
    pub rows: Vec<Vec<Cell>>,
    /// The least height of each row in points; 0 or missing is what its text needs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub heights: Vec<u16>,
    pub lines: Lines,
    pub dotted: bool,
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
    /// As in [`BarDesign`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heights: Vec<u16>,
    #[serde(default)]
    pub lines: Lines,
    #[serde(default)]
    pub dotted: bool,
    #[serde(default)]
    pub bars: BarDesigns,
}

impl StripLayout {
    /// The design of one kind of strip. `None` for a bar with the usual look.
    pub fn design(&self, kind: StripKind) -> Option<BarDesign> {
        match kind {
            StripKind::Strip => Some(BarDesign {
                rows: self.rows.clone(),
                heights: self.heights.clone(),
                lines: self.lines,
                dotted: self.dotted,
                fill: None,
            }),
            StripKind::DayBreak => self.bars.day_break.clone(),
            StripKind::ShootDay => self.bars.shoot_day.clone(),
            StripKind::Banner => self.bars.banner.clone(),
            StripKind::UnitBanner => self.bars.unit_banner.clone(),
        }
    }

    /// Changes one design. `None` gives a bar its usual look back; a strip always has a design.
    pub fn set_design(&mut self, kind: StripKind, design: Option<BarDesign>) {
        match kind {
            StripKind::Strip => {
                if let Some(d) = design {
                    self.rows = d.rows;
                    self.heights = d.heights;
                    self.lines = d.lines;
                    self.dotted = d.dotted;
                }
            }
            StripKind::DayBreak => self.bars.day_break = design,
            StripKind::ShootDay => self.bars.shoot_day = design,
            StripKind::Banner => self.bars.banner = design,
            StripKind::UnitBanner => self.bars.unit_banner = design,
        }
    }

    /// No design has more rows than a strip may have.
    pub fn is_valid(&self) -> bool {
        StripKind::ALL
            .into_iter()
            .filter_map(|k| self.design(k))
            .all(|d| d.rows.len() <= MAX_ROWS && d.heights.len() <= MAX_ROWS)
    }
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
    /// The colour of the text; `None` is black or white, whichever reads better.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<[u8; 3]>,
}

/// The fill of an omitted scene.
pub const OMITTED_COLOR: [u8; 3] = [0xA9, 0xA9, 0xAC];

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
        text: None,
    };
    let any = |tod: &str, fill: [u8; 3]| ColorRule {
        int_ext: None,
        time_of_day: Some(tod.into()),
        fill,
        text: None,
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
            text: None,
        },
    ]
}

/// The strip fill for a sheet.
pub fn strip_color(rules: &[ColorRule], int_ext: &str, time_of_day: &str) -> [u8; 3] {
    strip_colors(rules, int_ext, time_of_day).0
}

/// The strip fill for a sheet, and the text colour if the rule sets one.
pub fn strip_colors(
    rules: &[ColorRule],
    int_ext: &str,
    time_of_day: &str,
) -> ([u8; 3], Option<[u8; 3]>) {
    let own = |r: &&ColorRule| r.matches(int_ext, time_of_day);
    let names_a_word = |r: &&ColorRule| r.int_ext.is_some() || r.time_of_day.is_some();
    let found = rules.iter().find(own).filter(names_a_word).or_else(|| {
        // No rule has the scene's own words: `NOCHE` counts as `NIGHT`.
        let (ie, tod) = (usual_word(int_ext), usual_word(time_of_day));
        rules.iter().find(|r| r.matches(ie, tod))
    });
    found.map_or(([0xD9, 0xD9, 0xD9], None), |r| (r.fill, r.text))
}

/// The word of the default rules that means the same as a Spanish one, with or without accents.
/// Any other text comes back as it is.
fn usual_word(text: &str) -> &str {
    let plain: String = text
        .trim()
        .trim_end_matches('.')
        .chars()
        .flat_map(char::to_uppercase)
        // An accent may be a character of its own.
        .filter(|c| !matches!(c, '\u{301}' | '\u{303}'))
        .map(|c| match c {
            'Á' => 'A',
            'É' => 'E',
            'Í' => 'I',
            'Ó' => 'O',
            'Ú' => 'U',
            'Ñ' => 'N',
            c => c,
        })
        .collect();
    match plain.as_str() {
        "INTERIOR" => "INT",
        "EXTERIOR" => "EXT",
        "DIA" => "DAY",
        "NOCHE" | "MADRUGADA" => "NIGHT",
        "AMANECER" | "ALBA" => "DAWN",
        "MANANA" => "MORNING",
        "HORA MAGICA" => "MAGIC HOUR",
        "ATARDECER" | "ANOCHECER" | "OCASO" | "CREPUSCULO" => "DUSK",
        "TARDE" => "EVENING",
        _ => text,
    }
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
        heights: Vec::new(),
        lines: Lines::default(),
        dotted: false,
        bars: BarDesigns::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_words_have_the_colours_of_the_english_ones() {
        let mut rules = default_color_rules();
        for (spanish, english) in [
            (("EXT", "DÍA"), ("EXT", "DAY")),
            (("INT", "Di\u{301}a"), ("INT", "DAY")),
            (("INT", " noche "), ("INT", "NIGHT")),
            (("Exterior", "NOCHE"), ("EXT", "NIGHT")),
            (("INT", "MADRUGADA"), ("INT", "NIGHT")),
            (("INT/EXT", "AMANECER"), ("INT/EXT", "DAWN")),
            (("INT", "MAÑANA"), ("INT", "MORNING")),
            (("EXT", "HORA MÁGICA"), ("EXT", "MAGIC HOUR")),
            (("EXT", "ATARDECER"), ("EXT", "DUSK")),
            (("EXT", "TARDE"), ("EXT", "EVENING")),
        ] {
            let color = strip_color(&rules, spanish.0, spanish.1);
            assert_eq!(
                color,
                strip_color(&rules, english.0, english.1),
                "{spanish:?}"
            );
            assert_ne!(color, [0xD9, 0xD9, 0xD9], "{spanish:?}");
        }
        assert_eq!(strip_color(&rules, "INT", "LATER"), [0xD9, 0xD9, 0xD9]);

        // A rule with the scene's own word wins, wherever it is before the one for the rest. The
        // scenes that it leaves out keep the usual colours.
        let own = ColorRule {
            int_ext: Some("EXT".into()),
            time_of_day: Some("NOCHE".into()),
            fill: [1, 2, 3],
            text: None,
        };
        rules.insert(rules.len() - 1, own);
        assert_eq!(strip_color(&rules, "EXT", "NOCHE"), [1, 2, 3]);
        assert_eq!(strip_color(&rules, "INT", "NOCHE"), [0x6F, 0xA3, 0xE0]);
        assert_eq!(strip_color(&rules, "EXT", "NIGHT"), [0x7F, 0xC8, 0x7B]);
    }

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

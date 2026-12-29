//! What a report is: its kind and settings. A definition is plain data (JSON-friendly), so it
//! can be saved with the schedule or shared as a `.ksreport` file.

use jiff::civil::Date;
use ksched_core::{BoardId, CategoryId, ElementId, Item, RedFlagId, SubBoardId, WeekStart};
use serde::{Deserialize, Serialize};

use crate::page::PageStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportKind {
    OneLine,
    OneLineVertical,
    ShootingSchedule,
    Dood,
    DoodSummary,
    DailyCategoryTotal,
    Breakdown,
    Calendar,
    ElementList,
    ElementDetail,
    Conflict,
    RedFlag,
}

impl ReportKind {
    pub const ALL: [ReportKind; 12] = [
        ReportKind::OneLine,
        ReportKind::OneLineVertical,
        ReportKind::ShootingSchedule,
        ReportKind::Dood,
        ReportKind::DoodSummary,
        ReportKind::DailyCategoryTotal,
        ReportKind::Breakdown,
        ReportKind::Calendar,
        ReportKind::ElementList,
        ReportKind::ElementDetail,
        ReportKind::Conflict,
        ReportKind::RedFlag,
    ];

    /// Reports that make sense as an Excel sheet.
    pub fn exports_excel(self) -> bool {
        !matches!(self, ReportKind::Calendar | ReportKind::Breakdown)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportFont {
    Small,
    #[default]
    Default,
    Large,
}

impl ReportFont {
    /// The base size in points.
    pub fn points(self) -> f32 {
        match self {
            ReportFont::Small => 7.5,
            ReportFont::Default => 9.0,
            ReportFont::Large => 11.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageBreak {
    #[default]
    Continuous,
    /// A new page for every shooting day (or every element, in Element Detail).
    PerDay,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupBy {
    #[default]
    Strip,
    Day,
}

/// How the Daily Category Total counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuantityMode {
    /// Distinct elements working that day.
    #[default]
    Daily,
    /// Every appearance on every strip of the day (reuse is counted again).
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderOptions {
    pub production: bool,
    pub date: bool,
    pub page_numbers: bool,
}

impl Default for HeaderOptions {
    fn default() -> Self {
        HeaderOptions {
            production: true,
            date: true,
            page_numbers: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportDef {
    pub kind: ReportKind,
    pub board: Option<BoardId>,
    /// Several Sub-Boards print one after the other in one document. Empty: the first
    /// Sub-Board that is not the Boneyard.
    pub subs: Vec<SubBoardId>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub font: ReportFont,
    pub page: PageStyle,
    pub page_break: PageBreak,
    /// Empty: the report's default categories.
    pub categories: Vec<CategoryId>,
    pub group_by: GroupBy,
    pub quantity: QuantityMode,
    /// Element Detail and Element List: only this element.
    pub element: Option<ElementId>,
    /// Red Flag Report: only these flags. The Red Flags tab prints what it shows.
    #[serde(skip)]
    pub only_flags: Option<Vec<RedFlagId>>,
    /// One-line Schedule only: print just these items (Board "Print Selected").
    pub only_items: Option<Vec<Item>>,
    pub show_banners: bool,
    pub show_shoot_days: bool,
    pub header: HeaderOptions,
    /// The first day of the week in the Calendar Report and the Day-Out-of-Days.
    #[serde(default)]
    pub week_start: WeekStart,
}

impl ReportDef {
    pub fn new(kind: ReportKind) -> Self {
        ReportDef {
            kind,
            board: None,
            subs: Vec::new(),
            from: None,
            to: None,
            font: ReportFont::Default,
            page: PageStyle::default(),
            page_break: PageBreak::Continuous,
            categories: Vec::new(),
            group_by: GroupBy::Strip,
            quantity: QuantityMode::Daily,
            element: None,
            only_flags: None,
            only_items: None,
            show_banners: true,
            show_shoot_days: true,
            header: HeaderOptions::default(),
            week_start: WeekStart::Sunday,
        }
    }
}

/// The settings of a report that mean the same in any schedule (no Board, Sub-Board, element or
/// category IDs): what a `.ksreport` file holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportSettings {
    pub kind: ReportKind,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub font: ReportFont,
    pub page: PageStyle,
    pub page_break: PageBreak,
    pub group_by: GroupBy,
    pub quantity: QuantityMode,
    pub show_banners: bool,
    pub show_shoot_days: bool,
    pub header: HeaderOptions,
    pub week_start: WeekStart,
}

impl ReportSettings {
    pub fn of(def: &ReportDef) -> Self {
        ReportSettings {
            kind: def.kind,
            from: def.from,
            to: def.to,
            font: def.font,
            page: def.page,
            page_break: def.page_break,
            group_by: def.group_by,
            quantity: def.quantity,
            show_banners: def.show_banners,
            show_shoot_days: def.show_shoot_days,
            header: def.header,
            week_start: def.week_start,
        }
    }

    /// Puts these settings into `def`, leaving its Board, Sub-Boards and element as they are.
    pub fn apply(&self, def: &mut ReportDef) {
        def.kind = self.kind;
        def.from = self.from;
        def.to = self.to;
        def.font = self.font;
        def.page = self.page;
        def.page_break = self.page_break;
        def.group_by = self.group_by;
        def.quantity = self.quantity;
        def.show_banners = self.show_banners;
        def.show_shoot_days = self.show_shoot_days;
        def.header = self.header;
        def.week_start = self.week_start;
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReportError {
    #[error("the Board or Sub-Board does not exist")]
    NoBoard,
    #[error("this report needs Day Breaks on the Sub-Board")]
    NeedsDayBreaks,
    #[error("this report needs a start date on the Sub-Board")]
    NeedsStartDate,
}

impl ReportError {
    /// The message shown to the user, translated.
    pub fn message(&self) -> String {
        match self {
            ReportError::NoBoard => ksched_i18n::t!("report.no_board"),
            ReportError::NeedsDayBreaks => ksched_i18n::t!("report.needs_day_breaks"),
            ReportError::NeedsStartDate => ksched_i18n::t!("report.needs_start_date"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_carry_no_ids_and_apply_back() {
        let mut def = ReportDef::new(ReportKind::Dood);
        def.board = Some(BoardId(5));
        def.font = ReportFont::Large;
        def.week_start = WeekStart::Monday;
        let settings = ReportSettings::of(&def);
        let json = serde_json::to_string(&settings).unwrap();
        assert!(
            !json.contains("board") && !json.contains("subs") && !json.contains("element"),
            "{json}"
        );
        let mut other = ReportDef::new(ReportKind::OneLine);
        other.board = Some(BoardId(9));
        settings.apply(&mut other);
        assert_eq!(
            (other.kind, other.font, other.week_start, other.board),
            (
                ReportKind::Dood,
                ReportFont::Large,
                WeekStart::Monday,
                Some(BoardId(9))
            )
        );
    }

    #[test]
    fn a_definition_round_trips_through_json() {
        let mut def = ReportDef::new(ReportKind::OneLine);
        def.from = Some(jiff::civil::date(2026, 10, 16));
        def.categories = vec![CategoryId(3)];
        def.only_items = Some(vec![Item::Strip(ksched_core::SheetId(9))]);
        let json = serde_json::to_string(&def).unwrap();
        assert_eq!(serde_json::from_str::<ReportDef>(&json).unwrap(), def);
    }
}

//! Layout files (`.kslayout`) and report settings files (`.ksreport`).
//!
//! Inside a schedule, categories are referred to by ID, which means nothing in another
//! schedule. In a file they are written by built-in key or name, and matched again on import. A
//! category that is missing leaves its cell empty and is reported (the "missing Category"
//! warning).

use ksched_core::design::{
    Align, BarDesign, BarDesigns, Cell, CellStyle, FieldKind, FontSize, Lines, MAX_ROWS,
    StripLayout,
};
use ksched_core::{CategoryId, LayoutId, Schedule};
use serde::{Deserialize, Serialize};

use crate::{FORMAT_VERSION, IoError};

pub const LAYOUT_EXT: &str = "kslayout";
pub const REPORT_EXT: &str = "ksreport";

/// A category by built-in key or by name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryRef {
    #[serde(default)]
    pub builtin: Option<String>,
    pub name: String,
}

pub(crate) fn reference(s: &Schedule, id: CategoryId) -> Option<CategoryRef> {
    s.category(id).map(|c| CategoryRef {
        builtin: c.builtin.clone(),
        name: c.name.clone(),
    })
}

/// The category a reference names in this schedule.
pub(crate) fn resolve(s: &Schedule, r: &CategoryRef) -> Option<CategoryId> {
    s.all_categories()
        .find(|c| match (&r.builtin, &c.builtin) {
            (Some(a), Some(b)) => a == b,
            (None, None) => c.name.eq_ignore_ascii_case(&r.name),
            _ => false,
        })
        .map(|c| c.id)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum PortableField {
    SceneNumber,
    IntExt,
    Set,
    Element(CategoryRef),
    IdList(CategoryRef),
    CustomText(String),
    ScriptDay,
    Pages,
    ScriptPage,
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
    DayNight,
    ElementQuantity(CategoryRef),
    Sunrise,
    Sunset,
    Synopsis,
    Comments,
    Revision,
    DayTitle,
    DayLabel,
    StripCount,
    EstimatedTime,
    ElementFullQuantity(CategoryRef),
    BannerText,
    BannerDuration,
}

fn to_portable(s: &Schedule, f: &FieldKind) -> PortableField {
    let cat = |id: &CategoryId| reference(s, *id);
    match f {
        FieldKind::SceneNumber => PortableField::SceneNumber,
        FieldKind::IntExt => PortableField::IntExt,
        FieldKind::Set => PortableField::Set,
        FieldKind::Element(c) => cat(c).map_or(PortableField::Space, PortableField::Element),
        FieldKind::IdList(c) => cat(c).map_or(PortableField::Space, PortableField::IdList),
        FieldKind::CustomText(t) => PortableField::CustomText(t.clone()),
        FieldKind::ScriptDay => PortableField::ScriptDay,
        FieldKind::Pages => PortableField::Pages,
        FieldKind::ScriptPage => PortableField::ScriptPage,
        FieldKind::Page8th => PortableField::Page8th,
        FieldKind::Location => PortableField::Location,
        FieldKind::Unit => PortableField::Unit,
        FieldKind::ShootTime => PortableField::ShootTime,
        FieldKind::ScreenTime => PortableField::ScreenTime,
        FieldKind::Space => PortableField::Space,
        FieldKind::Episode => PortableField::Episode,
        FieldKind::Sequence => PortableField::Sequence,
        FieldKind::ShootingDate => PortableField::ShootingDate,
        FieldKind::ShootingDay => PortableField::ShootingDay,
        FieldKind::DayNight => PortableField::DayNight,
        FieldKind::ElementQuantity(c) => {
            cat(c).map_or(PortableField::Space, PortableField::ElementQuantity)
        }
        FieldKind::Sunrise => PortableField::Sunrise,
        FieldKind::Sunset => PortableField::Sunset,
        FieldKind::Synopsis => PortableField::Synopsis,
        FieldKind::Comments => PortableField::Comments,
        FieldKind::Revision => PortableField::Revision,
        FieldKind::DayTitle => PortableField::DayTitle,
        FieldKind::DayLabel => PortableField::DayLabel,
        FieldKind::StripCount => PortableField::StripCount,
        FieldKind::EstimatedTime => PortableField::EstimatedTime,
        FieldKind::ElementFullQuantity(c) => {
            cat(c).map_or(PortableField::Space, PortableField::ElementFullQuantity)
        }
        FieldKind::BannerText => PortableField::BannerText,
        FieldKind::BannerDuration => PortableField::BannerDuration,
    }
}

/// The field in this schedule; a category that does not exist becomes an empty cell and its
/// name is added to `missing`.
fn from_portable(s: &Schedule, f: &PortableField, missing: &mut Vec<String>) -> FieldKind {
    let mut cat = |r: &CategoryRef, make: fn(CategoryId) -> FieldKind| match resolve(s, r) {
        Some(id) => make(id),
        None => {
            if !missing.contains(&r.name) {
                missing.push(r.name.clone());
            }
            FieldKind::Space
        }
    };
    match f {
        PortableField::SceneNumber => FieldKind::SceneNumber,
        PortableField::IntExt => FieldKind::IntExt,
        PortableField::Set => FieldKind::Set,
        PortableField::Element(r) => cat(r, FieldKind::Element),
        PortableField::IdList(r) => cat(r, FieldKind::IdList),
        PortableField::CustomText(t) => FieldKind::CustomText(t.clone()),
        PortableField::ScriptDay => FieldKind::ScriptDay,
        PortableField::Pages => FieldKind::Pages,
        PortableField::ScriptPage => FieldKind::ScriptPage,
        PortableField::Page8th => FieldKind::Page8th,
        PortableField::Location => FieldKind::Location,
        PortableField::Unit => FieldKind::Unit,
        PortableField::ShootTime => FieldKind::ShootTime,
        PortableField::ScreenTime => FieldKind::ScreenTime,
        PortableField::Space => FieldKind::Space,
        PortableField::Episode => FieldKind::Episode,
        PortableField::Sequence => FieldKind::Sequence,
        PortableField::ShootingDate => FieldKind::ShootingDate,
        PortableField::ShootingDay => FieldKind::ShootingDay,
        PortableField::DayNight => FieldKind::DayNight,
        PortableField::ElementQuantity(r) => cat(r, FieldKind::ElementQuantity),
        PortableField::Sunrise => FieldKind::Sunrise,
        PortableField::Sunset => FieldKind::Sunset,
        PortableField::Synopsis => FieldKind::Synopsis,
        PortableField::Comments => FieldKind::Comments,
        PortableField::Revision => FieldKind::Revision,
        PortableField::DayTitle => FieldKind::DayTitle,
        PortableField::DayLabel => FieldKind::DayLabel,
        PortableField::StripCount => FieldKind::StripCount,
        PortableField::EstimatedTime => FieldKind::EstimatedTime,
        PortableField::ElementFullQuantity(r) => cat(r, FieldKind::ElementFullQuantity),
        PortableField::BannerText => FieldKind::BannerText,
        PortableField::BannerDuration => FieldKind::BannerDuration,
    }
}

#[derive(Serialize, Deserialize)]
struct PortableCell {
    field: PortableField,
    weight: u32,
    #[serde(default)]
    align: Align,
    #[serde(default)]
    size: FontSize,
    #[serde(default)]
    style: CellStyle,
}

#[derive(Serialize, Deserialize)]
struct PortableBar {
    rows: Vec<Vec<PortableCell>>,
    #[serde(default)]
    heights: Vec<u16>,
    #[serde(default)]
    lines: Lines,
    #[serde(default)]
    dotted: bool,
    #[serde(default)]
    fill: Option<[u8; 3]>,
}

#[derive(Serialize, Deserialize)]
struct LayoutFile {
    format_version: u32,
    kind: String,
    name: String,
    rows: Vec<Vec<PortableCell>>,
    #[serde(default = "yes")]
    show_conflicts: bool,
    #[serde(default = "yes")]
    show_red_flags: bool,
    #[serde(default)]
    heights: Vec<u16>,
    #[serde(default)]
    lines: Lines,
    #[serde(default)]
    dotted: bool,
    #[serde(default)]
    day_break: Option<PortableBar>,
    #[serde(default)]
    shoot_day: Option<PortableBar>,
    #[serde(default)]
    banner: Option<PortableBar>,
    #[serde(default)]
    unit_banner: Option<PortableBar>,
}

fn export_rows(s: &Schedule, rows: &[Vec<Cell>]) -> Vec<Vec<PortableCell>> {
    let cell = |c: &Cell| PortableCell {
        field: to_portable(s, &c.field),
        weight: c.weight,
        align: c.align,
        size: c.size,
        style: c.style,
    };
    rows.iter()
        .map(|row| row.iter().map(cell).collect())
        .collect()
}

fn import_rows(
    s: &Schedule,
    rows: &[Vec<PortableCell>],
    missing: &mut Vec<String>,
) -> Vec<Vec<Cell>> {
    let mut cell = |c: &PortableCell| Cell {
        field: from_portable(s, &c.field, missing),
        weight: c.weight.max(1),
        align: c.align,
        size: c.size,
        style: c.style,
    };
    rows.iter()
        .take(MAX_ROWS)
        .map(|row| row.iter().map(&mut cell).collect())
        .collect()
}

fn yes() -> bool {
    true
}

const LAYOUT_KIND: &str = "strip-layout";
const REPORT_KIND: &str = "report-settings";

/// A strip layout read from a file, ready to insert into a schedule.
#[derive(Debug, PartialEq)]
pub struct ImportedLayout {
    pub layout: StripLayout,
    /// Categories the file uses that this schedule does not have.
    pub missing: Vec<String>,
}

pub fn export_layout(s: &Schedule, layout: &StripLayout) -> Result<Vec<u8>, IoError> {
    let bar = |b: &Option<BarDesign>| {
        b.as_ref().map(|b| PortableBar {
            rows: export_rows(s, &b.rows),
            heights: b.heights.clone(),
            lines: b.lines,
            dotted: b.dotted,
            fill: b.fill,
        })
    };
    let file = LayoutFile {
        format_version: FORMAT_VERSION,
        kind: LAYOUT_KIND.into(),
        name: layout.name.clone(),
        rows: export_rows(s, &layout.rows),
        show_conflicts: layout.show_conflicts,
        show_red_flags: layout.show_red_flags,
        heights: layout.heights.clone(),
        lines: layout.lines,
        dotted: layout.dotted,
        day_break: bar(&layout.bars.day_break),
        shoot_day: bar(&layout.bars.shoot_day),
        banner: bar(&layout.bars.banner),
        unit_banner: bar(&layout.bars.unit_banner),
    };
    let mut bytes = serde_json::to_vec_pretty(&file)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Reads a layout. `id` is the new layout's ID (allocate it with `Schedule::new_layout_id`).
pub fn import_layout(s: &Schedule, bytes: &[u8], id: LayoutId) -> Result<ImportedLayout, IoError> {
    let file: LayoutFile = serde_json::from_slice(bytes)?;
    if file.format_version > FORMAT_VERSION {
        return Err(IoError::TooNew {
            found: file.format_version,
        });
    }
    if file.kind != LAYOUT_KIND {
        return Err(IoError::Json(serde::de::Error::custom(
            "this is not a strip layout file",
        )));
    }
    let mut missing = Vec::new();
    let rows = import_rows(s, &file.rows, &mut missing);
    let mut bar = |b: &Option<PortableBar>| {
        b.as_ref().map(|b| BarDesign {
            rows: import_rows(s, &b.rows, &mut missing),
            heights: b.heights.iter().take(MAX_ROWS).copied().collect(),
            lines: b.lines,
            dotted: b.dotted,
            fill: b.fill,
        })
    };
    let bars = BarDesigns {
        day_break: bar(&file.day_break),
        shoot_day: bar(&file.shoot_day),
        banner: bar(&file.banner),
        unit_banner: bar(&file.unit_banner),
    };
    Ok(ImportedLayout {
        layout: StripLayout {
            id,
            name: file.name,
            rows,
            show_conflicts: file.show_conflicts,
            show_red_flags: file.show_red_flags,
            heights: file.heights.into_iter().take(MAX_ROWS).collect(),
            lines: file.lines,
            dotted: file.dotted,
            bars,
        },
        missing,
    })
}

// ---------------------------------------------------------------- report settings

#[derive(Serialize, Deserialize)]
struct ReportFile {
    format_version: u32,
    kind: String,
    /// The report's settings with every ID removed.
    settings: serde_json::Value,
    categories: Vec<CategoryRef>,
}

/// Report settings read from a file.
pub struct ImportedReport<T> {
    pub settings: T,
    pub categories: Vec<CategoryId>,
    pub missing: Vec<String>,
}

/// Saves report settings (any serialisable value without IDs) and the chosen categories.
pub fn export_report_settings<T: Serialize>(
    s: &Schedule,
    settings: &T,
    categories: &[CategoryId],
) -> Result<Vec<u8>, IoError> {
    let file = ReportFile {
        format_version: FORMAT_VERSION,
        kind: REPORT_KIND.into(),
        settings: serde_json::to_value(settings)?,
        categories: categories.iter().filter_map(|c| reference(s, *c)).collect(),
    };
    let mut bytes = serde_json::to_vec_pretty(&file)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn import_report_settings<T: for<'de> Deserialize<'de>>(
    s: &Schedule,
    bytes: &[u8],
) -> Result<ImportedReport<T>, IoError> {
    let file: ReportFile = serde_json::from_slice(bytes)?;
    if file.format_version > FORMAT_VERSION {
        return Err(IoError::TooNew {
            found: file.format_version,
        });
    }
    if file.kind != REPORT_KIND {
        return Err(IoError::Json(serde::de::Error::custom(
            "this is not a report settings file",
        )));
    }
    let mut missing = Vec::new();
    let mut categories = Vec::new();
    for r in &file.categories {
        match resolve(s, r) {
            Some(id) => categories.push(id),
            None => missing.push(r.name.clone()),
        }
    }
    Ok(ImportedReport {
        settings: serde_json::from_value(file.settings)?,
        categories,
        missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::command::Command;
    use ksched_core::design::default_layout;
    use ksched_core::{Category, History};

    fn schedule_with_extra_category() -> (History, CategoryId, CategoryId) {
        let mut h = History::new(Schedule::with_builtin_categories("A"));
        let cast = h.schedule().categories().next().unwrap().id;
        let extra = h.schedule_mut_for_ids().new_category_id();
        h.execute(Command::InsertCategory(Category {
            id: extra,
            name: "Drones".into(),
            ..Default::default()
        }))
        .unwrap();
        (h, cast, extra)
    }

    #[test]
    fn a_layout_round_trips_and_gets_the_new_id() {
        let (mut h, cast, _) = schedule_with_extra_category();
        let mut layout = default_layout(LayoutId(1), "My strip", Some(cast));
        layout.rows[0][0].style = CellStyle {
            bold: true,
            merge_down: 1,
            color: Some([1, 2, 3]),
            ..Default::default()
        };
        layout.bars.unit_banner = Some(BarDesign {
            rows: vec![vec![Cell::new(FieldKind::ElementQuantity(cast), 5)]],
            heights: vec![30],
            lines: Lines::Horizontal,
            dotted: true,
            fill: Some([9, 8, 7]),
        });
        layout.lines = Lines::Vertical;
        layout.heights = vec![0, 40];
        let bytes = export_layout(h.schedule(), &layout).unwrap();
        let id = h.schedule_mut_for_ids().new_layout_id();
        let imported = import_layout(h.schedule(), &bytes, id).unwrap();
        assert!(imported.missing.is_empty());
        assert_eq!(imported.layout, StripLayout { id, ..layout });
        // The text is readable and stable.
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("\"strip-layout\"") && text.contains("cast_members"));
    }

    #[test]
    fn categories_are_matched_by_name_in_another_schedule_and_missing_ones_are_reported() {
        let (mut a, cast, drones) = schedule_with_extra_category();
        let mut layout = default_layout(LayoutId(1), "Drone strip", Some(cast));
        layout.rows[1].push(Cell::new(FieldKind::Element(drones), 30));
        let bytes = export_layout(a.schedule(), &layout).unwrap();

        // Another schedule: the built-in cast category has a different ID, and there are no Drones.
        let mut b = History::new(Schedule::with_builtin_categories("B"));
        let _ = b.schedule_mut_for_ids().new_layout_id();
        let id = b.schedule_mut_for_ids().new_layout_id();
        let imported = import_layout(b.schedule(), &bytes, id).unwrap();
        assert_eq!(imported.missing, ["Drones"]);
        let cast_b = b.schedule().categories().next().unwrap().id;
        assert!(
            imported.layout.rows[1]
                .iter()
                .any(|c| c.field == FieldKind::IdList(cast_b)),
            "cast found by its built-in key"
        );
        let last = imported.layout.rows[1].last().unwrap();
        assert_eq!(
            last.field,
            FieldKind::Space,
            "the missing category left its cell empty"
        );
        // A user category is matched by (case-insensitive) name.
        let drones_b = b.schedule_mut_for_ids().new_category_id();
        b.execute(Command::InsertCategory(Category {
            id: drones_b,
            name: "drones".into(),
            ..Default::default()
        }))
        .unwrap();
        let id = b.schedule_mut_for_ids().new_layout_id();
        let again = import_layout(b.schedule(), &bytes, id).unwrap();
        assert!(again.missing.is_empty());
        assert!(
            again.layout.rows[1]
                .iter()
                .any(|c| c.field == FieldKind::Element(drones_b))
        );
        let _ = a.schedule_mut_for_ids();
    }

    #[test]
    fn wrong_or_newer_files_are_refused() {
        let s = Schedule::with_builtin_categories("A");
        let report = export_report_settings(&s, &serde_json::json!({"a": 1}), &[]).unwrap();
        assert!(
            import_layout(&s, &report, LayoutId(9)).is_err(),
            "a report file is not a layout"
        );
        assert!(import_layout(&s, b"not json", LayoutId(9)).is_err());
        let newer = br#"{"format_version": 99, "kind": "strip-layout", "name": "x", "rows": []}"#;
        assert!(matches!(
            import_layout(&s, newer, LayoutId(9)),
            Err(IoError::TooNew { found: 99 })
        ));
        let layout = default_layout(LayoutId(1), "L", None);
        let l = export_layout(&s, &layout).unwrap();
        assert!(
            import_report_settings::<serde_json::Value>(&s, &l).is_err(),
            "a layout is not report settings"
        );
    }

    #[test]
    fn report_settings_keep_categories_by_name() {
        let (a, cast, drones) = schedule_with_extra_category();
        let bytes = export_report_settings(
            a.schedule(),
            &serde_json::json!({"font": "Large"}),
            &[cast, drones],
        )
        .unwrap();
        let b = Schedule::with_builtin_categories("B");
        let imported: ImportedReport<serde_json::Value> =
            import_report_settings(&b, &bytes).unwrap();
        assert_eq!(imported.settings["font"], "Large");
        assert_eq!(imported.categories, [b.categories().next().unwrap().id]);
        assert_eq!(imported.missing, ["Drones"]);
    }
}

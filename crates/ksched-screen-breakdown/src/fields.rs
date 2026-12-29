//! The 17 fields of the sheet header (program.md §3.2), as text in and out with validation.

use ksched_core::values::ValueError;
use ksched_core::{ClockTime, PageCount, ScreenTime, Sheet};
use ksched_i18n::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeaderField {
    SceneNumber,
    IntExt,
    Set,
    TimeOfDay,
    Sunrise,
    Sunset,
    Pages,
    ShootTime,
    Synopsis,
    Location,
    ScriptPages,
    ScriptDay,
    ScreenTime,
    Unit,
    Sequence,
    Episode,
    Comments,
}

impl HeaderField {
    pub const ALL: [HeaderField; 17] = [
        HeaderField::SceneNumber,
        HeaderField::IntExt,
        HeaderField::Set,
        HeaderField::TimeOfDay,
        HeaderField::Sunrise,
        HeaderField::Sunset,
        HeaderField::Pages,
        HeaderField::ShootTime,
        HeaderField::Synopsis,
        HeaderField::Location,
        HeaderField::ScriptPages,
        HeaderField::ScriptDay,
        HeaderField::ScreenTime,
        HeaderField::Unit,
        HeaderField::Sequence,
        HeaderField::Episode,
        HeaderField::Comments,
    ];

    pub fn key(self) -> &'static str {
        match self {
            HeaderField::SceneNumber => "scene_number",
            HeaderField::IntExt => "int_ext",
            HeaderField::Set => "set",
            HeaderField::TimeOfDay => "time_of_day",
            HeaderField::Sunrise => "sunrise",
            HeaderField::Sunset => "sunset",
            HeaderField::Pages => "pages",
            HeaderField::ShootTime => "shoot_time",
            HeaderField::Synopsis => "synopsis",
            HeaderField::Location => "location",
            HeaderField::ScriptPages => "script_pages",
            HeaderField::ScriptDay => "script_day",
            HeaderField::ScreenTime => "screen_time",
            HeaderField::Unit => "unit",
            HeaderField::Sequence => "sequence",
            HeaderField::Episode => "episode",
            HeaderField::Comments => "comments",
        }
    }

    pub fn label(self) -> String {
        match self {
            HeaderField::SceneNumber => t!("breakdown_screen.scene_number"),
            HeaderField::IntExt => t!("scene_header.interior_exterior"),
            HeaderField::Set => t!("scene_header.set"),
            HeaderField::TimeOfDay => t!("scene_header.time_of_day"),
            HeaderField::Sunrise => t!("scene_header.sunrise"),
            HeaderField::Sunset => t!("scene_header.sunset"),
            HeaderField::Pages => t!("scene_header.pages"),
            HeaderField::ShootTime => t!("scene_header.shoot_time"),
            HeaderField::Synopsis => t!("scene_header.synopsis"),
            HeaderField::Location => t!("scene_header.location"),
            HeaderField::ScriptPages => t!("scene_header.script_pages"),
            HeaderField::ScriptDay => t!("scene_header.script_day"),
            HeaderField::ScreenTime => t!("scene_header.screen_time"),
            HeaderField::Unit => t!("scene_header.unit"),
            HeaderField::Sequence => t!("scene_header.sequence"),
            HeaderField::Episode => t!("scene_header.episode"),
            HeaderField::Comments => t!("scene_header.comments"),
        }
    }

    /// The order a new user sees, as in Movie Magic; fields can be dragged to another place.
    pub const DEFAULT_ORDER: [HeaderField; 17] = [
        HeaderField::IntExt,
        HeaderField::SceneNumber,
        HeaderField::Set,
        HeaderField::TimeOfDay,
        HeaderField::ShootTime,
        HeaderField::Synopsis,
        HeaderField::Pages,
        HeaderField::ScriptPages,
        HeaderField::ScriptDay,
        HeaderField::Location,
        HeaderField::ScreenTime,
        HeaderField::Unit,
        HeaderField::Sequence,
        HeaderField::Episode,
        HeaderField::Sunrise,
        HeaderField::Sunset,
        HeaderField::Comments,
    ];

    /// The narrowest the text box may be, and its share of the space left in its row.
    pub fn width(self) -> (f32, f32) {
        match self {
            HeaderField::Synopsis => (300.0, 5.0),
            HeaderField::Set => (220.0, 3.0),
            HeaderField::Comments => (200.0, 4.0),
            HeaderField::Location => (170.0, 2.0),
            HeaderField::TimeOfDay
            | HeaderField::Unit
            | HeaderField::Sequence
            | HeaderField::Episode => (90.0, 1.0),
            HeaderField::ScriptDay => (70.0, 0.5),
            HeaderField::IntExt | HeaderField::SceneNumber => (64.0, 0.5),
            _ => (54.0, 0.0),
        }
    }

    /// The field as shown in its text box.
    pub fn get(self, s: &Sheet) -> String {
        let time = |t: Option<ClockTime>| t.map(|t| t.to_string()).unwrap_or_default();
        match self {
            HeaderField::SceneNumber => s.scene_number.clone(),
            HeaderField::IntExt => s.int_ext.clone(),
            HeaderField::Set => s.set.clone(),
            HeaderField::TimeOfDay => s.time_of_day.clone(),
            HeaderField::Sunrise => time(s.sunrise),
            HeaderField::Sunset => time(s.sunset),
            HeaderField::Pages => s.pages.to_string(),
            HeaderField::ShootTime => time(s.shoot_time),
            HeaderField::Synopsis => s.description.clone(),
            HeaderField::Location => s.location.clone(),
            HeaderField::ScriptPages => s.script_pages.clone(),
            HeaderField::ScriptDay => s.script_day.clone(),
            HeaderField::ScreenTime => s.screen_time.map(|t| t.to_string()).unwrap_or_default(),
            HeaderField::Unit => s.unit.clone(),
            HeaderField::Sequence => s.sequence.clone(),
            HeaderField::Episode => s.episode.clone(),
            HeaderField::Comments => s.comments.clone(),
        }
    }

    /// Parses `text` into the sheet. Times, pages and screen time are validated; an empty time
    /// clears it. Sunrise must be before noon and sunset from noon on.
    pub fn set(self, s: &mut Sheet, text: &str) -> Result<(), ValueError> {
        let text = text.trim();
        let optional_time = |text: &str| -> Result<Option<ClockTime>, ValueError> {
            if text.is_empty() {
                Ok(None)
            } else {
                text.parse().map(Some)
            }
        };
        match self {
            HeaderField::SceneNumber => s.scene_number = text.into(),
            HeaderField::IntExt => s.int_ext = text.to_uppercase(),
            HeaderField::Set => s.set = text.into(),
            HeaderField::TimeOfDay => s.time_of_day = text.to_uppercase(),
            HeaderField::Sunrise => {
                let v = optional_time(text)?;
                if v.is_some_and(|t| !t.is_morning()) {
                    return Err(ValueError::ClockTime(text.into()));
                }
                s.sunrise = v;
            }
            HeaderField::Sunset => {
                let v = optional_time(text)?;
                if v.is_some_and(|t| t.is_morning()) {
                    return Err(ValueError::ClockTime(text.into()));
                }
                s.sunset = v;
            }
            HeaderField::Pages => {
                s.pages = if text.is_empty() {
                    PageCount::ZERO
                } else {
                    text.parse()?
                }
            }
            HeaderField::ShootTime => s.shoot_time = optional_time(text)?,
            HeaderField::Synopsis => s.description = text.into(),
            HeaderField::Location => s.location = text.into(),
            HeaderField::ScriptPages => s.script_pages = text.into(),
            HeaderField::ScriptDay => s.script_day = text.into(),
            HeaderField::ScreenTime => {
                s.screen_time = if text.is_empty() {
                    None
                } else {
                    Some(text.parse::<ScreenTime>()?)
                }
            }
            HeaderField::Unit => s.unit = text.into(),
            HeaderField::Sequence => s.sequence = text.into(),
            HeaderField::Episode => s.episode = text.into(),
            HeaderField::Comments => s.comments = text.into(),
        }
        Ok(())
    }
}

/// Moves the item at `from` so that it ends up at index `to` (drag and drop reorder).
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from >= items.len() || to >= items.len() || from == to {
        return;
    }
    let item = items.remove(from);
    items.insert(to, item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_seventeen_distinct_fields() {
        let keys: std::collections::HashSet<_> = HeaderField::ALL.iter().map(|f| f.key()).collect();
        assert_eq!(keys.len(), 17);
    }

    #[test]
    fn every_field_round_trips_through_text() {
        let mut s = Sheet::default();
        for (field, text) in [
            (HeaderField::Sunrise, "06:15"),
            (HeaderField::Sunset, "18:40"),
            (HeaderField::ShootTime, "07:00"),
            (HeaderField::ScreenTime, "01:30"),
            (HeaderField::Pages, "2 3/8"),
            (HeaderField::IntExt, "INT"),
            (HeaderField::Episode, "EP10"),
        ] {
            field.set(&mut s, text).unwrap();
            assert_eq!(field.get(&s), text, "{field:?}");
        }
        HeaderField::Sunrise.set(&mut s, "").unwrap();
        assert!(s.sunrise.is_none());
    }

    #[test]
    fn times_are_validated() {
        let mut s = Sheet::default();
        assert!(
            HeaderField::Sunrise.set(&mut s, "18:00").is_err(),
            "sunrise is before noon"
        );
        assert!(
            HeaderField::Sunset.set(&mut s, "06:00").is_err(),
            "sunset is from noon"
        );
        assert!(HeaderField::ShootTime.set(&mut s, "25:00").is_err());
        assert!(HeaderField::ScreenTime.set(&mut s, "1:75").is_err());
        assert!(HeaderField::Pages.set(&mut s, "x").is_err());
        assert_eq!(s, Sheet::default(), "failed edits change nothing");
    }

    #[test]
    fn move_item_places_the_item_at_the_target_index() {
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
        move_item(&mut v, 3, 0);
        assert_eq!(v, [4, 2, 3, 1]);
        move_item(&mut v, 9, 0);
        assert_eq!(v, [4, 2, 3, 1]);
    }
}

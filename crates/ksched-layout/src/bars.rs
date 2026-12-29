//! Day Breaks, Shoot Days, Banners and Unit Banners as strips.

use ksched_core::design::{
    Align, BarDesign, Cell, CellStyle, FieldKind, FontSize, Lines, StripKind, StripLayout,
};
use ksched_core::{Banner, BannerSize, Schedule, Sheet, SheetId};
use ksched_engine::{DayInfo, Segment, Totals, quantity};
use ksched_i18n::t;

use crate::{ResolvedStrip, format_date, minutes_text, quantity_text};

/// What a bar is about.
#[derive(Clone, Copy, Debug)]
pub enum Bar<'a> {
    DayBreak {
        day: &'a DayInfo,
        label: &'a str,
    },
    ShootDay {
        day: &'a DayInfo,
        label: &'a str,
    },
    /// `segment` is what a Unit Banner totals.
    Banner {
        banner: &'a Banner,
        segment: Option<&'a Segment>,
    },
}

/// Nearly black: a Shoot Day above it stays apart.
const DAY_BREAK_FILL: [u8; 3] = [0x2B, 0x28, 0x2C];
const SHOOT_DAY_FILL: [u8; 3] = [0, 0, 0];

impl<'a> Bar<'a> {
    pub fn kind(&self) -> StripKind {
        match self {
            Bar::DayBreak { .. } => StripKind::DayBreak,
            Bar::ShootDay { .. } => StripKind::ShootDay,
            Bar::Banner { banner, .. } if banner.is_unit() => StripKind::UnitBanner,
            Bar::Banner { .. } => StripKind::Banner,
        }
    }

    fn day(&self) -> Option<&'a DayInfo> {
        match self {
            Bar::DayBreak { day, .. } | Bar::ShootDay { day, .. } => Some(day),
            Bar::Banner { .. } => None,
        }
    }

    fn totals(&self) -> Option<(&'a Totals, &'a [SheetId])> {
        match self {
            Bar::DayBreak { day, .. } | Bar::ShootDay { day, .. } => {
                Some((&day.totals, &day.strips))
            }
            Bar::Banner { segment, .. } => segment.map(|s| (&s.totals, s.strips.as_slice())),
        }
    }

    fn text(&self, field: &FieldKind, schedule: &Schedule) -> String {
        let of_totals = |f: &dyn Fn(&Totals, &[SheetId]) -> String| {
            self.totals().map(|(t, s)| f(t, s)).unwrap_or_default()
        };
        fn sheets<'s>(s: &'s Schedule, ids: &[SheetId]) -> Vec<&'s Sheet> {
            ids.iter().filter_map(|id| s.sheet(*id)).collect()
        }
        let of_banner = |f: &dyn Fn(&Banner) -> String| match self {
            Bar::Banner { banner, .. } => f(banner),
            _ => String::new(),
        };
        // A day without the times says 00:00, as the manual describes.
        let sun = |time: Option<ksched_core::ClockTime>| match time {
            Some(t) => t.to_string(),
            None => "00:00".into(),
        };
        match field {
            FieldKind::DayTitle => match self {
                Bar::DayBreak { day, .. } => t!("board.end_of_day", number = day.number),
                Bar::ShootDay { day, .. } => match schedule.labels().shoot_day.trim() {
                    "" => t!("board.shoot_day_label", number = day.number),
                    own => format!("{own} #{}", day.number),
                },
                Bar::Banner { .. } => String::new(),
            },
            FieldKind::DayLabel => match self {
                Bar::DayBreak { label, .. } | Bar::ShootDay { label, .. } => label.to_string(),
                Bar::Banner { .. } => String::new(),
            },
            FieldKind::ShootingDay => self.day().map(|d| d.number.to_string()).unwrap_or_default(),
            FieldKind::ShootingDate => self
                .day()
                .and_then(|d| d.date)
                .map(format_date)
                .unwrap_or_default(),
            FieldKind::Pages => of_totals(&|t, _| t!("strip_text.pages", pages = t.pages)),
            FieldKind::Page8th => of_totals(&|t, _| t.pages.eighths().to_string()),
            FieldKind::StripCount => {
                of_totals(&|t, _| t!("board_screen.strip_count", count = t.strips))
            }
            FieldKind::EstimatedTime => {
                of_totals(&|t, _| t!("strip_text.estimated", time = minutes_text(t.minutes)))
            }
            FieldKind::ScreenTime => {
                of_totals(&|t, _| t!("strip_text.screen_time", time = t.screen_time))
            }
            FieldKind::Sunrise => {
                of_totals(&|t, _| t!("strip_text.sunrise", time = sun(t.sunrise)))
            }
            FieldKind::Sunset => of_totals(&|t, _| t!("strip_text.sunset", time = sun(t.sunset))),
            FieldKind::ElementQuantity(c) => of_totals(&|_, ids| {
                let q = quantity::daily(schedule, *c, sheets(schedule, ids));
                quantity_text(schedule, *c, &q)
            }),
            FieldKind::ElementFullQuantity(c) => of_totals(&|_, ids| {
                let q = quantity::full(schedule, *c, sheets(schedule, ids));
                quantity_text(schedule, *c, &q)
            }),
            FieldKind::Unit => of_banner(&|b| {
                b.unit
                    .and_then(|id| schedule.element(id))
                    .map(|e| e.name.clone())
                    .unwrap_or_default()
            }),
            FieldKind::BannerText => of_banner(&|b| b.text.clone()),
            FieldKind::BannerDuration => of_banner(&|b| match b.duration_minutes {
                0 => String::new(),
                minutes => minutes_text(minutes),
            }),
            FieldKind::CustomText(text) => text.clone(),
            _ => String::new(),
        }
    }
}

/// The usual look of a bar, used until the layout has a design of its own.
pub fn default_design(kind: StripKind, schedule: &Schedule) -> BarDesign {
    let bold = |field, weight| {
        let mut cell = Cell::new(field, weight);
        cell.style = CellStyle {
            bold: true,
            ..Default::default()
        };
        cell
    };
    let right = |field, weight| Cell {
        align: Align::Right,
        ..Cell::new(field, weight)
    };
    let builtin = |key: &str| {
        let mut all = schedule.categories();
        all.find(|c| c.builtin.as_deref() == Some(key))
            .map(|c| c.id)
    };
    let count = |key, weight| {
        builtin(key).map(|c| Cell {
            size: FontSize::Small,
            ..Cell::new(FieldKind::ElementQuantity(c), weight)
        })
    };
    let row = match kind {
        StripKind::Strip => Vec::new(),
        StripKind::DayBreak => {
            let mut row = vec![
                bold(FieldKind::DayTitle, 17),
                Cell::new(FieldKind::ShootingDate, 12),
                Cell::new(FieldKind::StripCount, 10),
                Cell::new(FieldKind::Pages, 13),
                Cell::new(FieldKind::EstimatedTime, 14),
            ];
            row.extend(count("cast_members", 16));
            row.extend(count("background_actors", 18));
            row
        }
        StripKind::ShootDay => vec![
            bold(FieldKind::DayTitle, 17),
            bold(FieldKind::ShootingDate, 22),
            Cell::new(FieldKind::DayLabel, 61),
        ],
        StripKind::Banner => vec![
            Cell::new(FieldKind::BannerText, 90),
            right(FieldKind::BannerDuration, 10),
        ],
        StripKind::UnitBanner => {
            let mut row = vec![
                bold(FieldKind::Unit, 17),
                Cell::new(FieldKind::BannerText, 25),
                Cell::new(FieldKind::StripCount, 10),
                Cell::new(FieldKind::Pages, 13),
                Cell::new(FieldKind::EstimatedTime, 14),
            ];
            row.extend(count("cast_members", 21));
            row
        }
    };
    BarDesign {
        rows: vec![row],
        lines: Lines::None,
        ..Default::default()
    }
}

/// A bar laid out like a strip.
pub fn resolve_bar(layout: &StripLayout, bar: &Bar, schedule: &Schedule) -> ResolvedStrip {
    let kind = bar.kind();
    let mut design = layout
        .design(kind)
        .unwrap_or_else(|| default_design(kind, schedule));
    let usual = design.fill;
    let fill = match bar {
        Bar::DayBreak { .. } => usual.unwrap_or(DAY_BREAK_FILL),
        Bar::ShootDay { .. } => usual.unwrap_or(SHOOT_DAY_FILL),
        Bar::Banner { banner, .. } => {
            // Each banner has a look of its own for its text.
            let own = banner.style;
            for cell in design.rows.iter_mut().flatten() {
                if cell.field == FieldKind::BannerText {
                    cell.style.bold |= own.bold;
                    cell.style.italic |= own.italic;
                    cell.size = own.size;
                    cell.align = own.align;
                }
            }
            own.color.or(usual).unwrap_or_else(|| banner.fill())
        }
    };
    let strip = ResolvedStrip::new(&design, fill, None, |cell| bar.text(&cell.field, schedule));
    match bar {
        Bar::Banner { banner, .. } if banner.size == BannerSize::Thin => strip.into_thin(),
        _ => strip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::command::Command;
    use ksched_core::{Assignment, BannerStyle, ClockTime, History, Labels, PageCount, ops};

    fn texts(strip: &ResolvedStrip) -> Vec<&str> {
        let cells = strip.rows.iter().flatten();
        cells.map(|c| c.text.as_str()).collect()
    }

    /// A day with one scene: one cast member, 35 extras in the background.
    fn day() -> (History, DayInfo) {
        let mut h = History::new(Schedule::with_builtin_categories("T"));
        let mut elements = Vec::new();
        for (key, quantity) in [("cast_members", None), ("background_actors", Some(35))] {
            let mut all = h.schedule().categories();
            let c = all.find(|c| c.builtin.as_deref() == Some(key)).unwrap().id;
            drop(all);
            let e = ops::new_element(h.schedule_mut_for_ids(), c, key, None).unwrap();
            elements.push(Assignment {
                quantity,
                ..e.id.into()
            });
            h.execute(Command::InsertElement(e)).unwrap();
        }
        let id = h.schedule_mut_for_ids().new_sheet_id();
        let sheet = Sheet {
            id,
            elements,
            ..Default::default()
        };
        h.execute(Command::InsertSheet(sheet)).unwrap();
        let day = DayInfo {
            day_break: Default::default(),
            number: 3,
            date: Some(jiff::civil::date(2026, 10, 16)),
            strips: vec![id],
            totals: Totals {
                strips: 1,
                pages: PageCount::from_eighths(11),
                minutes: 150,
                sunrise: ClockTime::new(6, 21).ok(),
                ..Default::default()
            },
        };
        (h, day)
    }

    #[test]
    fn the_usual_day_bars_say_what_the_day_holds() {
        let (mut h, day) = day();
        let layout = h.schedule().layouts()[0].clone();
        let bar = Bar::DayBreak {
            day: &day,
            label: "",
        };
        let strip = resolve_bar(&layout, &bar, h.schedule());
        assert_eq!(
            texts(&strip),
            [
                "End of Day #3",
                "Fri Oct 16",
                "1 strip",
                "1 3/8 pages",
                "Est. time 2:30",
                "Cast Members (1)",
                "Background Actors (35)"
            ]
        );
        assert_eq!(strip.ink, [0xFF; 3], "white on black");
        let shoot = Bar::ShootDay {
            day: &day,
            label: "Company move",
        };
        let own = Labels {
            shoot_day: "Jornada".into(),
            ..Default::default()
        };
        assert_eq!(
            texts(&resolve_bar(&layout, &shoot, h.schedule())),
            ["Shoot Day #3", "Fri Oct 16", "Company move"]
        );
        let rename = ksched_core::BoardCommand::SetLabels(own);
        h.execute(Command::Board(rename)).unwrap();
        let renamed = resolve_bar(&layout, &shoot, h.schedule());
        assert_eq!(texts(&renamed)[0], "Jornada #3");
    }

    #[test]
    fn a_day_bar_can_show_every_field_it_is_offered() {
        let (h, day) = day();
        let s = h.schedule();
        for kind in [StripKind::DayBreak, StripKind::ShootDay] {
            for field in crate::available_fields(kind, s) {
                let blank = matches!(field, FieldKind::Space | FieldKind::CustomText(_));
                let bar = match kind {
                    StripKind::DayBreak => Bar::DayBreak {
                        day: &day,
                        label: "x",
                    },
                    _ => Bar::ShootDay {
                        day: &day,
                        label: "x",
                    },
                };
                assert_eq!(bar.text(&field, s).is_empty(), blank, "{field:?}");
            }
        }
        let bar = Bar::DayBreak {
            day: &day,
            label: "",
        };
        assert_eq!(bar.text(&FieldKind::Sunrise, s), "Sunrise 06:21");
        assert_eq!(
            bar.text(&FieldKind::Sunset, s),
            "Sunset 00:00",
            "none entered"
        );
    }

    #[test]
    fn a_banner_looks_as_its_own_style_says_and_a_thin_one_is_half_as_tall() {
        let (h, _) = day();
        let layout = h.schedule().layouts()[0].clone();
        let mut banner = Banner {
            text: "LUNCH".into(),
            duration_minutes: 45,
            style: BannerStyle {
                bold: true,
                color: Some([10, 20, 30]),
                ..Default::default()
            },
            ..Default::default()
        };
        let resolve = |banner: &Banner| {
            let bar = Bar::Banner {
                banner,
                segment: None,
            };
            resolve_bar(&layout, &bar, h.schedule())
        };
        let strip = resolve(&banner);
        assert_eq!(texts(&strip), ["LUNCH", "0:45"]);
        assert_eq!((strip.fill, strip.rows[0][0].bold), ([10, 20, 30], true));
        let height = |s: &ResolvedStrip| crate::draw::strip_height(s, 900.0, 1.0);
        let standard = height(&strip);
        banner.size = BannerSize::Thin;
        assert!((height(&resolve(&banner)) - standard / 2.0).abs() < 0.01);
    }
}

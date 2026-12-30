//! Validated value types (plan §3.2). Unlike MMS, times are validated.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValueError {
    #[error("invalid page count `{0}` (use e.g. `2 3/8`, `3/8` or `4`)")]
    PageCount(String),
    #[error("invalid time `{0}` (use HH:MM, 00:00 to 23:59)")]
    ClockTime(String),
    #[error("invalid screen time `{0}` (use MM:SS, seconds 00 to 59)")]
    ScreenTime(String),
}

/// A script length in eighths of a page. Displays as `2 3/8`, `3/8` or `4`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct PageCount(u32);

impl PageCount {
    pub const ZERO: PageCount = PageCount(0);

    pub const fn from_eighths(eighths: u32) -> Self {
        PageCount(eighths)
    }

    /// `pages` whole pages plus `eighths` (any size: 9 eighths rolls over to 1 page + 1/8).
    pub const fn new(pages: u32, eighths: u32) -> Self {
        PageCount(pages * 8 + eighths)
    }

    pub const fn eighths(self) -> u32 {
        self.0
    }

    pub const fn whole(self) -> u32 {
        self.0 / 8
    }

    pub const fn remainder(self) -> u32 {
        self.0 % 8
    }
}

impl std::ops::Add for PageCount {
    type Output = PageCount;
    fn add(self, rhs: PageCount) -> PageCount {
        PageCount(self.0 + rhs.0)
    }
}

impl std::iter::Sum for PageCount {
    fn sum<I: Iterator<Item = PageCount>>(iter: I) -> PageCount {
        PageCount(iter.map(|p| p.0).sum())
    }
}

impl fmt::Display for PageCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.whole(), self.remainder()) {
            (w, 0) => write!(f, "{w}"),
            (0, r) => write!(f, "{r}/8"),
            (w, r) => write!(f, "{w} {r}/8"),
        }
    }
}

impl FromStr for PageCount {
    type Err = ValueError;

    fn from_str(s: &str) -> Result<Self, ValueError> {
        let bad = || ValueError::PageCount(s.to_string());
        let mut total = 0u32;
        let mut parts = s.split_whitespace().peekable();
        parts.peek().ok_or_else(bad)?;
        let mut count = 0;
        for part in parts {
            count += 1;
            if let Some((n, d)) = part.split_once('/') {
                if d != "8" {
                    return Err(bad());
                }
                total += n.parse::<u32>().map_err(|_| bad())?;
            } else {
                total += part.parse::<u32>().map_err(|_| bad())? * 8;
            }
        }
        if count > 2 {
            return Err(bad());
        }
        Ok(PageCount(total))
    }
}

/// A time of day, stored as minutes since midnight. Used for Shoot Time, Sunrise, Sunset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ClockTime(u16);

impl ClockTime {
    pub fn new(hour: u16, minute: u16) -> Result<Self, ValueError> {
        if hour < 24 && minute < 60 {
            Ok(ClockTime(hour * 60 + minute))
        } else {
            Err(ValueError::ClockTime(format!("{hour}:{minute}")))
        }
    }

    pub const fn hour(self) -> u16 {
        self.0 / 60
    }

    pub const fn minute(self) -> u16 {
        self.0 % 60
    }

    /// Sunrise is entered as 00:00 to 11:59.
    pub const fn is_morning(self) -> bool {
        self.hour() < 12
    }
}

impl fmt::Display for ClockTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour(), self.minute())
    }
}

impl FromStr for ClockTime {
    type Err = ValueError;

    fn from_str(s: &str) -> Result<Self, ValueError> {
        let bad = || ValueError::ClockTime(s.to_string());
        let (h, m) = s.trim().split_once(':').ok_or_else(bad)?;
        ClockTime::new(h.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?)
            .map_err(|_| bad())
    }
}

/// Screen time, stored as seconds. Displays as `MM:SS` (minutes may exceed 59).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ScreenTime(u32);

impl ScreenTime {
    pub const fn from_seconds(seconds: u32) -> Self {
        ScreenTime(seconds)
    }

    pub const fn seconds(self) -> u32 {
        self.0
    }
}

impl std::iter::Sum for ScreenTime {
    fn sum<I: Iterator<Item = ScreenTime>>(iter: I) -> ScreenTime {
        ScreenTime(iter.map(|t| t.0).sum())
    }
}

impl fmt::Display for ScreenTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl FromStr for ScreenTime {
    type Err = ValueError;

    fn from_str(s: &str) -> Result<Self, ValueError> {
        let bad = || ValueError::ScreenTime(s.to_string());
        let (m, sec) = s.trim().split_once(':').ok_or_else(bad)?;
        let (m, sec): (u32, u32) = (
            m.parse().map_err(|_| bad())?,
            sec.parse().map_err(|_| bad())?,
        );
        if sec >= 60 {
            return Err(bad());
        }
        Ok(ScreenTime(m * 60 + sec))
    }
}

/// The first day of the week (a preference; it changes how calendars and the Day-Out-of-Days
/// are laid out).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeekStart {
    #[default]
    Sunday,
    Monday,
    Saturday,
}

impl WeekStart {
    pub const ALL: [WeekStart; 3] = [WeekStart::Sunday, WeekStart::Monday, WeekStart::Saturday];

    pub fn weekday(self) -> jiff::civil::Weekday {
        match self {
            WeekStart::Sunday => jiff::civil::Weekday::Sunday,
            WeekStart::Monday => jiff::civil::Weekday::Monday,
            WeekStart::Saturday => jiff::civil::Weekday::Saturday,
        }
    }
}

/// How dates are written on screen and in reports (a preference).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DateFormat {
    /// `Fri Oct 16`
    #[default]
    WeekdayMonthDay,
    /// `2026-10-16`
    Iso,
    /// `10/16/2026`
    MonthDayYear,
    /// `16/10/2026`
    DayMonthYear,
    /// `16 Oct 2026`
    DayMonthNameYear,
}

impl DateFormat {
    pub const ALL: [DateFormat; 5] = [
        DateFormat::WeekdayMonthDay,
        DateFormat::Iso,
        DateFormat::MonthDayYear,
        DateFormat::DayMonthYear,
        DateFormat::DayMonthNameYear,
    ];

    pub fn format(self, date: jiff::civil::Date) -> String {
        let pattern = match self {
            DateFormat::WeekdayMonthDay => "%a %b %d",
            DateFormat::Iso => "%Y-%m-%d",
            DateFormat::MonthDayYear => "%m/%d/%Y",
            DateFormat::DayMonthYear => "%d/%m/%Y",
            DateFormat::DayMonthNameYear => "%d %b %Y",
        };
        date.strftime(pattern).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_roll_over_and_display() {
        assert_eq!(PageCount::new(1, 9).to_string(), "2 1/8");
        assert_eq!(PageCount::from_eighths(3).to_string(), "3/8");
        assert_eq!(PageCount::new(4, 0).to_string(), "4");
        assert_eq!(PageCount::ZERO.to_string(), "0");
        assert_eq!(
            PageCount::new(2, 5) + PageCount::new(0, 4),
            PageCount::new(3, 1)
        );
    }

    #[test]
    fn pages_parse() {
        assert_eq!("2 3/8".parse(), Ok(PageCount::new(2, 3)));
        assert_eq!("3/8".parse(), Ok(PageCount::new(0, 3)));
        assert_eq!("4".parse(), Ok(PageCount::new(4, 0)));
        for bad in ["", "x", "1/4", "1 2 3", "-1"] {
            assert!(bad.parse::<PageCount>().is_err(), "{bad}");
        }
    }

    #[test]
    fn clock_time_is_validated() {
        assert_eq!("07:05".parse::<ClockTime>().unwrap().to_string(), "07:05");
        assert!("24:00".parse::<ClockTime>().is_err());
        assert!("12:60".parse::<ClockTime>().is_err());
        assert!("noon".parse::<ClockTime>().is_err());
        assert!(ClockTime::new(11, 59).unwrap().is_morning());
        assert!(!ClockTime::new(12, 0).unwrap().is_morning());
    }

    #[test]
    fn screen_time_is_validated() {
        assert_eq!(
            "1:30".parse::<ScreenTime>(),
            Ok(ScreenTime::from_seconds(90))
        );
        assert_eq!(ScreenTime::from_seconds(3725).to_string(), "62:05");
        assert!("1:60".parse::<ScreenTime>().is_err());
    }
}

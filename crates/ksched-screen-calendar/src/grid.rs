//! Month grid arithmetic.

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use ksched_i18n::t;

/// The dates of the month grid for the month containing `month`, from the first day of the first
/// week to the last day of the last, and the number of week rows.
pub fn month_grid(month: Date, week_start: Weekday) -> (Vec<Date>, usize) {
    let first = month.first_of_month();
    let lead = (i64::from(first.weekday().to_monday_zero_offset()) + 7
        - i64::from(week_start.to_monday_zero_offset()))
        % 7;
    let total = lead + i64::from(first.days_in_month());
    let rows = ((total + 6) / 7) as usize;
    let start = first.checked_sub(lead.days()).unwrap_or(first);
    let dates = (0..rows as i64 * 7)
        .filter_map(|i| start.checked_add(i.days()).ok())
        .collect();
    (dates, rows)
}

pub fn weekday_name(w: Weekday) -> String {
    match w {
        Weekday::Monday => t!("weekdays.mon"),
        Weekday::Tuesday => t!("weekdays.tue"),
        Weekday::Wednesday => t!("weekdays.wed"),
        Weekday::Thursday => t!("weekdays.thu"),
        Weekday::Friday => t!("weekdays.fri"),
        Weekday::Saturday => t!("weekdays.sat"),
        Weekday::Sunday => t!("weekdays.sun"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn october_2026_starts_on_a_thursday() {
        // Sunday-first grid: Sep 27 .. Oct 31 is 5 weeks.
        let (dates, rows) = month_grid(date(2026, 10, 1), Weekday::Sunday);
        assert_eq!((rows, dates.len()), (5, 35));
        assert_eq!(dates[0], date(2026, 9, 27));
        assert_eq!(dates[34], date(2026, 10, 31));
        // Monday-first needs the same 5 weeks but starts a day later.
        let (dates, rows) = month_grid(date(2026, 10, 17), Weekday::Monday);
        assert_eq!((rows, dates[0]), (5, date(2026, 9, 28)));
    }

    #[test]
    fn a_month_can_need_six_rows_or_four() {
        // February 2026 starts on a Sunday and has 28 days: 4 rows with Sunday-first.
        let (dates, rows) = month_grid(date(2026, 2, 10), Weekday::Sunday);
        assert_eq!((rows, dates[0]), (4, date(2026, 2, 1)));
        // August 2026 starts on a Saturday and has 31 days: 6 rows with Sunday-first.
        let (_, rows) = month_grid(date(2026, 8, 1), Weekday::Sunday);
        assert_eq!(rows, 6);
    }
}

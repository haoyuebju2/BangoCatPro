//! Local calendar date for daily input statistics aggregation.

use std::fmt;

/// A Gregorian calendar date in the user's local timezone.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct LocalCalendarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl LocalCalendarDate {
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// Format as `YYYY-MM-DD`.
    pub fn format_ymd(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Parse `YYYY-MM-DD` if valid.
    pub fn parse_ymd(value: &str) -> Option<Self> {
        let mut parts = value.split('-');
        let year = parts.next()?.parse::<i32>().ok()?;
        let month = parts.next()?.parse::<u8>().ok()?;
        let day = parts.next()?.parse::<u8>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        if !(1..=12).contains(&month) {
            return None;
        }
        let max_day = days_in_month(year, month);
        if day < 1 || day > max_day {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Step backward by one calendar day.
    pub const fn previous_day(self) -> Self {
        if self.day > 1 {
            return Self {
                year: self.year,
                month: self.month,
                day: self.day - 1,
            };
        }
        if self.month > 1 {
            let month = self.month - 1;
            return Self {
                year: self.year,
                month,
                day: days_in_month(self.year, month),
            };
        }
        let year = self.year - 1;
        Self {
            year,
            month: 12,
            day: 31,
        }
    }

    /// Shift this calendar date by `delta` days (positive moves forward, negative moves backward).
    pub const fn add_days(self, delta: i32) -> Self {
        civil_from_days(days_from_civil(self.year, self.month, self.day) + delta as i64)
    }

    /// Zero-based ISO weekday where `0` is Monday and `6` is Sunday.
    pub const fn weekday_mon0(self) -> u8 {
        // 1970-01-01 was a Thursday (index 3 when Monday = 0).
        let shifted = (days_from_civil(self.year, self.month, self.day) + 3).rem_euclid(7);
        shifted as u8
    }

    /// Return `count` consecutive dates ending at `self`, in ascending order.
    pub fn trailing_days(self, count: usize) -> Vec<Self> {
        if count == 0 {
            return Vec::new();
        }
        let mut dates = Vec::with_capacity(count);
        let mut current = self;
        for _ in 0..count {
            dates.push(current);
            current = current.previous_day();
        }
        dates.reverse();
        dates
    }
}

impl fmt::Display for LocalCalendarDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.year, self.month, self.day
        )
    }
}

const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 30,
    }
}

/// Days since 1970-01-01 using Howard Hinnant's proleptic Gregorian formula.
const fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = year as i64 - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Inverse of [`days_from_civil`].
const fn civil_from_days(days: i64) -> LocalCalendarDate {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    LocalCalendarDate::new(year, m as u8, d as u8)
}

/// A local calendar date paired with its 24-hour clock hour (`0..=23`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct LocalDateHour {
    pub date: LocalCalendarDate,
    pub hour: u8,
}

/// Current calendar date in the running system's local timezone.
pub fn local_calendar_date() -> LocalCalendarDate {
    local_calendar_date_and_hour().date
}

/// Current calendar date and local hour (`0..=23`) read from one system clock query.
pub fn local_calendar_date_and_hour() -> LocalDateHour {
    platform::now_date_and_hour()
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{LocalCalendarDate, LocalDateHour};
    use windows::Win32::System::SystemInformation::GetLocalTime;

    pub(super) fn now_date_and_hour() -> LocalDateHour {
        // SAFETY: `GetLocalTime` writes a stack-returned `SYSTEMTIME` value with no
        // borrowed pointers or process-wide side effects.
        let local = unsafe { GetLocalTime() };
        LocalDateHour {
            date: LocalCalendarDate::new(
                i32::from(local.wYear),
                u8::try_from(local.wMonth).unwrap_or(1),
                u8::try_from(local.wDay).unwrap_or(1),
            ),
            hour: u8::try_from(local.wHour).unwrap_or(0).min(23),
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{LocalCalendarDate, LocalDateHour};
    use std::mem::MaybeUninit;

    pub(super) fn now_date_and_hour() -> LocalDateHour {
        // SAFETY: `libc::time` with a null pointer returns the current Unix timestamp
        // without dereferencing any caller memory.
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        let mut local = MaybeUninit::<libc::tm>::zeroed();
        // SAFETY: `now` and `local` are valid stack allocations for the duration of
        // `localtime_r`, which initializes `local` on non-null return.
        let result = unsafe { libc::localtime_r(&now, local.as_mut_ptr()) };
        if result.is_null() {
            return LocalDateHour {
                date: LocalCalendarDate::new(1970, 1, 1),
                hour: 0,
            };
        }
        // SAFETY: `localtime_r` returned non-null, confirming `local` is initialized.
        let tm = unsafe { local.assume_init() };
        LocalDateHour {
            date: LocalCalendarDate::new(
                tm.tm_year + 1900,
                u8::try_from(tm.tm_mon + 1).unwrap_or(1),
                u8::try_from(tm.tm_mday).unwrap_or(1),
            ),
            hour: u8::try_from(tm.tm_hour).unwrap_or(0).min(23),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_calendar_date_reports_plausible_date() {
        let now = local_calendar_date_and_hour();
        let today = now.date;
        assert!(today.year >= 2020);
        assert!((1..=12).contains(&today.month));
        assert!((1..=31).contains(&today.day));
        assert!(now.hour <= 23);
        assert_eq!(
            LocalCalendarDate::parse_ymd(&today.format_ymd()),
            Some(today)
        );
    }

    #[test]
    fn previous_day_crosses_month_leap_day_and_year_boundaries() {
        assert_eq!(
            LocalCalendarDate::new(2024, 3, 1).previous_day(),
            LocalCalendarDate::new(2024, 2, 29)
        );
        assert_eq!(
            LocalCalendarDate::new(2025, 3, 1).previous_day(),
            LocalCalendarDate::new(2025, 2, 28)
        );
        assert_eq!(
            LocalCalendarDate::new(2026, 1, 1).previous_day(),
            LocalCalendarDate::new(2025, 12, 31)
        );
    }

    #[test]
    fn trailing_days_are_ascending_and_end_on_anchor() {
        let dates = LocalCalendarDate::new(2026, 3, 2).trailing_days(3);
        assert_eq!(
            dates,
            vec![
                LocalCalendarDate::new(2026, 2, 28),
                LocalCalendarDate::new(2026, 3, 1),
                LocalCalendarDate::new(2026, 3, 2),
            ]
        );
    }

    #[test]
    fn add_days_and_weekday_match_gregorian_calendar() {
        // 1970-01-01 was Thursday (index 3 when Monday = 0).
        assert_eq!(LocalCalendarDate::new(1970, 1, 1).weekday_mon0(), 3);
        // 2026-12-11 is Friday (4); Monday of that week is 2026-12-07; 52 weeks earlier is 2025-12-08 (Mon).
        let fri = LocalCalendarDate::new(2026, 12, 11);
        assert_eq!(fri.weekday_mon0(), 4);
        let monday = fri.add_days(-(fri.weekday_mon0() as i32));
        assert_eq!(monday, LocalCalendarDate::new(2026, 12, 7));
        assert_eq!(monday.weekday_mon0(), 0);
        let start_53w = monday.add_days(-52 * 7);
        assert_eq!(start_53w, LocalCalendarDate::new(2025, 12, 8));
        assert_eq!(start_53w.weekday_mon0(), 0);
        // Leap day crossing.
        assert_eq!(
            LocalCalendarDate::new(2024, 2, 28).add_days(2),
            LocalCalendarDate::new(2024, 3, 1)
        );
        assert_eq!(
            LocalCalendarDate::new(2024, 3, 1).add_days(-2),
            LocalCalendarDate::new(2024, 2, 28)
        );
    }
}

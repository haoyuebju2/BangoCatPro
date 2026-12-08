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

/// Current calendar date in the running system's local timezone.
pub fn local_calendar_date() -> LocalCalendarDate {
    platform::today()
}

#[cfg(target_os = "windows")]
mod platform {
    use super::LocalCalendarDate;
    use windows::Win32::System::SystemInformation::GetLocalTime;

    pub(super) fn today() -> LocalCalendarDate {
        // SAFETY: `GetLocalTime` writes a stack-returned `SYSTEMTIME` value with no
        // borrowed pointers or process-wide side effects.
        let local = unsafe { GetLocalTime() };
        LocalCalendarDate::new(
            i32::from(local.wYear),
            u8::try_from(local.wMonth).unwrap_or(1),
            u8::try_from(local.wDay).unwrap_or(1),
        )
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::LocalCalendarDate;
    use std::mem::MaybeUninit;

    pub(super) fn today() -> LocalCalendarDate {
        // SAFETY: `libc::time` with a null pointer returns the current Unix timestamp
        // without dereferencing any caller memory.
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        let mut local = MaybeUninit::<libc::tm>::zeroed();
        // SAFETY: `now` and `local` are valid stack allocations for the duration of
        // `localtime_r`, which initializes `local` on non-null return.
        let result = unsafe { libc::localtime_r(&now, local.as_mut_ptr()) };
        if result.is_null() {
            return LocalCalendarDate::new(1970, 1, 1);
        }
        // SAFETY: `localtime_r` returned non-null, confirming `local` is initialized.
        let tm = unsafe { local.assume_init() };
        LocalCalendarDate::new(
            tm.tm_year + 1900,
            u8::try_from(tm.tm_mon + 1).unwrap_or(1),
            u8::try_from(tm.tm_mday).unwrap_or(1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_calendar_date_reports_plausible_date() {
        let today = local_calendar_date();
        assert!(today.year >= 2020);
        assert!((1..=12).contains(&today.month));
        assert!((1..=31).contains(&today.day));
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
}

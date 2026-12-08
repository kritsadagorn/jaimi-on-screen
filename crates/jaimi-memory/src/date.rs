//! Calendar dates as the memory files write them: `yymmdd` and `yymm`, years 2000..=2099.
//! The caller supplies today's local date, so this crate never reads a clock or a time zone.

use std::fmt;

/// A calendar day. Ordering is chronological.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

/// A calendar month. Ordering is chronological.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Month {
    pub year: u16,
    pub month: u8,
}

impl Date {
    /// A valid date in 2000..=2099, or `None`.
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let ok =
            (2000..=2099).contains(&year) && (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month);
        ok.then_some(Date { year, month, day })
    }

    /// Parse `yymmdd`.
    pub fn parse_yymmdd(s: &str) -> Option<Self> {
        let n = two_digit_fields::<3>(s)?;
        Date::new(2000 + n[0], n[1] as u8, n[2] as u8)
    }

    pub fn month(self) -> Month {
        Month { year: self.year, month: self.month }
    }

    /// The date `days` days after the Unix epoch (1970-01-01). Handy for turning a clock reading plus a UTC
    /// offset into a local date without pulling in a date crate.
    pub fn from_unix_days(days: i64) -> Option<Self> {
        // Howard Hinnant's civil_from_days
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let y = yoe + era * 400 + i64::from(m <= 2);
        Date::new(u16::try_from(y).ok()?, m, d)
    }
}

impl Month {
    pub fn new(year: u16, month: u8) -> Option<Self> {
        ((2000..=2099).contains(&year) && (1..=12).contains(&month)).then_some(Month { year, month })
    }

    /// Parse `yymm`.
    pub fn parse_yymm(s: &str) -> Option<Self> {
        let n = two_digit_fields::<2>(s)?;
        Month::new(2000 + n[0], n[1] as u8)
    }

    fn index(self) -> i32 {
        i32::from(self.year) * 12 + i32::from(self.month) - 1
    }

    /// Whole months from `self` to `later` (negative if `later` is earlier).
    pub fn months_until(self, later: Month) -> i32 {
        later.index() - self.index()
    }
}

impl fmt::Display for Date {
    /// `yymmdd`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}{:02}{:02}", self.year % 100, self.month, self.day)
    }
}

impl fmt::Display for Month {
    /// `yymm`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}{:02}", self.year % 100, self.month)
    }
}

fn two_digit_fields<const N: usize>(s: &str) -> Option<[u16; N]> {
    let b = s.as_bytes();
    if b.len() != N * 2 || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut out = [0u16; N];
    for (i, v) in out.iter_mut().enumerate() {
        *v = u16::from(b[i * 2] - b'0') * 10 + u16::from(b[i * 2 + 1] - b'0');
    }
    Some(out)
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let d = Date::parse_yymmdd("261204").unwrap();
        assert_eq!(d, Date::new(2026, 12, 4).unwrap());
        assert_eq!(d.to_string(), "261204");
        assert_eq!(d.month().to_string(), "2612");
        assert_eq!(Month::parse_yymm("2612"), Some(d.month()));
    }

    #[test]
    fn rejects_bad_dates() {
        for s in ["260230", "261300", "2612", "26120a", "2612041"] {
            assert_eq!(Date::parse_yymmdd(s), None, "{s}");
        }
        assert!(Date::parse_yymmdd("280229").is_some(), "2028 is a leap year");
    }

    #[test]
    fn month_distance() {
        let a = Month::new(2026, 11).unwrap();
        assert_eq!(a.months_until(Month::new(2027, 2).unwrap()), 3);
        assert_eq!(a.months_until(a), 0);
    }

    #[test]
    fn from_unix_days() {
        assert_eq!(Date::from_unix_days(20_426), Date::new(2025, 12, 4));
        assert_eq!(Date::from_unix_days(20_791), Date::new(2026, 12, 4));
        assert_eq!(Date::from_unix_days(0), None, "1970 is outside 2000..=2099");
    }
}

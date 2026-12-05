//! Timers, reminders and short notes: the things the user asked Jaimi to keep. They live in `reminders.txt` and
//! `notes.txt` next to the memory folder; they are the user's own words, kept only until done or deleted.
//!
//! ```text
//! # reminders v1
//! 1796400600 261204-20:30 r กินยา
//! 1796398200 261204-19:50 t
//! ```
//! Each line: unix time, the local time for people reading the file, `t` (timer) or `r` (reminder), what.

use crate::When;

/// A moment as the app's clock sees it: unix seconds and the local UTC offset at that moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub unix: i64,
    pub offset: i32,
}

impl Now {
    /// Local (year, month, day, hour, minute).
    pub fn local(self) -> (i32, u8, u8, u8, u8) {
        let s = self.unix + i64::from(self.offset);
        let (y, m, d) = civil(s.div_euclid(86_400));
        let t = s.rem_euclid(86_400);
        (y, m, d, (t / 3600) as u8, (t % 3600 / 60) as u8)
    }

    /// When a `When` falls, in unix seconds: "in 5 minutes" counts from now; "at 20:30" is the next time the
    /// local clock reads 20:30 (today if still ahead, else tomorrow).
    pub fn resolve(self, when: When) -> i64 {
        match when {
            When::In { secs } => self.unix + i64::from(secs),
            When::At { hour, minute } => {
                let local = self.unix + i64::from(self.offset);
                let midnight = local - local.rem_euclid(86_400);
                let mut at = midnight + i64::from(hour) * 3600 + i64::from(minute) * 60;
                if at <= local {
                    at += 86_400;
                }
                at - i64::from(self.offset)
            }
        }
    }

    /// "20:30" for a unix time, in this offset.
    pub fn clock(self, unix: i64) -> String {
        let (_, _, _, h, m) = Now { unix, ..self }.local();
        format!("{h:02}:{m:02}")
    }

    /// yymmdd-hh:mm
    fn stamp(self, unix: i64) -> String {
        let (y, mo, d, h, mi) = Now { unix, ..self }.local();
        format!("{:02}{mo:02}{d:02}-{h:02}:{mi:02}", y.rem_euclid(100))
    }
}

/// (year, month, day) to days since 1970-01-01. Howard Hinnant's algorithm.
pub fn days_from_civil(y: i32, m: u8, d: u8) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Days since 1970-01-01 to (year, month, day). Howard Hinnant's algorithm.
fn civil(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
    (y, m, d)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alarm {
    pub id: u32,
    /// unix seconds
    pub at: i64,
    /// `true` for a plain countdown ("ตั้งเวลา 5 นาที"), `false` for a reminder with a message.
    pub timer: bool,
    pub what: String,
}

/// Most alarms kept at once.
pub const MAX_ALARMS: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schedule {
    /// Sorted by time.
    pub alarms: Vec<Alarm>,
    next_id: u32,
}

impl Schedule {
    pub fn parse(text: &str) -> Self {
        let mut s = Schedule::default();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut f = line.splitn(4, ' ');
            let (Some(at), Some(_), Some(kind)) = (f.next(), f.next(), f.next()) else {
                continue;
            };
            let Ok(at) = at.parse() else { continue };
            s.push(at, kind == "t", f.next().unwrap_or("").trim());
        }
        s
    }

    pub fn render(&self, now: Now) -> String {
        let mut out = String::from("# reminders v1\n");
        for a in &self.alarms {
            let kind = if a.timer { 't' } else { 'r' };
            out.push_str(&format!("{} {} {kind} {}\n", a.at, now.stamp(a.at), a.what).replace(" \n", "\n"));
        }
        out
    }

    /// Returns the new alarm's id, or `None` when full.
    pub fn add(&mut self, at: i64, timer: bool, what: &str) -> Option<u32> {
        (self.alarms.len() < MAX_ALARMS).then(|| self.push(at, timer, what))
    }

    fn push(&mut self, at: i64, timer: bool, what: &str) -> u32 {
        self.next_id += 1;
        let what = what.split_whitespace().collect::<Vec<_>>().join(" ");
        let i = self.alarms.partition_point(|a| a.at <= at);
        self.alarms.insert(i, Alarm { id: self.next_id, at, timer, what });
        self.next_id
    }

    pub fn cancel(&mut self, id: u32) -> Option<Alarm> {
        let i = self.alarms.iter().position(|a| a.id == id)?;
        Some(self.alarms.remove(i))
    }

    /// Remove and return everything due at `now` or before.
    pub fn take_due(&mut self, now: i64) -> Vec<Alarm> {
        let n = self.alarms.partition_point(|a| a.at <= now);
        self.alarms.drain(..n).collect()
    }

    pub fn next_at(&self) -> Option<i64> {
        self.alarms.first().map(|a| a.at)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteLine {
    /// yymmdd it was written
    pub day: String,
    pub text: String,
}

pub const MAX_NOTES: usize = 100;

/// `notes.txt`: one note per line, `<yymmdd> <text>`, newest last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub lines: Vec<NoteLine>,
}

impl Notes {
    pub fn parse(text: &str) -> Self {
        Notes {
            lines: text
                .lines()
                .filter(|l| !l.starts_with('#'))
                .filter_map(|l| {
                    let (day, text) = l.split_once(' ')?;
                    Some(NoteLine { day: day.into(), text: text.trim().into() })
                })
                .filter(|n| !n.text.is_empty())
                .collect(),
        }
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# notes v1\n");
        for n in &self.lines {
            out.push_str(&format!("{} {}\n", n.day, n.text));
        }
        out
    }

    /// Add a note (oldest dropped past `MAX_NOTES`). Returns false for an empty note.
    pub fn add(&mut self, now: Now, text: &str) -> bool {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return false;
        }
        let (y, m, d, ..) = now.local();
        self.lines.push(NoteLine { day: format!("{:02}{m:02}{d:02}", y.rem_euclid(100)), text });
        if self.lines.len() > MAX_NOTES {
            self.lines.remove(0);
        }
        true
    }

    pub fn remove(&mut self, i: usize) -> Option<NoteLine> {
        (i < self.lines.len()).then(|| self.lines.remove(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-04 19:00 in Bangkok (UTC+7)
    const BKK: Now = Now { unix: 1_796_385_600, offset: 7 * 3600 };

    #[test]
    fn local_time_and_resolve() {
        assert_eq!(BKK.local(), (2026, 12, 4, 19, 0));
        let at = BKK.resolve(When::At { hour: 20, minute: 30 });
        assert_eq!(at - BKK.unix, 90 * 60, "later today");
        assert_eq!(BKK.clock(at), "20:30");
        let at = BKK.resolve(When::At { hour: 6, minute: 0 });
        assert_eq!(at - BKK.unix, 11 * 3600, "tomorrow morning");
        let at = BKK.resolve(When::At { hour: 19, minute: 0 });
        assert_eq!(at - BKK.unix, 24 * 3600, "now counts as passed");
        assert_eq!(BKK.resolve(When::In { secs: 300 }) - BKK.unix, 300);
        assert_eq!(days_from_civil(2026, 12, 4), BKK.unix.div_euclid(86_400));
        assert_eq!(civil(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        let utc = Now { offset: 0, ..BKK };
        assert_eq!(utc.local(), (2026, 12, 4, 12, 0));
    }

    #[test]
    fn schedule_round_trip_and_due() {
        let mut s = Schedule::default();
        let a = s.add(BKK.unix + 600, false, "กิน  ยา").unwrap();
        let b = s.add(BKK.unix + 60, true, "").unwrap();
        assert_eq!(s.next_at(), Some(BKK.unix + 60));
        let text = s.render(BKK);
        assert_eq!(text, "# reminders v1\n1796385660 261204-19:01 t\n1796386200 261204-19:10 r กิน ยา\n");
        let mut back = Schedule::parse(&text);
        assert_eq!(back.alarms.len(), 2);
        assert_eq!(back.alarms[1].what, "กิน ยา");
        assert!(back.take_due(BKK.unix).is_empty());
        let due = back.take_due(BKK.unix + 60);
        assert_eq!((due.len(), due[0].timer), (1, true));
        assert_eq!(back.alarms.len(), 1);
        assert!(s.cancel(a).is_some() && s.cancel(a).is_none());
        assert_eq!(s.alarms[0].id, b);
    }

    #[test]
    fn notes() {
        let mut n = Notes::default();
        assert!(!n.add(BKK, "   "));
        assert!(n.add(BKK, "ซื้อ นม"));
        let back = Notes::parse(&n.render());
        assert_eq!(back.lines, vec![NoteLine { day: "261204".into(), text: "ซื้อ นม".into() }]);
        for i in 0..MAX_NOTES {
            n.add(BKK, &format!("n{i}"));
        }
        assert_eq!(n.lines.len(), MAX_NOTES);
        assert_eq!(n.lines[0].text, "n0", "oldest dropped");
    }
}

//! Calendar answers: days until or between dates (with weekdays counted), the date some days, weeks, months or years
//! away, the weekday of a date, age from a birthday, Buddhist ↔ Common Era years, today's date and the ISO week.
//!
//! Dates may be typed `25/12`, `25/12/2026`, `2026-12-25`, `25 Dec`, `December 25`, `25 ธ.ค. 69`, `25 ธันวาคม 2569`.
//! A Thai Buddhist year (2569) is understood; two-digit years are Buddhist in Thai (69 = 2569) and 19xx/20xx in
//! English. Names work too: today, tomorrow, new year, christmas, songkran, end of month, friday.

use crate::{Answer, Ctx, Lang, Query};

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i32, m: u8, d: u8) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// (year, month, day) for days since 1970-01-01.
pub fn civil(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    ((yoe + era * 400 + i64::from(m <= 2)) as i32, m, d)
}

/// 0 = Monday … 6 = Sunday.
pub fn weekday(days: i64) -> u8 {
    (days + 3).rem_euclid(7) as u8
}

pub fn days_in_month(y: i32, m: u8) -> u8 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `k` months later (earlier when negative), the day kept or cut to the month's last.
pub fn add_months(days: i64, k: i64) -> i64 {
    let (y, m, d) = civil(days);
    let total = i64::from(y) * 12 + i64::from(m) - 1 + k;
    let (y2, m2) = (total.div_euclid(12) as i32, (total.rem_euclid(12) + 1) as u8);
    days_from_civil(y2, m2, d.min(days_in_month(y2, m2)))
}

/// ISO 8601 week number.
pub fn iso_week(days: i64) -> u32 {
    let thursday = days - i64::from(weekday(days)) + 3;
    let (y, _, _) = civil(thursday);
    ((thursday - days_from_civil(y, 1, 1)) / 7 + 1) as u32
}

const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const MONTHS_TH: [&str; 12] = [
    "มกราคม",
    "กุมภาพันธ์",
    "มีนาคม",
    "เมษายน",
    "พฤษภาคม",
    "มิถุนายน",
    "กรกฎาคม",
    "สิงหาคม",
    "กันยายน",
    "ตุลาคม",
    "พฤศจิกายน",
    "ธันวาคม",
];
const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_TH: [&str; 7] = ["จันทร์", "อังคาร", "พุธ", "พฤหัสบดี", "ศุกร์", "เสาร์", "อาทิตย์"];

/// "Friday, 25 December 2026" / "วันศุกร์ที่ 25 ธันวาคม 2569".
pub fn long(days: i64, lang: Lang) -> String {
    let (y, m, d) = civil(days);
    let wd = weekday(days) as usize;
    match lang {
        Lang::En => format!("{}, {d} {} {y}", DAYS_EN[wd], MONTHS_EN[m as usize - 1]),
        Lang::Th => format!("วัน{}ที่ {d} {} {}", DAYS_TH[wd], MONTHS_TH[m as usize - 1], y + 543),
    }
}

fn day_name(days: i64, lang: Lang) -> String {
    let wd = weekday(days) as usize;
    match lang {
        Lang::En => DAYS_EN[wd].into(),
        Lang::Th => format!("วัน{}", DAYS_TH[wd]),
    }
}

/// "2 weeks 6 days" / "2 สัปดาห์ 6 วัน".
fn weeks(n: i64, lang: Lang) -> String {
    let (w, d) = (n.abs() / 7, n.abs() % 7);
    let p = |k: i64, one: &str, many: &str| format!("{k} {}", if k == 1 { one } else { many });
    match (lang, w, d) {
        (Lang::En, 0, _) => p(d, "day", "days"),
        (Lang::En, _, 0) => p(w, "week", "weeks"),
        (Lang::En, _, _) => format!("{} {}", p(w, "week", "weeks"), p(d, "day", "days")),
        (Lang::Th, 0, _) => format!("{d} วัน"),
        (Lang::Th, _, 0) => format!("{w} สัปดาห์"),
        (Lang::Th, _, _) => format!("{w} สัปดาห์ {d} วัน"),
    }
}

/// Monday to Friday from `a` to `b`, both counted.
fn weekdays_between(a: i64, b: i64) -> i64 {
    let (a, b) = (a.min(b), a.max(b));
    if b - a > 200_000 {
        return 0;
    }
    (a..=b).filter(|d| weekday(*d) < 5).count() as i64
}

/// "in 20 days" / "20 days ago" / "today", in either language.
fn relative(n: i64, lang: Lang) -> String {
    match (lang, n) {
        (Lang::En, 0) => "today".into(),
        (Lang::En, 1) => "tomorrow".into(),
        (Lang::En, -1) => "yesterday".into(),
        (Lang::En, n) if n > 0 => format!("in {n} days"),
        (Lang::En, n) => format!("{} days ago", -n),
        (Lang::Th, 0) => "วันนี้".into(),
        (Lang::Th, 1) => "พรุ่งนี้".into(),
        (Lang::Th, -1) => "เมื่อวาน".into(),
        (Lang::Th, n) if n > 0 => format!("อีก {n} วัน"),
        (Lang::Th, n) => format!("{} วันที่แล้ว", -n),
    }
}

// ------------------------------------------------------------------------------------------------ reading dates

#[rustfmt::skip]
const MONTH_NAMES: &[(&str, u8)] = &[
    ("january", 1), ("february", 2), ("march", 3), ("april", 4), ("may", 5), ("june", 6), ("july", 7),
    ("august", 8), ("september", 9), ("october", 10), ("november", 11), ("december", 12),
    ("jan", 1), ("feb", 2), ("mar", 3), ("apr", 4), ("jun", 6), ("jul", 7), ("aug", 8), ("sept", 9), ("sep", 9),
    ("oct", 10), ("nov", 11), ("dec", 12),
    ("มกราคม", 1), ("กุมภาพันธ์", 2), ("มีนาคม", 3), ("เมษายน", 4), ("พฤษภาคม", 5), ("มิถุนายน", 6), ("กรกฎาคม", 7),
    ("สิงหาคม", 8), ("กันยายน", 9), ("ตุลาคม", 10), ("พฤศจิกายน", 11), ("ธันวาคม", 12),
    ("ม.ค.", 1), ("ก.พ.", 2), ("มี.ค.", 3), ("เม.ย.", 4), ("พ.ค.", 5), ("มิ.ย.", 6), ("ก.ค.", 7), ("ส.ค.", 8),
    ("ก.ย.", 9), ("ต.ค.", 10), ("พ.ย.", 11), ("ธ.ค.", 12),
    ("ม.ค", 1), ("ก.พ", 2), ("มี.ค", 3), ("เม.ย", 4), ("พ.ค", 5), ("มิ.ย", 6), ("ก.ค", 7), ("ส.ค", 8),
    ("ก.ย", 9), ("ต.ค", 10), ("พ.ย", 11), ("ธ.ค", 12),
    ("มค", 1), ("กพ", 2), ("มีค", 3), ("เมย", 4), ("พค", 5), ("มิย", 6), ("กค", 7), ("สค", 8), ("กย", 9),
    ("ตค", 10), ("พย", 11), ("ธค", 12),
];

fn month_at(s: &str) -> Option<(u8, usize)> {
    MONTH_NAMES
        .iter()
        .filter(|(n, _)| s.starts_with(n) && (!n.is_ascii() || crate::num::word_end(&s[n.len()..])))
        .max_by_key(|(n, _)| n.len())
        .map(|(n, m)| (*m, n.len()))
}

/// A run of ASCII digits at the start: (value, digits).
fn digits(s: &str) -> Option<(u32, usize)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    (n > 0 && n <= 4).then(|| (s[..n].parse().unwrap(), n))
}

/// A typed year to the Common Era: 2569 → 2026; 69 → 2026 in Thai, 1969 in English.
fn year(y: u32, len: usize, lang: Lang) -> i32 {
    let y = y as i32;
    match len {
        1 | 2 if lang == Lang::Th => 2500 + y - 543,
        1 | 2 if y < 40 => 2000 + y,
        1 | 2 => 1900 + y,
        _ if y > 2400 => y - 543,
        _ => y,
    }
}

/// The next time (today or later) that month and day come round.
fn next(today: i64, m: u8, d: u8) -> i64 {
    let (y, _, _) = civil(today);
    let this = days_from_civil(y, m, d.min(days_in_month(y, m)));
    if this >= today { this } else { days_from_civil(y + 1, m, d.min(days_in_month(y + 1, m))) }
}

/// A date at the start of `s`: (days since 1970, a year was given, bytes used).
fn date_at(s: &str, today: i64, lang: Lang) -> Option<(i64, bool, usize)> {
    // bytes from the start of `s` to where `x` (a part of `s`) starts
    let start = s.as_ptr() as usize;
    let lead = |x: &str| x.as_ptr() as usize - start;
    let (y0, m0, _) = civil(today);
    let fixed = |m: u8, d: u8| next(today, m, d);
    #[rustfmt::skip]
    let named: &[(&str, i64)] = &[
        ("day after tomorrow", today + 2), ("มะรืนนี้", today + 2), ("มะรืน", today + 2),
        ("today", today), ("วันนี้", today), ("tomorrow", today + 1), ("พรุ่งนี้", today + 1),
        ("yesterday", today - 1), ("เมื่อวานนี้", today - 1), ("เมื่อวาน", today - 1),
        ("new year's eve", fixed(12, 31)), ("end of the year", fixed(12, 31)), ("end of year", fixed(12, 31)),
        ("วันสิ้นปี", fixed(12, 31)), ("สิ้นปี", fixed(12, 31)),
        ("new year's day", fixed(1, 1)), ("new year", fixed(1, 1)), ("วันขึ้นปีใหม่", fixed(1, 1)), ("ปีใหม่", fixed(1, 1)),
        ("christmas", fixed(12, 25)), ("xmas", fixed(12, 25)), ("คริสต์มาส", fixed(12, 25)), ("คริสมาส", fixed(12, 25)),
        ("valentine's day", fixed(2, 14)), ("valentine", fixed(2, 14)), ("วาเลนไทน์", fixed(2, 14)),
        ("songkran", fixed(4, 13)), ("สงกรานต์", fixed(4, 13)), ("halloween", fixed(10, 31)), ("ฮาโลวีน", fixed(10, 31)),
        ("end of the month", days_from_civil(y0, m0, days_in_month(y0, m0))),
        ("end of month", days_from_civil(y0, m0, days_in_month(y0, m0))),
        ("สิ้นเดือนนี้", days_from_civil(y0, m0, days_in_month(y0, m0))),
        ("สิ้นเดือน", days_from_civil(y0, m0, days_in_month(y0, m0))),
    ];
    if let Some((w, d)) = named.iter().filter(|(w, _)| s.starts_with(w)).max_by_key(|(w, _)| w.len()) {
        return Some((*d, false, w.len()));
    }
    // weekday names: the next one after today
    let s2 = s.strip_prefix("วัน").unwrap_or(s);
    let skipped = s.len() - s2.len();
    for (i, (en, th)) in DAYS_EN.iter().zip(DAYS_TH).enumerate() {
        let en = en.to_lowercase();
        for name in [en.as_str(), &en[..3], th] {
            if s2.starts_with(name) && (!name.is_ascii() || crate::num::word_end(&s2[name.len()..])) {
                let ahead = (i as i64 - i64::from(weekday(today))).rem_euclid(7);
                return Some((today + if ahead == 0 { 7 } else { ahead }, false, skipped + name.len()));
            }
        }
    }
    let s = s.strip_prefix("วันที่").map_or(s, str::trim_start);
    let skip = |x: &str| x.len() - x.trim_start_matches([' ', ',']).len();

    // yyyy-mm-dd
    if let Some((y, 4)) = digits(s) {
        let r = &s[4..];
        if let Some(r) = r.strip_prefix('-') {
            let (m, ml) = digits(r)?;
            let r = r[ml..].strip_prefix('-')?;
            let (d, dl) = digits(r)?;
            return valid(year(y, 4, lang), m, d).map(|days| (days, true, lead(&r[dl..])));
        }
    }
    // d/m[/y], d-m-y, d.m.y
    if let Some((d, dl)) = digits(s) {
        let r = &s[dl..];
        for sep in ['/', '-', '.'] {
            let Some(r) = r.strip_prefix(sep) else { continue };
            let Some((m, ml)) = digits(r) else { continue };
            let r = &r[ml..];
            if let Some(r2) = r.strip_prefix(sep) {
                if let Some((y, yl)) = digits(r2) {
                    return valid(year(y, yl, lang), m, d).map(|days| (days, true, lead(&r2[yl..])));
                }
            }
            if m > 12 || d > 31 || m == 0 || d == 0 {
                return None;
            }
            return Some((next(today, m as u8, d as u8), false, lead(r)));
        }
        // d monthname [year]
        let r1 = &r[skip(r)..];
        if let Some((m, ml)) = month_at(r1) {
            let r = &r1[ml..];
            let r2 = &r[skip(r)..];
            let r2 = r2.strip_prefix("พ.ศ.").or_else(|| r2.strip_prefix("ค.ศ.")).map_or(r2, str::trim_start);
            if let Some((y, yl)) = digits(r2) {
                if yl >= 2 {
                    return valid(year(y, yl, lang), u32::from(m), d).map(|days| (days, true, lead(&r2[yl..])));
                }
            }
            if d == 0 || d > u32::from(days_in_month(2024, m)) {
                return None;
            }
            return Some((next(today, m, d as u8), false, lead(r)));
        }
        return None;
    }
    // monthname d[,] [year]
    let (m, ml) = month_at(s)?;
    let r = &s[ml..];
    let r = &r[skip(r)..];
    let (d, dl) = digits(r)?;
    let r = &r[dl..];
    let r2 = r.trim_start_matches([',', ' ']);
    if let Some((y, yl)) = digits(r2) {
        if yl == 4 {
            return valid(year(y, yl, lang), u32::from(m), d).map(|days| (days, true, lead(&r2[yl..])));
        }
    }
    if d == 0 || d > u32::from(days_in_month(2024, m)) {
        return None;
    }
    Some((next(today, m, d as u8), false, lead(r)))
}

fn valid(y: i32, m: u32, d: u32) -> Option<i64> {
    ((1..=12).contains(&m) && (1..=9999).contains(&y) && d >= 1 && d <= u32::from(days_in_month(y, m as u8)))
        .then(|| days_from_civil(y, m as u8, d as u8))
}

/// Every date in `s` with where it is: (days, year given, start, end).
fn dates_in(s: &str, today: i64, lang: Lang) -> Vec<(i64, bool, usize, usize)> {
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        if !s.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let prev = s[..i].chars().next_back();
        let starts_word = prev.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '/' && c != '.' && c != '-');
        if starts_word {
            if let Some((d, y, used)) = date_at(&s[i..], today, lang) {
                if used > 0 {
                    out.push((d, y, i, i + used));
                    i += used;
                    continue;
                }
            }
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
    out
}

fn has(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

// ------------------------------------------------------------------------------------------------ answers

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let t = q.text.as_str();
    let lang = ctx.lang;
    let today = (ctx.now + i64::from(ctx.offset)).div_euclid(86_400);
    years(t, lang)
        .or_else(|| today_or_week(t, today, lang))
        .or_else(|| age(t, today, lang))
        .or_else(|| between(t, today, lang))
        .or_else(|| until(t, today, lang))
        .or_else(|| offset(t, today, lang))
        .or_else(|| which_day(t, today, lang))
}

/// พ.ศ. ↔ ค.ศ.
fn years(t: &str, lang: Lang) -> Option<Answer> {
    if !has(t, &["พ.ศ", "พศ", "ค.ศ", "คศ", "buddhist", "b.e.", "a.d.", "common era"]) {
        return None;
    }
    let y = crate::num::all(t).into_iter().find(|v| *v >= 1.0 && v.fract() == 0.0 && *v < 10_000.0)? as i32;
    let (be, ce) = if y > 2400 { (y, y - 543) } else { (y + 543, y) };
    let (title, body) = if y > 2400 {
        (format!("ค.ศ. {ce}"), format!("พ.ศ. {be} = ค.ศ. {ce}"))
    } else {
        (format!("พ.ศ. {be}"), format!("ค.ศ. {ce} = พ.ศ. {be}"))
    };
    let title = match lang {
        Lang::En if y > 2400 => format!("{ce} CE"),
        Lang::En => format!("{be} BE"),
        Lang::Th => title,
    };
    Some(Answer::new(title, body, if y > 2400 { ce.to_string() } else { be.to_string() }))
}

fn today_or_week(t: &str, today: i64, lang: Lang) -> Option<Answer> {
    let (y, _, _) = civil(today);
    let week = iso_week(today);
    if has(
        t,
        &[
            "week number",
            "what week",
            "which week",
            "week no",
            "สัปดาห์ที่เท่าไหร่",
            "สัปดาห์ที่เท่าไร",
            "สัปดาห์นี้สัปดาห์ที่",
            "weeknum",
        ],
    ) {
        let mon = today - i64::from(weekday(today));
        let short = |d: i64| {
            let (_, m, dd) = civil(d);
            match lang {
                Lang::En => format!("{} {dd} {}", &DAYS_EN[weekday(d) as usize][..3], &MONTHS_EN[m as usize - 1][..3]),
                Lang::Th => format!("{} {dd} {}", DAYS_TH[weekday(d) as usize], MONTHS_TH[m as usize - 1]),
            }
        };
        let title = match lang {
            Lang::En => format!("Week {week}"),
            Lang::Th => format!("สัปดาห์ที่ {week}"),
        };
        return Some(Answer::new(title, format!("{} – {}", short(mon), short(mon + 6)), week.to_string()));
    }
    let asks = [
        "today",
        "what's the date",
        "what is the date",
        "today's date",
        "date today",
        "what day is it",
        "what day is today",
        "วันนี้วันอะไร",
        "วันนี้วันที่เท่าไหร่",
        "วันนี้วันที่เท่าไร",
        "วันนี้วันที่",
        "วันที่เท่าไหร่",
        "วันนี้",
    ];
    if !asks.contains(&t) {
        return None;
    }
    let doy = today - days_from_civil(y, 1, 1) + 1;
    let len = if days_in_month(y, 2) == 29 { 366 } else { 365 };
    let body = match lang {
        Lang::En => format!("Week {week} · day {doy} of {len} · BE {}", y + 543),
        Lang::Th => format!("สัปดาห์ที่ {week} · วันที่ {doy} ของปี · ค.ศ. {y}"),
    };
    Some(Answer::new(long(today, lang), body, long(today, lang)))
}

fn age(t: &str, today: i64, lang: Lang) -> Option<Answer> {
    let asks = has(t, &["how old", "born", "birthday", "อายุ", "เกิด"]) || t.starts_with("age ") || t.contains(" age ");
    if !asks {
        return None;
    }
    let (born, has_year, ..) = *dates_in(t, today, lang).first()?;
    let (ty, tm, td) = civil(today);
    let (by, bm, bd) = civil(born);
    let birthday = |y: i32| days_from_civil(y, bm, bd.min(days_in_month(y, bm)));
    let next_bday = if birthday(ty) >= today { birthday(ty) } else { birthday(ty + 1) };
    if !has_year {
        // "birthday 15/8": how long until it
        let n = next_bday - today;
        let title = relative(n, lang);
        return Some(Answer::new(title, long(next_bday, lang), n.to_string()));
    }
    if born > today {
        return None;
    }
    let mut y = ty - by;
    let mut m = i32::from(tm) - i32::from(bm);
    let mut d = i32::from(td) - i32::from(bd);
    if d < 0 {
        m -= 1;
        let (py, pm) = if tm == 1 { (ty - 1, 12) } else { (ty, tm - 1) };
        d += i32::from(days_in_month(py, pm));
    }
    if m < 0 {
        y -= 1;
        m += 12;
    }
    let n = next_bday - today;
    let (title, body) = match lang {
        Lang::En => {
            (format!("{y} years"), format!("{y} years {m} months {d} days · turns {} {}", y + 1, relative(n, lang)))
        }
        Lang::Th => (format!("{y} ปี"), format!("{y} ปี {m} เดือน {d} วัน · ครบ {} ปี {}", y + 1, relative(n, lang))),
    };
    Some(Answer::new(title, body, y.to_string()))
}

fn between(t: &str, today: i64, lang: Lang) -> Option<Answer> {
    let asks = has(t, &["between", "from", "จาก", "ถึง", "ระหว่าง"]) && has(t, &["day", "วัน", "how long", "นานแค่ไหน"]);
    if !asks {
        return None;
    }
    let found = dates_in(t, today, lang);
    let [(a, ..), (b, ..)] = found.get(..2)? else { return None };
    let n = (b - a).abs();
    let title = match lang {
        Lang::En => format!("{n} days"),
        Lang::Th => format!("{n} วัน"),
    };
    let wd = weekdays_between(*a, *b);
    let body = match lang {
        Lang::En => format!("{} · {wd} weekdays (Mon–Fri, both ends counted)", weeks(n, lang)),
        Lang::Th => format!("{} · วันทำงาน (จ.–ศ.) {wd} วัน นับทั้งวันแรกและวันสุดท้าย", weeks(n, lang)),
    };
    Some(Answer::new(title, body, n.to_string()))
}

fn until(t: &str, today: i64, lang: Lang) -> Option<Answer> {
    let asks = has(
        t,
        &["until", "till", "how long to", "days to", "countdown", "อีกกี่วัน", "กี่วันถึง", "กี่วันจะถึง", "เหลือกี่วัน", "นับถอยหลัง"],
    );
    if !asks {
        return None;
    }
    let (target, ..) = *dates_in(t, today, lang).first()?;
    let n = target - today;
    let title = match (lang, n) {
        (_, -1..=1) => {
            let r = relative(n, lang);
            let mut c = r.chars();
            c.next().map_or(r.clone(), |f| f.to_uppercase().chain(c).collect())
        }
        (Lang::En, n) if n > 0 => format!("{n} days"),
        (Lang::Th, n) if n > 0 => format!("อีก {n} วัน"),
        _ => relative(n, lang),
    };
    let mut body = long(target, lang);
    if n.abs() > 7 {
        body += &format!(" · {}", weeks(n, lang));
    }
    if n > 1 {
        let wd = weekdays_between(today + 1, target);
        body += &match lang {
            Lang::En => format!(" · {wd} weekdays"),
            Lang::Th => format!(" · วันทำงาน {wd} วัน"),
        };
    }
    Some(Answer::new(title, body, n.to_string()))
}

/// `in 30 days`, `อีก 3 เดือน`, `90 days after 1/1/2027`, `100 วันที่แล้ว`.
fn offset(t: &str, today: i64, lang: Lang) -> Option<Answer> {
    let forward = ["in ", "from now", "from today", "after", "later", "อีก", "จากนี้", "หลังจาก", "ข้างหน้า", "ต่อจากนี้"];
    let back = ["ago", "before", "ที่แล้ว", "ก่อนหน้า", "ย้อนไป", "ย้อนหลัง", "ก่อน"];
    let is_back = has(t, &back);
    if !is_back && !has(t, &forward) {
        return None;
    }
    // the amount and its unit
    let units: &[(&str, char)] = &[
        ("days", 'd'),
        ("day", 'd'),
        ("วัน", 'd'),
        ("weeks", 'w'),
        ("week", 'w'),
        ("สัปดาห์", 'w'),
        ("อาทิตย์", 'w'),
        ("months", 'm'),
        ("month", 'm'),
        ("เดือน", 'm'),
        ("years", 'y'),
        ("year", 'y'),
        ("ปี", 'y'),
    ];
    let mut found = None;
    for (i, _) in t.char_indices() {
        let prev = t[..i].chars().next_back();
        if !t.as_bytes()[i].is_ascii_digit() || prev.is_some_and(|c| c.is_ascii_digit() || c == '/' || c == '.') {
            continue;
        }
        let Some((n, nl)) = digits(&t[i..]) else { continue };
        let r = t[i + nl..].trim_start();
        if let Some((w, u)) =
            units.iter().find(|(w, _)| r.starts_with(w) && (!w.is_ascii() || crate::num::word_end(&r[w.len()..])))
        {
            let end = t.len() - r.len() + w.len();
            found = Some((i64::from(n), *u, i, end));
            break;
        }
    }
    let (n, unit, at, end) = found?;
    // from a date given elsewhere (not the unit word itself: อาทิตย์ is also Sunday), or from today
    let base = dates_in(t, today, lang).into_iter().find(|d| d.2 >= end || d.3 <= at).map_or(today, |d| d.0);
    let k = if is_back { -n } else { n };
    let day = match unit {
        'd' => base + k,
        'w' => base + 7 * k,
        'm' => add_months(base, k),
        _ => add_months(base, 12 * k),
    };
    let (y, m, d) = civil(day);
    let what = match (lang, unit) {
        (Lang::En, 'd') => {
            if n == 1 {
                "day"
            } else {
                "days"
            }
        }
        (Lang::En, 'w') => {
            if n == 1 {
                "week"
            } else {
                "weeks"
            }
        }
        (Lang::En, 'm') => {
            if n == 1 {
                "month"
            } else {
                "months"
            }
        }
        (Lang::En, _) => {
            if n == 1 {
                "year"
            } else {
                "years"
            }
        }
        (Lang::Th, 'd') => "วัน",
        (Lang::Th, 'w') => "สัปดาห์",
        (Lang::Th, 'm') => "เดือน",
        (Lang::Th, _) => "ปี",
    };
    let from = if base == today { lang.pick("today", "วันนี้").to_string() } else { long(base, lang) };
    let body = match (lang, is_back) {
        (Lang::En, false) => format!("{n} {what} after {from}"),
        (Lang::En, true) => format!("{n} {what} before {from}"),
        (Lang::Th, false) => format!("{n} {what}นับจาก{from}"),
        (Lang::Th, true) => format!("{n} {what}ก่อน{from}"),
    };
    Some(Answer::new(long(day, lang), body, format!("{d:02}/{m:02}/{y}")))
}

fn which_day(t: &str, today: i64, lang: Lang) -> Option<Answer> {
    if !has(t, &["what day", "which day", "day of the week", "weekday", "วันอะไร", "ตรงกับวัน"])
    {
        return None;
    }
    let (day, ..) = *dates_in(t, today, lang).first()?;
    Some(Answer::new(
        day_name(day, lang),
        format!("{} · {}", long(day, lang), relative(day - today, lang)),
        day_name(day, lang),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang::{En, Th};
    use crate::testing::*;

    // the test clock: Saturday 5 December 2026

    #[test]
    fn calendar_math() {
        assert_eq!(civil(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(add_months(days_from_civil(2027, 1, 31), 1), days_from_civil(2027, 2, 28));
        assert_eq!(iso_week(days_from_civil(2026, 12, 5)), 49);
        assert_eq!(iso_week(days_from_civil(2027, 1, 1)), 53);
        assert_eq!(weekdays_between(days_from_civil(2026, 12, 7), days_from_civil(2026, 12, 13)), 5);
    }

    #[test]
    fn until_and_between() {
        assert_eq!(title(En, "days until christmas"), "20 days");
        assert_eq!(title(Th, "อีกกี่วันถึง 25 ธ.ค."), "อีก 20 วัน");
        assert_eq!(title(Th, "อีกกี่วันจะถึงปีใหม่"), "อีก 27 วัน");
        assert_eq!(title(En, "how many days until 6/12"), "Tomorrow");
        assert_eq!(title(En, "days between 1/1/2026 and 31/3/2026"), "89 days");
        assert_eq!(title(Th, "จาก 1 ม.ค. 2569 ถึง 31 มี.ค. 2569 กี่วัน"), "89 วัน");
    }

    #[test]
    fn dates_from_now() {
        assert_eq!(title(En, "in 30 days"), "Monday, 4 January 2027");
        assert_eq!(title(Th, "อีก 3 เดือน"), "วันศุกร์ที่ 5 มีนาคม 2570");
        assert_eq!(title(En, "90 days after 1/1/2027"), "Thursday, 1 April 2027");
        assert_eq!(title(Th, "อีก 2 อาทิตย์"), "วันเสาร์ที่ 19 ธันวาคม 2569");
        assert_eq!(title(Th, "100 วันที่แล้ว"), "วันพฤหัสบดีที่ 27 สิงหาคม 2569");
    }

    #[test]
    fn weekdays_ages_and_years() {
        assert_eq!(title(En, "what day is 1/1/2027"), "Friday");
        assert_eq!(title(Th, "25 ธันวาคม 2569 ตรงกับวันอะไร"), "วันศุกร์");
        assert_eq!(title(En, "age born 15/8/1995"), "31 years");
        assert_eq!(title(Th, "เกิด 15/8/2538 อายุเท่าไหร่"), "31 ปี");
        assert_eq!(title(Th, "พ.ศ. 2569"), "ค.ศ. 2026");
        assert_eq!(title(En, "2026 to buddhist"), "2569 BE");
        assert_eq!(title(En, "today"), "Saturday, 5 December 2026");
        assert_eq!(title(Th, "สัปดาห์นี้สัปดาห์ที่เท่าไหร่"), "สัปดาห์ที่ 49");
    }
}

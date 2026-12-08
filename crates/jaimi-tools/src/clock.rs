//! World clock: the time in a city now (`time in Tokyo`, `ตอนนี้ลอนดอนกี่โมง`), a time somewhere else in your own
//! (`9am New York`, `บ่าย 3 ที่ลอนดอน`), your time somewhere else (`15:00 to London`), between two cities
//! (`3pm London to Tokyo`), and the gap between two cities (`time difference Tokyo London`).
//!
//! Daylight saving follows the EU, US, Australian and New Zealand rules. Your own zone is the offset the app passes in.

use crate::dates::{civil, days_from_civil, days_in_month, weekday};
use crate::{Answer, Ctx, Lang, Query};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dst {
    No,
    /// last Sunday of March to last Sunday of October, 01:00 UTC
    Eu,
    /// second Sunday of March to first Sunday of November, 02:00 local
    Us,
    /// first Sunday of October to first Sunday of April (southern summer)
    Au,
    /// last Sunday of September to first Sunday of April
    Nz,
}

struct City {
    en: &'static str,
    th: &'static str,
    /// standard offset from UTC in minutes
    std: i32,
    dst: Dst,
    /// more lower-case names that find it (countries, nearby cities, zone abbreviations)
    also: &'static [&'static str],
}

const fn c(en: &'static str, th: &'static str, std: i32, dst: Dst, also: &'static [&'static str]) -> City {
    City { en, th, std, dst, also }
}

use Dst::*;

#[rustfmt::skip]
const CITIES: &[City] = &[
    c("Bangkok", "กรุงเทพฯ", 420, No, &["กรุงเทพ", "bkk", "thailand", "เมืองไทย", "ไทย"]),
    c("Tokyo", "โตเกียว", 540, No, &["japan", "ญี่ปุ่น", "osaka", "โอซาก้า"]),
    c("Seoul", "โซล", 540, No, &["korea", "เกาหลี"]),
    c("Beijing", "ปักกิ่ง", 480, No, &["shanghai", "เซี่ยงไฮ้", "china", "จีน"]),
    c("Hong Kong", "ฮ่องกง", 480, No, &["hk"]),
    c("Taipei", "ไทเป", 480, No, &["taiwan", "ไต้หวัน"]),
    c("Singapore", "สิงคโปร์", 480, No, &[]),
    c("Kuala Lumpur", "กัวลาลัมเปอร์", 480, No, &["malaysia", "มาเลเซีย", "kl"]),
    c("Manila", "มะนิลา", 480, No, &["philippines", "ฟิลิปปินส์"]),
    c("Perth", "เพิร์ท", 480, No, &[]),
    c("Jakarta", "จาการ์ตา", 420, No, &["indonesia", "อินโดนีเซีย"]),
    c("Ho Chi Minh City", "โฮจิมินห์", 420, No, &["ho chi minh", "saigon", "hanoi", "ฮานอย", "vietnam", "เวียดนาม"]),
    c("Phnom Penh", "พนมเปญ", 420, No, &["cambodia", "กัมพูชา"]),
    c("Vientiane", "เวียงจันทน์", 420, No, &["laos", "ลาว"]),
    c("Yangon", "ย่างกุ้ง", 390, No, &["myanmar", "เมียนมา", "พม่า"]),
    c("Delhi", "เดลี", 330, No, &["new delhi", "นิวเดลี", "mumbai", "มุมไบ", "bangalore", "india", "อินเดีย"]),
    c("Kathmandu", "กาฐมาณฑุ", 345, No, &["nepal", "เนปาล"]),
    c("Dubai", "ดูไบ", 240, No, &["abu dhabi", "uae"]),
    c("Riyadh", "ริยาด", 180, No, &["saudi arabia", "ซาอุดีอาระเบีย", "ซาอุ"]),
    c("Istanbul", "อิสตันบูล", 180, No, &["turkey", "ตุรกี"]),
    c("Moscow", "มอสโก", 180, No, &["russia", "รัสเซีย"]),
    c("Nairobi", "ไนโรบี", 180, No, &["kenya", "เคนยา"]),
    c("Johannesburg", "โจฮันเนสเบิร์ก", 120, No, &["cape town", "south africa", "แอฟริกาใต้"]),
    c("Athens", "เอเธนส์", 120, Eu, &["greece", "กรีซ"]),
    c("Helsinki", "เฮลซิงกิ", 120, Eu, &["finland", "ฟินแลนด์"]),
    c("Paris", "ปารีส", 60, Eu, &["france", "ฝรั่งเศส"]),
    c("Berlin", "เบอร์ลิน", 60, Eu, &["munich", "มิวนิก", "frankfurt", "germany", "เยอรมนี", "เยอรมัน"]),
    c("Amsterdam", "อัมสเตอร์ดัม", 60, Eu, &["netherlands", "เนเธอร์แลนด์", "holland", "ฮอลแลนด์"]),
    c("Madrid", "มาดริด", 60, Eu, &["barcelona", "บาร์เซโลนา", "spain", "สเปน"]),
    c("Rome", "โรม", 60, Eu, &["milan", "มิลาน", "italy", "อิตาลี"]),
    c("Zurich", "ซูริก", 60, Eu, &["geneva", "เจนีวา", "switzerland", "สวิตเซอร์แลนด์"]),
    c("Stockholm", "สตอกโฮล์ม", 60, Eu, &["oslo", "copenhagen", "sweden", "สวีเดน", "norway", "นอร์เวย์", "denmark", "เดนมาร์ก"]),
    c("London", "ลอนดอน", 0, Eu, &["dublin", "uk", "england", "อังกฤษ", "britain", "ireland", "ไอร์แลนด์"]),
    c("Lisbon", "ลิสบอน", 0, Eu, &["portugal", "โปรตุเกส"]),
    c("UTC", "UTC", 0, No, &["gmt"]),
    c("São Paulo", "เซาเปาลู", -180, No, &["sao paulo", "rio", "brazil", "บราซิล"]),
    c("Buenos Aires", "บัวโนสไอเรส", -180, No, &["argentina", "อาร์เจนตินา"]),
    c("New York", "นิวยอร์ก", -300, Us, &["nyc", "ny", "boston", "บอสตัน", "washington", "วอชิงตัน", "miami", "ไมอามี", "toronto", "โทรอนโต", "est", "edt"]),
    c("Chicago", "ชิคาโก", -360, Us, &["dallas", "ดัลลัส", "houston", "ฮิวสตัน", "cst", "cdt"]),
    c("Mexico City", "เม็กซิโกซิตี", -360, No, &["mexico", "เม็กซิโก"]),
    c("Denver", "เดนเวอร์", -420, Us, &["mst", "mdt"]),
    c("Phoenix", "ฟีนิกซ์", -420, No, &["arizona"]),
    c("Los Angeles", "ลอสแอนเจลิส", -480, Us, &["la", "แอลเอ", "san francisco", "ซานฟรานซิสโก", "sf", "seattle", "ซีแอตเทิล", "vancouver", "แวนคูเวอร์", "las vegas", "ลาสเวกัส", "california", "แคลิฟอร์เนีย", "pst", "pdt"]),
    c("Honolulu", "โฮโนลูลู", -600, No, &["hawaii", "ฮาวาย"]),
    c("Sydney", "ซิดนีย์", 600, Au, &["melbourne", "เมลเบิร์น", "canberra", "แคนเบอร์รา", "australia", "ออสเตรเลีย"]),
    c("Brisbane", "บริสเบน", 600, No, &["queensland"]),
    c("Auckland", "โอ๊คแลนด์", 720, Nz, &["wellington", "new zealand", "นิวซีแลนด์"]),
];

fn nth_sunday(y: i32, m: u8, n: i64) -> i64 {
    let first = days_from_civil(y, m, 1);
    first + (6 - i64::from(weekday(first))).rem_euclid(7) + 7 * (n - 1)
}

fn last_sunday(y: i32, m: u8) -> i64 {
    let last = days_from_civil(y, m, days_in_month(y, m));
    last - (i64::from(weekday(last)) + 1).rem_euclid(7)
}

/// The city's offset from UTC, in seconds, at a moment (Unix seconds).
fn offset_at(c: &City, utc: i64) -> i64 {
    let std = i64::from(c.std) * 60;
    let (year, _, _) = civil((utc + std).div_euclid(86_400));
    let at = |day: i64, secs: i64| day * 86_400 + secs;
    let summer = match c.dst {
        No => false,
        Eu => utc >= at(last_sunday(year, 3), 3600) && utc < at(last_sunday(year, 10), 3600),
        Us => utc >= at(nth_sunday(year, 3, 2), 7200 - std) && utc < at(nth_sunday(year, 11, 1), 3600 - std),
        Au => !(utc >= at(nth_sunday(year, 4, 1), 7200 - std) && utc < at(nth_sunday(year, 10, 1), 7200 - std)),
        Nz => !(utc >= at(nth_sunday(year, 4, 1), 7200 - std) && utc < at(last_sunday(year, 9), 7200 - std)),
    };
    std + if summer { 3600 } else { 0 }
}

/// Where a clock is: the user's own zone, or a city.
#[derive(Clone, Copy)]
enum Zone {
    Here(i64),
    At(&'static City),
}

impl Zone {
    fn offset(self, utc: i64) -> i64 {
        match self {
            Zone::Here(o) => o,
            Zone::At(c) => offset_at(c, utc),
        }
    }

    fn name(self, lang: Lang) -> &'static str {
        match self {
            Zone::Here(_) => lang.pick("your time", "เวลาของคุณ"),
            Zone::At(c) => lang.pick(c.en, c.th),
        }
    }

    /// The moment a wall clock here shows `minutes` after midnight on `day`.
    fn utc_of(self, day: i64, minutes: i64) -> i64 {
        let wall = day * 86_400 + minutes * 60;
        let guess = wall - self.offset(wall - self.offset(wall));
        // near a daylight-saving switch the first guess can be an hour off
        wall - self.offset(guess)
    }
}

/// Cities named in `t`, in order: (index into CITIES, start, end).
fn cities_in(t: &str) -> Vec<(usize, usize, usize)> {
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        if !t.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let rest = &t[i..];
        let prev = t[..i].chars().next_back();
        let mut best: Option<(usize, usize)> = None;
        for (ci, c) in CITIES.iter().enumerate() {
            let en = c.en.to_lowercase();
            for name in [en.as_str(), c.th].into_iter().chain(c.also.iter().copied()) {
                if !rest.starts_with(name) || best.is_some_and(|b| b.1 >= name.len()) {
                    continue;
                }
                // English names are whole words; Thai has no spaces between words
                let ascii = name.is_ascii();
                if ascii
                    && (prev.is_some_and(|p| p.is_ascii_alphanumeric()) || !crate::num::word_end(&rest[name.len()..]))
                {
                    continue;
                }
                best = Some((ci, name.len()));
            }
        }
        match best {
            Some((ci, len)) => {
                out.push((ci, i, i + len));
                i += len;
            }
            None => i += rest.chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

fn hours(s: &str) -> Option<(i64, usize)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    (1..=2).contains(&n).then(|| (s[..n].parse().unwrap_or(99), n))
}

/// `21:30`, `9.30`, `9am`, `9:30 pm`, `3 ทุ่ม`, `5 โมงเย็น`, `14:00 น.` at the start of `s`:
/// (minutes after midnight, bytes used).
fn clock_at(s: &str) -> Option<(i64, usize)> {
    let (h, mut k) = hours(s)?;
    let b = s.as_bytes();
    let mut m = 0;
    let mut sep = false;
    if matches!(b.get(k), Some(b':' | b'.'))
        && b.get(k + 1).is_some_and(u8::is_ascii_digit)
        && b.get(k + 2).is_some_and(u8::is_ascii_digit)
        && !b.get(k + 3).is_some_and(u8::is_ascii_digit)
    {
        m = s[k + 1..k + 3].parse().ok()?;
        k += 3;
        sep = true;
    }
    if m >= 60 {
        return None;
    }
    let rest = &s[k..];
    let r = rest.trim_start();
    let gap = rest.len() - r.len();
    for (w, kind) in [
        ("a.m.", 'a'),
        ("am", 'a'),
        ("p.m.", 'p'),
        ("pm", 'p'),
        ("ทุ่ม", 't'),
        ("โมงเช้า", 'a'),
        ("โมงเย็น", 'e'),
        ("โมง", 'o'),
        ("น.", 'n'),
    ] {
        if r.starts_with(w) && (!w.is_ascii() || crate::num::word_end(&r[w.len()..])) {
            let h = match kind {
                'a' if (1..=12).contains(&h) => h % 12,
                'p' if (1..=12).contains(&h) => h % 12 + 12,
                // 1 ทุ่ม = 19:00 … 5 ทุ่ม = 23:00
                't' if (1..=5).contains(&h) => h + 18,
                'e' if (1..=6).contains(&h) => h + 12,
                // 8 โมง is 8:00 and 12 โมง noon; 1 to 6 โมง are in the afternoon
                'o' if (7..=12).contains(&h) => h,
                'o' if (1..=6).contains(&h) => h + 12,
                'n' if h <= 24 => h % 24,
                _ => return None,
            };
            return Some((h * 60 + m, k + gap + w.len()));
        }
    }
    (sep && h <= 23).then_some((h * 60 + m, k))
}

/// A time of day anywhere in `t`: (minutes after midnight, start, end).
pub(crate) fn time_in(t: &str) -> Option<(i64, usize, usize)> {
    for (w, m) in [("เที่ยงคืน", 0), ("midnight", 0), ("เที่ยงวัน", 720), ("เที่ยง", 720), ("noon", 720), ("midday", 720)]
    {
        if let Some(i) = t.find(w) {
            return Some((m, i, i + w.len()));
        }
    }
    let mut i = 0;
    while i < t.len() {
        if !t.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let rest = &t[i..];
        let prev = t[..i].chars().next_back();
        // Thai: บ่าย 3 (15:00), ตี 5 (05:00), with or without โมง after
        for (p, add) in [("บ่าย", 12), ("ตี", 0)] {
            let Some(r) = rest.strip_prefix(p) else { continue };
            let r2 = r.trim_start();
            let Some((h, n)) = hours(r2) else { continue };
            if (1..=12).contains(&h) {
                let mut end = i + p.len() + (r.len() - r2.len()) + n;
                let tail = &t[end..];
                if let Some(x) = tail.trim_start().strip_prefix("โมง") {
                    end = t.len() - x.len();
                }
                let h = if add == 12 && h == 12 { 12 } else { (h + add) % 24 };
                return Some((h * 60, i, end));
            }
        }
        let starts = prev.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '.' && c != ':' && c != '/');
        if starts
            && rest.as_bytes()[0].is_ascii_digit()
            && let Some((mins, used)) = clock_at(rest)
        {
            return Some((mins, i, i + used));
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// `21:05`
pub(crate) fn hhmm(wall: i64) -> String {
    let s = wall.rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// `Sat 5 Dec` / `ส. 5 ธ.ค.`
fn day_label(wall: i64, lang: Lang) -> String {
    let day = wall.div_euclid(86_400);
    let (_, m, d) = civil(day);
    let wd = weekday(day) as usize;
    let m = m as usize - 1;
    match lang {
        Lang::En => {
            const D: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
            const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{} {d} {}", D[wd], M[m])
        }
        Lang::Th => {
            const D: [&str; 7] = ["จ.", "อ.", "พ.", "พฤ.", "ศ.", "ส.", "อา."];
            const M: [&str; 12] =
                ["ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.", "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค."];
            format!("{} {d} {}", D[wd], M[m])
        }
    }
}

/// `UTC+9`, `UTC+5:30`, `UTC−3`, `UTC`
fn utc_label(offset: i64) -> String {
    let m = offset / 60;
    if m == 0 {
        return "UTC".into();
    }
    let sign = if m > 0 { '+' } else { '−' };
    let (h, mm) = (m.abs() / 60, m.abs() % 60);
    if mm == 0 { format!("UTC{sign}{h}") } else { format!("UTC{sign}{h}:{mm:02}") }
}

/// `2 hours`, `5 h 30 min` / `2 ชั่วโมง`
fn span(secs: i64, lang: Lang) -> String {
    let m = secs.abs() / 60;
    let (h, mm) = (m / 60, m % 60);
    match (lang, h, mm) {
        (Lang::En, 1, 0) => "1 hour".into(),
        (Lang::En, h, 0) => format!("{h} hours"),
        (Lang::En, 0, mm) => format!("{mm} min"),
        (Lang::En, h, mm) => format!("{h} h {mm} min"),
        (Lang::Th, h, 0) => format!("{h} ชั่วโมง"),
        (Lang::Th, 0, mm) => format!("{mm} นาที"),
        (Lang::Th, h, mm) => format!("{h} ชั่วโมง {mm} นาที"),
    }
}

/// "ตอนนี้กี่โมง", "what time is it": this computer's clock, never a guess. Also "ตอนนี้ 12 ไม่ใช่เหรอ" (checking
/// the time someone said).
fn time_here(t: &str, ctx: &Ctx) -> Option<Answer> {
    let mut th: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    loop {
        let before = th.len();
        for p in ["อะ", "อ่ะ", "ล่ะ", "ละ", "เนี่ย", "จ๊ะ", "จ้ะ", "ครับ", "ค่ะ", "คะ", "นะ", "หน่อย", "?"]
        {
            if let Some(r) = th.strip_suffix(p) {
                th = r.to_string();
            }
        }
        for p in ["แล้วตอนนี้", "ตกลงตอนนี้", "ตอนนี้มัน", "ขอ", "ช่วย"]
        {
            if let Some(r) = th.strip_prefix(p) {
                th = format!("ตอนนี้{}", r.strip_prefix("ตอนนี้").unwrap_or(r));
            }
        }
        if th.len() == before {
            break;
        }
    }
    let th = th.replace("ตอนนี้เวลา", "ตอนนี้").replace("เวลาตอนนี้", "ตอนนี้");
    let asks_th = [
        "กี่โมง",
        "กี่โมงแล้ว",
        "ตอนนี้กี่โมง",
        "ตอนนี้กี่โมงแล้ว",
        "ตอนนี้กี่ทุ่ม",
        "กี่ทุ่มแล้ว",
        "ตอนนี้เท่าไหร่",
        "ตอนนี้",
        "บอกเวลา",
        "ดูเวลา",
        "เวลาเท่าไหร่",
        "เวลากี่โมง",
        "ตอนนี้ตีกี่",
        "ตีกี่แล้ว",
    ]
    .contains(&th.as_str());
    let en = t.trim_end_matches(['?', '.', '!', ' ']);
    let en = en.strip_suffix(" now").unwrap_or(en);
    let asks_en = [
        "what time is it",
        "what's the time",
        "whats the time",
        "what is the time",
        "time",
        "the time",
        "current time",
        "time now",
        "tell me the time",
        "what time",
        "do you know what time it is",
        "what time is it right",
    ]
    .contains(&en);
    // checking a time: "ตอนนี้ 12 ไม่ใช่เหรอ", "isn't it 12 now"
    let said = th
        .strip_prefix("ตอนนี้")
        .and_then(|r| {
            ["ไม่ใช่เหรอ", "ไม่ใช่หรอ", "ไม่ใช่หรือ", "ใช่ไหม", "ใช่มั้ย", "หรือเปล่า", "รึเปล่า", "แล้วไม่ใช่เหรอ", "แล้วใช่ไหม"]
                .iter()
                .find_map(|q| r.strip_suffix(q))
        })
        .or_else(|| ["isn't it ", "isnt it ", "is it "].iter().find_map(|p| en.strip_prefix(p)))
        .and_then(said_hour);
    if !asks_th && !asks_en && said.is_none() {
        return None;
    }
    let wall = ctx.now + i64::from(ctx.offset);
    let hour = wall.rem_euclid(86_400) / 3600;
    let right = said.map(|h| h % 12 == hour % 12);
    let body = match (ctx.lang, right) {
        (Lang::Th, Some(true)) => format!("ใช่แล้ว ตามนาฬิกาในเครื่องนี้ · {}", day_label(wall, Lang::Th)),
        (Lang::Th, _) => format!("ตามนาฬิกาในเครื่องนี้ · {}", day_label(wall, Lang::Th)),
        (Lang::En, Some(true)) => format!("Yes, by this computer's clock · {}", day_label(wall, Lang::En)),
        (Lang::En, _) => format!("By this computer's clock · {}", day_label(wall, Lang::En)),
    };
    Some(Answer::new(hhmm(wall), body, hhmm(wall)))
}

/// The hour in "12", "12 โมง", "บ่ายโมง", "3 ทุ่ม", "12:30", "12 o'clock".
fn said_hour(s: &str) -> Option<i64> {
    let s = s.trim().trim_end_matches("แล้ว").trim();
    if let Some((mins, ..)) = time_in(s) {
        return Some(mins / 60);
    }
    let s = s.trim_end_matches(" o'clock").trim_end_matches("โมง").trim_end_matches("นาฬิกา").trim();
    let n: i64 = s.parse().ok()?;
    (0..=24).contains(&n).then_some(n)
}

/// "อีกกี่ชั่วโมงจะเที่ยงคืน", "how long until 6pm": from this computer's clock to the next time it shows that.
fn until(t: &str, ctx: &Ctx) -> Option<Answer> {
    let th: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    let asks_th = ["อีกกี่ชั่วโมง", "อีกกี่นาที", "อีกนานไหม", "อีกนานแค่ไหน", "อีกนานเท่าไหร่", "เหลืออีกกี่ชั่วโมง", "เหลือเวลาอีกเท่าไหร่"]
        .iter()
        .any(|w| th.contains(w))
        && ["จะ", "ถึง", "ก่อน"].iter().any(|w| th.contains(w));
    let asks_en = [
        "how long until",
        "how long till",
        "how long is it until",
        "how many hours until",
        "how many hours till",
        "how many minutes until",
        "how many minutes till",
        "hours until",
        "minutes until",
        "time until",
        "time left until",
    ]
    .iter()
    .any(|w| t.contains(w));
    if !asks_th && !asks_en {
        return None;
    }
    let (mins, ..) = time_in(t)?;
    let wall = ctx.now + i64::from(ctx.offset);
    let today = wall.div_euclid(86_400) * 86_400;
    let mut at = today + mins * 60;
    if at <= wall {
        at += 86_400;
    }
    let left = (at - wall) / 60 * 60;
    let lang = ctx.lang;
    let body = match lang {
        Lang::Th => format!("ถึง {} ({}) · ตอนนี้ {}", hhmm(at), day_label(at, lang), hhmm(wall)),
        Lang::En => format!("Until {} ({}) · now {}", hhmm(at), day_label(at, lang), hhmm(wall)),
    };
    Some(Answer::new(span(left, lang), body, span(left, lang)))
}

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let t = q.text.as_str();
    if cities_in(t).is_empty()
        && let Some(a) = until(t, ctx)
    {
        return Some(a);
    }
    // "how long is the flight to Tokyo" is not a clock question
    let travel = ["how long", "flight", "fly ", "travel", "trip", "เดินทาง", "บิน", "เที่ยว", "นานไหม", "นานแค่ไหน"];
    if travel.iter().any(|w| t.contains(w)) {
        return None;
    }
    let cities = cities_in(t);
    if cities.is_empty() {
        return time_here(t, ctx);
    }
    let first = *cities.first()?;
    let at = time_in(t);
    let words = t.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| matches!(w, "time" | "timezone" | "clock"));
    let asks = words || ["กี่โมง", "เวลา", "time zone", "ต่างกันกี่", "ต่างกี่"].iter().any(|w| t.contains(w));
    if at.is_none() && !asks {
        return None;
    }
    let lang = ctx.lang;
    let now = ctx.now;
    let here = Zone::Here(i64::from(ctx.offset));
    let a = Zone::At(&CITIES[first.0]);
    let b = cities.get(1).map(|c| Zone::At(&CITIES[c.0]));

    if let Some((mins, start, end)) = at {
        let (from, to) = match b {
            Some(b) => (a, b),
            None => {
                // "15:00 to London": your time, shown there; otherwise the time is the city's
                let between = if end <= first.1 { &t[end..first.1] } else { "" };
                let into = ["to", "->", "→", "เป็น", "into"].iter().any(|w| between.contains(w));
                if into { (here, a) } else { (a, here) }
            }
        };
        let _ = start;
        // the next time that clock shows it
        let today = (now + from.offset(now)).div_euclid(86_400);
        let mut utc = from.utc_of(today, mins);
        if utc < now - 60 {
            utc = from.utc_of(today + 1, mins);
        }
        let (wf, wt) = (utc + from.offset(utc), utc + to.offset(utc));
        let body = format!(
            "{} {} ({}) = {} {} ({})",
            hhmm(wf),
            from.name(lang),
            day_label(wf, lang),
            hhmm(wt),
            to.name(lang),
            day_label(wt, lang)
        );
        return Some(Answer::new(hhmm(wt), body, hhmm(wt)));
    }

    if let Some(b) = b {
        let (oa, ob) = (a.offset(now), b.offset(now));
        let d = ob - oa;
        let (na, nb) = (a.name(lang), b.name(lang));
        let title = match (lang, d.signum()) {
            (Lang::En, 0) => format!("{nb} has the same time as {na}"),
            (Lang::En, 1) => format!("{nb} is {} ahead of {na}", span(d, lang)),
            (Lang::En, _) => format!("{nb} is {} behind {na}", span(d, lang)),
            (Lang::Th, 0) => format!("{nb} เวลาเดียวกับ{na}"),
            (Lang::Th, 1) => format!("{nb} เร็วกว่า{na} {}", span(d, lang)),
            (Lang::Th, _) => format!("{nb} ช้ากว่า{na} {}", span(d, lang)),
        };
        let body = format!("{na} {} · {nb} {}", hhmm(now + oa), hhmm(now + ob));
        return Some(Answer::new(title, body, span(d, lang)));
    }

    let off = a.offset(now);
    let wall = now + off;
    let d = off - i64::from(ctx.offset);
    let gap = match (lang, d.signum()) {
        (Lang::En, 0) => "same time as you".to_string(),
        (Lang::En, 1) => format!("{} ahead of you", span(d, lang)),
        (Lang::En, _) => format!("{} behind you", span(d, lang)),
        (Lang::Th, 0) => "เวลาเดียวกับคุณ".to_string(),
        (Lang::Th, 1) => format!("เร็วกว่าคุณ {}", span(d, lang)),
        (Lang::Th, _) => format!("ช้ากว่าคุณ {}", span(d, lang)),
    };
    let body = format!("{} · {} · {} · {gap}", a.name(lang), day_label(wall, lang), utc_label(off));
    Some(Answer::new(hhmm(wall), body, hhmm(wall)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang::{En, Th};
    use crate::testing::*;

    // the test clock: Saturday 5 December 2026, 03:00 UTC (10:00 in Bangkok)

    #[test]
    fn time_now_in_a_city() {
        assert_eq!(title(En, "time in tokyo"), "12:00");
        assert_eq!(title(Th, "ตอนนี้ลอนดอนกี่โมง"), "03:00");
        assert_eq!(title(En, "new york time"), "22:00");
        assert_eq!(title(En, "what time is it in sydney"), "14:00", "summer time in Sydney");
        assert_eq!(title(En, "auckland time"), "16:00");
        assert_eq!(title(Th, "เวลาที่ลอสแอนเจลิส"), "19:00");
        assert_eq!(title(En, "india time"), "08:30");
    }

    /// No city: this computer's clock (the test clock reads 10:00 in Bangkok), never the AI's guess.
    #[test]
    fn time_here() {
        for q in [
            "ตอนนี้กี่โมง",
            "กี่โมงแล้วอะ",
            "ตอนนี้กี่โมงแล้วครับ",
            "บอกเวลาหน่อย",
            "ตอนนี้เวลาเท่าไหร่",
            "what time is it?",
            "what's the time now",
        ] {
            assert_eq!(title(Th, q), "10:00", "{q}");
        }
        let a = ask(Th, "ตอนนี้มัน 12 ไม่ใช่เหรอ").unwrap();
        assert_eq!((a.title.as_str(), a.body.as_str()), ("10:00", "ตามนาฬิกาในเครื่องนี้ · ส. 5 ธ.ค."));
        assert_eq!(ask(Th, "ตอนนี้ 10 โมงใช่ไหม").unwrap().body, "ใช่แล้ว ตามนาฬิกาในเครื่องนี้ · ส. 5 ธ.ค.");
        assert_eq!(ask(En, "isn't it 10 now?").unwrap().body, "Yes, by this computer's clock · Sat 5 Dec");
        // the test clock: 10:00 in Bangkok
        assert_eq!(title(Th, "อีกกี่ชั่วโมงจะเที่ยงคืน"), "14 ชั่วโมง");
        assert_eq!(ask(Th, "อีกกี่นาทีจะ 10:45").unwrap().body, "ถึง 10:45 (ส. 5 ธ.ค.) · ตอนนี้ 10:00");
        assert_eq!(title(En, "how many hours until 6pm?"), "8 hours");
        assert_eq!(title(En, "how long until 9am"), "23 hours", "tomorrow's 9:00");
        assert_eq!(title(Th, "อีกนานไหมจะถึงบ่าย 3"), "5 ชั่วโมง");
        for q in ["กี่โมงดี", "ตอนนี้ทำอะไรอยู่", "time management tips", "นัดกี่โมง"]
        {
            assert_eq!(title(Th, q), "<none>", "{q}");
        }
    }

    #[test]
    fn converts_times() {
        assert_eq!(title(En, "9am new york"), "21:00");
        assert_eq!(title(En, "15:00 to london"), "08:00");
        assert_eq!(title(En, "3pm london to tokyo"), "00:00");
        assert_eq!(title(Th, "บ่าย 3 ที่ลอนดอน"), "22:00");
        assert_eq!(title(En, "time difference tokyo london"), "London is 9 hours behind Tokyo");
    }

    #[test]
    fn daylight_saving() {
        let city = |n: &str| CITIES.iter().find(|c| c.en == n).unwrap();
        let july = days_from_civil(2026, 7, 1) * 86_400;
        assert_eq!(offset_at(city("London"), july), 3600);
        assert_eq!(offset_at(city("New York"), july), -4 * 3600);
        assert_eq!(offset_at(city("Sydney"), july), 10 * 3600);
        assert_eq!(offset_at(city("Auckland"), july), 12 * 3600);
        // the US switch: 2026-03-08 at 02:00 in New York (07:00 UTC)
        let switch = days_from_civil(2026, 3, 8) * 86_400 + 7 * 3600;
        assert_eq!(offset_at(city("New York"), switch - 1), -5 * 3600);
        assert_eq!(offset_at(city("New York"), switch), -4 * 3600);
    }

    #[test]
    fn reads_times() {
        assert_eq!(time_in("at 9:30 pm").map(|x| x.0), Some(21 * 60 + 30));
        assert_eq!(time_in("2 ทุ่ม").map(|x| x.0), Some(20 * 60));
        assert_eq!(time_in("ตี 5").map(|x| x.0), Some(5 * 60));
        assert_eq!(time_in("4 โมงเย็น").map(|x| x.0), Some(16 * 60));
        assert_eq!(time_in("noon").map(|x| x.0), Some(12 * 60));
        assert_eq!(time_in("2026"), None);
        assert_eq!(time_in("9.75"), None);
    }

    #[test]
    fn leaves_other_questions() {
        for s in ["tokyo", "how long is the flight to tokyo", "ใช้เวลาเดินทางไปโตเกียวกี่ชั่วโมง"]
        {
            assert_eq!(title(En, s), "<none>", "{s}");
        }
    }
}

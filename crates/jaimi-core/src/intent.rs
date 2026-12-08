//! The local command parser: everyday Thai and English commands become actions without an AI call, so timers,
//! reminders, lists, lookups and notes work offline and cost nothing. Anything it doesn't recognize is `Ask`.
//!
//! Input is what the user typed or what speech-to-text heard, with or without spaces between Thai words.

/// When a reminder fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// After this many seconds.
    In { secs: u32 },
    /// The next time the local clock reads this (today if still ahead, else tomorrow).
    At { hour: u8, minute: u8 },
    /// On a given day ("พรุ่งนี้", "วันศุกร์", "15 ม.ค."), at this time.
    On { day: DayRef, hour: u8, minute: u8 },
}

/// A day the user named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayRef {
    /// Days from today: 1 is tomorrow.
    InDays(u16),
    /// The next one of these (0 Monday .. 6 Sunday); today if the time is still ahead.
    Weekday(u8),
    /// A day of the month, in a given month or the next time it comes.
    Date { day: u8, month: Option<u8> },
}

/// How often a reminder comes back after it rings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Once,
    Daily,
    Weekly,
    Yearly,
    /// Every this many seconds ("ทุกชั่วโมง"): at least 5 minutes.
    Every {
        secs: u32,
    },
}

/// Which list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    /// Things to buy.
    Shopping,
    /// Things to do.
    Todo,
}

/// A media key: works with whatever is playing (Spotify, YouTube in a browser, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    PlayPause,
    Next,
    Previous,
    VolumeUp,
    VolumeDown,
    Mute,
}

/// What to cancel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cancel {
    /// The timers ("ยกเลิกตั้งเวลา").
    Timers,
    /// Everything ("ยกเลิกทั้งหมด").
    All,
    /// Reminders with these words in them ("ไม่ต้องเตือนกินยาแล้ว").
    Matching(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    Timer {
        secs: u32,
    },
    /// `when` is `None` if the user didn't say; the UI asks.
    Remind {
        what: String,
        when: Option<When>,
        repeat: Repeat,
    },
    /// "เหลืออีกกี่นาที", "how long is left".
    TimeLeft,
    Cancel(Cancel),
    /// "เพิ่มนมกับไข่ในรายการซื้อของ", "add milk to my shopping list".
    ListAdd {
        list: List,
        items: Vec<String>,
    },
    /// "ต้องซื้ออะไรบ้าง", "what's on my to-do list".
    ListShow {
        list: List,
    },
    /// "ลบนมออกจากรายการซื้อของ", "cross milk off my shopping list".
    ListRemove {
        list: List,
        item: String,
    },
    Define {
        word: String,
    },
    /// Read the selected text (or the last answer) aloud.
    Speak,
    Media(Media),
    Note {
        text: String,
    },
    Remember {
        text: String,
    },
    Forget {
        text: String,
    },
    Ask {
        text: String,
    },
}

pub fn parse(input: &str) -> Intent {
    let text = clean(input);
    let t = text.as_str();

    if let Some(rest) = strip_any(t, &["จำไว้", "remember that", "remember"]) {
        // "ช่วยจำไว้หน่อยนะว่า ...", "จำไว้ให้ด้วยว่า ..."
        let mut rest = rest;
        loop {
            let before = rest.len();
            for w in ["หน่อย", "ด้วย", "ให้", "นะ", "ว่า", " "] {
                rest = rest.strip_prefix(w).unwrap_or(rest);
            }
            if rest.len() == before {
                break;
            }
        }
        if !rest.is_empty() {
            return Intent::Remember { text: rest.to_string() };
        }
    }
    if let Some(rest) = strip_any(t, &["ลืมเรื่อง", "ลืมว่า", "ลืม", "forget about", "forget that", "forget"])
        && !rest.is_empty()
    {
        return Intent::Forget { text: rest.to_string() };
    }
    if let Some(i) = cancel(t) {
        return i;
    }
    if time_left(t) {
        return Intent::TimeLeft;
    }
    if let Some(i) = lists(t) {
        return i;
    }
    if !t.starts_with("จดหมาย")
        && let Some(rest) = strip_any(
            t,
            &[
                "จดไว้ว่า",
                "จดว่า",
                "จดไว้",
                "จดโน้ต",
                "จด",
                "โน้ตว่า",
                "take a note that",
                "take a note",
                "make a note that",
                "make a note",
                "note that",
                "note:",
                "note",
                "jot down",
                "write down",
            ],
        )
    {
        let rest = strip_fillers(rest);
        if !rest.is_empty() {
            return Intent::Note { text: rest.to_string() };
        }
    }
    if let Some(i) = remind(t) {
        return i;
    }
    if let Some(i) = timer(t) {
        return i;
    }
    if let Some(word) = define(t) {
        return Intent::Define { word };
    }
    if let Some(m) = media(t) {
        return Intent::Media(m);
    }
    let bare = t.trim_end_matches(['.', '!']);
    if [
        "อ่านให้ฟัง",
        "อ่านออกเสียง",
        "อ่านอันนี้",
        "อ่านนี่",
        "อ่านให้ฟังหน่อย",
        "read this",
        "read it",
        "read aloud",
        "read this aloud",
        "read it aloud",
        "read this out loud",
        "read it out loud",
    ]
    .contains(&bare)
    {
        return Intent::Speak;
    }
    Intent::Ask { text: input.trim().to_string() }
}

/// "ซื้อนมแล้ว", "bought milk", "ส่งรายงานแล้ว", "done: call the bank": what may be on a list and is done now. The
/// app takes it off only if it is there word for word, so "ซื้อรถแล้ว" stays a message.
pub fn done_item(input: &str) -> Vec<String> {
    let t = clean(input);
    let mut out = vec![];
    for tail in ["เรียบร้อยแล้ว", "เสร็จแล้ว", "มาแล้ว", "แล้ว", "เรียบร้อย"]
    {
        if let Some(x) = t.strip_suffix(tail) {
            let x = x.trim();
            if !x.is_empty() {
                out.push(x.to_string());
                if let Some(y) = x.strip_prefix("ซื้อ") {
                    out.push(y.trim().to_string());
                }
            }
            break;
        }
    }
    for lead in [
        "i bought ",
        "bought ",
        "i got ",
        "got ",
        "picked up ",
        "i did ",
        "did ",
        "done: ",
        "done ",
        "finished ",
        "i finished ",
    ] {
        if let Some(x) = t.strip_prefix(lead) {
            let x = x.trim_end_matches(['.', '!']).trim();
            out.push(x.strip_prefix("the ").unwrap_or(x).to_string());
        }
    }
    if let Some(x) = t.strip_suffix(" done") {
        out.push(x.trim().to_string());
    }
    out.retain(|x| !x.is_empty());
    out
}

/// A reminder or timer the parser couldn't read ("เตือนด้วย", "remind me later"): the app asks for a time instead
/// of handing it to the AI, which can't set one.
pub fn sounds_like_reminder(input: &str) -> bool {
    let t = clean(input);
    [
        "เตือน",
        "ฝากเตือน",
        "ตั้งเตือน",
        "ตั้งเวลา",
        "ตั้งปลุก",
        "ปลุก",
        "จับเวลา",
        "remind",
        "set a reminder",
        "set reminder",
        "set an alarm",
        "set alarm",
        "set a timer",
        "set timer",
        "wake me",
    ]
    .iter()
    .any(|w| t.starts_with(w))
        && !asks(&t)
}

// ------------------------------------------------------------------------------------------- cleanup

/// Lower-case ASCII, Thai digits to Arabic, single spaces, the wake phrase and polite particles off the ends.
pub(crate) fn clean(input: &str) -> String {
    let mut s: String = input
        .chars()
        .map(|c| match c {
            '๐'..='๙' => char::from(b'0' + (c as u32 - '๐' as u32) as u8),
            '’' | '‘' => '\'',
            c => c.to_ascii_lowercase(),
        })
        .collect();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    loop {
        let before = s.len();
        for w in [
            "นี่ ไจ๋มิ",
            "นี่ไจ๋มิ",
            "เฮ้ ไจ๋มิ",
            "ไจ๋มิ",
            "ไจมิ",
            "นี่ เจมี่",
            "นี่เจมี่",
            "เฮ้ เจมี่",
            "เจมี่",
            "hey jaimi",
            "jaimi",
            "ช่วย",
            "please",
            "ขอ",
            "can you ",
            "could you ",
        ] {
            if let Some(r) = s.strip_prefix(w) {
                s = r.trim_start_matches([' ', ',']).to_string();
            }
        }
        for w in ["ครับ", "ค่ะ", "คะ", "นะ", "หน่อย", "ด้วย", "จ้า", "please", "?", "!", " "]
        {
            if let Some(r) = s.strip_suffix(w) {
                s = r.trim_end().to_string();
            }
        }
        if s.len() == before {
            return s;
        }
    }
}

fn strip_any<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| s.strip_prefix(p)).map(|r| r.trim_start_matches([' ', ':', ',']).trim())
}

/// "หน่อยว่าต้องซื้อนม" -> "ต้องซื้อนม": the little words between a command and what it's about.
fn strip_fillers(mut s: &str) -> &str {
    loop {
        let before = s.len();
        for f in ["หน่อย", "ด้วย", "ให้", "ไว้", "ทีว่า", "ว่า", ":", ",", "-", "that ", "this "]
        {
            s = s.strip_prefix(f).unwrap_or(s).trim_start();
        }
        if s.len() == before {
            return s.trim();
        }
    }
}

/// Remove a byte span and tidy the spaces.
fn cut(s: &str, (a, b): (usize, usize)) -> String {
    format!("{} {}", &s[..a], &s[b..]).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where `w` starts in `s` as a word of its own (English) or anywhere (Thai).
fn word_at(s: &str, w: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = s[from..].find(w).map(|i| i + from) {
        let english = w.starts_with(|c: char| c.is_ascii_alphabetic());
        let ok = !english
            || (s[..i].chars().next_back().is_none_or(|c| !c.is_ascii_alphanumeric())
                && s[i + w.len()..].chars().next().is_none_or(|c| !c.is_ascii_alphanumeric()));
        if ok {
            return Some(i);
        }
        from = i + w.len();
    }
    None
}

// ------------------------------------------------------------------------------------------- numbers

const THAI_NUM: &[(&str, u32)] = &[
    ("หนึ่ง", 1),
    ("เอ็ด", 1),
    ("สอง", 2),
    ("ยี่", 2),
    ("สาม", 3),
    ("สี่", 4),
    ("ห้า", 5),
    ("หก", 6),
    ("เจ็ด", 7),
    ("แปด", 8),
    ("เก้า", 9),
    ("สิบ", 10),
    ("ร้อย", 100),
];

/// A number at the start of `s`: digits, or Thai number words up to 999. Returns (value, bytes used).
pub(crate) fn number(s: &str) -> Option<(u32, usize)> {
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 {
        return Some((s[..digits].parse().ok()?, digits));
    }
    let (mut total, mut cur, mut used, mut any) = (0u32, 0u32, 0usize, false);
    'scan: loop {
        for &(w, v) in THAI_NUM {
            if s[used..].starts_with(w) {
                match v {
                    10 => (total, cur) = (total + cur.max(1) * 10, 0),
                    100 => (total, cur) = (total + cur.max(1) * 100, 0),
                    _ => cur = v,
                }
                used += w.len();
                any = true;
                continue 'scan;
            }
        }
        break;
    }
    any.then_some((total + cur, used))
}

/// The unit at the start of `s` (after optional spaces), in seconds, and bytes used.
fn unit(s: &str, after_digits: bool) -> Option<(u32, usize)> {
    let sp = s.len() - s.trim_start().len();
    let r = &s[sp..];
    const UNITS: &[(&str, u32)] = &[
        ("ชั่วโมง", 3600),
        ("ชม.", 3600),
        ("ชม", 3600),
        ("นาที", 60),
        ("วินาที", 1),
        ("วิ", 1),
        ("hours", 3600),
        ("hour", 3600),
        ("hrs", 3600),
        ("hr", 3600),
        ("minutes", 60),
        ("minute", 60),
        ("mins", 60),
        ("min", 60),
        ("seconds", 1),
        ("second", 1),
        ("secs", 1),
        ("sec", 1),
    ];
    for &(w, v) in UNITS {
        if r.starts_with(w) && word_end(&r[w.len()..]) {
            return Some((v, sp + w.len()));
        }
    }
    // 5m, 2h, 30s only glued to digits
    if after_digits && sp == 0 {
        for (w, v) in [("h", 3600), ("m", 60), ("s", 1)] {
            if r.starts_with(w) && word_end(&r[1..]) {
                return Some((v, 1));
            }
        }
    }
    None
}

/// English words must end at a non-letter; Thai has no word breaks, so anything Thai may follow.
fn word_end(rest: &str) -> bool {
    rest.chars().next().is_none_or(|c| !c.is_ascii_alphabetic())
}

/// A duration anywhere in `s`: "5 นาที", "หนึ่งชั่วโมงครึ่ง", "1 ชม 20 นาที", "ครึ่งชั่วโมง", "10 min", "an hour",
/// "half an hour". Returns (seconds, byte span).
fn duration(s: &str) -> Option<(u32, (usize, usize))> {
    for (start, _) in s.char_indices() {
        if !at_word_start(s, start) {
            continue;
        }
        let r = &s[start..];
        for (w, secs) in
            [("ครึ่งชั่วโมง", 1800), ("half an hour", 1800), ("an hour", 3600), ("a minute", 60), ("ครึ่งนาที", 30)]
        {
            if r.starts_with(w) {
                return Some((secs, (start, start + w.len())));
            }
        }
        let mut total = 0u32;
        let mut end = start;
        while let Some((n, used)) = number(&s[end..]) {
            let glued = s.as_bytes()[end].is_ascii_digit();
            let Some((u, uused)) = unit(&s[end + used..], glued) else {
                break;
            };
            total = total.saturating_add(n.saturating_mul(u));
            end += used + uused;
            let after = s[end..].trim_start();
            if let Some(rest) = after.strip_prefix("ครึ่ง").or_else(|| after.strip_prefix("and a half")) {
                total += u / 2;
                end = s.len() - rest.len();
            }
            end += s[end..].len() - s[end..].trim_start_matches([' ', ',']).len();
            if let Some(rest) = s[end..].strip_prefix("and ") {
                end = s.len() - rest.len();
            }
        }
        if total > 0 {
            let end = start + s[start..end].trim_end_matches([' ', ',']).len();
            return Some((total, (start, end)));
        }
    }
    None
}

/// English numbers shouldn't start mid-word ("a5"); Thai can start anywhere.
fn at_word_start(s: &str, i: usize) -> bool {
    s[..i].chars().next_back().is_none_or(|c| !c.is_ascii_alphanumeric())
}

/// A clock time anywhere in `s`. Thai: "2 ทุ่ม", "สองทุ่มครึ่ง", "ตีห้า", "เที่ยง", "เที่ยงคืน", "บ่ายสาม", "บ่ายโมง",
/// "7 โมงเช้า", "5 โมงเย็น", "10 โมง 15 นาที", "20:30", "8.30 น.", "18 นาฬิกา". English: "8pm", "8:30 am", "20:00",
/// "noon", "midnight". Returns ((hour, minute), byte span).
pub(crate) fn clock(s: &str) -> Option<((u8, u8), (usize, usize))> {
    for (start, _) in s.char_indices() {
        if !at_word_start(s, start) {
            continue;
        }
        if let Some((hm, len)) = clock_at(&s[start..]) {
            return Some((hm, (start, start + len)));
        }
    }
    None
}

pub(crate) fn clock_at(r: &str) -> Option<((u8, u8), usize)> {
    let fixed: &[(&str, (u8, u8))] = &[
        ("เที่ยงคืน", (0, 0)),
        ("เที่ยงวัน", (12, 0)),
        ("เที่ยง", (12, 0)),
        ("บ่ายโมง", (13, 0)),
        ("midnight", (0, 0)),
        ("noon", (12, 0)),
    ];
    for &(w, hm) in fixed {
        if let Some(rest) = r.strip_prefix(w) {
            return Some(half(hm, r, rest));
        }
    }
    // ตีห้า, บ่ายสาม(โมง)
    for (w, base) in [("ตี", 0u8), ("บ่าย", 12u8)] {
        if let Some(rest) = r.strip_prefix(w) {
            let rest = rest.trim_start();
            if let Some((n, used)) = number(rest) {
                let after = &rest[used..];
                let after = after.trim_start().strip_prefix("โมง").unwrap_or(after);
                if (1..=6).contains(&n) {
                    return Some(half(((base + n as u8) % 24, 0), r, after));
                }
            }
        }
    }
    // hh:mm, hh.mm (+ น. / นาฬิกา / am / pm)
    let (n, used) = number(r)?;
    let mut rest = &r[used..];
    let mut minute = 0u32;
    if let Some(m) = rest.strip_prefix(':').or_else(|| rest.strip_prefix('.')) {
        let d = m.bytes().take_while(u8::is_ascii_digit).count();
        if d == 2 {
            minute = m[..2].parse().ok()?;
            rest = &m[2..];
        }
    }
    let t = rest.trim_start();
    let (hour, rest) = if let Some(x) = t.strip_prefix("ทุ่ม") {
        ((18 + n) % 24, x)
    } else if let Some(x) = t.strip_prefix("โมงเช้า") {
        (if n >= 6 { n } else { n + 6 }, x)
    } else if let Some(x) = t.strip_prefix("โมงเย็น") {
        (n % 12 + 12, x)
    } else if let Some(x) = t.strip_prefix("โมง") {
        (if (7..=12).contains(&n) { n } else { n % 12 + 12 }, x)
    } else if let Some(x) = t.strip_prefix("pm").or_else(|| t.strip_prefix("p.m.")) {
        (n % 12 + 12, x)
    } else if let Some(x) = t.strip_prefix("am").or_else(|| t.strip_prefix("a.m.")) {
        (n % 12, x)
    } else if let Some(x) = t.strip_prefix("นาฬิกา").or_else(|| t.strip_prefix("น.")) {
        (n, x)
    } else if rest.len() < r.len() - used {
        (n, rest) // had :mm
    } else {
        return None;
    };
    if hour > 23 || minute > 59 {
        return None;
    }
    // "10 โมง 15 นาที"
    let mut rest = rest;
    if minute == 0
        && let Some((m, mu)) = number(rest.trim_start())
    {
        let r2 = rest.trim_start();
        if let Some(x) = r2[mu..].trim_start().strip_prefix("นาที")
            && m < 60
        {
            minute = m;
            rest = x;
        }
    }
    let ((h, m), len) = half((hour as u8, minute as u8), r, rest);
    Some(((h, m), len))
}

/// A trailing "ครึ่ง" adds half an hour. Returns the time and the bytes used from `whole`.
fn half((h, m): (u8, u8), whole: &str, rest: &str) -> ((u8, u8), usize) {
    let t = rest.trim_start();
    match t.strip_prefix("ครึ่ง") {
        Some(x) if m == 0 => ((h, 30), whole.len() - x.len()),
        _ => ((h, m), whole.len() - rest.len()),
    }
}

// ------------------------------------------------------------------------------------------- days

const WEEKDAYS_TH: &[(&str, u8)] =
    &[("จันทร์", 0), ("อังคาร", 1), ("พุธ", 2), ("พฤหัสบดี", 3), ("พฤหัส", 3), ("ศุกร์", 4), ("เสาร์", 5), ("อาทิตย์", 6)];
const WEEKDAYS_EN: &[(&str, u8)] =
    &[("monday", 0), ("tuesday", 1), ("wednesday", 2), ("thursday", 3), ("friday", 4), ("saturday", 5), ("sunday", 6)];

/// A day named anywhere in `s` and its byte span.
fn day_in(s: &str) -> Option<(DayRef, (usize, usize))> {
    for (w, n) in
        [("day after tomorrow", 2), ("มะรืนนี้", 2), ("มะรืน", 2), ("พรุ่งนี้", 1), ("tomorrow", 1), ("วันนี้", 0), ("today", 0)]
    {
        if let Some(i) = word_at(s, w) {
            let lead = ["the ", "on "].iter().find(|l| s[..i].ends_with(*l)).map_or(0, |l| l.len());
            return Some((DayRef::InDays(n), (i - lead, i + w.len())));
        }
    }
    // วันศุกร์(นี้|หน้า), ศุกร์หน้า; not "อาทิตย์หน้า" (next week)
    for &(w, d) in WEEKDAYS_TH {
        if let Some(i) = s.find(w) {
            let with_wan = s[..i].ends_with("วัน");
            let after = &s[i + w.len()..];
            let tail = ["นี้", "หน้า"].iter().find(|x| after.starts_with(*x)).map_or(0, |x| x.len());
            if with_wan || (tail > 0 && d != 6) {
                let start = if with_wan { i - "วัน".len() } else { i };
                return Some((DayRef::Weekday(d), (start, i + w.len() + tail)));
            }
        }
    }
    for &(w, d) in WEEKDAYS_EN {
        if let Some(i) = word_at(s, w) {
            let lead =
                ["on next ", "next ", "this ", "on "].iter().find(|l| s[..i].ends_with(*l)).map_or(0, |l| l.len());
            return Some((DayRef::Weekday(d), (i - lead, i + w.len())));
        }
    }
    // "15 ม.ค.", "january 15"
    if let Some((d, span)) = crate::facts::date_in(s) {
        let start = if s[..span.0].ends_with("on ") { span.0 - 3 } else { span.0 };
        return Some((DayRef::Date { day: d.day, month: Some(d.month) }, (start, span.1)));
    }
    // "วันที่ 15", "on the 15th"
    for lead in ["วันที่ ", "วันที่", "on the ", "the "] {
        if let Some(i) = s.find(lead)
            && let Some((n, used)) = number(&s[i + lead.len()..])
            && (1..=31).contains(&n)
        {
            let mut end = i + lead.len() + used;
            for o in ["st", "nd", "rd", "th"] {
                if s[end..].starts_with(o) {
                    end += o.len();
                }
            }
            // not "วันที่ 15 นาที"
            if unit(&s[end..], true).is_none() {
                return Some((DayRef::Date { day: n as u8, month: None }, (i, end)));
            }
        }
    }
    None
}

/// How often, anywhere in `s`: "ทุกวัน", "every monday", "ทุก 2 ชั่วโมง". With a weekday for "every monday".
fn repeat_in(s: &str) -> Option<(Repeat, Option<DayRef>, (usize, usize))> {
    // every N hours/minutes
    for lead in ["ทุกๆ", "ทุก", "every"] {
        let Some(i) = word_at(s, lead) else { continue };
        let at = i + lead.len();
        let r = s[at..].trim_start();
        let skip = s[at..].len() - r.len();
        // "every hour", "ทุกชั่วโมง", "every 2 hours", "ทุกครึ่งชั่วโมง"
        let (secs, used) = if let Some((secs, (a, b))) = duration(r).filter(|(_, (a, _))| *a == 0) {
            (secs, b - a)
        } else if let Some((u, n)) = unit(r, false) {
            (u, n)
        } else if r.starts_with("ครึ่งชั่วโมง") {
            (1800, "ครึ่งชั่วโมง".len())
        } else {
            (0, 0)
        };
        if secs >= 300 {
            return Some((Repeat::Every { secs }, None, (i, at + skip + used)));
        }
    }
    for &(w, d) in WEEKDAYS_TH {
        for lead in ["ทุกวัน", "ทุก"] {
            let p = format!("{lead}{w}");
            if let Some(i) = s.find(&p) {
                return Some((Repeat::Weekly, Some(DayRef::Weekday(d)), (i, i + p.len())));
            }
        }
    }
    for &(w, d) in WEEKDAYS_EN {
        for lead in ["every ", "on "] {
            let p = format!("{lead}{w}s");
            if let Some(i) =
                word_at(s, &p).or_else(|| (lead == "every ").then(|| word_at(s, &format!("{lead}{w}"))).flatten())
            {
                let len = if s[i..].starts_with(&p) { p.len() } else { p.len() - 1 };
                return Some((Repeat::Weekly, Some(DayRef::Weekday(d)), (i, i + len)));
            }
        }
    }
    for (w, r) in [
        ("ทุกสัปดาห์", Repeat::Weekly),
        ("ทุกอาทิตย์", Repeat::Weekly),
        ("every week", Repeat::Weekly),
        ("weekly", Repeat::Weekly),
        ("ทุกๆวัน", Repeat::Daily),
        ("ทุกวัน", Repeat::Daily),
        ("ทุกเช้า", Repeat::Daily),
        ("ทุกเย็น", Repeat::Daily),
        ("ทุกคืน", Repeat::Daily),
        ("every day", Repeat::Daily),
        ("everyday", Repeat::Daily),
        ("daily", Repeat::Daily),
        ("every morning", Repeat::Daily),
        ("every evening", Repeat::Daily),
        ("every night", Repeat::Daily),
        ("ทุกปี", Repeat::Yearly),
        ("every year", Repeat::Yearly),
    ] {
        if let Some(i) = word_at(s, w) {
            return Some((r, None, (i, i + w.len())));
        }
    }
    None
}

/// The time a part of the day stands for, when no clock time was said: "พรุ่งนี้เช้า", "tonight".
fn part_of_day(s: &str) -> Option<(u8, u8)> {
    for (w, hm) in [
        ("เช้า", (8, 0)),
        ("morning", (8, 0)),
        ("บ่าย", (14, 0)),
        ("afternoon", (14, 0)),
        ("เย็น", (18, 0)),
        ("evening", (18, 0)),
        ("ค่ำ", (20, 0)),
        ("คืน", (21, 0)),
        ("tonight", (21, 0)),
        ("night", (21, 0)),
    ] {
        if word_at(s, w).is_some() {
            return Some(hm);
        }
    }
    None
}

const PARTS: &[(&str, (u8, u8))] = &[
    ("เช้า", (8, 0)),
    ("morning", (8, 0)),
    ("บ่าย", (14, 0)),
    ("afternoon", (14, 0)),
    ("เย็น", (18, 0)),
    ("evening", (18, 0)),
    ("ค่ำ", (20, 0)),
    ("คืน", (21, 0)),
    ("night", (21, 0)),
];

/// A part of the day that only says when ("คืนนี้", "tonight", "in the morning"), or one right at `at` (after a
/// day: "พรุ่งนี้เช้า", "friday evening"). Its time and span.
fn part_span(s: &str, at: Option<usize>) -> Option<((u8, u8), (usize, usize))> {
    for (w, hm) in [
        ("คืนนี้", (21, 0)),
        ("เย็นนี้", (18, 0)),
        ("เช้านี้", (8, 0)),
        ("บ่ายนี้", (14, 0)),
        ("tonight", (21, 0)),
        ("this morning", (8, 0)),
        ("this afternoon", (14, 0)),
        ("this evening", (18, 0)),
        ("in the morning", (8, 0)),
        ("in the afternoon", (14, 0)),
        ("in the evening", (18, 0)),
        ("at night", (21, 0)),
    ] {
        if let Some(i) = word_at(s, w) {
            return Some((hm, (i, i + w.len())));
        }
    }
    let at = at?;
    let r = s.get(at..)?;
    let sp = r.len() - r.trim_start().len();
    // "บ่ายสอง" is a clock time
    if clock_at(&r[sp..]).is_some() {
        return None;
    }
    PARTS.iter().find_map(|(w, hm)| {
        let rest = r[sp..].strip_prefix(w)?;
        (!w.is_ascii() || rest.chars().next().is_none_or(|c| !c.is_ascii_alphanumeric()))
            .then_some((*hm, (at + sp, at + sp + w.len())))
    })
}

/// English "at 9", "at 6": a bare hour. 7 to 12 is the morning or noon, 1 to 6 the afternoon (as Thai "โมง").
fn bare_hour(s: &str) -> Option<((u8, u8), (usize, usize))> {
    let i = word_at(s, "at")?;
    let r = s[i + 2..].strip_prefix(' ')?;
    let (n, used) = number(r).filter(|(_, u)| r.as_bytes()[..*u].iter().all(u8::is_ascii_digit))?;
    if !(1..=12).contains(&n) || r[used..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == ':') {
        return None;
    }
    let h = if n == 12 || n > 6 { n } else { n + 12 };
    Some(((h as u8, 0), (i, i + 3 + used)))
}

// ------------------------------------------------------------------------------------------- intents

/// "เตือน...", "remind me...", "ปลุก 7 โมง", "อีก 10 นาทีเรียกหน่อย", "พรุ่งนี้ 8 โมงต้องไปหาหมอ เตือนด้วย".
fn remind(t: &str) -> Option<Intent> {
    // "แจ้งเตือน" is a notification, "คำเตือน" a warning
    let warn = t.match_indices("เตือน").any(|(i, _)| {
        !["แจ้ง", "คำ", "ตัก", "สัญญาณ", "ข้อ"].iter().any(|w| t[..i].ends_with(w)) && !t[i..].starts_with("เตือนภัย")
    });
    let remind_word = warn
        || word_at(t, "remind").is_some()
        || ["อย่าลืมบอก", "บอกให้", "don't let me forget", "let me know", "ping me"].iter().any(|w| t.contains(w));
    let wake = ["ปลุก", "wake me", "alarm"].iter().any(|w| t.contains(w));
    // "เรียกหน่อย", "call me in 10 minutes": a nudge, not "เรียกฉันว่า..."
    let call = !t.contains("เรียกฉันว่า")
        && !t.contains("เรียกผมว่า")
        && !t.contains("call me by")
        && ["เรียกที", "เรียกด้วย", "เรียกฉัน", "เรียกผม", "เรียกหนู", "เรียก", "call me", "ping me", "บอกที", "บอกด้วย"]
            .iter()
            .any(|w| word_at(t, w).is_some());
    if !remind_word && !wake && !call {
        return None;
    }
    let mut text = t.to_string();
    let mut repeat = Repeat::Once;
    let mut day = None;
    if let Some((r, d, span)) = repeat_in(&text) {
        let said = text[span.0..span.1].to_string();
        repeat = r;
        day = d;
        text = cut(&text, span);
        // "ทุกเช้า" says when, too
        if let Some(hm) = part_of_day(&said)
            && clock(&text).is_none()
        {
            text = format!(
                "{text} {}",
                if hm.0 == 8 {
                    "8 โมงเช้า"
                } else if hm.0 == 18 {
                    "6 โมงเย็น"
                } else {
                    "3 ทุ่ม"
                }
            );
        }
    }
    let mut day_at = None;
    if day.is_none()
        && let Some((d, span)) = day_in(&text)
    {
        day = Some(d);
        text = cut(&text, span);
        day_at = Some(span.0.min(text.len()));
    }
    let mut part = None;
    if let Some((hm, span)) = part_span(&text, day_at) {
        part = Some(hm);
        text = cut(&text, span);
    }
    let mut time = None;
    let mut wait = None;
    if let Some((hm, span)) = clock(&text).or_else(|| bare_hour(&text)) {
        time = Some(hm);
        text = cut(&text, span);
    } else if let Some((secs, span)) = duration(&text)
        && !matches!(repeat, Repeat::Every { .. })
    {
        wait = Some(secs);
        text = cut(&text, span);
    }
    if let (Some((h, m)), Some((ph, _))) = (time, part)
        && h < 12
        && ph >= 14
    {
        time = Some((h + 12, m)); // "คืนนี้ 9 โมง", "tonight at 9"
    }
    if time.is_none() && wait.is_none() {
        time = part.or((day.is_some()).then_some((9, 0)));
    }
    let what = what_of(&text, wake);
    // "เรียก" alone is only a nudge when nothing else is said: "ทำไมแมวชอบเรียกตอนตีสาม" is a question
    if !remind_word && !wake && !what.is_empty() {
        return None;
    }
    // "อีก 10 นาทีเรียกหน่อย": a timer, nothing to say when it rings
    if !remind_word && what.is_empty() && repeat == Repeat::Once && day.is_none() {
        if let Some(secs) = wait {
            return Some(Intent::Timer { secs });
        }
        time?;
    }
    if !remind_word && time.is_none() && wait.is_none() {
        return None;
    }
    // "ตั้งเตือนในมือถือยังไง": a question about reminders, not one
    if time.is_none() && wait.is_none() && asks(t) {
        return None;
    }
    let what = if what.is_empty() && wake {
        if is_thai(t) { "ตื่นได้แล้ว".into() } else { "wake up".into() }
    } else {
        what
    };
    let when = match (day, time, wait, repeat) {
        (_, _, _, Repeat::Every { secs }) => Some(When::In { secs }),
        (Some(day), Some((hour, minute)), _, _) => Some(When::On { day, hour, minute }),
        (None, Some((hour, minute)), _, _) => Some(When::At { hour, minute }),
        (_, None, Some(secs), _) => Some(When::In { secs }),
        _ => None,
    };
    Some(Intent::Remind { what, when, repeat })
}

fn asks(s: &str) -> bool {
    ["ยังไง", "อย่างไร", "ไหม", "มั้ย", "อะไร", "ทำไม", "เหรอ", "หรือเปล่า", "?"].iter().any(|q| s.contains(q))
        || ["how", "what", "why", "can i", "does", "is it"].iter().any(|q| word_at(s, q) == Some(0))
}

fn is_thai(s: &str) -> bool {
    s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

/// What to be reminded of, once the command words are gone.
fn what_of(text: &str, wake: bool) -> String {
    let mut what = format!(" {text} ");
    for w in [
        "อย่าลืมบอกให้",
        "อย่าลืมบอก",
        "ฝากเตือนให้",
        "ฝากเตือน",
        "เตือนให้",
        "เตือนฉัน",
        "เตือนผม",
        "เตือนหนู",
        "เตือนเรา",
        "เตือนที",
        "เตือน",
        "ปลุกฉัน",
        "ปลุกผม",
        "ปลุก",
        "เรียกฉัน",
        "เรียกผม",
        "เรียกหนู",
        "เรียกที",
        "เรียก",
        "บอกให้",
        "บอกที",
        "บอกด้วย",
        "หน่อย",
        "ด้วย",
        "อีก",
        "ตอน",
        "เวลา",
        "ให้",
        "ว่า",
        "นะ",
        "ช่วย",
    ] {
        what = what.replace(w, " ");
    }
    for w in [" call me ", " ping me ", " wake me up ", " wake me "] {
        what = what.replace(w, " ");
    }
    let mut words: Vec<&str> = what.split_whitespace().collect();
    const EDGE: &[&str] = &[
        "later",
        "soon",
        "sometime",
        "ทีหลัง",
        "เดี๋ยว",
        "ใน",
        "remind",
        "me",
        "to",
        "about",
        "that",
        "at",
        "in",
        "on",
        "for",
        "please",
        "don't",
        "let",
        "forget",
        "know",
        "ping",
        "wake",
        "up",
        "an",
        "alarm",
        "set",
        "and",
        "then",
        "ต้อง",
        "ที",
        "ไว้",
        "นี้",
    ];
    while words.first().is_some_and(|w| EDGE.contains(w)) {
        words.remove(0);
    }
    while words.last().is_some_and(|w| EDGE.contains(w)) {
        words.pop();
    }
    let mut out = words.join(" ");
    if let Some(r) = out.strip_prefix("ต้อง") {
        out = r.trim().to_string();
    }
    if wake && ["ตื่น", "wake", "up"].contains(&out.as_str()) {
        out.clear();
    }
    out
}

fn timer(t: &str) -> Option<Intent> {
    let keyed = ["ตั้งเวลา", "จับเวลา", "นับถอยหลัง", "timer", "countdown", "set a timer"].iter().any(|k| t.contains(k));
    let (secs, span) = duration(t)?;
    // a bare duration ("5 นาที", "10 min") is a timer too
    let rest = cut(t, span);
    let bare = rest.replace("for", "").replace("อีก", "").trim().is_empty();
    (keyed || bare).then_some(Intent::Timer { secs })
}

/// The whole message is a media command: "หยุดเพลง", "next song", "ลดเสียง". Only whole messages, so "เพลงต่อไปของ
/// วงนี้ชื่ออะไร" is a question.
fn media(t: &str) -> Option<Media> {
    let th: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    let t = t.trim_end_matches(['.', '!']);
    const ALL: &[(Media, &[&str])] = &[
        (
            Media::PlayPause,
            &[
                "หยุดเพลง",
                "พักเพลง",
                "หยุดเพลงก่อน",
                "เล่นเพลงต่อ",
                "เปิดเพลงต่อ",
                "เล่นต่อ",
                "หยุดชั่วคราว",
                "pause",
                "pause music",
                "pause the music",
                "resume",
                "resume music",
                "resume the music",
                "play music",
                "play/pause",
            ],
        ),
        (
            Media::Next,
            &[
                "เพลงต่อไป",
                "เพลงถัดไป",
                "ข้ามเพลง",
                "เปลี่ยนเพลง",
                "next song",
                "next track",
                "skip song",
                "skip this song",
                "skip",
            ],
        ),
        (Media::Previous, &["เพลงก่อนหน้า", "ย้อนเพลง", "เพลงที่แล้ว", "previous song", "previous track", "last song"]),
        (
            Media::VolumeUp,
            &["เพิ่มเสียง", "เร่งเสียง", "เสียงดังขึ้น", "ดังขึ้น", "volume up", "louder", "turn it up", "turn up the volume"],
        ),
        (
            Media::VolumeDown,
            &[
                "ลดเสียง",
                "เบาเสียง",
                "เสียงเบาลง",
                "เบาลง",
                "volume down",
                "quieter",
                "turn it down",
                "turn down the volume",
            ],
        ),
        (Media::Mute, &["ปิดเสียง", "เปิดเสียง", "mute", "unmute", "mute sound", "unmute sound"]),
    ];
    ALL.iter().find(|(_, words)| words.contains(&t) || words.contains(&th.as_str())).map(|(m, _)| *m)
}

/// "ยกเลิกตั้งเวลา", "cancel the timer", "ไม่ต้องเตือนกินยาแล้ว", "stop all reminders".
fn cancel(t: &str) -> Option<Intent> {
    let rest = strip_any(t, &["ยกเลิก", "ลบ", "cancel", "stop", "delete", "remove", "turn off", "ปิด"])
        .map(str::to_string)
        .or_else(|| {
            let r = t.strip_prefix("ไม่ต้อง")?;
            let r = r.strip_suffix("แล้ว").unwrap_or(r).trim();
            r.starts_with("เตือน").then(|| r.to_string())
        })?;
    let r = rest.trim();
    let timers = ["ตั้งเวลา", "การตั้งเวลา", "นับถอยหลัง", "จับเวลา", "the timer", "timers", "timer", "my timer"];
    let reminders = ["การเตือน", "เตือน", "the reminder", "reminders", "reminder", "my reminder", "alarm", "the alarm"];
    if ["ทั้งหมด", "ทุกอย่าง", "all", "everything", "all timers and reminders"].contains(&r)
        || ["all reminders", "all alarms", "เตือนทั้งหมด", "การเตือนทั้งหมด"].contains(&r)
    {
        return Some(Intent::Cancel(Cancel::All));
    }
    if timers.iter().any(|w| r == *w || r == format!("{w}ทั้งหมด") || r == format!("all {w}")) {
        return Some(Intent::Cancel(Cancel::Timers));
    }
    let what = reminders.iter().find_map(|w| r.strip_prefix(w)).map(|x| x.trim())?;
    let what = strip_fillers(what.strip_prefix("to ").or_else(|| what.strip_prefix("about ")).unwrap_or(what));
    let what = what.strip_suffix("แล้ว").unwrap_or(what).trim();
    Some(Intent::Cancel(if what.is_empty() { Cancel::All } else { Cancel::Matching(what.to_string()) }))
}

fn time_left(t: &str) -> bool {
    let th: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    [
        "เหลืออีกกี่นาที",
        "เหลือกี่นาที",
        "เหลืออีกนานไหม",
        "เหลือเวลาอีกเท่าไหร่",
        "เหลือเวลาเท่าไหร่",
        "อีกกี่นาที",
        "อีกนานไหม",
        "ตั้งเวลาไว้กี่โมง",
        "เตือนอะไรไว้บ้าง",
        "มีเตือนอะไรบ้าง",
        "มีอะไรต้องทำบ้าง",
    ]
    .contains(&th.as_str())
        || [
            "how long is left",
            "how much time is left",
            "how much time left",
            "how long left",
            "time left",
            "timer status",
            "how long until the timer",
            "what reminders do i have",
            "what are my reminders",
            "what timers do i have",
            "show my reminders",
        ]
        .contains(&t)
}

const SHOPPING: &[&str] = &[
    "รายการซื้อของ",
    "ลิสต์ซื้อของ",
    "ลิสซื้อของ",
    "รายการของที่ต้องซื้อ",
    "ของที่ต้องซื้อ",
    "shopping list",
    "grocery list",
    "shopping",
];
const TODO: &[&str] = &[
    "รายการสิ่งที่ต้องทำ",
    "สิ่งที่ต้องทำ",
    "ลิสต์งาน",
    "รายการงาน",
    "งานที่ต้องทำ",
    "to-do list",
    "todo list",
    "to do list",
    "to-do",
    "todo",
    "to do",
];

fn which_list(s: &str) -> Option<(List, usize, usize)> {
    for (list, words) in [(List::Shopping, SHOPPING), (List::Todo, TODO)] {
        for w in words {
            if let Some(i) = s.find(w) {
                return Some((list, i, i + w.len()));
            }
        }
    }
    None
}

/// Things in a list as people say them: "นม ไข่ และขนมปัง", "milk, eggs and bread".
fn items(s: &str) -> Vec<String> {
    s.split([',', '、'])
        .flat_map(|p| p.split(" and "))
        .flat_map(|p| p.split("และ"))
        .flat_map(|p| p.split("กับ"))
        .flat_map(|p| p.split(" แล้วก็ "))
        .map(|p| {
            let p = p.trim().trim_start_matches("แล้วก็").trim();
            let p = ["some ", "a ", "an ", "the "].iter().find_map(|a| p.strip_prefix(a)).unwrap_or(p);
            p.trim().to_string()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

fn lists(t: &str) -> Option<Intent> {
    let th: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    // what's on it
    for (list, asks) in [
        (List::Shopping, &["ต้องซื้ออะไรบ้าง", "ต้องซื้ออะไร", "มีอะไรต้องซื้อบ้าง", "มีอะไรต้องซื้อ"][..]),
        (List::Todo, &["ต้องทำอะไรบ้าง", "มีงานอะไรต้องทำบ้าง", "มีอะไรต้องทำ"][..]),
    ] {
        if asks.contains(&th.as_str()) {
            return Some(Intent::ListShow { list });
        }
    }
    let (list, a, b) = which_list(t)?;
    let before = t[..a].trim();
    let after = t[b..].trim();
    let shows = |s: &str| {
        [
            "มีอะไรบ้าง",
            "มีอะไร",
            "ดู",
            "เปิด",
            "อ่าน",
            "what's on my",
            "what is on my",
            "what's on the",
            "show my",
            "show me my",
            "show",
            "read my",
            "read me my",
            "open my",
        ]
        .iter()
        .any(|w| s.starts_with(w) || s.ends_with(w))
    };
    if (before.is_empty() || shows(before))
        && (after.is_empty() || shows(after))
        && !(before.is_empty() && after.is_empty())
        || (before.is_empty() && after.is_empty())
    {
        return Some(Intent::ListShow { list });
    }
    // add: "เพิ่มนมในรายการซื้อของ", "ใส่นมลงรายการซื้อของ", "add milk to my shopping list", "รายการซื้อของ: นม ไข่"
    for (verbs, joints) in [
        (&["เพิ่ม", "ใส่", "จด"][..], &["ในรายการ", "ลงในรายการ", "ลงรายการ", "ใน", "ลงใน", "ลง", "เข้า", "ไว้ใน"][..]),
        (&["add ", "put ", "write "][..], &[" to my", " on my", " in my", " to the", " on the", " to", " on"][..]),
    ] {
        for v in verbs {
            let Some(rest) = before.strip_prefix(v) else { continue };
            let mut what = rest.trim();
            for j in joints {
                if let Some(x) = what.strip_suffix(j) {
                    what = x.trim();
                    break;
                }
            }
            // the list word may have eaten "รายการ": "เพิ่มนมในรายการซื้อของ" -> "นมใน"
            for j in ["ใน", "ลง", "เข้า"] {
                what = what.strip_suffix(j).unwrap_or(what).trim();
            }
            let items = items(what);
            if !items.is_empty() {
                return Some(Intent::ListAdd { list, items });
            }
        }
    }
    if before.is_empty()
        && let Some(rest) =
            after.strip_prefix(':').or_else(|| after.strip_prefix("เพิ่ม")).or_else(|| after.strip_prefix("add"))
    {
        let items = items(rest);
        if !items.is_empty() {
            return Some(Intent::ListAdd { list, items });
        }
    }
    // remove: "ลบนมออกจากรายการซื้อของ", "เอานมออกจากรายการซื้อของ", "remove milk from my shopping list"
    for (verbs, joints) in [
        (&["ลบ", "เอา", "ขีด", "ติ๊ก"][..], &["ออกจากรายการ", "ออกจาก", "ออก", "ใน", "จาก"][..]),
        (
            &["remove ", "delete ", "cross off ", "cross ", "take "][..],
            &[" off my", " off the", " from my", " from the", " from", " off"][..],
        ),
    ] {
        for v in verbs {
            let Some(rest) = before.strip_prefix(v) else { continue };
            let mut what = rest.trim();
            for j in joints {
                if let Some(x) = what.strip_suffix(j) {
                    what = x.trim();
                    break;
                }
            }
            let what = what.strip_suffix("off").unwrap_or(what).trim();
            if !what.is_empty() {
                return Some(Intent::ListRemove { list, item: what.to_string() });
            }
        }
    }
    None
}

fn define(t: &str) -> Option<String> {
    let suffixes = ["แปลว่าอะไร", "แปลว่า อะไร", "หมายถึงอะไร", "หมายความว่าอะไร", "แปลว่า", "meaning", "mean"];
    let prefixes = [
        "ความหมายของคำว่า",
        "ความหมายของ",
        "ความหมาย",
        "คำว่า",
        "แปลคำว่า",
        "แปล",
        "define",
        "meaning of",
        "what does",
        "what is the meaning of",
        "definition of",
    ];
    let mut w = t.trim().to_string();
    let mut hit = false;
    for s in suffixes {
        if let Some(x) = w.strip_suffix(s) {
            w = x.trim().to_string();
            hit = true;
            break;
        }
    }
    for p in prefixes {
        if let Some(x) = w.strip_prefix(p) {
            w = x.trim().to_string();
            hit = true;
            break;
        }
    }
    let w = w.trim_start_matches("คำว่า").trim().trim_matches(['"', '\'', '“', '”']).to_string();
    // a word or a short phrase; longer text is a translation request for the AI
    (hit && !w.is_empty() && w.split_whitespace().count() <= 3 && w.chars().count() <= 30).then_some(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Intent::*;

    fn at(hour: u8, minute: u8) -> Option<When> {
        Some(When::At { hour, minute })
    }

    #[test]
    fn thai_numbers() {
        for (s, v) in [
            ("ห้า", 5),
            ("สิบ", 10),
            ("สิบเอ็ด", 11),
            ("ยี่สิบ", 20),
            ("ยี่สิบห้า", 25),
            ("สามสิบ", 30),
            ("สี่สิบห้า", 45),
            ("ร้อยยี่สิบ", 120),
            ("15", 15),
        ] {
            assert_eq!(number(s).map(|x| x.0), Some(v), "{s}");
        }
    }

    #[test]
    fn timers() {
        for (s, secs) in [
            ("ตั้งเวลา 5 นาที", 300),
            ("ตั้งเวลาห้านาที", 300),
            ("นี่ เจมี่ ตั้งเวลา 12 นาทีครับ", 720),
            ("นี่ ไจ๋มิ ตั้งเวลา 12 นาทีนะ", 720),
            ("จับเวลา ๓๐ วินาที", 30),
            ("ตั้งเวลาหนึ่งชั่วโมงครึ่ง", 5400),
            ("ตั้งเวลา 1 ชม 20 นาที", 4800),
            ("ตั้งเวลาครึ่งชั่วโมง", 1800),
            ("set a timer for 10 minutes", 600),
            ("timer 90s", 90),
            ("Hey Jaimi, timer 2 hours and 30 minutes", 9000),
            ("5 นาที", 300),
            ("10 min", 600),
        ] {
            assert_eq!(parse(s), Timer { secs }, "{s}");
        }
    }

    #[test]
    fn reminders() {
        let r = |what: &str, when| Remind { what: what.into(), when, repeat: Repeat::Once };
        assert_eq!(parse("เตือนกินยาตอนสองทุ่ม"), r("กินยา", at(20, 0)));
        assert_eq!(parse("เตือนให้กินยา 2 ทุ่มครึ่ง"), r("กินยา", at(20, 30)));
        assert_eq!(parse("อีก 10 นาที เตือนให้ปิดเตา"), r("ปิดเตา", Some(When::In { secs: 600 })));
        assert_eq!(parse("เตือนประชุมตอนบ่ายสาม"), r("ประชุม", at(15, 0)));
        assert_eq!(parse("เตือนตื่นตีห้าครึ่ง"), r("ตื่น", at(5, 30)));
        assert_eq!(parse("เตือนกินข้าวเที่ยง"), r("กินข้าว", at(12, 0)));
        assert_eq!(parse("เตือนโทรหาแม่ 7 โมงเช้า"), r("โทรหาแม่", at(7, 0)));
        assert_eq!(parse("เตือนรดน้ำต้นไม้ 5 โมงเย็น"), r("รดน้ำต้นไม้", at(17, 0)));
        assert_eq!(parse("เตือนส่งงาน 16:45"), r("ส่งงาน", at(16, 45)));
        assert_eq!(parse("เตือนจ่ายบิล 10 โมง 15 นาที"), r("จ่ายบิล", at(10, 15)));
        assert_eq!(parse("remind me to stretch at 8pm"), r("stretch", at(20, 0)));
        assert_eq!(
            parse("remind me in 20 minutes to check the oven"),
            r("check the oven", Some(When::In { secs: 1200 }))
        );
        assert_eq!(parse("remind me to call mom at 8:30 am"), r("call mom", at(8, 30)));
        assert_eq!(parse("เตือนซื้อนม"), r("ซื้อนม", None));
    }

    fn on(day: DayRef, hour: u8, minute: u8) -> Option<When> {
        Some(When::On { day, hour, minute })
    }

    /// The way people actually ask (from trying the AI with them): a day, "เรียกหน่อย", fillers, English order.
    #[test]
    fn reminders_as_people_say_them() {
        let r = |what: &str, when| Remind { what: what.into(), when, repeat: Repeat::Once };
        let tomorrow = DayRef::InDays(1);
        assert_eq!(parse("พรุ่งนี้ 8 โมงต้องไปหาหมอ เตือนด้วยนะ"), r("ไปหาหมอ", on(tomorrow, 8, 0)));
        assert_eq!(parse("remind me tomorrow at 9 to pay rent"), r("pay rent", on(tomorrow, 9, 0)));
        assert_eq!(
            parse("in 20 minutes remind me to check the oven"),
            r("check the oven", Some(When::In { secs: 1200 }))
        );
        assert_eq!(parse("เตือนหน่อยนะ 5 โมงเย็นต้องไปรับลูก"), r("ไปรับลูก", at(17, 0)));
        assert_eq!(parse("ฝากเตือน 3 ทุ่ม โทรหาแม่"), r("โทรหาแม่", at(21, 0)));
        assert_eq!(parse("เตือนกินข้าวตอนเที่ยงด้วย"), r("กินข้าว", at(12, 0)));
        assert_eq!(parse("เตือนประชุมวันศุกร์บ่ายสอง"), r("ประชุม", on(DayRef::Weekday(4), 14, 0)));
        assert_eq!(parse("remind me to call the bank on monday"), r("call the bank", on(DayRef::Weekday(0), 9, 0)));
        assert_eq!(parse("เตือนจ่ายค่าบ้านวันที่ 25"), r("จ่ายค่าบ้าน", on(DayRef::Date { day: 25, month: None }, 9, 0)));
        assert_eq!(parse("พรุ่งนี้เช้าเตือนเอาขยะไปทิ้ง"), r("เอาขยะไปทิ้ง", on(tomorrow, 8, 0)));
        assert_eq!(parse("ปลุกตอน 7 โมง"), r("ตื่นได้แล้ว", at(7, 0)));
        assert_eq!(parse("wake me up at 6:30 am"), r("wake up", at(6, 30)));
        assert_eq!(parse("let me know at 5pm to leave"), r("leave", at(17, 0)));
        assert_eq!(parse("remind me tonight at 9 to call dad"), r("call dad", at(21, 0)));
        assert_eq!(parse("คืนนี้ 3 ทุ่มเตือนชาร์จแบต"), r("ชาร์จแบต", at(21, 0)));
        assert_eq!(parse("remind me friday evening to buy flowers"), r("buy flowers", on(DayRef::Weekday(4), 18, 0)));
        assert_eq!(parse("เตือนกินอาหารเช้า 7 โมง"), r("กินอาหารเช้า", at(7, 0)), "breakfast keeps its เช้า");
        // a nudge with nothing to say: a timer
        assert_eq!(parse("อีก 10 นาทีเรียกหน่อย"), Timer { secs: 600 });
        assert_eq!(parse("10 นาทีเรียกที"), Timer { secs: 600 });
        assert_eq!(parse("call me in 15 minutes"), Timer { secs: 900 });
        // not a nudge
        assert!(matches!(parse("เรียกฉันว่าแซม"), Ask { .. }));
        assert!(matches!(parse("ทำไมแมวชอบเรียกตอนตีสาม"), Ask { .. }));
    }

    #[test]
    fn repeating_reminders() {
        let r = |what: &str, when, repeat| Remind { what: what.into(), when, repeat };
        assert_eq!(parse("เตือนกินยาทุกวัน 2 ทุ่ม"), r("กินยา", at(20, 0), Repeat::Daily));
        assert_eq!(parse("remind me to take my pills every day at 8pm"), r("take my pills", at(20, 0), Repeat::Daily));
        assert_eq!(parse("เตือนดื่มน้ำทุกชั่วโมง"), r("ดื่มน้ำ", Some(When::In { secs: 3600 }), Repeat::Every { secs: 3600 }));
        assert_eq!(
            parse("remind me to stretch every 30 minutes"),
            r("stretch", Some(When::In { secs: 1800 }), Repeat::Every { secs: 1800 })
        );
        assert_eq!(parse("เตือนรดน้ำต้นไม้ทุกเช้า"), r("รดน้ำต้นไม้", at(8, 0), Repeat::Daily));
        assert_eq!(parse("เตือนทิ้งขยะทุกวันพุธ 2 ทุ่ม"), r("ทิ้งขยะ", on(DayRef::Weekday(2), 20, 0), Repeat::Weekly));
        assert_eq!(
            parse("remind me to call grandma every sunday at 10am"),
            r("call grandma", on(DayRef::Weekday(6), 10, 0), Repeat::Weekly)
        );
        assert_eq!(parse("เตือนกินยาทุกวัน"), r("กินยา", None, Repeat::Daily), "no time: Jaimi asks");
    }

    #[test]
    fn cancel_and_time_left() {
        assert_eq!(parse("ยกเลิกตั้งเวลา"), Cancel(super::Cancel::Timers));
        assert_eq!(parse("cancel the timer"), Cancel(super::Cancel::Timers));
        assert_eq!(parse("ยกเลิกทั้งหมด"), Cancel(super::Cancel::All));
        assert_eq!(parse("ไม่ต้องเตือนกินยาแล้ว"), Cancel(super::Cancel::Matching("กินยา".into())));
        assert_eq!(parse("ยกเลิกเตือนประชุม"), Cancel(super::Cancel::Matching("ประชุม".into())));
        assert_eq!(parse("cancel the reminder to call mom"), Cancel(super::Cancel::Matching("call mom".into())));
        assert_eq!(parse("เหลืออีกกี่นาที"), TimeLeft);
        assert_eq!(parse("how long is left?"), TimeLeft);
        assert_eq!(parse("มีเตือนอะไรบ้าง"), TimeLeft);
        assert!(matches!(parse("ลบคำว่า hello ออกจากประโยคนี้"), Ask { .. }));
    }

    #[test]
    fn done_items() {
        assert_eq!(done_item("ซื้อนมแล้ว"), ["ซื้อนม", "นม"]);
        assert_eq!(done_item("ส่งรายงานเสร็จแล้ว"), ["ส่งรายงาน"]);
        assert_eq!(done_item("bought the milk"), ["milk"]);
        assert_eq!(done_item("call the bank done"), ["call the bank"]);
        assert!(done_item("สวัสดี").is_empty());
        assert!(sounds_like_reminder("เตือนด้วยนะ"));
        assert!(sounds_like_reminder("remind me later"));
        assert!(!sounds_like_reminder("ตั้งเตือนในไอโฟนยังไง"));
        assert!(!sounds_like_reminder("แจ้งเตือนเยอะมาก"));
    }

    #[test]
    fn media_keys() {
        assert_eq!(parse("หยุดเพลงหน่อย"), Media(super::Media::PlayPause));
        assert_eq!(parse("next song"), Media(super::Media::Next));
        assert_eq!(parse("เพลงถัดไป"), Media(super::Media::Next));
        assert_eq!(parse("ลดเสียงหน่อย"), Media(super::Media::VolumeDown));
        assert_eq!(parse("mute"), Media(super::Media::Mute));
        assert!(matches!(parse("เพลงต่อไปของวงนี้ชื่ออะไร"), Ask { .. }));
        assert!(matches!(parse("ปิดเสียงแจ้งเตือนไลน์ยังไง"), Ask { .. }));
        assert!(matches!(parse("ตั้งเตือนในมือถือยังไง"), Ask { .. }));
        assert!(matches!(parse("how do reminders work"), Ask { .. }));
    }

    #[test]
    fn shopping_and_todo_lists() {
        let add = |list, items: &[&str]| ListAdd { list, items: items.iter().map(|s| s.to_string()).collect() };
        assert_eq!(parse("เพิ่มนมในรายการซื้อของ"), add(List::Shopping, &["นม"]));
        assert_eq!(parse("เพิ่มนม ไข่ และขนมปังในรายการซื้อของ"), add(List::Shopping, &["นม ไข่", "ขนมปัง"]));
        assert_eq!(
            parse("add milk, eggs and bread to my shopping list"),
            add(List::Shopping, &["milk", "eggs", "bread"])
        );
        assert_eq!(parse("put batteries on the shopping list"), add(List::Shopping, &["batteries"]));
        assert_eq!(parse("รายการซื้อของ: นม, ไข่"), add(List::Shopping, &["นม", "ไข่"]));
        assert_eq!(parse("add call the plumber to my to-do list"), add(List::Todo, &["call the plumber"]));
        assert_eq!(parse("เพิ่มส่งรายงานในสิ่งที่ต้องทำ"), add(List::Todo, &["ส่งรายงาน"]));
        assert_eq!(parse("ต้องซื้ออะไรบ้าง"), ListShow { list: List::Shopping });
        assert_eq!(parse("รายการซื้อของมีอะไรบ้าง"), ListShow { list: List::Shopping });
        assert_eq!(parse("what's on my shopping list"), ListShow { list: List::Shopping });
        assert_eq!(parse("show my to-do list"), ListShow { list: List::Todo });
        assert_eq!(parse("ลบนมออกจากรายการซื้อของ"), ListRemove { list: List::Shopping, item: "นม".into() });
        assert_eq!(
            parse("remove milk from my shopping list"),
            ListRemove { list: List::Shopping, item: "milk".into() }
        );
        assert_eq!(parse("cross eggs off my shopping list"), ListRemove { list: List::Shopping, item: "eggs".into() });
    }

    #[test]
    fn lookups() {
        for (s, w) in [
            ("serendipity แปลว่าอะไร", "serendipity"),
            ("คำว่า ถนอม แปลว่าอะไร", "ถนอม"),
            ("ความหมายของคำว่าอาลัย", "อาลัย"),
            ("define ephemeral", "ephemeral"),
            ("what does ubiquitous mean", "ubiquitous"),
            ("แปล resilience", "resilience"),
        ] {
            assert_eq!(parse(s), Define { word: w.into() }, "{s}");
        }
        assert!(matches!(parse("แปลประโยคนี้เป็นภาษาอังกฤษให้หน่อยว่าฉันชอบกินข้าวผัดมากที่สุดในโลก"), Ask { .. }));
    }

    #[test]
    fn notes_memory_speech_and_the_rest() {
        assert_eq!(parse("จดว่า ซื้อไข่ 10 ฟอง"), Note { text: "ซื้อไข่ 10 ฟอง".into() });
        assert_eq!(parse("จดไว้หน่อยว่าต้องซื้อนม"), Note { text: "ต้องซื้อนม".into() });
        assert_eq!(parse("ช่วยจดหน่อย ประชุมพรุ่งนี้บ่ายสอง"), Note { text: "ประชุมพรุ่งนี้บ่ายสอง".into() });
        assert_eq!(
            parse("make a note that the wifi password is on the router"),
            Note { text: "the wifi password is on the router".into() }
        );
        assert!(matches!(parse("จดหมายถึงแม่ควรเขียนยังไง"), Ask { .. }));
        assert_eq!(parse("note: call the bank"), Note { text: "call the bank".into() });
        assert_eq!(parse("จำไว้นะว่าแพ้กุ้ง"), Remember { text: "แพ้กุ้ง".into() });
        assert_eq!(parse("ช่วยจำไว้หน่อยว่าพรุ่งนี้มีประชุม"), Remember { text: "พรุ่งนี้มีประชุม".into() });
        assert_eq!(parse("จำไว้ให้ด้วยนะว่าแพ้กุ้ง"), Remember { text: "แพ้กุ้ง".into() });
        assert_eq!(parse("remember that I like jazz"), Remember { text: "i like jazz".into() });
        assert_eq!(parse("ลืมเรื่องกุ้ง"), Forget { text: "กุ้ง".into() });
        assert_eq!(parse("อ่านให้ฟังหน่อย"), Speak);
        assert_eq!(parse("Read this out loud"), Speak);
        assert_eq!(
            parse("แนะนำหนังสือแนวสืบสวนให้หน่อย"),
            Ask {
                text: "แนะนำหนังสือแนวสืบสวนให้หน่อย".into()
            }
        );
        assert_eq!(parse("What's the weather like?"), Ask { text: "What's the weather like?".into() });
    }
}

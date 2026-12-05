//! The local command parser: everyday Thai and English commands become actions without an AI call, so timers,
//! reminders, lookups and notes work offline and cost nothing. Anything it doesn't recognize is `Ask`.
//!
//! Input is what the user typed or what speech-to-text heard, with or without spaces between Thai words.

/// When a reminder fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// After this many seconds.
    In { secs: u32 },
    /// The next time the local clock reads this (today if still ahead, else tomorrow).
    At { hour: u8, minute: u8 },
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
    },
    Define {
        word: String,
    },
    /// Read the selected text (or the last answer) aloud.
    Speak,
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

    if let Some(rest) =
        strip_any(t, &["จำไว้นะว่า", "จำไว้ว่า", "จำไว้ด้วยว่า", "จำไว้นะ", "จำไว้", "remember that", "remember"])
    {
        if !rest.is_empty() {
            return Intent::Remember { text: rest.to_string() };
        }
    }
    if let Some(rest) = strip_any(t, &["ลืมเรื่อง", "ลืมว่า", "ลืม", "forget about", "forget that", "forget"])
    {
        if !rest.is_empty() {
            return Intent::Forget { text: rest.to_string() };
        }
    }
    if let Some(rest) = strip_any(
        t,
        &[
            "จดไว้ว่า",
            "จดว่า",
            "จดไว้",
            "จด",
            "โน้ตว่า",
            "take a note that",
            "take a note",
            "note that",
            "note:",
            "note",
            "jot down",
        ],
    ) {
        if !rest.is_empty() {
            return Intent::Note { text: rest.to_string() };
        }
    }
    if t.contains("เตือน") || t.starts_with("remind") {
        return remind(t);
    }
    if let Some(i) = timer(t) {
        return i;
    }
    if let Some(word) = define(t) {
        return Intent::Define { word };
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

// ------------------------------------------------------------------------------------------- cleanup

/// Lower-case ASCII, Thai digits to Arabic, single spaces, the wake phrase and polite particles off the ends.
fn clean(input: &str) -> String {
    let mut s: String = input
        .chars()
        .map(|c| match c {
            '๐'..='๙' => char::from(b'0' + (c as u32 - '๐' as u32) as u8),
            c => c.to_ascii_lowercase(),
        })
        .collect();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    loop {
        let before = s.len();
        for w in ["นี่ เจมี่", "นี่เจมี่", "เฮ้ เจมี่", "เจมี่", "hey jaimi", "jaimi", "ช่วย", "please", "ขอ"]
        {
            if let Some(r) = s.strip_prefix(w) {
                s = r.trim_start_matches([' ', ',']).to_string();
            }
        }
        for w in ["ครับ", "ค่ะ", "คะ", "นะ", "หน่อย", "ด้วย", "จ้า", "please", "?", " "]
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

/// Remove a byte span and tidy the spaces.
fn cut(s: &str, (a, b): (usize, usize)) -> String {
    format!("{} {}", &s[..a], &s[b..]).split_whitespace().collect::<Vec<_>>().join(" ")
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
fn number(s: &str) -> Option<(u32, usize)> {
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
fn clock(s: &str) -> Option<((u8, u8), (usize, usize))> {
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

fn clock_at(r: &str) -> Option<((u8, u8), usize)> {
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
    if minute == 0 {
        if let Some((m, mu)) = number(rest.trim_start()) {
            let r2 = rest.trim_start();
            if let Some(x) = r2[mu..].trim_start().strip_prefix("นาที") {
                if m < 60 {
                    minute = m;
                    rest = x;
                }
            }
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

// ------------------------------------------------------------------------------------------- intents

fn remind(t: &str) -> Intent {
    let mut text = t.to_string();
    let mut when = None;
    // a clock time first: "10 โมง 15 นาที" holds a duration-looking "15 นาที"
    if let Some(((hour, minute), span)) = clock(&text) {
        when = Some(When::At { hour, minute });
        text = cut(&text, span);
    } else if let Some((secs, span)) = duration(&text) {
        when = Some(When::In { secs });
        text = cut(&text, span);
    }
    // what's left once the command words are gone
    let mut what = format!(" {text} ");
    for w in [
        "remind me to",
        "remind me about",
        "remind me",
        "remind",
        " to ",
        " at ",
        " in ",
        " about ",
        "เตือนให้",
        "เตือนฉัน",
        "เตือนผม",
        "เตือนหนู",
        "เตือนเรา",
        "เตือน",
        "อีก",
        "ตอน",
        "เวลา",
        "ให้",
        "ว่า",
        "ด้วย",
        "นะ",
    ] {
        what = what.replace(w, " ");
    }
    let what = what.split_whitespace().collect::<Vec<_>>().join(" ");
    Intent::Remind { what, when }
}

fn timer(t: &str) -> Option<Intent> {
    let keyed = ["ตั้งเวลา", "จับเวลา", "นับถอยหลัง", "timer", "countdown", "set a timer"].iter().any(|k| t.contains(k));
    let (secs, span) = duration(t)?;
    // a bare duration ("5 นาที", "10 min") is a timer too
    let bare = cut(t, span).replace("for", "").trim().is_empty();
    (keyed || bare).then_some(Intent::Timer { secs })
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
        let r = |what: &str, when| Remind { what: what.into(), when };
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
        assert_eq!(parse("note: call the bank"), Note { text: "call the bank".into() });
        assert_eq!(parse("จำไว้นะว่าแพ้กุ้ง"), Remember { text: "แพ้กุ้ง".into() });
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

//! The four memory files. Each parses leniently (a bad line is dropped, never an error) and renders back to the
//! exact format in MASTER.md, header first.

use crate::date::{Date, Month};
use crate::keyword::{self, Origin, Refusal};

/// The first line of every file: `# <name> v1 <yymm>` (the month "forget on its own" last ran).
pub(crate) fn header(text: &str, name: &str) -> Option<Month> {
    let mut f = text.lines().next()?.split_whitespace();
    (f.next() == Some("#") && f.next() == Some(name) && f.next() == Some("v1")).then_some(())?;
    Month::parse_yymm(f.next()?)
}

fn render(name: &str, maintained: Month, lines: impl Iterator<Item = String>) -> String {
    let mut out = format!("# {name} v1 {maintained}\n");
    for l in lines {
        out.push_str(&l);
        out.push('\n');
    }
    out
}

fn body(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
}

// ---------------------------------------------------------------------------------------------------- fav

/// What a session saw about a topic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// It came up (asked about it, looked it up).
    Seen,
    /// The user said they like it.
    Like,
    /// The user said they don't like it.
    Dislike,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavEntry {
    pub key: String,
    /// -3..=3, never 0
    pub level: i8,
    pub seen: Date,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fav {
    pub entries: Vec<FavEntry>,
}

impl Fav {
    pub const MAX: usize = 64;
    /// Lines not seen for longer than this many months fade a level each month.
    pub const FADE_AFTER: i32 = 3;

    pub fn parse(text: &str) -> Self {
        let entries = body(text)
            .filter_map(|l| {
                let mut f = l.split_whitespace();
                let (key, level, seen) = (f.next()?, f.next()?, f.next()?);
                Some(FavEntry {
                    key: keyword::normalize(key)?,
                    level: parse_level(level)?,
                    seen: Date::parse_yymmdd(seen)?,
                })
            })
            .collect();
        let mut fav = Fav { entries };
        fav.dedup();
        fav
    }

    pub fn render(&self, maintained: Month) -> String {
        render("fav", maintained, self.entries.iter().map(|e| format!("{} {} {}", e.key, level_str(e.level), e.seen)))
    }

    pub fn get(&self, key: &str) -> Option<&FavEntry> {
        self.entries.iter().find(|e| e.key == key)
    }

    /// Apply one session's signal about a topic (MASTER.md, fav.txt rules). Returns the normalized key.
    pub fn observe(&mut self, topic: &str, signal: Signal, today: Date) -> Result<String, Refusal> {
        let key = keyword::accept(topic, Origin::Learned)?;
        match self.entries.iter_mut().find(|e| e.key == key) {
            None => {
                let level = match signal {
                    Signal::Seen => 1,
                    Signal::Like => 2,
                    Signal::Dislike => -1,
                };
                self.entries.push(FavEntry { key: key.clone(), level, seen: today });
            }
            Some(e) => {
                let new_day = e.seen != today;
                e.level = match signal {
                    Signal::Seen if new_day && e.level > 0 => (e.level + 1).min(3),
                    Signal::Seen => e.level,
                    Signal::Like if e.level < 2 => 2,
                    Signal::Like => 3,
                    Signal::Dislike if e.level > 0 => -1,
                    Signal::Dislike => (e.level - 1).max(-3),
                };
                e.seen = e.seen.max(today);
            }
        }
        self.trim();
        Ok(key)
    }

    /// Forget on its own: run once per elapsed month (at most 3 at a time).
    pub fn fade(&mut self, now: Month, months: u32) {
        for _ in 0..months.min(3) {
            for e in &mut self.entries {
                if e.seen.month().months_until(now) > Self::FADE_AFTER {
                    e.level -= e.level.signum();
                }
            }
            self.entries.retain(|e| e.level != 0);
        }
    }

    pub fn remove(&mut self, topic: &str) -> bool {
        let Some(key) = keyword::normalize(topic) else {
            return false;
        };
        let n = self.entries.len();
        self.entries.retain(|e| e.key != key);
        n != self.entries.len()
    }

    fn dedup(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.entries.retain(|e| e.level != 0 && seen.insert(e.key.clone()));
        self.trim();
    }

    /// Over the cap: drop the weakest (closest to 0), oldest first.
    fn trim(&mut self) {
        while self.entries.len() > Self::MAX {
            let (i, _) = self.entries.iter().enumerate().min_by_key(|(_, e)| (e.level.unsigned_abs(), e.seen)).unwrap();
            self.entries.remove(i);
        }
    }
}

fn parse_level(s: &str) -> Option<i8> {
    match s {
        "+" => Some(1),
        "++" => Some(2),
        "+++" => Some(3),
        "-" => Some(-1),
        "--" => Some(-2),
        "---" => Some(-3),
        _ => None,
    }
}

fn level_str(l: i8) -> &'static str {
    ["---", "--", "-", "", "+", "++", "+++"][(l.clamp(-3, 3) + 3) as usize]
}

// ---------------------------------------------------------------------------------------------------- note

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteEntry {
    pub topic: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub entries: Vec<NoteEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteError {
    Refused(Refusal),
    /// 32 lines already: the user has to forget something first.
    Full,
}

impl Note {
    pub const MAX: usize = 32;

    pub fn parse(text: &str) -> Self {
        let entries = body(text)
            .map(|l| {
                let (topic, value) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
                NoteEntry { topic: topic.to_string(), value: value.trim().to_string() }
            })
            .take(Self::MAX)
            .collect();
        Note { entries }
    }

    pub fn render(&self, maintained: Month) -> String {
        render(
            "note",
            maintained,
            self.entries
                .iter()
                .map(|e| if e.value.is_empty() { e.topic.clone() } else { format!("{} {}", e.topic, e.value) }),
        )
    }

    /// "จำไว้นะว่า แพ้ กุ้ง": the first word is the topic, the rest (up to 3 words) its value. A topic already
    /// there is replaced.
    pub fn remember(&mut self, text: &str) -> Result<&NoteEntry, NoteError> {
        keyword::check(text, Origin::UserAsked).map_err(NoteError::Refused)?;
        let mut words = text.split_whitespace();
        let topic = keyword::normalize(words.next().unwrap_or("")).ok_or(NoteError::Refused(Refusal::Empty))?;
        let value = keyword::normalize(&words.collect::<Vec<_>>().join(" ")).unwrap_or_default().replace('_', " ");
        let i = match self.entries.iter().position(|e| e.topic == topic) {
            Some(i) => {
                self.entries[i].value = value;
                i
            }
            None if self.entries.len() >= Self::MAX => return Err(NoteError::Full),
            None => {
                self.entries.push(NoteEntry { topic, value });
                self.entries.len() - 1
            }
        };
        Ok(&self.entries[i])
    }

    /// What Jaimi picked up from the conversation (jaimi-core's `facts`), already a topic and a value. A topic that
    /// holds several things (`many`: allergies, foods) gets another line unless the thing is there already; any
    /// other topic is replaced. Returns whether anything changed.
    pub fn learn(&mut self, topic: &str, value: &str, many: bool) -> Result<bool, NoteError> {
        keyword::check(&format!("{topic} {value}"), Origin::UserAsked).map_err(NoteError::Refused)?;
        let topic = keyword::normalize(topic).ok_or(NoteError::Refused(Refusal::Empty))?;
        let value = keyword::normalize(value).unwrap_or_default().replace('_', " ");
        if self.entries.iter().any(|e| e.topic == topic && e.value == value) {
            return Ok(false);
        }
        match self.entries.iter().position(|e| e.topic == topic) {
            Some(i) if !many => self.entries[i].value = value,
            _ if self.entries.len() >= Self::MAX => return Err(NoteError::Full),
            _ => self.entries.push(NoteEntry { topic, value }),
        }
        Ok(true)
    }

    /// The value of a one-value topic.
    pub fn get(&self, topic: &str) -> Option<&str> {
        self.entries.iter().find(|e| e.topic == topic).map(|e| e.value.as_str())
    }

    /// Every value of a topic that holds several things.
    pub fn all(&self, topic: &str) -> Vec<&str> {
        self.entries.iter().filter(|e| e.topic == topic).map(|e| e.value.as_str()).collect()
    }

    /// Take back one line (an "undo" right after Jaimi picked it up). Returns whether it was there.
    pub fn unlearn(&mut self, topic: &str, value: &str) -> bool {
        let n = self.entries.len();
        self.entries.retain(|e| !(e.topic == topic && e.value == value));
        n != self.entries.len()
    }

    /// "ลืมเรื่องกุ้ง": drop every line whose topic or value contains the word. Returns how many went.
    pub fn forget(&mut self, word: &str) -> usize {
        let w = word.trim().to_lowercase();
        if w.is_empty() {
            return 0;
        }
        let n = self.entries.len();
        self.entries.retain(|e| !e.topic.to_lowercase().contains(&w) && !e.value.to_lowercase().contains(&w));
        n - self.entries.len()
    }
}

// ---------------------------------------------------------------------------------------------------- habit

/// Time of day, as habit.txt names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Morning,
    Afternoon,
    Evening,
    Night,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Morning, Slot::Afternoon, Slot::Evening, Slot::Night];

    /// เช้า 05–11, บ่าย 11–17, เย็น 17–22, ดึก 22–05 (local hour 0..=23)
    pub fn from_hour(h: u8) -> Self {
        match h {
            5..=10 => Slot::Morning,
            11..=16 => Slot::Afternoon,
            17..=21 => Slot::Evening,
            _ => Slot::Night,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Slot::Morning => "เช้า",
            Slot::Afternoon => "บ่าย",
            Slot::Evening => "เย็น",
            Slot::Night => "ดึก",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Slot::ALL.into_iter().find(|x| x.name() == s)
    }
}

/// Features habit.txt counts.
pub const FEATURES: &[&str] = &["ask", "dict", "tts", "timer", "remind", "note", "translate", "screen"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HabitEntry {
    pub slot: Slot,
    pub feature: &'static str,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Habit {
    pub entries: Vec<HabitEntry>,
}

impl Habit {
    pub const MAX: usize = 24;

    pub fn parse(text: &str) -> Self {
        let mut h = Habit::default();
        for l in body(text) {
            let mut f = l.split_whitespace();
            let (Some(slot), Some(feature), Some(count)) =
                (f.next().and_then(Slot::parse), f.next(), f.next().and_then(|c| c.parse().ok()))
            else {
                continue;
            };
            let Some(feature) = FEATURES.iter().copied().find(|x| *x == feature) else {
                continue;
            };
            if h.entries.iter().all(|e| (e.slot, e.feature) != (slot, feature)) && h.entries.len() < Self::MAX {
                h.entries.push(HabitEntry { slot, feature, count });
            }
        }
        h
    }

    pub fn render(&self, maintained: Month) -> String {
        render("habit", maintained, self.entries.iter().map(|e| format!("{} {} {}", e.slot.name(), e.feature, e.count)))
    }

    /// Count one use. Unknown features are ignored.
    pub fn used(&mut self, feature: &str, hour: u8) {
        let slot = Slot::from_hour(hour);
        let Some(feature) = FEATURES.iter().copied().find(|x| *x == feature) else {
            return;
        };
        match self.entries.iter_mut().find(|e| e.slot == slot && e.feature == feature) {
            Some(e) => e.count = e.count.saturating_add(1),
            None => self.entries.push(HabitEntry { slot, feature, count: 1 }),
        }
        while self.entries.len() > Self::MAX {
            let (i, _) = self.entries.iter().enumerate().min_by_key(|(_, e)| e.count).unwrap();
            self.entries.remove(i);
        }
    }

    /// The Dial's order for this hour: most used first, the rest in `default` order.
    pub fn order<'a>(&self, hour: u8, default: &[&'a str]) -> Vec<&'a str> {
        let slot = Slot::from_hour(hour);
        let count = |f: &str| self.entries.iter().find(|e| e.slot == slot && e.feature == f).map_or(0, |e| e.count);
        let mut v = default.to_vec();
        v.sort_by_key(|f| std::cmp::Reverse(count(f)));
        v
    }

    /// Monthly: halve every count, drop zeros.
    pub fn fade(&mut self, months: u32) {
        for _ in 0..months.min(8) {
            for e in &mut self.entries {
                e.count /= 2;
            }
        }
        self.entries.retain(|e| e.count > 0);
    }
}

// ---------------------------------------------------------------------------------------------------- words

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Th,
    En,
}

impl Lang {
    /// Thai if the word has any Thai letter.
    pub fn of(word: &str) -> Self {
        if word.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c)) { Lang::Th } else { Lang::En }
    }
    fn code(self) -> &'static str {
        match self {
            Lang::Th => "th",
            Lang::En => "en",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordEntry {
    pub word: String,
    pub lang: Lang,
    pub count: u32,
    pub last: Month,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub entries: Vec<WordEntry>,
}

impl Words {
    pub const MAX: usize = 200;
    pub const FORGET_SINGLE_AFTER: i32 = 6;

    pub fn parse(text: &str) -> Self {
        let entries = body(text)
            .filter_map(|l| {
                let mut f = l.split_whitespace();
                let word = keyword::normalize(f.next()?)?;
                let lang = match f.next()? {
                    "th" => Lang::Th,
                    "en" => Lang::En,
                    _ => return None,
                };
                Some(WordEntry { word, lang, count: f.next()?.parse().ok()?, last: Month::parse_yymm(f.next()?)? })
            })
            .take(Self::MAX)
            .collect();
        Words { entries }
    }

    pub fn render(&self, maintained: Month) -> String {
        render(
            "words",
            maintained,
            self.entries.iter().map(|e| format!("{} {} {} {}", e.word, e.lang.code(), e.count, e.last)),
        )
    }

    /// Count a dictionary lookup.
    pub fn looked_up(&mut self, word: &str, today: Date) -> Result<(), Refusal> {
        let w = keyword::accept(word, Origin::Learned).or_else(|r| match r {
            // a word like "religion" is fine to look up and review; only contact details are refused here
            Refusal::Sensitive => keyword::normalize(word).ok_or(Refusal::Empty),
            r => Err(r),
        })?;
        match self.entries.iter_mut().find(|e| e.word == w) {
            Some(e) => {
                e.count = e.count.saturating_add(1);
                e.last = e.last.max(today.month());
            }
            None => self.entries.push(WordEntry { lang: Lang::of(&w), word: w, count: 1, last: today.month() }),
        }
        while self.entries.len() > Self::MAX {
            let (i, _) = self.entries.iter().enumerate().min_by_key(|(_, e)| (e.count, e.last)).unwrap();
            self.entries.remove(i);
        }
        Ok(())
    }

    /// Monthly: words looked up once and not since, for more than 6 months, go.
    pub fn fade(&mut self, now: Month) {
        self.entries.retain(|e| e.count > 1 || e.last.months_until(now) <= Self::FORGET_SINGLE_AFTER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        Date::parse_yymmdd(s).unwrap()
    }
    fn m(s: &str) -> Month {
        Month::parse_yymm(s).unwrap()
    }

    #[test]
    fn fav_round_trip_and_lenient() {
        let text =
            "# fav v1 2612\nหนังสือ ++ 261204\nbad line\nกาแฟ + 261120\nค้างคาว - 261015\nหนังสือ + 261101\nx ++++ 261101\n";
        let f = Fav::parse(text);
        assert_eq!(f.entries.len(), 3, "bad lines and the duplicate are dropped");
        assert_eq!(header(text, "fav"), Some(m("2612")));
        assert_eq!(f.render(m("2612")), "# fav v1 2612\nหนังสือ ++ 261204\nกาแฟ + 261120\nค้างคาว - 261015\n");
    }

    #[test]
    fn fav_rules() {
        let mut f = Fav::default();
        f.observe("หนังสือ", Signal::Seen, d("261201")).unwrap();
        assert_eq!(f.get("หนังสือ").unwrap().level, 1);
        f.observe("หนังสือ", Signal::Seen, d("261201")).unwrap();
        assert_eq!(f.get("หนังสือ").unwrap().level, 1, "same day doesn't count again");
        f.observe("หนังสือ", Signal::Seen, d("261202")).unwrap();
        f.observe("หนังสือ", Signal::Seen, d("261203")).unwrap();
        f.observe("หนังสือ", Signal::Seen, d("261204")).unwrap();
        assert_eq!(f.get("หนังสือ").unwrap().level, 3, "capped at +++");

        f.observe("Bats", Signal::Dislike, d("261204")).unwrap();
        assert_eq!(f.get("bats").unwrap().level, -1);
        f.observe("bats", Signal::Seen, d("261205")).unwrap();
        assert_eq!(f.get("bats").unwrap().level, -1, "seen doesn't turn a dislike around");

        f.observe("กาแฟ", Signal::Like, d("261204")).unwrap();
        assert_eq!(f.get("กาแฟ").unwrap().level, 2);
        f.observe("กาแฟ", Signal::Dislike, d("261204")).unwrap();
        assert_eq!(f.get("กาแฟ").unwrap().level, -1, "a dislike of something liked flips it");

        assert_eq!(f.observe("me@x.com", Signal::Like, d("261204")), Err(Refusal::Email));
        assert_eq!(f.observe("มะเร็ง", Signal::Seen, d("261204")), Err(Refusal::Sensitive));
    }

    #[test]
    fn fav_fades_and_caps() {
        let mut f = Fav::parse("# fav v1 2609\nเก่า +++ 260801\nใหม่ + 261201\nลบ - 260701\n");
        f.fade(m("2612"), 1);
        assert_eq!(f.get("เก่า").unwrap().level, 2);
        assert_eq!(f.get("ใหม่").unwrap().level, 1, "seen this month");
        assert!(f.get("ลบ").is_none(), "- fades to 0 and goes");

        let mut f = Fav::default();
        for i in 0..70 {
            f.observe(&format!("t{i}"), if i < 5 { Signal::Like } else { Signal::Seen }, d("261204")).unwrap();
        }
        assert_eq!(f.entries.len(), Fav::MAX);
        assert!(f.get("t0").is_some(), "the strong ones stay");
    }

    #[test]
    fn note_remember_forget() {
        let mut n = Note::default();
        n.remember("แพ้ กุ้ง").unwrap();
        n.remember("ตื่น 06:00").unwrap();
        n.remember("ตื่น 07:00").unwrap();
        assert_eq!(n.render(m("2612")), "# note v1 2612\nแพ้ กุ้ง\nตื่น 07:00\n");
        assert_eq!(n.remember("เบอร์แม่ 0812345678"), Err(NoteError::Refused(Refusal::LongNumber)));
        assert_eq!(n.forget("กุ้ง"), 1);
        assert_eq!(n.entries.len(), 1);
        for i in 0..40 {
            let _ = n.remember(&format!("k{i} v"));
        }
        assert_eq!(n.remember("ใหม่ ค่า"), Err(NoteError::Full));
    }

    #[test]
    fn note_learn_lists_and_single_values() {
        let mut n = Note::default();
        assert_eq!(n.learn("แพ้", "กุ้ง", true), Ok(true));
        assert_eq!(n.learn("แพ้", "ปู", true), Ok(true));
        assert_eq!(n.learn("แพ้", "กุ้ง", true), Ok(false), "already there");
        assert_eq!(n.learn("ตื่น", "06:30", false), Ok(true));
        assert_eq!(n.learn("ตื่น", "07:00", false), Ok(true));
        assert_eq!(n.learn("วันเกิด_แม่", "12 aug", false), Ok(true));
        assert_eq!(n.all("แพ้"), ["กุ้ง", "ปู"]);
        assert_eq!(n.get("ตื่น"), Some("07:00"));
        assert_eq!(n.get("วันเกิด_แม่"), Some("12 aug"));
        assert_eq!(n.render(m("2612")), "# note v1 2612\nแพ้ กุ้ง\nแพ้ ปู\nตื่น 07:00\nวันเกิด_แม่ 12 aug\n");
        assert!(n.unlearn("แพ้", "ปู"));
        assert_eq!(n.all("แพ้"), ["กุ้ง"]);
        assert_eq!(n.learn("เบอร์", "0812345678", false), Err(NoteError::Refused(Refusal::LongNumber)));
    }

    #[test]
    fn habit_counts_orders_fades() {
        let mut h = Habit::parse("# habit v1 2612\nเช้า dict 14\nดึก ask 9\nบ่าย tts 3\nเช้า nope 4\n");
        assert_eq!(h.entries.len(), 3);
        h.used("timer", 8);
        h.used("timer", 9);
        let order = h.order(7, &["ask", "dict", "tts", "timer", "note"]);
        assert_eq!(order, ["dict", "timer", "ask", "tts", "note"]);
        h.fade(1);
        assert_eq!(h.render(m("2612")), "# habit v1 2612\nเช้า dict 7\nดึก ask 4\nบ่าย tts 1\nเช้า timer 1\n");
    }

    #[test]
    fn words_count_and_forget() {
        let mut w = Words::parse("# words v1 2612\nserendipity en 3 2612\nถนอม th 1 2605\n");
        w.looked_up("Serendipity", d("261204")).unwrap();
        w.looked_up("religion", d("261204")).unwrap();
        assert_eq!(w.entries[0].count, 4);
        assert_eq!(w.entries[2].lang, Lang::En);
        w.fade(m("2612"));
        assert!(w.entries.iter().all(|e| e.word != "ถนอม"), "looked up once, 7 months ago");
    }
}

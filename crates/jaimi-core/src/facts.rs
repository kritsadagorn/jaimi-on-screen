//! What the user tells Jaimi about themselves in passing ("แพ้กุ้ง", "call me Sam", "วันเกิดแม่ 12 สิงหา",
//! "I don't eat pork", "ปกติตื่นหกโมงครึ่ง", "ฉันชอบส้มตำ"), and questions about it ("แพ้อะไร",
//! "when is mom's birthday?").
//!
//! The people in the user's life count too: "แฟนผมชื่อขนุน", "แม่แพ้กุ้ง", "my mom's birthday is 12 August". Once a
//! name is known, it means that person: "ขนุนแพ้ปู" is the partner's allergy, not a fruit's.
//!
//! Only plain statements in a fixed set of phrasings are picked up: a story ("ทีมฉันแพ้", "เมื่อวานแม่ไปตลาด") or a
//! question is left alone. What is found becomes a line in the memory files (jaimi-memory); the app tells the user,
//! with a way to take it back.

use crate::intent::{clean, clock_at, number};
use crate::schedule::{Now, days_from_civil};

/// The note.txt topics the rest of Jaimi knows how to use. Thai, like the rest of the memory files (MASTER.md).
pub mod topic {
    /// What to call the user: `เรียกฉันว่า แซม`.
    pub const NAME: &str = "เรียกฉันว่า";
    /// One line per thing: `แพ้ กุ้ง`.
    pub const ALLERGY: &str = "แพ้";
    /// One line per thing: `ไม่กิน หมู`.
    pub const AVOID: &str = "ไม่กิน";
    /// `วันเกิด 12 aug`; someone else's: `วันเกิด_แม่ 12 aug`.
    pub const BIRTHDAY: &str = "วันเกิด";
    /// `วันครบรอบ 3 mar`, `วันครบรอบ_แต่งงาน 3 mar`.
    pub const ANNIVERSARY: &str = "วันครบรอบ";
    /// `ตื่น 06:30`.
    pub const WAKE: &str = "ตื่น";
    /// The service charge usually added when splitting a bill: `ค่าบริการ 10%`.
    pub const SERVICE: &str = "ค่าบริการ";

    /// Someone's name: `ชื่อ_แฟน ขนุน`, `ชื่อ_แมว ส้ม` (the relation is one of [`super::RELATIONS`]).
    pub const NAME_OF: &str = "ชื่อ";
    /// What someone else likes or doesn't: `ชอบ_แฟน กุหลาบ`, `ไม่ชอบ_แม่ ทุเรียน`.
    pub const LIKES: &str = "ชอบ";
    pub const DISLIKES: &str = "ไม่ชอบ";
    /// The user's work: `อาชีพ โปรแกรมเมอร์`.
    pub const JOB: &str = "อาชีพ";
    /// Where the user lives (a city or a province, nothing finer): `อยู่ที่ เชียงใหม่`.
    pub const HOME: &str = "อยู่ที่";
    /// The user made Jaimi: `ผู้สร้างไจ๋มิ ฉันเอง`.
    pub const MAKER: &str = "ผู้สร้างไจ๋มิ";
    /// `MAKER`'s one value.
    pub const ME: &str = "ฉันเอง";

    /// Topics that hold several lines (one thing each); the others hold one value.
    pub fn is_list(topic: &str) -> bool {
        if topic == ALLERGY || topic == AVOID {
            return true;
        }
        if let Some(rel) = name_of(topic) {
            return super::relation_by_id(rel).is_some_and(|r| r.many);
        }
        of_person(topic).is_some_and(|(base, _)| base != BIRTHDAY)
    }

    /// `ชื่อ_แฟน` -> `Some("แฟน")`.
    pub fn name_of(topic: &str) -> Option<&str> {
        topic.strip_prefix(NAME_OF)?.strip_prefix('_')
    }

    /// Someone else's fact: `แพ้_แม่` -> `Some(("แพ้", "แม่"))`, `วันเกิด_แฟน` -> `Some(("วันเกิด", "แฟน"))`.
    pub fn of_person(topic: &str) -> Option<(&'static str, &str)> {
        // longest first: ไม่ชอบ before ชอบ
        [DISLIKES, AVOID, ALLERGY, LIKES, BIRTHDAY]
            .into_iter()
            .find_map(|b| Some((b, topic.strip_prefix(b)?.strip_prefix('_')?)))
    }

    /// `วันเกิด_แม่` -> `Some("แม่")`, `วันเกิด` -> `Some("")`, anything else `None`.
    pub fn birthday_of(topic: &str) -> Option<&str> {
        let rest = topic.strip_prefix(BIRTHDAY)?;
        if rest.is_empty() { Some("") } else { rest.strip_prefix('_') }
    }
}

/// A person in the user's life, by how they are related.
#[derive(Debug)]
pub struct Relation {
    /// How it is kept in note.txt (Thai): `แฟน`.
    pub id: &'static str,
    /// In English, after "your": `partner`.
    pub en: &'static str,
    th: &'static [&'static str],
    english: &'static [&'static str],
    /// More than one is usual (children, pets): each has a name line, and facts about one go by their name.
    pub many: bool,
}

/// The relations Jaimi knows, longest words first within each.
pub const RELATIONS: &[Relation] = &[
    Relation {
        id: "แฟน",
        en: "partner",
        th: &["แฟน", "ที่รัก"],
        english: &["girlfriend", "boyfriend", "partner", "fiancee", "fiance"],
        many: false,
    },
    Relation {
        id: "ภรรยา", en: "wife", th: &["ภรรยา", "ภริยา", "เมีย"], english: &["wife"], many: false
    },
    Relation {
        id: "สามี", en: "husband", th: &["สามี", "ผัว"], english: &["husband"], many: false
    },
    Relation {
        id: "แม่",
        en: "mom",
        th: &["คุณแม่", "หม่าม้า", "มาม้า", "แม่"],
        english: &["mother", "mommy", "mom", "mum", "mama"],
        many: false,
    },
    Relation {
        id: "พ่อ",
        en: "dad",
        th: &["คุณพ่อ", "ปะป๊า", "ป๊า", "พ่อ"],
        english: &["father", "daddy", "dad", "papa"],
        many: false,
    },
    Relation {
        id: "ลูก",
        en: "child",
        th: &["ลูกชาย", "ลูกสาว", "ลูก"],
        english: &["daughter", "son", "kid", "child"],
        many: true,
    },
    Relation {
        id: "พี่น้อง",
        en: "sibling",
        th: &["พี่ชาย", "พี่สาว", "น้องชาย", "น้องสาว"],
        english: &["brother", "sister", "sibling"],
        many: true,
    },
    Relation {
        id: "เพื่อนสนิท", en: "best friend", th: &["เพื่อนสนิท"], english: &["best friend", "bestie"], many: true
    },
    Relation {
        id: "หัวหน้า", en: "boss", th: &["หัวหน้า", "เจ้านาย", "บอส"], english: &["boss", "manager"], many: false
    },
    Relation {
        id: "ยาย",
        en: "grandma",
        th: &["คุณยาย", "คุณย่า", "ยาย", "ย่า"],
        english: &["grandmother", "grandma"],
        many: false,
    },
    Relation {
        id: "ตา",
        en: "grandpa",
        th: &["คุณตา", "คุณปู่", "ปู่", "ตา"],
        english: &["grandfather", "grandpa"],
        many: false,
    },
    Relation {
        id: "หมา", en: "dog", th: &["น้องหมา", "สุนัข", "หมา"], english: &["puppy", "dog"], many: true
    },
    Relation {
        id: "แมว", en: "cat", th: &["น้องแมว", "แมว"], english: &["kitten", "cat"], many: true
    },
];

/// The relation a word names, in either language: `คุณแม่`, `mom` and `แม่` are all `แม่`.
pub fn relation(word: &str) -> Option<&'static Relation> {
    let w = word.trim().to_lowercase();
    RELATIONS.iter().find(|r| r.id == w || r.th.contains(&w.as_str()) || r.english.contains(&w.as_str()))
}

pub fn relation_by_id(id: &str) -> Option<&'static Relation> {
    RELATIONS.iter().find(|r| r.id == id)
}

/// Someone Jaimi knows by name (from note.txt's `ชื่อ_` lines).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// The relation's id: `แฟน`.
    pub rel: String,
    pub name: String,
}

impl Person {
    /// How facts about them are kept: `แพ้_แฟน` for the one partner, `แพ้_ส้ม` for one of the cats.
    pub fn key(&self) -> String {
        if relation_by_id(&self.rel).is_some_and(|r| r.many) { self.name.clone() } else { self.rel.clone() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// A note.txt line: a topic (mostly one of [`topic`]) and its value.
    Fact { topic: String, value: String },
    /// Something the user likes, for fav.txt.
    Like(String),
    /// Something the user doesn't like.
    Dislike(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    pub said: Vec<Said>,
    /// The message was only that: nothing is left for the tools or the AI to answer.
    pub only: bool,
}

/// What `input` says about the user.
pub fn hear(input: &str) -> Heard {
    hear_knowing(input, false, &[])
}

/// The same, for what the user asked Jaimi to remember ("remember the service charge is 10%"): a few things are
/// taken without the words that otherwise show they are about the user ("usually").
pub fn hear_told(input: &str) -> Heard {
    hear_knowing(input, true, &[])
}

/// With the people Jaimi already knows by name, so "ขนุนแพ้ปู" is about them.
pub fn hear_knowing(input: &str, told: bool, people: &[Person]) -> Heard {
    let t = clean(&input.replace(['’', '‘'], "'"));
    let mut f = Found { people: people.to_vec(), ..Found::default() };
    service(&t, told, &mut f);
    names_of_people(&t, &mut f);
    name(&t, &mut f);
    dates(&t, &mut f);
    wake(&t, &mut f);
    work_and_home(&t, &mut f);
    made_jaimi(&t, &mut f);
    avoid(&t, &mut f);
    allergy(&t, &mut f);
    likes(&t, &mut f);
    // "แฟนผมชื่อขนุน น่ารักมาก": the rest is only a remark, nothing to answer (and nothing for the AI to praise)
    let only = !f.said.is_empty() && remark(&leftover(&t, &f.spans));
    // "วันเกิดคุณแม่", "mom's birthday", "ขนุน's birthday": one way to write each person
    let mut said: Vec<Said> = vec![];
    for s in f.said {
        let s = match s {
            Said::Fact { topic, value } => match topic::of_person(&topic) {
                Some((base, who)) => Said::Fact { topic: format!("{base}_{}", person_key(who, &f.people)), value },
                None => Said::Fact { topic, value },
            },
            s => s,
        };
        if !said.contains(&s) {
            said.push(s);
        }
    }
    Heard { said, only }
}

/// How someone is kept in a topic: their relation's id (`mom`, `คุณแม่` -> `แม่`), a known name as that person
/// (see [`Person::key`]), else the word as said.
fn person_key(who: &str, people: &[Person]) -> String {
    if let Some(r) = relation(who) {
        return r.id.to_string();
    }
    let w = who.to_lowercase();
    match people.iter().find(|p| p.name.to_lowercase() == w) {
        Some(p) => p.key(),
        None => who.to_string(),
    }
}

#[derive(Default)]
struct Found {
    said: Vec<Said>,
    spans: Vec<(usize, usize)>,
    people: Vec<Person>,
}

impl Found {
    fn free(&self, (a, b): (usize, usize)) -> bool {
        self.spans.iter().all(|&(x, y)| b <= x || a >= y)
    }

    fn fact(&mut self, topic: &str, value: String, span: (usize, usize)) {
        self.add(Said::Fact { topic: topic.to_string(), value }, span);
    }

    fn add(&mut self, said: Said, span: (usize, usize)) {
        if !self.said.contains(&said) {
            self.said.push(said);
        }
        self.spans.push(span);
    }
}

// ------------------------------------------------------------------------------------------------ words

/// Where `phrase` first appears in `t`, starting a word if it is English. `from` is where to start looking.
fn find(t: &str, phrase: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(i) = t.get(at..)?.find(phrase) {
        let i = at + i;
        let starts = !phrase.starts_with(|c: char| c.is_ascii_alphabetic())
            || t[..i].chars().next_back().is_none_or(|c| !c.is_ascii_alphanumeric() && c != '\'');
        if starts {
            return Some(i);
        }
        at = i + phrase.len();
    }
    None
}

/// Every place `phrase` appears (see [`find`]).
fn find_all(t: &str, phrase: &str) -> Vec<usize> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(i) = find(t, phrase, at) {
        out.push(i);
        at = i + phrase.len();
    }
    out
}

const PARTICLES: &[&str] = &["นะครับ", "นะคะ", "ครับ", "ค่ะ", "คะ", "จ้า", "จ้ะ", "ค่า", "เด้อ", "น้า", "นะ", "น่ะ", "จ๊ะ", "ๆ"];

/// The first word of `s`: letters up to a space or punctuation, Thai particles off its end.
fn first_word(s: &str) -> &str {
    let end = s.find(|c: char| c.is_whitespace() || ",.!?;:()\"".contains(c)).unwrap_or(s.len());
    trim_particles(&s[..end])
}

fn trim_particles(mut w: &str) -> &str {
    loop {
        let before = w.len();
        for p in PARTICLES {
            if w.len() > p.len() {
                w = w.strip_suffix(p).unwrap_or(w);
            }
        }
        if w.len() == before {
            return w;
        }
    }
}

fn is_thai(s: &str) -> bool {
    s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

/// Asking, not telling.
const QUESTION: &[&str] =
    &["อะไร", "ไหม", "มั้ย", "หรือเปล่า", "รึเปล่า", "ป่ะ", "เหรอ", "หรอ", "ใคร", "ไร", "เท่าไหร่", "what", "who", "?"];

fn asks(s: &str) -> bool {
    QUESTION.iter().any(|q| if q.is_ascii() { s.split_whitespace().any(|w| w == *q) } else { s.contains(q) })
}

/// Nothing to answer: empty, or a short remark that neither asks nor wants something done ("น่ารักมาก",
/// "จำไว้ด้วย"). "แพ้กุ้ง กินอะไรดี" and "แพ้กุ้ง ช่วยแนะนำร้านหน่อย" still need an answer.
fn remark(rest: &str) -> bool {
    const WANTS: &[&str] = &[
        "ช่วย",
        "หน่อย",
        "แนะนำ",
        "ไหน",
        "ยังไง",
        "อย่างไร",
        "ทำไม",
        "เมื่อไหร่",
        "กี่",
        "ควร",
        "บอก",
        "ขอ",
        "หา",
        "how",
        "why",
        "when",
        "where",
        "which",
        "should",
        "can",
        "could",
        "would",
        "please",
        "recommend",
        "suggest",
        "tell",
        "help",
        "give",
        "find",
    ];
    rest.is_empty()
        || (rest.chars().count() <= 24
            && !asks(rest)
            && !WANTS
                .iter()
                .any(|w| if w.is_ascii() { rest.split_whitespace().any(|x| x == *w) } else { rest.contains(w) }))
}

/// A yes-or-no question right after a statement: "แพ้กุ้งไหม", "กินหมูเหรอ".
fn yes_no(rest: &str) -> bool {
    let r = rest.trim_start();
    ["ไหม", "มั้ย", "หรือเปล่า", "รึเปล่า", "หรือไม่", "ป่ะ", "ปะ", "เหรอ", "หรอ", "มะ", "?"].iter().any(|q| r.starts_with(q))
}

const SELF_TH: &[&str] = &["ดิฉัน", "ฉัน", "ผม", "หนู", "เรา"];

/// Who a statement is about.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Who {
    Me,
    /// Someone the user knows, as their facts are kept: a relation's id (`แม่`) or a known name (see
    /// [`Person::key`]).
    Other(String),
}

const LITTLE_TH: &[&str] =
    &["ปกติ", "แต่", "ส่วน", "คือ", "จริงๆ", "แล้ว", "ก็", "อ้อ", "อ๋อ", "เออ", "บอกไว้", "เป็นคน", "จะ", "ตัว", "เอง"];

/// `w` with `words` taken off its start (and its end, with `both`) until none is left there.
fn strip_words<'a>(mut w: &'a str, words: &[&str], both: bool) -> &'a str {
    loop {
        let before = w.len();
        for x in words {
            w = w.strip_prefix(x).unwrap_or(w);
            if both {
                w = w.strip_suffix(x).unwrap_or(w);
            }
        }
        w = trim_particles(w);
        if w.len() == before || w.is_empty() {
            return w;
        }
    }
}

/// Thai has no spaces between words, so what runs up to `i` (since the last space) says who a statement is about:
/// nothing, or only "ฉัน", "ปกติ", "แต่", is the user; "แม่", "แฟนผม", a known name is that person; "ทีมฉัน" is
/// nobody Jaimi keeps anything about.
fn who_at(t: &str, i: usize, people: &[Person]) -> Option<Who> {
    let run = t[..i].rsplit(' ').next().unwrap_or("");
    let all: Vec<&str> = LITTLE_TH.iter().chain(SELF_TH).copied().collect();
    if strip_words(run, &all, true).is_empty() {
        return Some(Who::Me);
    }
    // "แม่ผม", "แฟนของฉัน", "ปกติแม่"
    let mut w = strip_words(run, LITTLE_TH, true);
    for s in SELF_TH {
        w = w.strip_suffix(s).unwrap_or(w);
    }
    w = w.strip_suffix("ของ").unwrap_or(w);
    if let Some(r) = relation(w) {
        return Some(Who::Other(r.id.to_string()));
    }
    people.iter().find(|p| p.name == w).map(|p| Who::Other(p.key()))
}

fn about_me(t: &str, i: usize) -> bool {
    who_at(t, i, &[]) == Some(Who::Me)
}

/// English: who comes before "is allergic to", "doesn't eat", "likes": `Me` for "i", "i'm"; `Other` for "my mom",
/// "my best friend", a known name.
fn who_en(before: &str, people: &[Person]) -> Option<Who> {
    let mut b = before.trim().trim_end_matches(',');
    for tail in [" also", " too", " really", " is", " are", " was", "'s"] {
        b = b.strip_suffix(tail).unwrap_or(b);
    }
    let words: Vec<&str> = b.split_whitespace().collect();
    match words.last() {
        None => return Some(Who::Me),
        Some(&("i" | "i'm" | "im" | "i've")) => return Some(Who::Me),
        _ => {}
    }
    // "my best friend", "my mom"
    for n in [2, 1] {
        if words.len() > n
            && words[words.len() - n - 1] == "my"
            && let Some(r) = relation(&words[words.len() - n..].join(" "))
        {
            return Some(Who::Other(r.id.to_string()));
        }
    }
    let last = *words.last()?;
    (words.len() == 1).then(|| people.iter().find(|p| p.name.to_lowercase() == last).map(|p| Who::Other(p.key())))?
}

/// A topic for the user, or for someone else (`แพ้_แม่`).
fn topic_for(base: &str, who: &Who) -> String {
    match who {
        Who::Me => base.to_string(),
        Who::Other(key) => format!("{base}_{key}"),
    }
}

/// Where the English clause holding `i` starts (after the last . ! ? , or "and", "but", "so").
fn clause_start(t: &str, i: usize) -> usize {
    let b = &t[..i];
    let mut start = b.rfind(['.', '!', '?', ';', ',']).map_or(0, |k| k + 1);
    for joint in [" and ", " but ", " so "] {
        if let Some(k) = b.rfind(joint) {
            start = start.max(k + joint.len());
        }
    }
    start
}

/// The start of the Thai run (since the last space) that holds `i`.
fn run_start(t: &str, i: usize) -> usize {
    t[..i].rfind(' ').map_or(0, |k| k + 1)
}

// ------------------------------------------------------------------------------------------------ food

/// Foods and other things people are allergic to: Thai and English names (both lead to the same English id),
/// longest first so `ถั่วลิสง` wins over `ถั่ว`. `true` = something to eat.
const VOCAB: &[(&str, &str, bool)] = &[
    ("อาหารทะเล", "seafood", true),
    ("เนื้อสัตว์", "meat", true),
    ("เกสรดอกไม้", "pollen", false),
    ("ละอองเกสร", "pollen", false),
    ("ถั่วลิสง", "peanuts", true),
    ("ถั่วเหลือง", "soy", true),
    ("แป้งสาลี", "wheat", true),
    ("เครื่องใน", "offal", true),
    ("เนื้อวัว", "beef", true),
    ("เนื้อหมู", "pork", true),
    ("อาหารเผ็ด", "spicy food", true),
    ("กลูเตน", "gluten", true),
    ("ผักชี", "coriander", true),
    ("นมวัว", "milk", true),
    ("ขนแมว", "cats", false),
    ("ขนหมา", "dogs", false),
    ("หมึก", "squid", true),
    ("เผ็ด", "spicy food", true),
    ("กุ้ง", "shrimp", true),
    ("หอย", "shellfish", true),
    ("ปลา", "fish", true),
    ("หมู", "pork", true),
    ("วัว", "beef", true),
    ("เนื้อ", "beef", true),
    ("ไก่", "chicken", true),
    ("เป็ด", "duck", true),
    ("ถั่ว", "nuts", true),
    ("ไข่", "eggs", true),
    ("นม", "milk", true),
    ("ฝุ่น", "dust", false),
    ("แมว", "cats", false),
    ("หมา", "dogs", false),
    ("งา", "sesame", true),
    ("ปู", "crab", true),
];

/// English words for the same ids.
const ENGLISH: &[(&str, &str)] = &[
    ("shrimps", "shrimp"),
    ("shrimp", "shrimp"),
    ("prawns", "shrimp"),
    ("prawn", "shrimp"),
    ("crabs", "crab"),
    ("crab", "crab"),
    ("squid", "squid"),
    ("shellfish", "shellfish"),
    ("oysters", "shellfish"),
    ("clams", "shellfish"),
    ("mussels", "shellfish"),
    ("seafood", "seafood"),
    ("fish", "fish"),
    ("pork", "pork"),
    ("beef", "beef"),
    ("chicken", "chicken"),
    ("duck", "duck"),
    ("meat", "meat"),
    ("eggs", "eggs"),
    ("egg", "eggs"),
    ("dairy", "milk"),
    ("milk", "milk"),
    ("lactose", "milk"),
    ("peanuts", "peanuts"),
    ("peanut", "peanuts"),
    ("tree nuts", "nuts"),
    ("nuts", "nuts"),
    ("nut", "nuts"),
    ("soy", "soy"),
    ("soya", "soy"),
    ("wheat", "wheat"),
    ("gluten", "gluten"),
    ("sesame", "sesame"),
    ("coriander", "coriander"),
    ("cilantro", "coriander"),
    ("spicy food", "spicy food"),
    ("spicy", "spicy food"),
    ("chili", "spicy food"),
    ("chilli", "spicy food"),
    ("offal", "offal"),
    ("dust", "dust"),
    ("pollen", "pollen"),
    ("cats", "cats"),
    ("cat", "cats"),
    ("dogs", "dogs"),
    ("dog", "dogs"),
];

/// How each id is shown: (id, English, Thai).
const NAMES: &[(&str, &str, &str)] = &[
    ("seafood", "seafood", "อาหารทะเล"),
    ("meat", "meat", "เนื้อสัตว์"),
    ("pollen", "pollen", "เกสรดอกไม้"),
    ("peanuts", "peanuts", "ถั่วลิสง"),
    ("soy", "soy", "ถั่วเหลือง"),
    ("wheat", "wheat", "แป้งสาลี"),
    ("offal", "offal", "เครื่องใน"),
    ("beef", "beef", "เนื้อวัว"),
    ("pork", "pork", "หมู"),
    ("spicy food", "spicy food", "อาหารเผ็ด"),
    ("gluten", "gluten", "กลูเตน"),
    ("coriander", "coriander", "ผักชี"),
    ("milk", "milk", "นม"),
    ("cats", "cats", "แมว"),
    ("dogs", "dogs", "หมา"),
    ("squid", "squid", "หมึก"),
    ("shrimp", "shrimp", "กุ้ง"),
    ("shellfish", "shellfish", "หอย"),
    ("fish", "fish", "ปลา"),
    ("chicken", "chicken", "ไก่"),
    ("duck", "duck", "เป็ด"),
    ("nuts", "nuts", "ถั่ว"),
    ("eggs", "eggs", "ไข่"),
    ("dust", "dust", "ฝุ่น"),
    ("sesame", "sesame", "งา"),
    ("crab", "crab", "ปู"),
];

/// The English id of a food or allergen, in either language: `กุ้ง` and `prawns` are both `shrimp`.
pub fn canonical(word: &str) -> Option<&'static str> {
    let w = word.trim().to_lowercase().replace('_', " ");
    VOCAB
        .iter()
        .find(|(th, ..)| *th == w)
        .map(|(_, id, _)| *id)
        .or_else(|| ENGLISH.iter().find(|(en, _)| *en == w).map(|(_, id)| *id))
}

/// A remembered food or allergen in the interface's language (`thai`); anything unknown as it was written.
pub fn food_name(word: &str, thai: bool) -> String {
    match canonical(word).and_then(|id| NAMES.iter().find(|(i, ..)| *i == id)) {
        Some((_, en, th)) => if thai { th } else { en }.to_string(),
        None => word.replace('_', " "),
    }
}

/// The Thai food or allergen word at the start of `s`.
fn thai_food(s: &str, food_only: bool) -> Option<(&'static str, usize)> {
    VOCAB.iter().find(|(th, _, food)| s.starts_with(th) && (*food || !food_only)).map(|(th, ..)| (*th, th.len()))
}

/// How a thing is kept: in the language the user wrote it in, the usual name for known foods.
fn kept(word: &str) -> String {
    let thai = is_thai(word);
    match canonical(word) {
        Some(_) => food_name(word, thai),
        None => word.to_string(),
    }
}

/// English list after a phrase: `shrimp, crab and peanuts so what can I cook` -> the three, and where the list
/// ended.
fn items_en(rest: &str, words: usize) -> (Vec<String>, usize) {
    let mut end = rest.find(['.', '!', '?', ';', '\n']).unwrap_or(rest.len());
    for stop in [
        " but ",
        " so ",
        " what",
        " which",
        " can ",
        " could ",
        " please",
        " recommend",
        " suggest",
        " help",
        " for ",
        " because",
        " though",
        " anymore",
        " any more",
        " at all",
    ] {
        if let Some(i) = rest[..end].find(stop)
            && i > 0
        {
            end = i;
        }
    }
    let mut out = vec![];
    for part in rest[..end].split([',', '&', '/']).flat_map(|p| p.split(" and ")).flat_map(|p| p.split(" or ")) {
        let mut p = part.trim();
        for lead in ["a ", "an ", "the ", "any ", "some ", "eating ", "to ", "and ", "or "] {
            p = p.strip_prefix(lead).unwrap_or(p);
        }
        let item = p.split_whitespace().take(words).collect::<Vec<_>>().join(" ");
        let item = trim_particles(&item).to_string();
        if item.is_empty()
            || ["it", "that", "this", "them", "you", "anything", "much", "well", "there", "him", "her", "me"]
                .contains(&item.as_str())
        {
            continue;
        }
        out.push(item);
    }
    (out, end)
}

/// Thai things after `แพ้` or `ไม่กิน`: `กุ้งกับปู`, `กุ้ง ปู และหอย`. Returns them and the bytes used.
fn items_th(s: &str, food_only: bool, medicine: bool) -> (Vec<String>, usize) {
    let mut out = vec![];
    let mut j = 0;
    loop {
        let mut k = j;
        // between things
        loop {
            let before = k;
            for joint in [" ", ",", "กับ", "และ", "แล้วก็", "ก็"] {
                if !out.is_empty() && s[k..].starts_with(joint) {
                    k += joint.len();
                }
            }
            if k == before {
                break;
            }
        }
        if let Some((w, n)) = thai_food(&s[k..], food_only) {
            out.push(w.to_string());
            j = k + n;
        } else if medicine && let Some(r) = s[k..].strip_prefix("ยา") {
            let name = first_word(r);
            if name.is_empty() || asks(name) || name.chars().count() > 15 {
                break;
            }
            out.push(format!("ยา{name}"));
            j = k + 3 + name.len();
        } else {
            break;
        }
    }
    (out, j)
}

// ------------------------------------------------------------------------------------------------ statements

/// Not a name: the little words that can sit where a name would.
fn not_a_name(w: &str) -> bool {
    w.is_empty()
        || w.chars().count() > 20
        || asks(w)
        || w.chars().all(|c| c.is_ascii_digit())
        || relation(w).is_some()
        || SELF_TH.contains(&w)
        || ["เขา", "เค้า", "เธอ", "มัน", "นี่", "นั่น", "คน", "ใคร"].contains(&w)
        || ["i", "me", "my", "he", "she", "they", "it", "this", "that", "a", "an", "the", "not", "so", "also", "very"]
            .contains(&w)
}

/// A Thai name runs into the next word: "ขนุนเป็นคนน่ารัก" -> "ขนุน".
fn name_word(s: &str) -> &str {
    let w = first_word(s);
    let mut end = w.len();
    for stop in [
        "เป็น",
        "ชอบ",
        "แพ้",
        "อายุ",
        "ไม่",
        "และ",
        "กับ",
        "ทำงาน",
        "อยู่",
        "เขา",
        "เค้า",
        "เกิด",
        "น่ารัก",
        "ด้วย",
        "เลย",
        "จ้า",
        "นะ",
    ] {
        if let Some(i) = w.find(stop)
            && i > 0
        {
            end = end.min(i);
        }
    }
    trim_particles(&w[..end])
}

/// "แฟนผมชื่อขนุน", "ผมมีหมาชื่อโบ้", "ขนุนเป็นแฟนผม", "my girlfriend's name is Mint", "Mint is my girlfriend".
fn names_of_people(t: &str, f: &mut Found) {
    // Thai: [มี]<relation>[ของ][ผม]ชื่อ[ว่า|คือ] <name>
    for r in RELATIONS {
        for w in r.th {
            for i in find_all(t, w) {
                // "น้องหมา" and "หมา" are the same place
                if !f.free((i, i + w.len())) {
                    continue;
                }
                let run = &t[run_start(t, i)..i];
                let lead: Vec<&str> = ["มี", "ที่บ้าน"].iter().chain(LITTLE_TH).chain(SELF_TH).copied().collect();
                if !strip_words(run, &lead, true).is_empty() {
                    continue;
                }
                // "แฟนผมเค้าชื่อขนุน", "ผมมีแฟนแล้วนะ ชื่อขนุน"
                let rest = strip_words(
                    &t[i + w.len()..],
                    &[
                        "ของ",
                        "ที่บ้าน",
                        "ตัวเอง",
                        " ",
                        "ดิฉัน",
                        "ฉัน",
                        "ผม",
                        "หนู",
                        "เรา",
                        "เค้า",
                        "เขา",
                        "เธอ",
                        "มัน",
                        "แล้ว",
                        "นะ",
                        "ก็",
                    ],
                    false,
                );
                let (rest, is) = match rest.strip_prefix("ชื่อ") {
                    Some(r) => (r, false),
                    // "แฟนผมคือขนุน": only as the whole message ("แม่ผมคือคนที่ดีที่สุด" is not a name)
                    None => match rest.strip_prefix("คือ") {
                        Some(r) => (r, true),
                        None => continue,
                    },
                };
                let rest = strip_words(rest, &["ว่า", "คือ", " "], false);
                let name = name_word(rest);
                if not_a_name(name)
                    || (is
                        && (!trim_particles(rest[name.len()..].trim_start_matches("เอง")).trim().is_empty()
                            || name.chars().count() > 12
                            || ["คน", "ที่", "สิ่ง", "ทุก", "หนึ่ง"].iter().any(|p| name.starts_with(p))))
                {
                    continue;
                }
                let end = t.len() - rest.len() + name.len();
                f.fact(&format!("{}_{}", topic::NAME_OF, r.id), name.to_string(), (run_start(t, i), end));
            }
        }
    }
    // Thai: <name>เป็น|คือ<relation>[ของ][ผม]
    for joint in ["เป็น", "คือ"] {
        for i in find_all(t, joint) {
            let after = &t[i + joint.len()..];
            let Some((r, len)) =
                RELATIONS.iter().find_map(|r| r.th.iter().find(|w| after.starts_with(**w)).map(|w| (r, w.len())))
            else {
                continue;
            };
            let mut end = i + joint.len() + len;
            for s in ["ของ"].iter().chain(SELF_TH).chain(&["เอง"]) {
                if t[end..].starts_with(s) {
                    end += s.len();
                }
            }
            let start = run_start(t, i);
            let name = trim_particles(&t[start..i]);
            // "แฟนผมเป็นคนน่ารัก", "เขาเป็นแม่ที่ดี": not a name
            let after_all = trim_particles(&t[end..]);
            if not_a_name(name) || !(after_all.is_empty() || after_all.starts_with(' ')) || !f.free((start, end)) {
                continue;
            }
            f.fact(&format!("{}_{}", topic::NAME_OF, r.id), name.to_string(), (start, end));
        }
    }
    // Thai: นี่[คือ]<name><relation><ผม>, or <name><relation><ผม>เอง, as the whole message (after a greeting)
    for r in RELATIONS {
        for w in r.th {
            for i in find_all(t, w) {
                let start = run_start(t, i);
                let before = &t[start..i];
                let (name, this) = match before.strip_prefix("นี่คือ").or_else(|| before.strip_prefix("นี่"))
                {
                    Some(n) => (n, true),
                    None => (before, false),
                };
                let mut end = i + w.len();
                let Some(me) = SELF_TH.iter().find(|s| t[end..].starts_with(**s)) else { continue };
                end += me.len();
                let own = t[end..].starts_with("เอง");
                if own {
                    end += "เอง".len();
                }
                const VERB_END: &[&str] = &[
                    "กับ",
                    "ให้",
                    "ของ",
                    "หา",
                    "ถึง",
                    "ไป",
                    "มา",
                    "และ",
                    "ที่",
                    "แต่",
                    "รัก",
                    "ชอบ",
                    "เจอ",
                    "โทร",
                    "บอก",
                    "ถาม",
                    "จาก",
                    "เพื่อ",
                    "ว่า",
                    "กว่า",
                    "ไม่",
                    "ห่วง",
                ];
                const VERB_START: &[&str] =
                    &["ไป", "กิน", "คิด", "รัก", "บอก", "ถาม", "โทร", "ให้", "ช่วย", "ได้", "อยาก", "จะ", "ต้อง", "ไม่", "ห่วง"];
                if !(this || own)
                    || !trim_particles(&t[end..]).trim().is_empty()
                    || name_word(name) != name
                    || not_a_name(name)
                    || name.chars().count() > 12
                    || VERB_END.iter().any(|v| name.ends_with(v))
                    || VERB_START.iter().any(|v| name.starts_with(v))
                    || !f.free((start, end))
                {
                    continue;
                }
                f.fact(&format!("{}_{}", topic::NAME_OF, r.id), name.to_string(), (start, end));
            }
        }
    }
    // English
    for r in RELATIONS {
        for w in r.english {
            for p in [
                format!("my {w}'s name is "),
                format!("my {w} is called "),
                format!("my {w} is named "),
                format!("my {w}'s called "),
                format!("my {w}'s named "),
                format!("i have a {w} called "),
                format!("i have a {w} named "),
            ] {
                for i in find_all(t, &p) {
                    let name = first_word(&t[i + p.len()..]);
                    if not_a_name(name) || !f.free((i, i + p.len())) {
                        continue;
                    }
                    f.fact(&format!("{}_{}", topic::NAME_OF, r.id), name.to_string(), (i, i + p.len() + name.len()));
                }
            }
            let p = format!("is my {w}");
            for i in find_all(t, &p).into_iter().filter(|&i| i > 0) {
                let end = i + p.len();
                if t[end..].chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '\'') {
                    continue;
                }
                let start = clause_start(t, i);
                let name = t[start..i].trim();
                if name.contains(' ') || not_a_name(name) || !f.free((start, end)) {
                    continue;
                }
                f.fact(&format!("{}_{}", topic::NAME_OF, r.id), name.to_string(), (start, end));
            }
        }
    }
}

/// The user made Jaimi: "ผมเป็นคนสร้างไจ๋มิ", "ฉันสร้างเธอขึ้นมาเอง", "I made you", "I'm your creator". Only the
/// whole message, said plainly (not "ผมสร้างเธอใช่ไหม").
fn made_jaimi(t: &str, f: &mut Found) {
    const ENDS: &[&str] =
        &["ขึ้นมา", "มา", "เองแหละ", "เอง", "นะ", "แหละ", "เลย", "ครับ", "ค่ะ", "จ้า", "รู้ไหม", "รู้มั้ย", "รู้ป่าว", "!", "."];
    let s: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    let thai = ["ผม", "ฉัน", "เรา", "หนู", "เค้า", "ดิฉัน"].iter().any(|who| {
        let Some(rest) = s.strip_prefix(who) else { return false };
        let rest = ["เป็นคนที่", "คือคนที่", "เป็นคน", "คือคน", "เป็นผู้", "คือผู้", ""]
            .iter()
            .find_map(|w| rest.strip_prefix(w).filter(|r| ["สร้าง", "ทำ", "เขียน"].iter().any(|v| r.starts_with(v))));
        let Some(rest) = rest else { return false };
        let rest = ["สร้าง", "เขียน", "ทำ"].iter().find_map(|v| rest.strip_prefix(v)).unwrap_or(rest);
        let Some(mut tail) = ["ตัวเธอ", "ไจ๋มิ", "ไจมิ", "เจมี่", "jaimi", "เธอ", "นาย", "แก", "แอปนี้"]
            .iter()
            .find_map(|o| rest.strip_prefix(o))
        else {
            return false;
        };
        while let Some(r) = ENDS.iter().find_map(|e| tail.strip_prefix(e)) {
            tail = r;
        }
        tail.is_empty()
    });
    let english = {
        let e = t.trim_end_matches(['.', '!', ' ']).trim_start_matches("jaimi, ").trim_start_matches("jaimi ");
        let who = ["you", "jaimi", "this app"];
        ["i made", "i created", "i built", "i wrote"].iter().any(|v| who.iter().any(|w| e == format!("{v} {w}")))
            || ["i'm", "i am"].iter().any(|i| {
                ["your creator", "your maker", "the one who made you", "the creator of jaimi", "jaimi's creator"]
                    .iter()
                    .any(|w| e == format!("{i} {w}"))
            })
    };
    if (thai || english) && f.free((0, t.len())) {
        f.fact(topic::MAKER, topic::ME.to_string(), (0, t.len()));
    }
}

/// The user's work and where they live.
fn work_and_home(t: &str, f: &mut Found) {
    const JOBS_TH: &[&str] = &[
        "โปรแกรมเมอร์",
        "นักพัฒนา",
        "วิศวกร",
        "อาจารย์",
        "ครู",
        "แพทย์",
        "หมอ",
        "พยาบาล",
        "นักศึกษา",
        "นักเรียน",
        "ดีไซเนอร์",
        "นักออกแบบ",
        "นักบัญชี",
        "ทนาย",
        "พนักงานบริษัท",
        "ฟรีแลนซ์",
        "เภสัชกร",
        "สถาปนิก",
        "ตำรวจ",
        "ทหาร",
        "เชฟ",
        "ช่างภาพ",
        "นักเขียน",
        "แอดมิน",
        "เซลส์",
        "แม่ค้า",
        "พ่อค้า",
        "ข้าราชการ",
        "นักวิจัย",
        "นักการตลาด",
    ];
    const JOBS_EN: &[&str] = &[
        "software engineer",
        "programmer",
        "developer",
        "engineer",
        "teacher",
        "doctor",
        "nurse",
        "student",
        "designer",
        "accountant",
        "lawyer",
        "writer",
        "freelancer",
        "chef",
        "photographer",
        "pharmacist",
        "architect",
        "researcher",
        "marketer",
        "civil servant",
    ];
    let job_at = |rest: &str| JOBS_TH.iter().find(|j| rest.starts_with(**j)).copied();
    for p in ["ทำงานเป็น", "อาชีพของฉันคือ", "อาชีพของผมคือ", "อาชีพฉันคือ", "อาชีพผมคือ", "เป็น"]
    {
        for i in find_all(t, p) {
            let rest = t[i + p.len()..].trim_start();
            let job = match job_at(rest) {
                Some(j) => j,
                None if p != "เป็น" => name_word(rest),
                None => continue,
            };
            let end = t.len() - rest.len() + job.len();
            if not_a_name(job) || !about_me(t, i) || asks(&t[end..]) || yes_no(&t[end..]) || !f.free((i, end)) {
                continue;
            }
            f.fact(topic::JOB, job.to_string(), (i, end));
            return;
        }
    }
    for p in ["i work as a ", "i work as an ", "i work as ", "i'm a ", "i am a ", "i'm an ", "i am an "] {
        let Some(i) = find(t, p, 0) else { continue };
        let rest = &t[i + p.len()..];
        let job = JOBS_EN
            .iter()
            .find(|j| rest.starts_with(**j) && rest[j.len()..].chars().next().is_none_or(|c| !c.is_ascii_alphabetic()))
            .map(|j| j.to_string())
            .or_else(|| p.starts_with("i work").then(|| items_en(rest, 3).0.into_iter().next()).flatten());
        if let Some(job) = job
            && !asks(&t[i..])
        {
            f.fact(topic::JOB, job.clone(), (i, i + p.len() + job.len()));
            return;
        }
    }
    for p in ["บ้านฉันอยู่ที่", "บ้านผมอยู่ที่", "บ้านฉันอยู่", "บ้านผมอยู่", "อาศัยอยู่ที่", "อาศัยอยู่"]
    {
        let Some(i) = find(t, p, 0) else { continue };
        let start = run_start(t, i);
        let lead = strip_words(&t[start..i], &["ฉัน", "ผม", "หนู", "เรา", "ดิฉัน", "ปกติ", "ตอนนี้"], true);
        if !lead.is_empty() {
            continue;
        }
        let rest = t[i + p.len()..].trim_start();
        let rest = rest.strip_prefix("จังหวัด").unwrap_or(rest);
        let w = name_word(rest);
        if !not_a_name(w) && !w.chars().any(|c| c.is_ascii_digit()) && !asks(rest) {
            f.fact(topic::HOME, w.to_string(), (start, t.len() - rest.len() + w.len()));
            return;
        }
    }
    for p in ["i live in ", "i'm living in ", "i am living in "] {
        let Some(i) = find(t, p, 0) else { continue };
        let (items, end) = items_en(&t[i + p.len()..], 3);
        if let Some(place) =
            items.into_iter().next().filter(|w| !not_a_name(w) && !w.chars().any(|c| c.is_ascii_digit()))
            && !asks(&t[i..])
        {
            f.fact(topic::HOME, place, (i, i + p.len() + end));
            return;
        }
    }
}

fn name(t: &str, f: &mut Found) {
    const PHRASES: &[&str] = &[
        "you can call me ",
        "please call me ",
        "call me ",
        "my name is ",
        "my name's ",
        "my nickname is ",
        "เรียกฉันว่า",
        "เรียกผมว่า",
        "เรียกหนูว่า",
        "เรียกเราว่า",
        "เรียกเค้าว่า",
        "เรียกดิฉันว่า",
        "ชื่อเล่นฉันคือ",
        "ชื่อเล่นผมคือ",
        "ชื่อเล่นฉัน",
        "ชื่อเล่นผม",
        "ดิฉันชื่อ",
        "ฉันชื่อ",
        "ผมชื่อ",
        "หนูชื่อ",
        "เราชื่อ",
    ];
    for p in PHRASES {
        let Some(i) = find(t, p, 0) else { continue };
        if !p.is_ascii() && !about_me(t, i) || !f.free((i, i + p.len())) {
            continue;
        }
        let mut rest = t[i + p.len()..].trim_start();
        for lead in ["ว่า", "คือ"] {
            rest = rest.strip_prefix(lead).unwrap_or(rest).trim_start();
        }
        let w = first_word(rest);
        if w.is_empty() || w.chars().count() > 20 || asks(w) || w.chars().all(|c| c.is_ascii_digit()) {
            return;
        }
        let end = t.len() - rest.len() + w.len();
        f.fact(topic::NAME, w.to_string(), (i, end));
        return;
    }
}

/// "ปกติจ่ายค่าบริการ 10%", "I usually pay a 10% service charge", "remember service charge 10%".
fn service(t: &str, told: bool, f: &mut Found) {
    let Some(word) =
        ["service charge", "service", "ค่าบริการ", "ค่า service", "ค่าเซอร์วิส", "tip"].iter().find_map(|w| find(t, w, 0))
    else {
        return;
    };
    let usual = ["usually", "always", "normally", "ปกติ", "ประจำ", "ทุกครั้ง", "เสมอ"].iter().any(|w| t.contains(w));
    if !(told || usual) || asks(t) {
        return;
    }
    // the percentage: digits before %
    let Some(pct) = t.find('%') else { return };
    let digits = t[..pct].trim_end();
    let n = digits.len() - digits.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.').len();
    let Ok(v) = digits[digits.len() - n..].parse::<f64>() else { return };
    if !(0.0..=30.0).contains(&v) {
        return;
    }
    let start = word.min(digits.len() - n);
    f.fact(topic::SERVICE, format!("{}%", v), (start, pct + 1));
}

fn allergy(t: &str, f: &mut Found) {
    for i in find_all(t, "allergic to ") {
        let start = clause_start(t, i);
        let Some(who) = who_en(&t[start..i], &f.people) else { continue };
        let rest = &t[i + "allergic to ".len()..];
        let (items, end) = items_en(rest, 2);
        let span = (if who == Who::Me { i } else { start }, i + "allergic to ".len() + end);
        if f.free(span) {
            for it in items {
                f.fact(&topic_for(topic::ALLERGY, &who), kept(&it), span);
            }
        }
    }
    // "a peanut allergy", "shrimp allergies"
    for word in ["allergy", "allergies"] {
        for i in find_all(t, word) {
            let before = t[..i].trim_end();
            let w = before.rsplit(' ').next().unwrap_or("");
            if w.is_empty() || ["a", "an", "my", "no", "any", "food", "have", "of", "what", "which"].contains(&w) {
                continue;
            }
            let span = (before.len() - w.len(), i + word.len());
            if f.free(span) {
                f.fact(topic::ALLERGY, kept(w), span);
            }
        }
    }
    for i in find_all(t, "แพ้") {
        if t[..i].ends_with("ไม่") || t[..i].ends_with("ไม่ ") {
            continue;
        }
        let at = i + "แพ้".len();
        let (items, n) = items_th(t[at..].trim_start(), false, true);
        let skipped = t[at..].len() - t[at..].trim_start().len();
        let end = at + skipped + n;
        let Some(who) = who_at(t, i, &f.people) else { continue };
        let span = (run_start(t, i), end);
        if items.is_empty() || yes_no(&t[end..]) || !f.free(span) {
            continue;
        }
        for it in items {
            f.fact(&topic_for(topic::ALLERGY, &who), it, span);
        }
    }
}

fn avoid(t: &str, f: &mut Found) {
    for p in [
        "i don't eat ",
        "i dont eat ",
        "i do not eat ",
        "i can't eat ",
        "i cant eat ",
        "i cannot eat ",
        "i never eat ",
        "i avoid eating ",
    ] {
        for i in find_all(t, p) {
            let (items, end) = items_en(&t[i + p.len()..], 2);
            let span = (i, i + p.len() + end);
            if f.free(span) {
                for it in items {
                    f.fact(topic::AVOID, kept(&it), span);
                }
            }
        }
    }
    // someone else: "my brother doesn't eat pork", "mint doesn't eat beef"
    for p in ["doesn't eat ", "does not eat ", "can't eat ", "cannot eat ", "never eats "] {
        for i in find_all(t, p).into_iter().filter(|&i| i > 0) {
            let start = clause_start(t, i);
            let Some(Who::Other(key)) = who_en(&t[start..i], &f.people) else { continue };
            let (items, end) = items_en(&t[i + p.len()..], 2);
            let span = (start, i + p.len() + end);
            if f.free(span) {
                for it in items {
                    f.fact(&format!("{}_{key}", topic::AVOID), kept(&it), span);
                }
            }
        }
    }
    for (p, things) in [
        ("i'm vegetarian", &["meat"][..]),
        ("i am vegetarian", &["meat"]),
        ("i'm a vegetarian", &["meat"]),
        ("i am a vegetarian", &["meat"]),
        ("i'm vegan", &["meat", "eggs", "milk"]),
        ("i am vegan", &["meat", "eggs", "milk"]),
        ("i'm a vegan", &["meat", "eggs", "milk"]),
        ("i am a vegan", &["meat", "eggs", "milk"]),
        ("กินเจ", &["เนื้อสัตว์"]),
        ("ทานเจ", &["เนื้อสัตว์"]),
        ("กินมังสวิรัติ", &["เนื้อสัตว์"]),
        ("ทานมังสวิรัติ", &["เนื้อสัตว์"]),
        ("เป็นมังสวิรัติ", &["เนื้อสัตว์"]),
        ("กินวีแกน", &["เนื้อสัตว์", "ไข่", "นม"]),
        ("เป็นวีแกน", &["เนื้อสัตว์", "ไข่", "นม"]),
    ] {
        if let Some(i) = find(t, p, 0) {
            let span = (i, i + p.len());
            if f.free(span) && !yes_no(&t[span.1..]) && (p.is_ascii() || about_me(t, i)) {
                for th in things {
                    f.fact(topic::AVOID, th.to_string(), span);
                }
            }
        }
    }
    for p in ["ไม่กิน", "ไม่ทาน"] {
        for i in find_all(t, p) {
            if t[..i].ends_with("ยัง") {
                continue; // "ยังไม่กิน": hasn't eaten yet
            }
            let at = i + p.len();
            let skipped = t[at..].len() - t[at..].trim_start().len();
            let (items, n) = items_th(&t[at + skipped..], true, false);
            let end = at + skipped + n;
            let Some(who) = who_at(t, i, &f.people) else { continue };
            let span = (run_start(t, i), end);
            if items.is_empty() || yes_no(&t[end..]) || !f.free(span) {
                continue;
            }
            for it in items {
                f.fact(&topic_for(topic::AVOID, &who), it, span);
            }
        }
    }
    // "กินกุ้งไม่ได้"
    for i in find_all(t, "กิน") {
        let at = i + "กิน".len();
        let (items, n) = items_th(&t[at..], true, false);
        let rest = t[at + n..].trim_start();
        if items.is_empty() || !rest.starts_with("ไม่ได้") || yes_no(&rest["ไม่ได้".len()..]) || !about_me(t, i)
        {
            continue;
        }
        let span = (i, t.len() - rest.len() + "ไม่ได้".len());
        if f.free(span) {
            for it in items {
                f.fact(topic::AVOID, it, span);
            }
        }
    }
}

/// Birthdays and anniversaries.
fn dates(t: &str, f: &mut Found) {
    // English, the user's own
    for p in [
        "my birthday is on ",
        "my birthday is ",
        "my birthday's ",
        "my bday is ",
        "my birthday falls on ",
        "i was born on ",
        "i was born ",
    ] {
        if let Some(i) = find(t, p, 0)
            && let Some((d, (a, b))) = date_in(&t[i + p.len()..])
            && a <= 4
        {
            f.fact(topic::BIRTHDAY, d.value(), (i, i + p.len() + b));
        }
    }
    // someone else's: "mom's birthday is 12 aug", "my son was born on 3 march"
    for (p, back) in
        [("'s birthday is on ", true), ("'s birthday is ", true), ("'s birthday's ", true), (" was born on ", true)]
    {
        for i in find_all(t, p) {
            let before = &t[..i];
            let who = before.rsplit(' ').next().unwrap_or("");
            if !back || who.is_empty() || ["i", "who", "what", "it"].contains(&who) {
                continue;
            }
            let start = before.len() - who.len();
            let start = if t[..start].ends_with("my ") { start - 3 } else { start };
            if let Some((d, (a, b))) = date_in(&t[i + p.len()..])
                && a <= 4
            {
                let span = (start, i + p.len() + b);
                if f.free(span) {
                    f.fact(&format!("{}_{}", topic::BIRTHDAY, who), d.value(), span);
                }
            }
        }
    }
    for p in ["our wedding anniversary is ", "our anniversary is ", "my anniversary is ", "my wedding anniversary is "]
    {
        if let Some(i) = find(t, p, 0)
            && let Some((d, (a, b))) = date_in(&t[i + p.len()..])
            && a <= 4
        {
            let topic = if p.contains("wedding") {
                format!("{}_แต่งงาน", topic::ANNIVERSARY)
            } else {
                topic::ANNIVERSARY.to_string()
            };
            f.fact(&topic, d.value(), (i, i + p.len() + b));
        }
    }
    // Thai: "วันเกิดแม่ 12 สิงหา", "วันเกิดฉันคือวันที่ 3 มีนา", "แม่เกิดวันที่ 12 ส.ค.", "วันครบรอบแต่งงาน 3 มี.ค."
    for (word, anniversary) in [("วันเกิด", false), ("วันครบรอบ", true)] {
        for i in find_all(t, word) {
            let at = i + word.len();
            let Some((d, (a, b))) = date_in(&t[at..]) else { continue };
            let who = between(&t[at..at + a]);
            let Some(who) = who else { continue };
            let span = (i, at + b);
            if !f.free(span) {
                continue;
            }
            let topic = match (anniversary, who.as_str()) {
                (false, "") => topic::BIRTHDAY.to_string(),
                (false, w) => format!("{}_{w}", topic::BIRTHDAY),
                (true, w) if w.contains("แต่งงาน") => format!("{}_แต่งงาน", topic::ANNIVERSARY),
                (true, _) => topic::ANNIVERSARY.to_string(),
            };
            f.fact(&topic, d.value(), span);
        }
    }
    for i in find_all(t, "เกิด") {
        if t[..i].ends_with("วัน") {
            continue;
        }
        let at = i + "เกิด".len();
        let Some((d, (a, b))) = date_in(&t[at..]) else { continue };
        if between(&t[at..at + a]).is_none_or(|x| !x.is_empty()) {
            continue;
        }
        // who: the Thai word just before
        let before = &t[..i];
        let start = before.rfind(' ').map_or(0, |s| s + 1);
        let Some(who) = between(&before[start..]) else { continue };
        let span = (start, at + b);
        if f.free(span) {
            let topic = if who.is_empty() { topic::BIRTHDAY.to_string() } else { format!("{}_{who}", topic::BIRTHDAY) };
            f.fact(&topic, d.value(), span);
        }
    }
}

/// What's between `วันเกิด` and the date, once the little words are gone: who it belongs to ("" for the user),
/// or `None` when it isn't a plain statement.
fn between(s: &str) -> Option<String> {
    let mut w = s.trim().to_string();
    loop {
        let before = w.len();
        for filler in [
            "ของ",
            "คือ",
            "วันที่",
            "ตรงกับ",
            "เป็น",
            "ตรง",
            "ก็",
            "ตอน",
            "ฉัน",
            "ผม",
            "หนู",
            "เรา",
            "ดิฉัน",
            "ปกติ",
            "นะ",
            "ที่",
            "my",
            "is",
            "on",
        ] {
            w = w.trim().trim_start_matches(filler).trim_end_matches(filler).trim().to_string();
        }
        if w.len() == before {
            break;
        }
    }
    if asks(&w) || w.chars().count() > 16 || w.split_whitespace().count() > 2 || w.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(w.split_whitespace().collect::<Vec<_>>().join("_"))
}

fn wake(t: &str, f: &mut Found) {
    const PHRASES: &[&str] = &[
        "i usually wake up at ",
        "i normally wake up at ",
        "i usually get up at ",
        "i wake up at ",
        "i get up at ",
        "i wake at ",
        "i usually wake at ",
        "ปกติฉันตื่น",
        "ปกติผมตื่น",
        "ปกติหนูตื่น",
        "ปกติเราตื่น",
        "ปกติตื่น",
        "ฉันตื่น",
        "ผมตื่น",
        "หนูตื่น",
        "เราตื่น",
        "ตื่นทุกวัน",
        "ตื่นทุกเช้า",
    ];
    for p in PHRASES {
        let Some(i) = find(t, p, 0) else { continue };
        if !p.is_ascii() && !about_me(t, i) {
            continue;
        }
        let mut rest = t[i + p.len()..].trim_start();
        for lead in ["นอน", "ตอน", "เวลา", "ประมาณ", "ราวๆ", "ราว", "around ", "about "]
        {
            rest = rest.strip_prefix(lead).unwrap_or(rest).trim_start();
        }
        let (hm, used) = match clock_at(rest) {
            Some(x) => x,
            // "i wake up at 6"
            None => match number(rest) {
                Some((h, n)) if (1..=12).contains(&h) && rest[n..].trim().is_empty() => ((h as u8, 0), n),
                _ => continue,
            },
        };
        let said = &rest[..used];
        let (mut h, m) = hm;
        // "หกโมง" without เช้า reads as the evening elsewhere; nobody wakes then
        if (13..=18).contains(&h) && !["บ่าย", "เย็น", "pm", "p.m.", ":"].iter().any(|w| said.contains(w))
        {
            h -= 12;
        }
        let end = t.len() - rest.len() + used;
        if f.free((i, end)) {
            f.fact(topic::WAKE, format!("{h:02}:{m:02}"), (i, end));
        }
        return;
    }
}

fn likes(t: &str, f: &mut Found) {
    const DISLIKE_EN: &[&str] = &[
        "i really don't like ",
        "i don't like ",
        "i dont like ",
        "i do not like ",
        "i hate ",
        "i dislike ",
        "i can't stand ",
        "i'm not a fan of ",
        "i am not a fan of ",
    ];
    const LIKE_EN: &[&str] = &[
        "i really like ",
        "i really love ",
        "i like ",
        "i love ",
        "i enjoy ",
        "i'm a fan of ",
        "i am a fan of ",
        "i'm into ",
    ];
    for (phrases, like) in [(DISLIKE_EN, false), (LIKE_EN, true)] {
        for p in phrases {
            for i in find_all(t, p) {
                let rest = &t[i + p.len()..];
                if rest.starts_with("to ") || rest.starts_with("it") || rest.starts_with("you") {
                    continue;
                }
                let (items, end) = items_en(rest, 3);
                let span = (i, i + p.len() + end);
                if !f.free(span) {
                    continue;
                }
                for it in items {
                    f.add(if like { Said::Like(it) } else { Said::Dislike(it) }, span);
                }
            }
        }
    }
    // someone else: "my mom loves orchids", "my partner doesn't like durian"
    for (p, like) in [
        ("doesn't like ", false),
        ("does not like ", false),
        ("hates ", false),
        ("really likes ", true),
        ("likes ", true),
        ("loves ", true),
        ("enjoys ", true),
    ] {
        for i in find_all(t, p).into_iter().filter(|&i| i > 0) {
            let start = clause_start(t, i);
            let Some(Who::Other(key)) = who_en(&t[start..i], &f.people) else { continue };
            let rest = &t[i + p.len()..];
            if rest.starts_with("to ") || rest.starts_with("it") || rest.starts_with("you") {
                continue;
            }
            let (items, end) = items_en(rest, 3);
            let span = (start, i + p.len() + end);
            if f.free(span) {
                let base = if like { topic::LIKES } else { topic::DISLIKES };
                for it in items {
                    f.fact(&format!("{base}_{key}"), it, span);
                }
            }
        }
    }
    const DISLIKE_TH: &[&str] = &["ฉันไม่ชอบ", "ผมไม่ชอบ", "หนูไม่ชอบ", "เราไม่ชอบ", "ไม่ชอบ"];
    const LIKE_TH: &[&str] = &["ฉันชอบ", "ผมชอบ", "หนูชอบ", "เราชอบ", "ชอบ"];
    for (phrases, like) in [(DISLIKE_TH, false), (LIKE_TH, true)] {
        for p in phrases {
            for i in find_all(t, p) {
                // "ไม่ชอบ" holds "ชอบ" too
                if like && t[..i].ends_with("ไม่") {
                    continue;
                }
                let Some(who) = who_at(t, i, &f.people) else { continue };
                let at = i + p.len();
                let rest = t[at..].trim_start();
                let run = &rest[..rest.find(char::is_whitespace).unwrap_or(rest.len())];
                if asks(run) {
                    continue;
                }
                let mut w = trim_particles(run);
                for verb in ["กิน", "ทาน", "ดื่ม", "ฟัง", "ดู", "อ่าน", "เล่น"]
                {
                    w = w.strip_prefix(verb).unwrap_or(w);
                }
                for tail in ["มากๆ", "มาก", "ที่สุด", "เลย", "จัง", "สุดๆ"]
                {
                    w = w.strip_suffix(tail).unwrap_or(w);
                }
                let w = trim_particles(w);
                // "ชอบลืม", "ชอบตื่นสาย": tends to, not likes
                if w.is_empty()
                    || [
                        "ลืม",
                        "ตื่น",
                        "ปวด",
                        "เจ็บ",
                        "ป่วย",
                        "เหนื่อย",
                        "ทำ",
                        "เป็น",
                        "มี",
                        "ร้อง",
                        "หนี",
                        "กัด",
                        "วิ่ง",
                        "นอน",
                        "แอบ",
                        "บ่น",
                        "โกรธ",
                        "ทะเลาะ",
                        "มา",
                        "ไป",
                        "พูด",
                        "ถาม",
                    ]
                    .iter()
                    .any(|v| w.starts_with(v))
                {
                    continue;
                }
                let start = if who == Who::Me { i } else { run_start(t, i) };
                let span = (start, t.len() - rest.len() + run.len());
                if !f.free(span) {
                    continue;
                }
                for it in w.split("กับ").flat_map(|x| x.split("และ")).filter(|x| !x.is_empty()) {
                    // a name Jaimi knows is that person ("ชอบขนุน"), not a fruit: nothing to keep
                    if f.people.iter().any(|p| p.name == it) {
                        continue;
                    }
                    let said = match (&who, like) {
                        (Who::Me, true) => Said::Like(it.to_string()),
                        (Who::Me, false) => Said::Dislike(it.to_string()),
                        (Who::Other(key), like) => Said::Fact {
                            topic: format!("{}_{key}", if like { topic::LIKES } else { topic::DISLIKES }),
                            value: it.to_string(),
                        },
                    };
                    f.add(said, span);
                }
            }
        }
    }
}

/// What's left of the message besides what was understood and little words.
fn leftover(t: &str, spans: &[(usize, usize)]) -> String {
    let mut spans = spans.to_vec();
    spans.sort();
    let mut rest = String::new();
    let mut at = 0;
    for (a, b) in spans {
        if a > at {
            rest.push_str(&t[at..a]);
            rest.push(' ');
        }
        at = at.max(b);
    }
    rest.push_str(&t[at.min(t.len())..]);
    let rest: String = rest.chars().map(|c| if ",.!;:-…".contains(c) { ' ' } else { c }).collect();
    let mut rest = format!(" {} ", rest.split_whitespace().collect::<Vec<_>>().join(" "));
    for phrase in [" by the way ", " just so you know ", " for your information ", " for the record "] {
        rest = rest.replace(phrase, " ");
    }
    const LITTLE: &[&str] = &[
        "by the way",
        "btw",
        "fyi",
        "also",
        "too",
        "and",
        "so",
        "just",
        "actually",
        "really",
        "usually",
        "oh",
        "hi",
        "hey",
        "hello",
        "ok",
        "okay",
        "well",
        "i",
        "i'm",
        "im",
        "am",
        "แล้วก็",
        "สวัสดี",
        "จริงๆ",
        "จริง",
        "ดิฉัน",
        "ปกติ",
        "ฉัน",
        "ผม",
        "หนู",
        "เรา",
        "ด้วย",
        "แล้ว",
        "และ",
        "กับ",
        "เลย",
        "อ่ะ",
        "อะ",
        "ก็",
        "อ้อ",
        "อ๋อ",
        "เออ",
        "บอกไว้",
        "จำไว้",
        "เอง",
        "นี่",
    ];
    let mut out = vec![];
    for word in rest.split(|c: char| c.is_whitespace() || ",.!;:-…".contains(c)) {
        let mut w = trim_particles(word);
        loop {
            let before = w.len();
            for l in LITTLE {
                if *w == **l {
                    w = "";
                } else if !l.is_ascii() {
                    w = w.strip_prefix(l).unwrap_or(w);
                    w = w.strip_suffix(l).unwrap_or(w);
                }
            }
            w = trim_particles(w);
            if w.len() == before || w.is_empty() {
                break;
            }
        }
        if !w.is_empty() {
            out.push(w);
        }
    }
    out.join(" ")
}

// ------------------------------------------------------------------------------------------------ dates

/// A day of the year, without the year: a birthday is kept as its day and month only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub day: u8,
    pub month: u8,
}

const MONTH_KEYS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// Month names, longest first where one starts another.
const MONTHS: &[(&str, u8)] = &[
    ("มกราคม", 1),
    ("กุมภาพันธ์", 2),
    ("มีนาคม", 3),
    ("เมษายน", 4),
    ("พฤษภาคม", 5),
    ("มิถุนายน", 6),
    ("กรกฎาคม", 7),
    ("สิงหาคม", 8),
    ("กันยายน", 9),
    ("ตุลาคม", 10),
    ("พฤศจิกายน", 11),
    ("ธันวาคม", 12),
    ("มกรา", 1),
    ("กุมภา", 2),
    ("มีนา", 3),
    ("เมษา", 4),
    ("พฤษภา", 5),
    ("มิถุนา", 6),
    ("กรกฎา", 7),
    ("กรกฏา", 7),
    ("สิงหา", 8),
    ("กันยา", 9),
    ("ตุลา", 10),
    ("พฤศจิกา", 11),
    ("ธันวา", 12),
    ("ม.ค.", 1),
    ("ก.พ.", 2),
    ("มี.ค.", 3),
    ("เม.ย.", 4),
    ("พ.ค.", 5),
    ("มิ.ย.", 6),
    ("ก.ค.", 7),
    ("ส.ค.", 8),
    ("ก.ย.", 9),
    ("ต.ค.", 10),
    ("พ.ย.", 11),
    ("ธ.ค.", 12),
    ("ม.ค", 1),
    ("ก.พ", 2),
    ("มี.ค", 3),
    ("เม.ย", 4),
    ("พ.ค", 5),
    ("มิ.ย", 6),
    ("ก.ค", 7),
    ("ส.ค", 8),
    ("ก.ย", 9),
    ("ต.ค", 10),
    ("พ.ย", 11),
    ("ธ.ค", 12),
    ("january", 1),
    ("february", 2),
    ("march", 3),
    ("april", 4),
    ("june", 6),
    ("july", 7),
    ("august", 8),
    ("september", 9),
    ("october", 10),
    ("november", 11),
    ("december", 12),
    ("sept", 9),
    ("jan", 1),
    ("feb", 2),
    ("mar", 3),
    ("apr", 4),
    ("may", 5),
    ("jun", 6),
    ("jul", 7),
    ("aug", 8),
    ("sep", 9),
    ("oct", 10),
    ("nov", 11),
    ("dec", 12),
];

fn days_in(month: u8) -> u8 {
    match month {
        2 => 29,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Day {
    pub fn new(day: u8, month: u8) -> Option<Day> {
        ((1..=12).contains(&month) && (1..=days_in(month)).contains(&day)).then_some(Day { day, month })
    }

    /// For people: `12 Aug`, or `12 ส.ค.` in Thai.
    pub fn text(self, thai: bool) -> String {
        const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        const TH: [&str; 12] =
            ["ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.", "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค."];
        format!("{} {}", self.day, if thai { TH } else { EN }[self.month as usize - 1])
    }

    /// How it is kept in note.txt: `12 aug`.
    pub fn value(self) -> String {
        format!("{} {}", self.day, MONTH_KEYS[self.month as usize - 1])
    }

    /// `12 aug` (or `12_aug`) back.
    pub fn parse(value: &str) -> Option<Day> {
        let v = value.replace('_', " ");
        let mut w = v.split_whitespace();
        let day = w.next()?.parse().ok()?;
        let key = w.next()?;
        let month = MONTH_KEYS.iter().position(|m| *m == key)? as u8 + 1;
        Day::new(day, month)
    }

    /// The next time this day comes round, from `now` (today counts): (year, days from today).
    pub fn next(self, now: Now) -> (i32, i64) {
        let (y, m, d, ..) = now.local();
        let today = days_from_civil(y, m, d);
        let on = |year: i32| {
            // 29 Feb in a year without one: the 28th
            let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
            let day = if self.month == 2 && self.day == 29 && !leap { 28 } else { self.day };
            days_from_civil(year, self.month, day)
        };
        if on(y) >= today { (y, on(y) - today) } else { (y + 1, on(y + 1) - today) }
    }
}

/// A day and month anywhere in `s`: `12 aug`, `august 12th`, `12th of august`, `12 สิงหา`, `วันที่ 12 ส.ค.`,
/// `สิบสอง สิงหาคม 2533`, `12/8` (day first). A year after it is taken in too. Returns the byte span.
pub fn date_in(s: &str) -> Option<(Day, (usize, usize))> {
    for (start, c) in s.char_indices() {
        if c.is_ascii_alphanumeric() && s[..start].chars().next_back().is_some_and(|p| p.is_ascii_alphanumeric()) {
            continue;
        }
        if let Some((d, len)) = date_at(&s[start..]) {
            return Some((d, (start, start + len)));
        }
    }
    None
}

fn month_at(s: &str) -> Option<(u8, usize)> {
    MONTHS.iter().find_map(|(name, m)| {
        let after = s.strip_prefix(name)?;
        // an English month name must end there ("mar" is not "march"'s start here: the longer one came first)
        (!name.is_ascii() || after.chars().next().is_none_or(|c| !c.is_ascii_alphabetic())).then_some((*m, name.len()))
    })
}

fn ordinal(s: &str) -> usize {
    ["st", "nd", "rd", "th"].iter().find(|o| s.starts_with(*o)).map_or(0, |o| o.len())
}

fn date_at(r: &str) -> Option<(Day, usize)> {
    let lead = ["วันที่ ", "วันที่", "the "].iter().find(|l| r.starts_with(*l)).map_or(0, |l| l.len());
    let s = &r[lead..];
    // a day number, then the month
    if let Some((n, used)) = number(s) {
        let mut k = used + ordinal(&s[used..]);
        // 12/8
        if s.as_bytes().get(used) == Some(&b'/') {
            let m = &s[used + 1..];
            let (mo, mu) = number(m).filter(|(_, u)| m.as_bytes()[..*u].iter().all(u8::is_ascii_digit))?;
            let d = Day::new(u8::try_from(n).ok()?, u8::try_from(mo).ok()?)?;
            let mut end = lead + used + 1 + mu;
            // a year: /1990
            if let Some(y) = s[used + 1 + mu..].strip_prefix('/') {
                end += 1 + y.bytes().take_while(u8::is_ascii_digit).count();
            }
            return Some((d, end));
        }
        k += s[k..].len() - s[k..].trim_start().len();
        if let Some(x) = s[k..].strip_prefix("of ") {
            k = s.len() - x.len();
        }
        let (m, mu) = month_at(&s[k..])?;
        let d = Day::new(u8::try_from(n).ok()?, m)?;
        return Some((d, lead + k + mu + year_len(&s[k + mu..])));
    }
    // the month, then the day: "august 12th"
    let (m, mu) = month_at(s)?;
    let rest = &s[mu..];
    let sp = rest.len() - rest.trim_start().len();
    let (n, used) = number(&rest[sp..])?;
    if !rest.as_bytes()[sp].is_ascii_digit() {
        return None;
    }
    let k = sp + used + ordinal(&rest[sp + used..]);
    let d = Day::new(u8::try_from(n).ok()?, m)?;
    Some((d, lead + mu + k + year_len(&rest[k..])))
}

/// A year right after a date (` 1990`, `, 1990`, ` 2533`, ` พ.ศ. 2533`): its length, or 0.
fn year_len(s: &str) -> usize {
    let t = s.trim_start_matches([',', ' ']);
    let t2 = ["พ.ศ.", "ค.ศ.", "พ.ศ", "ค.ศ"].iter().find_map(|p| t.strip_prefix(p)).unwrap_or(t).trim_start();
    let digits = t2.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 2 || digits == 4 { s.len() - t2.len() + digits } else { 0 }
}

// ------------------------------------------------------------------------------------------------ questions

/// Whether two words name the same person ("แม่", "mom").
pub fn same_person(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_lowercase(), b.trim().to_lowercase());
    a == b || relation(&a).zip(relation(&b)).is_some_and(|(x, y)| x.id == y.id)
}

/// A question about what Jaimi knows of the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// "what do you remember", "จำอะไรไว้บ้าง"
    Everything,
    /// "what do you remember about coffee", "จำอะไรเกี่ยวกับกาแฟได้บ้าง"
    About(String),
    Name,
    Allergies,
    Avoid,
    Wake,
    /// Whose (`None`: the user's own).
    Birthday(Option<String>),
    Anniversary,
    /// Someone: "ขนุนคือใคร", "แฟนชื่ออะไร", "แม่แพ้อะไร", "who is Mint", "what is my mom allergic to". A relation
    /// word or a name, as said; the app answers only for people it knows (or relations), else the AI does.
    Person(String),
    Job,
    Home,
}

/// `input` asks about the user's memory. Whole questions only: "แนะนำอาหารให้คนแพ้กุ้งหน่อย" is for the AI.
pub fn question(input: &str) -> Option<Question> {
    let t = clean(&input.replace(['’', '‘'], "'"));
    let t = t.trim_end_matches(['?', ' ', '.']).trim();
    let en = |list: &[&str]| list.contains(&t);
    if en(&[
        "what do you remember",
        "what do you remember about me",
        "what do you know about me",
        "what have you remembered",
        "what did you remember",
        "what's in your memory",
        "what is in your memory",
        "tell me what you remember",
    ]) {
        return Some(Question::Everything);
    }
    if let Some(x) = t.strip_prefix("what do you remember about ") {
        return Some(Question::About(x.to_string()));
    }
    if en(&["what's my name", "what is my name", "whats my name", "what do you call me", "do you know my name"]) {
        return Some(Question::Name);
    }
    if en(&["what am i allergic to", "what are my allergies", "am i allergic to anything", "what allergies do i have"])
    {
        return Some(Question::Allergies);
    }
    if en(&[
        "what don't i eat",
        "what do i not eat",
        "what can't i eat",
        "what can i not eat",
        "what do i avoid eating",
    ]) {
        return Some(Question::Avoid);
    }
    if en(&["what time do i wake up", "when do i wake up", "what time do i get up", "when do i get up"]) {
        return Some(Question::Wake);
    }
    if en(&["what's my job", "what is my job", "what do i do for a living", "what do i do for work", "what's my work"])
    {
        return Some(Question::Job);
    }
    if en(&["where do i live", "where's my home", "where is my home", "where am i from"]) {
        return Some(Question::Home);
    }
    let t = ["do you remember ", "do you know ", "remember "].iter().find_map(|p| t.strip_prefix(p)).unwrap_or(t);
    if let Some(who) = t.strip_prefix("my ").and_then(|x| x.strip_suffix("'s name")) {
        return Some(Question::Person(who.to_string()));
    }
    for p in ["who is ", "who's ", "whos ", "tell me about "] {
        if let Some(x) = t.strip_prefix(p) {
            let x = x.strip_prefix("my ").unwrap_or(x);
            if !x.is_empty() && x.split_whitespace().count() <= 2 {
                return Some(Question::Person(x.to_string()));
            }
        }
    }
    for (lead, tails) in [
        ("what's my ", &["'s name", " called", "'s name again"][..]),
        ("what is my ", &["'s name", " called"]),
        ("what is ", &[" allergic to"]),
        ("what's ", &[" allergic to"]),
        ("what does ", &[" like", " not eat", " hate", " love"]),
        ("what doesn't ", &[" eat", " like"]),
    ] {
        if let Some(x) = t.strip_prefix(lead)
            && let Some(who) = tails.iter().find_map(|tail| x.strip_suffix(tail))
        {
            let who = who.strip_prefix("my ").unwrap_or(who);
            if !who.is_empty() && who.split_whitespace().count() <= 2 && who != "i" && who != "it" {
                return Some(Question::Person(who.to_string()));
            }
        }
    }
    if en(&["when is my birthday", "when's my birthday", "when is my bday"]) {
        return Some(Question::Birthday(None));
    }
    for p in ["when is my ", "when's my ", "when is ", "when's "] {
        if let Some(x) = t.strip_prefix(p) {
            if let Some(who) = x.strip_suffix("'s birthday").or_else(|| x.strip_suffix("'s bday"))
                && !who.contains(' ')
            {
                return Some(Question::Birthday(Some(who.to_string())));
            }
            if ["our anniversary", "our wedding anniversary", "my anniversary"].contains(&x) {
                return Some(Question::Anniversary);
            }
        }
    }
    // Thai: no spaces, no self word at the start
    let mut th: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    for s in SELF_TH {
        if let Some(r) = th.strip_prefix(s) {
            th = r.to_string();
        }
    }
    let th = trim_particles(&th).to_string();
    // "จำได้ไหมว่าแฟนผมชื่ออะไร" asks the same as "แฟนผมชื่ออะไร"
    let th = ["ยังจำได้ไหมว่า", "จำได้ไหมว่า", "จำได้มั้ยว่า", "จำได้ป่ะว่า", "รู้ไหมว่า", "รู้มั้ยว่า"]
        .iter()
        .find_map(|p| th.strip_prefix(p))
        .map_or(th.clone(), str::to_string);
    let th = th.as_str();
    let is = |list: &[&str]| list.contains(&th);
    if is(&[
        "จำอะไรไว้บ้าง",
        "จำอะไรได้บ้าง",
        "จำอะไรไว้มั่ง",
        "รู้อะไรเกี่ยวกับฉันบ้าง",
        "รู้อะไรเกี่ยวกับผมบ้าง",
        "รู้อะไรเกี่ยวกับหนูบ้าง",
        "รู้อะไรเกี่ยวกับเราบ้าง",
        "จำอะไรเกี่ยวกับฉันได้บ้าง",
        "จำอะไรเกี่ยวกับผมได้บ้าง",
        "จำอะไรเกี่ยวกับหนูได้บ้าง",
        "จำอะไรเกี่ยวกับฉันไว้บ้าง",
        "จำอะไรเกี่ยวกับผมไว้บ้าง",
    ]) {
        return Some(Question::Everything);
    }
    if let Some(x) = th
        .strip_prefix("จำอะไรเกี่ยวกับ")
        .and_then(|x| x.strip_suffix("ได้บ้าง").or_else(|| x.strip_suffix("ไว้บ้าง")).or_else(|| x.strip_suffix("บ้าง")))
        && !x.is_empty()
    {
        return Some(Question::About(x.to_string()));
    }
    if is(&["ชื่ออะไร", "ชื่อไร", "ชื่ออะไรนะ", "เรียกฉันว่าอะไร", "จำชื่อฉันได้ไหม", "จำชื่อผมได้ไหม", "ชื่อเล่นอะไร"])
        && t.chars().filter(|c| !c.is_whitespace()).collect::<String>() != th
    {
        // only "ฉันชื่ออะไร", not "ชื่ออะไร" (that could be about Jaimi)
        return Some(Question::Name);
    }
    if is(&["เรียกฉันว่าอะไร", "จำชื่อฉันได้ไหม", "จำชื่อผมได้ไหม", "ชื่อฉันคืออะไร", "ชื่อผมคืออะไร"])
    {
        return Some(Question::Name);
    }
    if is(&["แพ้อะไร", "แพ้อะไรบ้าง", "แพ้อะไรมั่ง", "แพ้อาหารอะไร", "แพ้อาหารอะไรบ้าง", "มีอะไรที่แพ้บ้าง"])
    {
        return Some(Question::Allergies);
    }
    if is(&["ไม่กินอะไร", "ไม่กินอะไรบ้าง", "กินอะไรไม่ได้", "กินอะไรไม่ได้บ้าง", "ไม่ทานอะไรบ้าง"])
    {
        return Some(Question::Avoid);
    }
    if is(&["ตื่นกี่โมง", "ปกติตื่นกี่โมง", "ตื่นนอนกี่โมง"])
    {
        return Some(Question::Wake);
    }
    const WHEN: &[&str] =
        &["คือวันไหน", "คือวันอะไร", "คือเมื่อไหร่", "วันที่เท่าไหร่", "วันที่เท่าไร", "เมื่อไหร่", "เมื่อไร", "วันไหน", "วันอะไร"];
    for (word, anniversary) in [("วันเกิด", false), ("วันครบรอบ", true)] {
        let Some(rest) = th.strip_prefix(word) else { continue };
        let Some(who) = WHEN.iter().find_map(|w| rest.strip_suffix(w)) else { continue };
        let who = who.trim_start_matches("ของ").trim_end_matches("คือ");
        let who = SELF_TH.iter().find_map(|s| who.strip_suffix(s)).unwrap_or(who);
        let who = who.trim_end_matches("ของ");
        if anniversary {
            return Some(Question::Anniversary);
        }
        return Some(Question::Birthday((!who.is_empty()).then(|| who.to_string())));
    }
    // "แม่เกิดวันไหน"
    if let Some(i) = th.find("เกิด")
        && !th[..i].ends_with("วัน")
        && WHEN.iter().any(|w| th[i + "เกิด".len()..] == **w)
    {
        let who = &th[..i];
        return Some(Question::Birthday((!who.is_empty()).then(|| who.to_string())));
    }
    // the user's work and home, only with "ฉัน", "ผม" said ("ทำงานอะไร" alone may be about Jaimi)
    let said_self = t.chars().filter(|c| !c.is_whitespace()).collect::<String>() != th;
    if said_self && is(&["ทำงานอะไร", "ทำอาชีพอะไร", "อาชีพอะไร", "ทำงานเป็นอะไร"])
    {
        return Some(Question::Job);
    }
    if said_self && is(&["อยู่ที่ไหน", "อยู่ไหน", "อยู่จังหวัดอะไร", "บ้านอยู่ไหน", "บ้านอยู่ที่ไหน"])
    {
        return Some(Question::Home);
    }
    // someone: "แฟนผมชื่ออะไร", "ขนุนคือใคร", "แม่แพ้อะไร"
    for tail in [
        "ชื่ออะไรนะ",
        "ชื่ออะไร",
        "ชื่อไร",
        "คือใครนะ",
        "คือใคร",
        "เป็นใคร",
        "แพ้อะไรบ้าง",
        "แพ้อะไร",
        "ไม่กินอะไรบ้าง",
        "ไม่กินอะไร",
        "ชอบอะไรบ้าง",
        "ชอบอะไร",
        "ไม่ชอบอะไร",
    ] {
        if let Some(who) = th.strip_suffix(tail) {
            let who = SELF_TH.iter().find_map(|s| who.strip_suffix(s)).unwrap_or(who);
            let who = who.strip_suffix("ของ").unwrap_or(who);
            if !who.is_empty() && who.chars().count() <= 20 {
                return Some(Question::Person(who.to_string()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(s: &str) -> Vec<(String, String)> {
        hear(s)
            .said
            .into_iter()
            .filter_map(|x| match x {
                Said::Fact { topic, value } => Some((topic, value)),
                _ => None,
            })
            .collect()
    }

    fn fact(topic: &str, value: &str) -> (String, String) {
        (topic.to_string(), value.to_string())
    }

    #[test]
    fn names() {
        assert_eq!(facts("Call me Sam"), [fact(topic::NAME, "sam")]);
        assert_eq!(facts("เรียกฉันว่าแซมนะ"), [fact(topic::NAME, "แซม")]);
        assert_eq!(facts("ผมชื่อ แซม ครับ"), [fact(topic::NAME, "แซม")]);
        assert_eq!(facts("my name is Sam"), [fact(topic::NAME, "sam")]);
        assert!(facts("ฉันชื่ออะไร").is_empty());
        assert!(facts("what's my name?").is_empty());
        assert!(hear("เรียกฉันว่าแซมนะ").only);
    }

    #[test]
    fn allergies_and_food() {
        assert_eq!(facts("แพ้กุ้ง"), [fact(topic::ALLERGY, "กุ้ง")]);
        assert_eq!(facts("ฉันแพ้กุ้งกับปู"), [fact(topic::ALLERGY, "กุ้ง"), fact(topic::ALLERGY, "ปู")]);
        assert_eq!(
            facts("I'm allergic to shrimp and peanuts"),
            [fact(topic::ALLERGY, "shrimp"), fact(topic::ALLERGY, "peanuts")]
        );
        assert_eq!(facts("I have a peanut allergy"), [fact(topic::ALLERGY, "peanuts")]);
        assert_eq!(facts("แพ้ยาพารา"), [fact(topic::ALLERGY, "ยาพารา")]);
        assert_eq!(facts("ฉันไม่กินหมู"), [fact(topic::AVOID, "หมู")]);
        assert_eq!(facts("กินเผ็ดไม่ได้"), [fact(topic::AVOID, "เผ็ด")]);
        assert_eq!(facts("I don't eat pork or beef"), [fact(topic::AVOID, "pork"), fact(topic::AVOID, "beef")]);
        assert_eq!(facts("I'm vegetarian"), [fact(topic::AVOID, "meat")]);
        assert_eq!(facts("กินเจ"), [fact(topic::AVOID, "เนื้อสัตว์")]);
        // losing a game, not having eaten yet, someone else, a question
        assert!(facts("ทีมฉันแพ้อีกแล้ว").is_empty());
        assert!(facts("ยังไม่กินข้าวเลย").is_empty());
        assert!(facts("แพ้กุ้งไหม").is_empty());
        assert!(facts("ไม่แพ้อะไรเลย").is_empty());
    }

    #[test]
    fn statement_or_more() {
        let h = hear("ฉันแพ้กุ้ง กินอะไรดี");
        assert_eq!(h.said.len(), 1);
        assert!(!h.only, "the question is left for the tools");
        assert!(hear("แพ้กุ้งนะครับ").only);
        assert!(!hear("I'm allergic to shrimp, what can I cook tonight?").only);
        assert!(hear("by the way, I'm allergic to shrimp").only);
    }

    #[test]
    fn dates() {
        assert_eq!(facts("วันเกิดแม่ 12 สิงหา"), [fact("วันเกิด_แม่", "12 aug")]);
        assert_eq!(facts("วันเกิดฉันคือวันที่ 3 มีนาคม 2533"), [fact(topic::BIRTHDAY, "3 mar")]);
        assert_eq!(facts("แม่เกิดวันที่ 12 ส.ค."), [fact("วันเกิด_แม่", "12 aug")]);
        assert_eq!(facts("ฉันเกิด 1 มกรา"), [fact(topic::BIRTHDAY, "1 jan")]);
        assert_eq!(facts("my birthday is August 12th"), [fact(topic::BIRTHDAY, "12 aug")]);
        assert_eq!(facts("Mom's birthday is 12 Aug"), [fact("วันเกิด_แม่", "12 aug")]);
        assert_eq!(facts("my mom's birthday is on the 3rd of March"), [fact("วันเกิด_แม่", "3 mar")]);
        assert_eq!(facts("วันเกิดคุณแม่ 12 สิงหา"), [fact("วันเกิด_แม่", "12 aug")]);
        assert_eq!(facts("วันครบรอบแต่งงาน 3 มี.ค."), [fact("วันครบรอบ_แต่งงาน", "3 mar")]);
        assert_eq!(facts("our anniversary is 14/2"), [fact(topic::ANNIVERSARY, "14 feb")]);
        assert!(hear("วันเกิดแม่ 12 สิงหา").only);
        assert!(facts("วันเกิดแม่วันไหน").is_empty());
        assert!(facts("when is mom's birthday?").is_empty());
    }

    #[test]
    fn waking() {
        assert_eq!(facts("ปกติตื่นหกโมงครึ่ง"), [fact(topic::WAKE, "06:30")]);
        assert_eq!(facts("ฉันตื่นตีห้า"), [fact(topic::WAKE, "05:00")]);
        assert_eq!(facts("I usually wake up at 6:30"), [fact(topic::WAKE, "06:30")]);
        assert_eq!(facts("i wake up at 7"), [fact(topic::WAKE, "07:00")]);
        assert!(facts("ฉันตื่นสาย").is_empty());
    }

    #[test]
    fn likes() {
        assert_eq!(hear("ฉันชอบส้มตำ").said, [Said::Like("ส้มตำ".into())]);
        assert_eq!(hear("ไม่ชอบเผ็ด").said, [Said::Dislike("เผ็ด".into())]);
        assert_eq!(hear("I love jazz and coffee").said, [Said::Like("jazz".into()), Said::Like("coffee".into())]);
        assert_eq!(hear("I don't like horror movies").said, [Said::Dislike("horror movies".into())]);
        assert!(hear("ชอบไหม").said.is_empty());
        assert!(hear("ฉันชอบลืมของ").said.is_empty());
        assert!(hear("I like it").said.is_empty());
        assert!(hear("I'd like to book a table").said.is_empty());
    }

    #[test]
    fn ordinary_messages_say_nothing() {
        for s in [
            "แนะนำหนังสือแนวสืบสวนให้หน่อย",
            "what's the weather like?",
            "เมื่อวานแม่ไปตลาด",
            "split 1,200 by 4",
            "ใครชนะ ใครแพ้",
            "ทีมฉันแพ้ปลา",
            "she doesn't eat pork",
            "ลูกชอบร้องไห้ตอนกลางคืน",
            "แฟนผมเป็นคนน่ารัก",
            "แม่ชื่ออะไรนะ",
            "ขนุนแพ้ปู",
            "my friend likes it",
        ] {
            assert!(hear(s).said.is_empty(), "{s}: {:?}", hear(s).said);
        }
    }

    /// The people in the user's life: names, then facts about them by name or by relation.
    #[test]
    fn people() {
        assert_eq!(facts("แฟนผมชื่อขนุน"), [fact("ชื่อ_แฟน", "ขนุน")]);
        assert_eq!(facts("ผมมีแฟนชื่อขนุนนะ"), [fact("ชื่อ_แฟน", "ขนุน")]);
        assert_eq!(facts("แฟนผมชื่อขนุนเป็นคนน่ารัก"), [fact("ชื่อ_แฟน", "ขนุน")]);
        assert_eq!(facts("ขนุนเป็นแฟนผม"), [fact("ชื่อ_แฟน", "ขนุน")]);
        // other ways to say it
        for s in ["แฟนผมเค้าชื่อขนุน", "ผมมีแฟนแล้วนะ ชื่อขนุน", "แฟนผมคือขนุน", "ขนุนคือแฟนผมเอง", "นี่ขนุนแฟนผม", "ขนุนแฟนผมเอง"]
        {
            assert_eq!(facts(s), [fact("ชื่อ_แฟน", "ขนุน")], "{s}");
        }
        for s in ["กินข้าวกับแฟนผม", "คิดถึงแฟนผม", "แม่ผมคือคนที่ดีที่สุด", "ห่วงแฟนผมเอง", "รักแฟนผมเอง"]
        {
            assert_eq!(facts(s), [], "{s}");
        }
        // a remark after it needs no answer (and gives the AI nothing to praise); a question or a request does
        assert!(hear("แฟนผมชื่อขนุน น่ารักมาก").only);
        assert!(hear("แฟนผมชื่อขนุนนะ จำไว้ด้วย").only);
        assert!(!hear("แพ้กุ้ง กินอะไรดี").only);
        assert!(!hear("แพ้กุ้ง ช่วยแนะนำร้านหน่อย").only);
        assert!(!hear("I'm allergic to shrimp, can you suggest a dinner").only);
        assert_eq!(facts("my girlfriend's name is Mint"), [fact("ชื่อ_แฟน", "mint")]);
        assert_eq!(facts("Mint is my girlfriend"), [fact("ชื่อ_แฟน", "mint")]);
        assert_eq!(facts("ที่บ้านมีแมวชื่อส้ม"), [fact("ชื่อ_แมว", "ส้ม")]);
        assert_eq!(facts("ลูกชายชื่อต้น"), [fact("ชื่อ_ลูก", "ต้น")]);
        assert_eq!(facts("i have a dog named Bo"), [fact("ชื่อ_หมา", "bo")]);
        assert!(hear("แฟนผมชื่อขนุน").only);
        assert!(topic::is_list("ชื่อ_แมว") && !topic::is_list("ชื่อ_แฟน"));
        // what they eat and like
        assert_eq!(facts("แม่แพ้กุ้ง"), [fact("แพ้_แม่", "กุ้ง")]);
        assert_eq!(facts("พ่อผมไม่กินหมู"), [fact("ไม่กิน_พ่อ", "หมู")]);
        assert_eq!(facts("my brother doesn't eat pork"), [fact("ไม่กิน_พี่น้อง", "pork")]);
        assert_eq!(facts("my mom is allergic to peanuts"), [fact("แพ้_แม่", "peanuts")]);
        assert_eq!(facts("แฟนผมชอบกุหลาบ"), [fact("ชอบ_แฟน", "กุหลาบ")]);
        assert_eq!(facts("ลูกฉันชอบการ์ตูน"), [fact("ชอบ_ลูก", "การ์ตูน")]);
        assert_eq!(facts("my partner doesn't like durian"), [fact("ไม่ชอบ_แฟน", "durian")]);
        assert_eq!(facts("my dad loves jazz"), [fact("ชอบ_พ่อ", "jazz")]);
        // a name Jaimi knows is that person
        let known = [
            Person { rel: "แฟน".into(), name: "ขนุน".into() },
            Person { rel: "แมว".into(), name: "ส้ม".into() },
            Person { rel: "แฟน".into(), name: "mint".into() },
        ];
        let with = |s: &str| -> Vec<(String, String)> {
            hear_knowing(s, false, &known)
                .said
                .into_iter()
                .filter_map(|s| match s {
                    Said::Fact { topic, value } => Some((topic, value)),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(with("ขนุนแพ้ปู"), [fact("แพ้_แฟน", "ปู")]);
        assert_eq!(with("วันเกิดขนุน 3 มีนา"), [fact("วันเกิด_แฟน", "3 mar")]);
        assert_eq!(with("ส้มไม่กินปลา"), [fact("ไม่กิน_ส้ม", "ปลา")], "one of the cats goes by name");
        assert_eq!(with("Mint is allergic to crab"), [fact("แพ้_แฟน", "crab")]);
        assert!(hear_knowing("ชอบขนุน", false, &known).said.is_empty(), "the person, not the fruit");
        assert_eq!(hear("ชอบขนุน").said, [Said::Like("ขนุน".into())], "the fruit");
    }

    #[test]
    fn questions_about_people() {
        use Question::*;
        let person = |s: &str| Some(Person(s.into()));
        assert_eq!(question("แฟนผมชื่ออะไร"), person("แฟน"));
        assert_eq!(question("จำได้ไหมว่าแฟนผมชื่ออะไร"), person("แฟน"));
        assert_eq!(question("do you remember my girlfriend's name?"), person("girlfriend"));
        assert_eq!(question("แฟนชื่ออะไรนะ"), person("แฟน"));
        assert_eq!(question("ขนุนคือใคร"), person("ขนุน"));
        assert_eq!(question("แม่แพ้อะไรบ้าง"), person("แม่"));
        assert_eq!(question("who is Mint?"), person("mint"));
        assert_eq!(question("what's my girlfriend's name"), person("girlfriend"));
        assert_eq!(question("what is my mom allergic to"), person("mom"));
        assert_eq!(question("what does my dad like?"), person("dad"));
        assert_eq!(question("ผมทำงานอะไร"), Some(Job));
        assert_eq!(question("where do I live"), Some(Home));
        // the user, not someone
        assert_eq!(question("ฉันแพ้อะไร"), Some(Allergies));
        assert_eq!(question("what am i allergic to"), Some(Allergies));
        assert_eq!(question("ทำงานอะไร"), None, "could be about Jaimi");
    }

    #[test]
    fn who_made_jaimi() {
        let maker = || vec![fact(topic::MAKER, topic::ME)];
        for t in [
            "ผมเป็นคนสร้างไจ๋มิ",
            "ผมเป็นคนสร้างเธอนะ",
            "ฉันสร้างเธอขึ้นมาเอง",
            "ผมคือคนที่สร้างเธอ",
            "เราเป็นคนเขียนไจ๋มิเองแหละ",
            "ผมสร้างเธอเองนะ รู้ไหม",
            "ไจ๋มิ ผมเป็นคนสร้างเธอ",
            "I made you",
            "I'm your creator!",
            "Jaimi, I created you.",
        ] {
            assert_eq!(facts(t), maker(), "{t}");
        }
        for t in ["ผมสร้างเธอใช่ไหม", "ใครสร้างเธอ", "ผมเป็นคนสร้างเว็บ", "I made you a cake", "who made you"]
        {
            assert_eq!(facts(t), vec![], "{t}");
        }
    }

    #[test]
    fn work_and_home() {
        assert_eq!(facts("ผมเป็นโปรแกรมเมอร์"), [fact(topic::JOB, "โปรแกรมเมอร์")]);
        assert_eq!(facts("ฉันทำงานเป็นพยาบาล"), [fact(topic::JOB, "พยาบาล")]);
        assert_eq!(facts("I work as a nurse"), [fact(topic::JOB, "nurse")]);
        assert_eq!(facts("I'm a teacher"), [fact(topic::JOB, "teacher")]);
        assert_eq!(facts("ผมอาศัยอยู่ที่เชียงใหม่"), [fact(topic::HOME, "เชียงใหม่")]);
        assert_eq!(facts("I live in Chiang Mai"), [fact(topic::HOME, "chiang mai")]);
        assert!(facts("แม่เป็นครู").is_empty());
        assert!(facts("I'm a little tired").is_empty());
        assert!(facts("ผมเป็นหมอได้ไหม").is_empty());
    }

    #[test]
    fn questions() {
        use Question::*;
        for (s, q) in [
            ("what do you remember?", Everything),
            ("จำอะไรไว้บ้าง", Everything),
            ("รู้อะไรเกี่ยวกับฉันบ้าง", Everything),
            ("what am I allergic to?", Allergies),
            ("ฉันแพ้อะไรบ้าง", Allergies),
            ("แพ้อะไร", Allergies),
            ("ไม่กินอะไรบ้าง", Avoid),
            ("what's my name?", Name),
            ("ฉันชื่ออะไร", Name),
            ("when is my birthday?", Birthday(None)),
            ("วันเกิดฉันวันไหน", Birthday(None)),
            ("when is mom's birthday?", Birthday(Some("mom".into()))),
            ("วันเกิดแม่วันไหน", Birthday(Some("แม่".into()))),
            ("แม่เกิดวันไหน", Birthday(Some("แม่".into()))),
            ("วันครบรอบเมื่อไหร่", Anniversary),
            ("ฉันตื่นกี่โมง", Wake),
            ("what do you remember about coffee", About("coffee".into())),
        ] {
            assert_eq!(question(s), Some(q), "{s}");
        }
        for s in ["ชื่ออะไร", "แนะนำอาหารให้คนแพ้กุ้งหน่อย", "what do you know about black holes", "วันเกิดแม่ 12 สิงหา"]
        {
            assert_eq!(question(s), None, "{s}");
        }
    }

    /// What the README shows people to type.
    #[test]
    fn readme_examples() {
        for said in [
            "I'm allergic to shrimp",
            "my mom's birthday is 12 August",
            "call me Sam",
            "ฉันแพ้กุ้ง",
            "วันเกิดแม่ 12 สิงหา",
            "เรียกฉันว่าแซม",
        ] {
            let h = hear(said);
            assert!(h.only && !h.said.is_empty(), "{said} -> {h:?}");
        }
        assert_eq!(question("what do you know about me?"), Some(Question::Everything));
        assert_eq!(question("รู้อะไรเกี่ยวกับฉันบ้าง"), Some(Question::Everything));
        assert_eq!(question("what am I allergic to?"), Some(Question::Allergies));
        assert_eq!(question("ฉันแพ้อะไร"), Some(Question::Allergies));
        assert!(
            matches!(question("when is mom's birthday?"), Some(Question::Birthday(Some(w))) if same_person(&w, "แม่"))
        );
        assert!(matches!(question("วันเกิดแม่วันไหน"), Some(Question::Birthday(Some(w))) if w == "แม่"));
    }

    #[test]
    fn service_charge() {
        assert_eq!(facts("ปกติจ่ายค่าบริการ 10%"), [fact(topic::SERVICE, "10%")]);
        assert_eq!(facts("I usually pay a 10% service charge"), [fact(topic::SERVICE, "10%")]);
        let told: Vec<_> = hear_told("service charge 10%").said;
        assert_eq!(told, [Said::Fact { topic: topic::SERVICE.into(), value: "10%".into() }]);
        assert!(facts("split 1,200 by 4 with 10% service").is_empty(), "a bill, not a habit");
        assert!(same_person("แม่", "Mom") && same_person("คุณแม่", "แม่") && !same_person("แม่", "พ่อ"));
        assert_eq!(Day { day: 12, month: 8 }.text(true), "12 ส.ค.");
        assert_eq!(Day { day: 12, month: 8 }.text(false), "12 Aug");
    }

    #[test]
    fn days() {
        let d = Day::parse("12 aug").unwrap();
        assert_eq!(d, Day { day: 12, month: 8 });
        assert_eq!(d.value(), "12 aug");
        assert_eq!(Day::parse("12_aug"), Some(d));
        assert_eq!(Day::new(30, 2), None);
        // 2026-12-04 in Bangkok
        let now = Now { unix: 1_796_385_600, offset: 7 * 3600 };
        assert_eq!(Day { day: 4, month: 12 }.next(now), (2026, 0), "today");
        assert_eq!(Day { day: 5, month: 12 }.next(now), (2026, 1));
        assert_eq!(Day { day: 1, month: 1 }.next(now), (2027, 28));
        assert_eq!(Day { day: 29, month: 2 }.next(now), (2027, 86), "28 Feb in 2027");
    }

    #[test]
    fn food_names() {
        assert_eq!(canonical("กุ้ง"), Some("shrimp"));
        assert_eq!(canonical("Prawns"), Some("shrimp"));
        assert_eq!(food_name("กุ้ง", false), "shrimp");
        assert_eq!(food_name("shrimp", true), "กุ้ง");
        assert_eq!(food_name("ยาพารา", false), "ยาพารา");
        assert_eq!(topic::birthday_of("วันเกิด_แม่"), Some("แม่"));
        assert_eq!(topic::birthday_of("วันเกิด"), Some(""));
        assert_eq!(topic::birthday_of("วันครบรอบ"), None);
    }
}

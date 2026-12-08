//! Jaimi's everyday tools: small answers worked out on the user's own machine, with no AI and no network.
//!
//! [`run`] takes what the user typed (Thai or English) and returns an [`Answer`] when one of the tools knows what
//! to do with it, or `None` so the app can try something else (the AI, if the user set one up).
//!
//! | module      | understands, for example                                                     |
//! |-------------|-------------------------------------------------------------------------------|
//! | [`calc`]    | `1,250 * 12 + 7%`, `15% of 80`, `30 is what % of 120`                         |
//! | [`units`]   | `5 km to mi`, `1 ไร่ กี่ตารางเมตร`, `100 f to c`                                |
//! | [`money`]   | `vat 1,070`, `20% off 1,500`, `split 1,200 by 4`, `cost 80 price 120`, loans    |
//! | [`baht`]    | `baht text 1,234.50` (Thai cheque wording, like Excel's BAHTTEXT)            |
//! | [`dates`]   | `days until 31/12`, `in 30 days`, `what day is 1/1/2027`, `พ.ศ. 2569`          |
//! | [`clock`]   | `time in Tokyo`, `9am New York` (daylight saving included)                    |
//! | [`text`]    | `count …`, `snake Hello World`, `fix l;ylfu` (typed in the wrong layout)       |
//! | [`dev`]     | `uuid`, `base64 …`, `url encode …`, `timestamp`, `hex 255`, `password 20`       |
//! | [`design`]  | `#f5bec8`, `rgb(245, 190, 200)`, `24px to rem`, `1920x1080`, `16:9 width 1280`  |
//! | [`fun`]     | `flip a coin`, `roll 2d6`, `pick tea, coffee`, `what should I eat`             |
//! | [`health`]  | `bmi 170 65`, `wake up at 6:30`, `sleep now` (90-minute sleep cycles)          |
//!
//! Each module has a `run` function and its own tests. To add a tool: write a module with
//! `pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer>`, add it to [`run`] (more specific tools go
//! first: [`calc`] and [`units`] are the most eager), and give it tests in both languages.

pub mod baht;
pub mod calc;
pub mod cards;
pub mod clock;
pub mod dates;
pub mod design;
pub mod dev;
pub mod fun;
pub mod health;
pub mod money;
pub mod num;
pub mod skill;
pub mod text;
pub mod units;

/// The language to answer in. Commands are understood in both, whatever this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Th,
}

impl Lang {
    /// `en` or `th`, whichever matches.
    pub fn pick<'a>(self, en: &'a str, th: &'a str) -> &'a str {
        match self {
            Lang::En => en,
            Lang::Th => th,
        }
    }
}

/// What the user told Jaimi about themselves (its memory), for the tools that can use it. Everything is optional.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    /// The service charge they usually add when splitting a bill, in percent.
    pub service: Option<f64>,
    /// When they usually wake up: (hour, minute).
    pub wake: Option<(u8, u8)>,
    /// What they are allergic to or don't eat, as English ids (`shrimp`, `pork`, `seafood`, `meat`, `spicy food`).
    pub avoid: Vec<String>,
}

/// What a tool may need from the app.
pub struct Ctx<'a> {
    pub lang: Lang,
    /// Unix seconds now.
    pub now: i64,
    /// The local UTC offset in seconds (Bangkok: 25200).
    pub offset: i32,
    /// 64 fresh random bits per call, from the operating system (passwords and UUIDs need good ones).
    pub random: &'a mut dyn FnMut() -> u64,
    /// What Jaimi remembers about the user.
    pub known: &'a Known,
}

impl Ctx<'_> {
    /// A random number in `0..n` (n > 0), without modulo bias. Values in the uneven top of the range are drawn
    /// again (with a real generator that is almost never needed); a generator stuck up there still ends after
    /// 64 draws.
    pub fn below(&mut self, n: u64) -> u64 {
        let n = n.max(1);
        let zone = u64::MAX - u64::MAX % n;
        let mut r = (self.random)();
        for _ in 0..64 {
            if r < zone {
                break;
            }
            r = (self.random)();
        }
        r % n
    }
}

/// A worked-out answer.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Answer {
    /// The result, shown large: `40`, `3.107 mi`, `หนึ่งพันบาทถ้วน`.
    pub title: String,
    /// How it got there or more about it; may be empty.
    pub body: String,
    /// What a copy button copies: the bare result.
    pub copy: String,
    /// A color to show next to the answer (the color tools), as 0xRRGGBB.
    pub swatch: Option<u32>,
    /// The answer used something from [`Known`]: the app says so beside it.
    pub remembered: bool,
    /// The same sum as a skill, the main number typed each time ([`skill`] lines after the name line, with a
    /// `check:` of this answer): the app offers to keep it.
    pub recipe: Option<String>,
}

impl Answer {
    pub fn new(title: impl Into<String>, body: impl Into<String>, copy: impl Into<String>) -> Self {
        Answer {
            title: title.into(),
            body: body.into(),
            copy: copy.into(),
            swatch: None,
            remembered: false,
            recipe: None,
        }
    }

    pub(crate) fn with_recipe(mut self, recipe: String) -> Self {
        self.recipe = Some(recipe);
        self
    }
}

/// The user's words, ready for the tools.
pub struct Query<'a> {
    /// As typed, trimmed (case kept: text tools need it).
    pub raw: &'a str,
    /// Lower-case, Thai digits as 0-9, single spaces, the wake word and polite words off the ends.
    pub text: String,
}

impl<'a> Query<'a> {
    pub fn new(raw: &'a str) -> Self {
        Query { raw: strip_lead(raw.trim()), text: clean(raw) }
    }

    /// The raw text after the first of `prefixes` (matched without case), trimmed; None if none matches.
    pub fn after(&self, prefixes: &[&str]) -> Option<&'a str> {
        let low = self.raw.to_lowercase();
        // lower-casing can change byte lengths only outside ASCII and Thai, which the prefixes don't use
        if low.len() != self.raw.len() {
            return None;
        }
        prefixes
            .iter()
            .find_map(|p| low.starts_with(p).then(|| self.raw[p.len()..].trim_start_matches([' ', ':', ',']).trim()))
    }
}

/// Words that may open a request and mean nothing to the tools: the wake word and "please".
const LEAD: &[&str] = &["นี่ ไจ๋มิ", "นี่ไจ๋มิ", "ไจ๋มิ", "ไจมิ", "นี่ เจมี่", "นี่เจมี่", "เจมี่", "hey jaimi", "jaimi", "ช่วย", "please"];
/// Words that may close one: Thai polite particles, "please", a question mark.
const TAIL: &[&str] = &["ครับ", "ค่ะ", "คะ", "นะ", "หน่อย", "ด้วย", "จ้า", "please", "?"];

/// `s` without the words in [`LEAD`] at its start (any case). English words must end there: "pleased" stays.
fn strip_lead(mut s: &str) -> &str {
    loop {
        let before = s.len();
        for w in LEAD {
            let n = w.len();
            if s.len() >= n
                && s.is_char_boundary(n)
                && s[..n].eq_ignore_ascii_case(w)
                && (!w.is_ascii() || num::word_end(&s[n..]))
            {
                s = s[n..].trim_start_matches([' ', ',']);
            }
        }
        if s.len() == before {
            return s;
        }
    }
}

/// Lower-case ASCII, Thai digits as 0-9, single spaces, and the words in [`LEAD`] and [`TAIL`] taken off the ends.
pub fn clean(input: &str) -> String {
    let s: String = input
        .chars()
        .map(|c| match c {
            '๐'..='๙' => char::from(b'0' + (c as u32 - '๐' as u32) as u8),
            c => c.to_ascii_lowercase(),
        })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut s = strip_lead(&s).to_string();
    loop {
        let before = s.len();
        for w in TAIL {
            if let Some(r) = s.strip_suffix(w) {
                // an English word must start there: "displease" stays
                if w.is_ascii()
                    && w.starts_with(|c: char| c.is_ascii_alphabetic())
                    && r.ends_with(|c: char| c.is_ascii_alphanumeric())
                {
                    continue;
                }
                s = r.trim_end().to_string();
            }
        }
        if s.len() == before {
            return s;
        }
    }
}

/// Every tool, most specific first. The first that knows the words answers.
pub fn run(input: &str, ctx: &mut Ctx) -> Option<Answer> {
    let q = Query::new(input);
    if q.text.is_empty() {
        return None;
    }
    const TOOLS: &[fn(&Query, &mut Ctx) -> Option<Answer>] = &[
        baht::run,
        text::run,
        dev::run,
        design::run,
        health::run,
        money::run,
        dates::run,
        clock::run,
        fun::run,
        units::run,
        calc::run,
    ];
    TOOLS.iter().find_map(|tool| tool(&q, ctx))
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// Run with a fixed clock (2026-12-05 10:00 in Bangkok) and a fixed random stream.
    pub fn ask(lang: Lang, input: &str) -> Option<Answer> {
        ask_knowing(lang, input, &Known::default())
    }

    /// The same, with something remembered about the user.
    pub fn ask_knowing(lang: Lang, input: &str, known: &Known) -> Option<Answer> {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut random = move || {
            // splitmix64
            seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        };
        let mut ctx = Ctx { lang, now: 1_796_439_600, offset: 7 * 3600, random: &mut random, known };
        run(input, &mut ctx)
    }

    pub fn title(lang: Lang, input: &str) -> String {
        ask(lang, input).map(|a| a.title).unwrap_or_else(|| "<none>".into())
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn the_test_clock_is_saturday_morning_in_bangkok() {
        // 1_796_439_600 = 2026-12-05 03:00 UTC = 10:00 in Bangkok
        let (y, m, d) = dates::civil((1_796_439_600 + 7 * 3600) / 86_400);
        assert_eq!((y, m, d), (2026, 12, 5));
        assert_eq!(dates::weekday(dates::days_from_civil(2026, 12, 5)), 5, "Saturday");
    }

    #[test]
    fn plain_chat_is_left_alone() {
        for s in ["hello", "สวัสดี", "recommend a good book", "แนะนำหนังสือหน่อย", "what's the weather like", "5", "2026"]
        {
            assert_eq!(ask(Lang::En, s), None, "{s}");
        }
    }

    #[test]
    fn cleans_the_ends() {
        assert_eq!(clean("นี่ เจมี่ ๒๕ + ๑๗ หน่อยครับ"), "25 + 17");
        assert_eq!(clean("นี่ไจ๋มิ 25 + 17 หน่อย"), "25 + 17");
        assert_eq!(clean("Please convert 5 KM?"), "convert 5 km");
        assert_eq!(clean("pleased to meet you"), "pleased to meet you");
        assert_eq!(Query::new("Hey Jaimi, snake Hello").raw, "snake Hello");
    }

    #[test]
    fn prefixes_keep_the_case() {
        let q = Query::new("Snake Hello World");
        assert_eq!(q.after(&["snake "]), Some("Hello World"));
        assert_eq!(q.after(&["camel "]), None);
    }
}

//! Text helpers: count words and characters, change case (UPPER, lower, Title, Sentence, snake_case, kebab-case,
//! camelCase, PascalCase, CONSTANT_CASE), make a URL slug, lorem ipsum, and fix text typed on the wrong keyboard
//! layout (Thai Kedmanee and US QWERTY, both ways: `l;ylfu` → `สวัสดี`).

use crate::num;
use crate::{Answer, Ctx, Lang, Query};

/// Prefixes that ask for it, the change, and its name.
type CaseTool = (&'static [&'static str], fn(&str) -> String, &'static str);

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let lang = ctx.lang;
    if let Some(s) = q.after(&["fix layout ", "fix keyboard ", "fix ", "แก้ภาษา ", "แก้แป้น ", "แก้คีย์บอร์ด ", "แปลงแป้น "])
    {
        return (!s.is_empty()).then(|| layout(s, lang));
    }
    if let Some(s) = q.after(&["word count ", "count words ", "count ", "นับคำ ", "นับตัวอักษร ", "นับ "])
    {
        return (!s.is_empty()).then(|| count(s, lang));
    }
    if let Some(n) = lorem(q) {
        return Some(n);
    }
    #[rustfmt::skip]
    let cases: &[CaseTool] = &[
        (&["uppercase ", "upper case ", "upper ", "ตัวพิมพ์ใหญ่ ", "ตัวใหญ่ "], |s| s.to_uppercase(), "UPPER CASE"),
        (&["lowercase ", "lower case ", "lower ", "ตัวพิมพ์เล็ก ", "ตัวเล็ก "], |s| s.to_lowercase(), "lower case"),
        (&["title case ", "titlecase ", "title "], title_case, "Title Case"),
        (&["sentence case ", "sentence "], sentence_case, "Sentence case"),
        (&["snake case ", "snake_case ", "snake "], |s| join(s, "_", Case::Lower), "snake_case"),
        (&["kebab case ", "kebab-case ", "kebab "], |s| join(s, "-", Case::Lower), "kebab-case"),
        (&["constant case ", "constant ", "screaming snake "], |s| join(s, "_", Case::Upper), "CONSTANT_CASE"),
        (&["camel case ", "camelcase ", "camel "], |s| join(s, "", Case::Camel), "camelCase"),
        (&["pascal case ", "pascalcase ", "pascal "], |s| join(s, "", Case::Pascal), "PascalCase"),
        (&["slug ", "slugify ", "url slug "], |s| join(s, "-", Case::Lower), "url-slug"),
    ];
    for (prefixes, f, name) in cases {
        if let Some(s) = q.after(prefixes) {
            if s.is_empty() {
                return None;
            }
            let out = f(s);
            return Some(Answer::new(out.clone(), *name, out));
        }
    }
    None
}

fn count(s: &str, lang: Lang) -> Answer {
    let chars = s.chars().count();
    let no_space = s.chars().filter(|c| !c.is_whitespace()).count();
    let words = s.split_whitespace().count();
    let lines = s.lines().count().max(1);
    let thai = s.chars().any(is_thai);
    // Thai has no spaces between words, so it is counted in characters
    let title = match (lang, thai) {
        (Lang::En, false) => format!("{} word{}", num::int(words as i64), if words == 1 { "" } else { "s" }),
        (Lang::En, true) => format!("{} characters", num::int(chars as i64)),
        (Lang::Th, false) => format!("{} คำ", num::int(words as i64)),
        (Lang::Th, true) => format!("{} ตัวอักษร", num::int(chars as i64)),
    };
    let mut body = match lang {
        Lang::En => format!(
            "{chars} characters · {no_space} without spaces · {lines} line{}",
            if lines == 1 { "" } else { "s" }
        ),
        Lang::Th => format!("{chars} ตัวอักษร · ไม่นับช่องว่าง {no_space} · {lines} บรรทัด"),
    };
    if !thai && words >= 50 {
        let mins = (words as f64 / 200.0).ceil() as i64;
        body += &match lang {
            Lang::En => format!(" · about {mins} min to read"),
            Lang::Th => format!(" · อ่านประมาณ {mins} นาที"),
        };
    }
    let n = if thai { chars } else { words };
    Answer::new(title, body, n.to_string())
}

/// `lorem`, `lorem 30`, `lorem ipsum 3 paragraphs`, `ข้อความตัวอย่าง 50 คำ`
fn lorem(q: &Query) -> Option<Answer> {
    let t = q.text.as_str();
    if !(t.starts_with("lorem")
        || t.starts_with("ข้อความตัวอย่าง")
        || t.starts_with("dummy text")
        || t.starts_with("placeholder text"))
    {
        return None;
    }
    const WORDS: &str = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et \
        dolore magna aliqua ut enim ad minim veniam quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo \
        consequat duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur \
        excepteur sint occaecat cupidatat non proident sunt in culpa qui officia deserunt mollit anim id est laborum";
    let words: Vec<&str> = WORDS.split_whitespace().collect();
    let n = num::all(t).first().map_or(50.0, |v| *v).clamp(1.0, 2000.0) as usize;
    let paragraphs = t.contains("paragraph") || t.contains("ย่อหน้า");
    let (count, per) = if paragraphs { (n.min(20) * 60, 60) } else { (n, usize::MAX) };
    let mut out = String::new();
    for i in 0..count {
        let w = words[i % words.len()];
        let start = i == 0 || (paragraphs && i % per == 0) || out.ends_with(". ");
        if paragraphs && i > 0 && i % per == 0 {
            let keep = out.trim_end().trim_end_matches('.').len();
            out.truncate(keep);
            out.push_str(".\n\n");
        }
        if start {
            let mut c = w.chars();
            out.extend(c.next().map(|f| f.to_ascii_uppercase()));
            out.push_str(c.as_str());
        } else {
            out.push_str(w);
        }
        // a full stop every 12 words or so keeps it readable
        out.push_str(if i % 12 == 11 && i + 1 < count { ". " } else { " " });
    }
    let out = format!("{}.", out.trim_end().trim_end_matches('.'));
    let title = out.split_whitespace().take(6).collect::<Vec<_>>().join(" ") + " …";
    Some(Answer::new(title, out.clone(), out))
}

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Lower,
    Upper,
    Camel,
    Pascal,
}

/// Words in `s`: split at spaces and punctuation, and inside camelCase and HTTPServer.
pub fn words(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() && !is_thai(c) {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1).copied();
        let boundary = c.is_uppercase()
            && prev.is_some_and(|p| {
                p.is_lowercase() || p.is_ascii_digit() || (p.is_uppercase() && next.is_some_and(char::is_lowercase))
            });
        if boundary && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect())
}

fn join(s: &str, sep: &str, case: Case) -> String {
    words(s)
        .iter()
        .enumerate()
        .map(|(i, w)| match case {
            Case::Lower => w.to_lowercase(),
            Case::Upper => w.to_uppercase(),
            Case::Camel if i == 0 => w.to_lowercase(),
            Case::Camel | Case::Pascal => capital(w),
        })
        .collect::<Vec<_>>()
        .join(sep)
}

/// Every word capitalized, except short joining words in the middle.
fn title_case(s: &str) -> String {
    const SMALL: &[&str] =
        &["a", "an", "and", "as", "at", "but", "by", "for", "in", "nor", "of", "on", "or", "the", "to", "with"];
    let parts: Vec<&str> = s.split(' ').collect();
    let last = parts.len().saturating_sub(1);
    parts
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i != 0 && i != last && SMALL.contains(&w.to_lowercase().as_str()) {
                w.to_lowercase()
            } else {
                capital(w)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first letter of each sentence capitalized, the rest lower case.
fn sentence_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            start = false;
        } else {
            out.extend(c.to_lowercase());
        }
        if matches!(c, '.' | '!' | '?' | '\n') {
            start = true;
        }
    }
    out
}

pub fn is_thai(c: char) -> bool {
    ('\u{0e00}'..='\u{0e7f}').contains(&c)
}

/// US QWERTY keys, unshifted then shifted, in the same order as [`KEDMANEE`].
const QWERTY: &str = "`1234567890-=qwertyuiop[]\\asdfghjkl;'zxcvbnm,./~!@#$%^&*()_+QWERTYUIOP{}|ASDFGHJKL:\"ZXCVBNM<>?";
/// What the same keys type on the Thai Kedmanee layout (TIS 820-2538).
const KEDMANEE: &str = "_ๅ/-ภถุึคตจขชๆไำพะัีรนยบลฃฟหกดเ้่าสวงผปแอิืทมใฝ%+๑๒๓๔ู฿๕๖๗๘๙๐\"ฎฑธํ๊ณฯญฐ,ฅฤฆฏโฌ็๋ษศซ.()ฉฮฺ์?ฒฬฦ";

/// Text typed with the wrong layout, typed again with the other one. Mostly Thai in, English out; otherwise English
/// in, Thai out. Spaces and anything not on the keyboard stay as they are.
pub fn fix_layout(s: &str) -> String {
    let thai = s.chars().filter(|c| is_thai(*c)).count();
    let latin = s.chars().filter(char::is_ascii_alphabetic).count();
    let (from, to): (Vec<char>, Vec<char>) = if thai > latin {
        (KEDMANEE.chars().collect(), QWERTY.chars().collect())
    } else {
        (QWERTY.chars().collect(), KEDMANEE.chars().collect())
    };
    let to_latin = thai > latin;
    s.chars()
        .map(|c| {
            // going to English, the punctuation that the Thai layout types as itself stays put
            if to_latin && !is_thai(c) {
                return c;
            }
            from.iter().position(|f| *f == c).map_or(c, |i| to[i])
        })
        .collect()
}

fn layout(s: &str, lang: Lang) -> Answer {
    let fixed = fix_layout(s);
    let to_thai = fixed.chars().any(is_thai);
    let body = match (lang, to_thai) {
        (Lang::En, true) => "Typed with the English layout, meant for Thai",
        (Lang::En, false) => "Typed with the Thai layout, meant for English",
        (Lang::Th, true) => "พิมพ์ตอนแป้นเป็นภาษาอังกฤษ แปลงเป็นไทยแล้ว",
        (Lang::Th, false) => "พิมพ์ตอนแป้นเป็นภาษาไทย แปลงเป็นอังกฤษแล้ว",
    };
    Answer::new(fixed.clone(), body, fixed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang::{En, Th};
    use crate::testing::*;

    #[test]
    fn the_layouts_line_up() {
        assert_eq!(QWERTY.chars().count(), 94);
        assert_eq!(KEDMANEE.chars().count(), 94);
    }

    #[test]
    fn fixes_the_keyboard_layout() {
        assert_eq!(fix_layout("l;ylfu"), "สวัสดี");
        assert_eq!(fix_layout("ะำหะ"), "test");
        assert_eq!(fix_layout("l;ylfu8iy["), "สวัสดีครับ");
        assert_eq!(fix_layout("hello world"), "้ำสสน ไนพสก");
        assert_eq!(title(En, "fix l;ylfu"), "สวัสดี");
        assert_eq!(title(Th, "แก้ภาษา ะำหะ"), "test");
    }

    #[test]
    fn counts() {
        assert_eq!(title(En, "count the quick brown fox"), "4 words");
        assert_eq!(title(Th, "นับคำ hello world"), "2 คำ");
        assert_eq!(title(Th, "นับ สวัสดีครับ"), "10 ตัวอักษร");
    }

    #[test]
    fn changes_case() {
        assert_eq!(title(En, "snake Hello World"), "hello_world");
        assert_eq!(title(En, "camel hello big world"), "helloBigWorld");
        assert_eq!(title(En, "pascal user_id"), "UserId");
        assert_eq!(title(En, "kebab parseHTTPResponse"), "parse-http-response");
        assert_eq!(title(En, "constant max retries"), "MAX_RETRIES");
        assert_eq!(title(En, "title the lord of the rings"), "The Lord of the Rings");
        assert_eq!(title(En, "sentence HELLO THERE. HOW ARE YOU?"), "Hello there. How are you?");
        assert_eq!(title(En, "upper Jaimi"), "JAIMI");
        assert_eq!(title(En, "slug Hello, World! 2026"), "hello-world-2026");
    }

    #[test]
    fn lorem_ipsum() {
        let a = ask(En, "lorem 12").unwrap();
        assert_eq!(a.copy.split_whitespace().count(), 12);
        assert!(a.copy.starts_with("Lorem ipsum dolor"));
        assert!(a.copy.ends_with('.'));
    }
}

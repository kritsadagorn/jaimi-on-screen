//! English text to the phonemes of the Kitten TTS voices, following what the voices were trained on: Kitten's
//! `tts_norm.py` (numbers, times, dates, money and units spelled out), then misaki's English lexicon (Apache-2.0,
//! by hexgrad) with CMUdict (as converted by Kitten) for the words misaki lacks.
//!
//! What's left out: misaki tags each word's part of speech with spaCy, which picks between a few words' two
//! readings ("read" now and in the past); here every word gets its usual reading. Kitten's last resort for words
//! no dictionary has is a small neural network; here such words are sounded out by spelling rules.

use crate::lexicon::Lexicon;
use crate::numbers::{cardinal, ordinal, year};
use crate::text::{at, digits, edge, first_of, rewrite, run, text, word};

// ---------------------------------------------------------------------------------------------------------------
// Text normalisation (Kitten's tts_norm.py)
// ---------------------------------------------------------------------------------------------------------------

const MONTHS: [&str; 12] = [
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

const UNITS: &[(&str, &str)] = &[
    ("km", "kilometres"),
    ("mi", "miles"),
    ("cm", "centimetres"),
    ("mm", "millimetres"),
    ("kg", "kilograms"),
    ("lb", "pounds"),
    ("lbs", "pounds"),
    ("oz", "ounces"),
    ("ml", "millilitres"),
    ("l", "litres"),
    ("ft", "feet"),
    ("hr", "hours"),
    ("hrs", "hours"),
    ("min", "minutes"),
    ("mins", "minutes"),
    ("sec", "seconds"),
    ("secs", "seconds"),
    ("ms", "milliseconds"),
    ("gb", "gigabytes"),
    ("mb", "megabytes"),
    ("kb", "kilobytes"),
    ("tb", "terabytes"),
    ("hz", "hertz"),
    ("khz", "kilohertz"),
    ("mhz", "megahertz"),
    ("ghz", "gigahertz"),
    ("kw", "kilowatts"),
    ("mph", "miles per hour"),
    ("kph", "kilometres per hour"),
];

fn magnitude(c: char) -> Option<&'static str> {
    Some(match c.to_ascii_lowercase() {
        'k' => "thousand",
        'm' => "million",
        'b' => "billion",
        't' => "trillion",
        _ => return None,
    })
}

const ABBREV: &[(&str, &str)] = &[
    ("mr", "Mister"),
    ("mrs", "Missus"),
    ("ms", "Miss"),
    ("dr", "Doctor"),
    ("prof", "Professor"),
    ("rev", "Reverend"),
    ("hon", "Honourable"),
    ("ext", "extension"),
    ("approx", "approximately"),
    ("vs", "versus"),
    ("est", "estimated"),
    ("dept", "department"),
    ("univ", "university"),
    ("fig", "figure"),
    ("eq", "equation"),
    ("ref", "reference"),
    ("vol", "volume"),
    ("incl", "including"),
    ("excl", "excluding"),
    ("min", "minimum"),
    ("max", "maximum"),
    ("avg", "average"),
    ("mt", "mount"),
    ("ft", "fort"),
    ("appt", "appointment"),
    ("pp", "pages"),
    ("jr", "Junior"),
    ("sr", "Senior"),
    ("inc", "Incorporated"),
    ("ltd", "Limited"),
    ("corp", "Corporation"),
    ("mins", "minutes"),
    ("hrs", "hours"),
    ("wks", "weeks"),
    ("yrs", "years"),
];

/// Day and month abbreviations (with their dot; only in this case).
const DATES: &[(&str, &str)] = &[
    ("Mon", "Monday"),
    ("Tue", "Tuesday"),
    ("Tues", "Tuesday"),
    ("Wed", "Wednesday"),
    ("Weds", "Wednesday"),
    ("Thu", "Thursday"),
    ("Thur", "Thursday"),
    ("Thurs", "Thursday"),
    ("Fri", "Friday"),
    ("Sat", "Saturday"),
    ("Sun", "Sunday"),
    ("Jan", "January"),
    ("Feb", "February"),
    ("Mar", "March"),
    ("Apr", "April"),
    ("Jun", "June"),
    ("Jul", "July"),
    ("Aug", "August"),
    ("Sep", "September"),
    ("Sept", "September"),
    ("Oct", "October"),
    ("Nov", "November"),
    ("Dec", "December"),
];

const SYMBOLS: &[(&str, &str)] = &[
    ("%", " percent "),
    ("&", " and "),
    ("@", " at "),
    ("+", " plus "),
    ("=", " equals "),
    ("×", " times "),
    ("÷", " divided by "),
    ("<", " less than "),
    (">", " greater than "),
    ("~", " about "),
    ("°", " degrees "),
    ("€", " euros "),
    ("£", " pounds "),
    ("¥", " yen "),
    ("©", " copyright "),
    ("™", " trademark "),
    ("§", " section "),
];

const ROMAN_AFTER: &[(&str, &str)] = &[
    ("chapter", ""),
    ("section", ""),
    ("part", ""),
    ("volume", ""),
    ("book", ""),
    ("act", ""),
    ("phase", ""),
    ("appendix", ""),
    ("world war", ""),
    ("type", ""),
    ("class", ""),
    ("figure", ""),
    ("table", ""),
    ("step", ""),
    ("stage", ""),
];
const ROMAN: [&str; 12] = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii"];

fn num(c: &[char]) -> u64 {
    text(c).chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

/// A number token ("1,234", "3.14") in words.
fn decimal(tok: &str) -> String {
    let tok: String = tok.chars().filter(|&c| c != ',').collect();
    let whole = |s: &str| match s.parse::<u64>() {
        Ok(n) => cardinal(n),
        Err(_) if s.is_empty() => cardinal(0),
        Err(_) => s.chars().map(|d| cardinal(d.to_digit(10).unwrap_or(0) as u64)).collect::<Vec<_>>().join(" "),
    };
    match tok.split_once('.') {
        Some((a, b)) => {
            let b: Vec<String> = b.chars().filter_map(|d| d.to_digit(10)).map(|d| cardinal(d as u64)).collect();
            format!("{} point {}", whole(a), b.join(" "))
        }
        None => whole(&tok),
    }
}

fn year_or_number(y: u64) -> String {
    if (1100..=2099).contains(&y) { year(y) } else { cardinal(y) }
}

/// A number from `i`: a digit, then digits and commas (not ending in a comma), then maybe a dot and digits.
fn number_at(c: &[char], i: usize) -> Option<usize> {
    if !c.get(i)?.is_ascii_digit() {
        return None;
    }
    let mut j = run(c, i, |ch| ch.is_ascii_digit() || ch == ',');
    while c[j - 1] == ',' {
        j -= 1;
    }
    if c.get(j) == Some(&'.') && c.get(j + 1).is_some_and(char::is_ascii_digit) {
        j = digits(c, j + 1);
    }
    Some(j)
}

/// Like `number_at`, ending at a word edge (giving up the decimals if it has to).
fn number_to_edge(c: &[char], i: usize) -> Option<usize> {
    let j = number_at(c, i)?;
    if edge(c, j) {
        return Some(j);
    }
    let int = {
        let mut k = run(c, i, |ch| ch.is_ascii_digit() || ch == ',');
        while c[k - 1] == ',' {
            k -= 1;
        }
        k
    };
    (int < j && edge(c, int)).then_some(int)
}

fn url(c: &[char], i: usize) -> Option<(usize, String)> {
    ["http://", "https://", "www."].iter().find_map(|p| at(c, i, p, false))?;
    Some((run(c, i, |ch| !ch.is_whitespace()), " link ".into()))
}

fn email(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    let a = run(c, i, |ch| word(ch) || ".+-".contains(ch));
    if a == i || c.get(a) != Some(&'@') {
        return None;
    }
    let d = run(c, a + 1, |ch| word(ch) || ch == '-');
    if d == a + 1 || c.get(d) != Some(&'.') {
        return None;
    }
    let mut end = run(c, d + 1, |ch| word(ch) || ch == '.');
    while end > d + 1 && !edge(c, end) {
        end -= 1;
    }
    (end > d + 1).then(|| (end, " email address ".into()))
}

fn latin(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    let pair = |a: &str, b: &str| {
        let j = at(c, i, a, true)?;
        let j = if c.get(j).is_some_and(|ch| ch.is_whitespace()) { j + 1 } else { j };
        at(c, j, b, true)
    };
    if let Some(e) = pair("e.", "g.") {
        return Some((e, "for example,".into()));
    }
    if let Some(e) = pair("i.", "e.") {
        return Some((e, "that is,".into()));
    }
    if let Some(e) = at(c, i, "etc.", true) {
        return Some((e, "etcetera".into()));
    }
    let e = at(c, i, "vs", true)?;
    if c.get(e) == Some(&'.') && edge(c, e + 1) {
        return Some((e + 1, "versus".into()));
    }
    edge(c, e).then(|| (e, "versus".into()))
}

fn date_words(month: usize, day: u64, y: u64) -> Option<String> {
    ((1..=12).contains(&month) && (1..=31).contains(&day))
        .then(|| format!("{} {}, {}", MONTHS[month - 1], ordinal(day), year_or_number(y)))
}

/// 2026-10-13, 10/13/2026 (month first) and "October 13, 2026".
fn date(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    if c[i].is_ascii_digit() {
        let a = digits(c, i);
        let sep = *c.get(a)?;
        if a - i == 4 && sep == '-' {
            let b = digits(c, a + 1);
            let d = digits(c, b + 1);
            if (1..=2).contains(&(b - a - 1)) && c.get(b) == Some(&'-') && (1..=2).contains(&(d - b - 1)) && edge(c, d)
            {
                let said = date_words(num(&c[a + 1..b]) as usize, num(&c[b + 1..d]), num(&c[i..a]))?;
                return Some((d, said));
            }
        }
        if (1..=2).contains(&(a - i)) && sep == '/' {
            let b = digits(c, a + 1);
            let d = digits(c, b + 1);
            if (1..=2).contains(&(b - a - 1)) && c.get(b) == Some(&'/') && (2..=4).contains(&(d - b - 1)) && edge(c, d)
            {
                let mut y = num(&c[b + 1..d]);
                if y < 100 {
                    y += if y < 50 { 2000 } else { 1900 };
                }
                return Some((d, date_words(num(&c[i..a]) as usize, num(&c[a + 1..b]), y)?));
            }
        }
        return None;
    }
    let end = MONTHS.iter().find_map(|name| at(c, i, name, true))?;
    let d0 = run(c, end, char::is_whitespace);
    if d0 == end {
        return None;
    }
    let d1 = digits(c, d0);
    if !(1..=2).contains(&(d1 - d0)) {
        return None;
    }
    let mut y0 = d1;
    if c.get(y0) == Some(&',') {
        y0 += 1;
    }
    let y0b = run(c, y0, char::is_whitespace);
    let y1 = digits(c, y0b);
    if y0b == y0 || y1 - y0b != 4 || !edge(c, y1) {
        return None;
    }
    Some((y1, format!("{} {}, {}", text(&c[i..end]), ordinal(num(&c[d0..d1])), year_or_number(num(&c[y0b..y1])))))
}

/// "3:45pm." loses its sentence-ending dot to the "p.m." pattern: give it back when the sentence ended there.
fn keep_final_dot(c: &[char], end: usize, said: String) -> String {
    if c[end - 1] != '.' {
        return said;
    }
    let rest = &c[end..];
    let next = rest.iter().find(|ch| !ch.is_whitespace());
    if next.is_none() || rest[0].is_whitespace() && next.is_some_and(|ch| ch.is_uppercase()) {
        said + "."
    } else {
        said
    }
}

/// "a", "am", "a.m.", "p.m." after a time: (is it the morning, where it ends).
fn am_pm(c: &[char], j: usize) -> Option<(bool, usize)> {
    let morning = match c.get(j)?.to_ascii_lowercase() {
        'a' => true,
        'p' => false,
        _ => return None,
    };
    let mut k = j + 1;
    if c.get(k) == Some(&'.') {
        k += 1;
    }
    if !c.get(k)?.eq_ignore_ascii_case(&'m') {
        return None;
    }
    k += 1;
    if c.get(k) == Some(&'.') {
        k += 1;
    }
    Some((morning, k))
}

fn time(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_digit() {
        return None;
    }
    let a = digits(c, i);
    if a - i > 2 || c.get(a) != Some(&':') || digits(c, a + 1) < a + 3 {
        return None;
    }
    let (mut h, m) = (num(&c[i..a]), num(&c[a + 1..a + 3]));
    let mut end = a + 3;
    let ampm = am_pm(c, run(c, end, char::is_whitespace));
    if let Some((_, e)) = ampm {
        end = e;
    }
    if h > 23 || m > 59 {
        return None;
    }
    let mut suffix = match ampm {
        Some((true, _)) => " AM",
        Some((false, _)) => " PM",
        None => "",
    };
    if ampm.is_none() && h == 0 {
        h = 12;
        suffix = " AM";
    }
    let hour = if h <= 12 || suffix.is_empty() { h } else { h - 12 };
    let spoken = match m {
        0 if suffix.is_empty() => format!("{} o'clock", cardinal(h)),
        0 => cardinal(if h <= 12 { h } else { h - 12 }),
        1..10 => format!("{} oh {}", cardinal(hour), cardinal(m)),
        _ => format!("{} {}", cardinal(hour), cardinal(m)),
    };
    Some((end, keep_final_dot(c, end, spoken + suffix)))
}

/// "9am", "9 PM", "11a.m.".
fn bare_hour(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_digit() {
        return None;
    }
    let a = digits(c, i);
    let h = num(&c[i..a]);
    let (morning, end) = am_pm(c, run(c, a, char::is_whitespace))?;
    if a - i > 2 || !(1..=12).contains(&h) || c.get(end).is_some_and(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    Some((end, keep_final_dot(c, end, format!("{} {}", cardinal(h), if morning { "AM" } else { "PM" }))))
}

/// "555-123-4567", "(555) 123 4567", "+1 555 123 4567": the digits in groups of three, three and the rest.
fn phone(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    let sep = |ch: Option<&char>| ch.is_some_and(|&ch| ch == '-' || ch == '.' || ch.is_whitespace());
    let mut j = i;
    // an optional country code: +1 or 1 and a separator
    let start = if c[j] == '+' { j + 1 } else { j };
    if c.get(start) == Some(&'1') && sep(c.get(start + 1)) && c.get(start + 2).is_some_and(|ch| ch.is_ascii_digit()) {
        j = start + 2;
    } else if c[j] == '+' {
        return None;
    }
    let area_end = if c.get(j) == Some(&'(') {
        let e = digits(c, j + 1);
        if e - j - 1 != 3 || c.get(e) != Some(&')') {
            return None;
        }
        e + 1
    } else {
        let e = digits(c, j);
        if e - j != 3 {
            return None;
        }
        e
    };
    if !sep(c.get(area_end)) {
        return None;
    }
    let p = area_end + 4;
    if digits(c, area_end + 1) < p {
        return None;
    }
    // then maybe a separator, and up to four digits ending at a word edge (the regex's backtracking order)
    let tail = |q: usize| (0..=(digits(c, q) - q).min(4)).rev().map(|n| q + n).find(|&e| edge(c, e));
    let end = sep(c.get(p)).then(|| tail(p + 1)).flatten().or_else(|| tail(p))?;
    let all: Vec<u64> = c[i..end].iter().filter_map(|ch| ch.to_digit(10)).map(u64::from).collect();
    if !(7..=11).contains(&all.len()) {
        return None;
    }
    let mut groups = vec![];
    let mut at_ = 0;
    if all.len() == 11 && all[0] == 1 {
        groups.push("one".to_string());
        at_ = 1;
    }
    for (a, b) in [(at_, at_ + 3), (at_ + 3, at_ + 6), (at_ + 6, all.len())] {
        if a < all.len() {
            let g: Vec<String> = all[a..b.min(all.len())].iter().map(|&d| cardinal(d)).collect();
            if !g.is_empty() {
                groups.push(g.join(" "));
            }
        }
    }
    Some((end, groups.join(", ")))
}

fn money(c: &[char], i: usize) -> Option<(usize, String)> {
    if c[i] != '$' {
        return None;
    }
    let mut j = i + 1;
    if c.get(j).is_some_and(|ch| ch.is_whitespace()) {
        j += 1;
    }
    let n_end = number_at(c, j)?;
    let amount: String = c[j..n_end].iter().filter(|&&ch| ch != ',').collect();
    // an optional magnitude: $24.5B
    let k = if c.get(n_end).is_some_and(|ch| ch.is_whitespace()) { n_end + 1 } else { n_end };
    if let Some(mag) = c.get(k).and_then(|&ch| magnitude(ch)).filter(|_| edge(c, k + 1)) {
        let value: f64 = amount.parse().unwrap_or(0.0);
        let whole = if value.fract() == 0.0 { cardinal(value as u64) } else { decimal(&amount) };
        return Some((k + 1, format!("{whole} {mag} dollars")));
    }
    let plural = |n: u64, w: &str| format!("{} {w}{}", cardinal(n), if n == 1 { "" } else { "s" });
    let said = match amount.split_once('.') {
        Some((d, cents)) => {
            let cents: String = format!("{cents}00").chars().take(2).collect();
            let (d, cents) = (d.parse().unwrap_or(0), cents.parse().unwrap_or(0));
            if cents > 0 {
                format!("{} and {}", plural(d, "dollar"), plural(cents, "cent"))
            } else {
                plural(d, "dollar")
            }
        }
        None => plural(amount.parse().unwrap_or(0), "dollar"),
    };
    Some((n_end, said))
}

/// "2.0.1": two point zero point one.
fn version(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_digit() {
        return None;
    }
    let mut parts = vec![];
    let mut j = i;
    for n in 0..3 {
        let e = digits(c, j);
        if e == j {
            return None;
        }
        parts.push(cardinal(num(&c[j..e])));
        j = e;
        if n < 2 {
            if c.get(j) != Some(&'.') {
                return None;
            }
            j += 1;
        }
    }
    edge(c, j).then(|| (j, parts.join(" point ")))
}

fn fraction(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_digit() {
        return None;
    }
    let a = digits(c, i);
    if a - i > 3 || c.get(a) != Some(&'/') {
        return None;
    }
    let b = digits(c, a + 1);
    if b == a + 1 || b - a - 1 > 3 || !edge(c, b) {
        return None;
    }
    let (x, y) = (num(&c[i..a]), num(&c[a + 1..b]));
    let said = match (x, y) {
        (_, 0) => return None,
        (1, 2) => "a half".into(),
        (1, 3) => "a third".into(),
        (2, 3) => "two thirds".into(),
        (1, 4) => "a quarter".into(),
        (3, 4) => "three quarters".into(),
        (1, 8) => "an eighth".into(),
        _ => format!("{} {}{}", cardinal(x), ordinal(y), if x == 1 { "" } else { "s" }),
    };
    Some((b, said))
}

/// "5K", "2.5 M".
fn magnitudes(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    let n = number_at(c, i)?;
    let k = run(c, n, char::is_whitespace);
    let ch = *c.get(k)?;
    if !"KMBT".contains(ch) || !edge(c, k + 1) {
        return None;
    }
    Some((k + 1, format!("{} {}", decimal(&text(&c[i..n])), magnitude(ch)?)))
}

fn units(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    let n = number_at(c, i)?;
    let k = if c.get(n).is_some_and(|ch| ch.is_whitespace()) { n + 1 } else { n };
    let (u, end) = first_of(c, k, UNITS, true, |e| edge(c, e))?;
    let value = text(&c[i..n]).replace(',', "");
    let mut name = UNITS[u].1.to_string();
    if value == "1" || value == "1.0" {
        name = match name.as_str() {
            "feet" => "foot".into(),
            w => w.strip_suffix('s').unwrap_or(w).into(),
        };
    }
    Some((end, format!("{} {name}", decimal(&value))))
}

/// "-3°C": minus three degrees Celsius.
fn degrees(c: &[char], i: usize) -> Option<(usize, String)> {
    let minus = matches!(c[i], '-' | '−');
    let s = if minus { i + 1 } else { i };
    let n = run(c, s, |ch| ch.is_ascii_digit() || ch == '.');
    if n == s || (s > 0 && !minus && (c[s - 1].is_ascii_digit() || c[s - 1] == '.')) {
        return None;
    }
    let mut k = if c.get(n).is_some_and(|ch| ch.is_whitespace()) { n + 1 } else { n };
    if c.get(k) != Some(&'°') {
        return None;
    }
    k += 1;
    if c.get(k).is_some_and(|ch| ch.is_whitespace()) {
        k += 1;
    }
    let scale = match c.get(k) {
        Some('C') => "Celsius",
        Some('F') => "Fahrenheit",
        _ => return None,
    };
    if !edge(c, k + 1) {
        return None;
    }
    Some((k + 1, format!("{}{} degrees {scale}", if minus { "minus " } else { "" }, decimal(&text(&c[s..n])))))
}

fn abbreviations(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    if let Some(e) = at(c, i, "St.", false) {
        let k = run(c, e, char::is_whitespace);
        let next = c.get(k);
        if k > e && next.is_some_and(|ch| ch.is_ascii_uppercase()) {
            return Some((k, "Saint ".into()));
        }
        if next.is_none() || next.is_some_and(|ch| "\"')".contains(*ch)) {
            return Some((e, "Street.".into()));
        }
        return Some((e, "Street".into()));
    }
    for (w, said) in [("Ave.", "Avenue"), ("Rd.", "Road"), ("Blvd.", "Boulevard")] {
        if let Some(e) = at(c, i, w, false) {
            return Some((e, said.into()));
        }
    }
    for (w, said) in [("Nos.", "numbers "), ("No.", "number ")] {
        if let Some(e) = at(c, i, w, false) {
            let k = run(c, e, char::is_whitespace);
            if c.get(k).is_some_and(char::is_ascii_digit) {
                return Some((k, said.into()));
            }
        }
    }
    let dotted = |e: usize| c.get(e) == Some(&'.');
    if let Some((n, e)) = first_of(c, i, DATES, false, dotted) {
        return Some((e + 1, DATES[n].1.into()));
    }
    let (n, e) = first_of(c, i, ABBREV, true, dotted)?;
    Some((e + 1, ABBREV[n].1.into()))
}

/// "Chapter IV": chapter four.
fn roman(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    let (_, e) = first_of(c, i, ROMAN_AFTER, true, |e| c.get(e).is_some_and(|ch| ch.is_whitespace()))?;
    let k = run(c, e, char::is_whitespace);
    let r = run(c, k, |ch| "IVXivx".contains(ch));
    if r == k || r - k > 4 || !edge(c, r) {
        return None;
    }
    let numeral = text(&c[k..r]).to_lowercase();
    let n = ROMAN.iter().position(|&x| x == numeral)? as u64 + 1;
    Some((r, format!("{} {}", text(&c[i..e]), cardinal(n))))
}

/// "3rd": third.
fn ordinals(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_digit() {
        return None;
    }
    let d = digits(c, i);
    let e = ["st", "nd", "rd", "th"].iter().find_map(|s| at(c, d, s, true))?;
    edge(c, e).then(|| (e, ordinal(num(&c[i..d]))))
}

/// "10-15": ten to fifteen.
fn ranges(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_digit() {
        return None;
    }
    let a = digits(c, i);
    let mut k = a;
    if c.get(k).is_some_and(|ch| ch.is_whitespace()) {
        k += 1;
    }
    if !matches!(c.get(k), Some('-' | '–' | '—')) {
        return None;
    }
    k += 1;
    if c.get(k).is_some_and(|ch| ch.is_whitespace()) {
        k += 1;
    }
    let b = digits(c, k);
    if b == k || !edge(c, b) {
        return None;
    }
    Some((b, format!("{} to {}", cardinal(num(&c[i..a])), cardinal(num(&c[k..b])))))
}

fn minus(c: &[char], i: usize) -> Option<(usize, String)> {
    let starts = matches!(c[i], '-' | '−') && c.get(i + 1).is_some_and(char::is_ascii_digit);
    (starts && (i == 0 || !(word(c[i - 1]) || c[i - 1] == '.'))).then(|| (i + 1, "minus ".into()))
}

fn numbers(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    let e = number_to_edge(c, i)?;
    let tok = text(&c[i..e]);
    if tok.len() == 4 && tok.chars().all(|d| d.is_ascii_digit()) {
        let y = num(&c[i..e]);
        if (1100..=2099).contains(&y) {
            return Some((e, year(y)));
        }
    }
    Some((e, decimal(&tok)))
}

/// Spell out what the voice can't read as words: numbers, times, dates, money, units, abbreviations, symbols.
/// Sentence punctuation stays, for the voice's pauses and tune.
pub fn normalize(s: &str) -> String {
    let mut s =
        s.replace(['’', '‘'], "'").replace(['“', '”'], "\"").replace('—', " - ").replace('–', "-").replace('…', "...");
    type Rule = fn(&[char], usize) -> Option<(usize, String)>;
    let before_symbols: [Rule; 17] = [
        url,
        email,
        latin,
        date,
        time,
        bare_hour,
        phone,
        money,
        version,
        fraction,
        magnitudes,
        units,
        degrees,
        abbreviations,
        roman,
        ordinals,
        ranges,
    ];
    for rule in before_symbols {
        s = rewrite(&s, rule);
    }
    for (k, v) in SYMBOLS {
        s = s.replace(k, v);
    }
    s = rewrite(&s, minus);
    s = rewrite(&s, numbers);
    let s: String = s
        .chars()
        .map(|c| {
            if c == ':' {
                ','
            } else if "_*`^|\\/[]{}<>".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    tidy(&s)
}

/// No space before . , ! ? ; and one after them; single spaces.
fn tidy(s: &str) -> String {
    let marks = ".,!?;";
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        if c[i].is_whitespace() {
            let j = run(&c, i, char::is_whitespace);
            if j < c.len() && marks.contains(c[j]) {
                i = j;
                continue;
            }
            out.push(' ');
            i = j;
            continue;
        }
        out.push(c[i]);
        if marks.contains(c[i]) && c.get(i + 1).is_some_and(|&n| !n.is_whitespace() && !"\"',.!?;".contains(n)) {
            out.push(' ');
        }
        i += 1;
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------------------------------------------
// Words to phonemes (misaki's English lexicon)
// ---------------------------------------------------------------------------------------------------------------

const PRIMARY: char = 'ˈ';
const SECONDARY: char = 'ˌ';
const VOWELS: &str = "AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻ";
const CONSONANTS: &str = "bdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθ";
const NON_QUOTE_PUNCTS: &str = ";:,.!?—…";
/// Vowels after which an American "t" becomes a flap ("butter").
const TAUS: &str = "AIOWYiuæɑəɛɪɹʊʌ";

fn vowel(c: char) -> bool {
    VOWELS.contains(c)
}

/// Move each stress mark to just before the vowel it stresses.
fn restress(ps: &str) -> String {
    let chars: Vec<char> = ps.chars().collect();
    let mut keyed: Vec<(f32, usize, char)> = chars.iter().enumerate().map(|(i, &c)| (i as f32, i, c)).collect();
    for (i, &c) in chars.iter().enumerate() {
        if (c == PRIMARY || c == SECONDARY)
            && let Some(j) = (i..chars.len()).find(|&j| vowel(chars[j]))
        {
            keyed[i].0 = j as f32 - 0.5;
        }
    }
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    keyed.into_iter().map(|(_, _, c)| c).collect()
}

/// misaki's `apply_stress`: stress below 0 lowers a word's stress, above 0 adds it where it has none.
fn apply_stress(ps: &str, stress: Option<f32>) -> String {
    let Some(s) = stress else { return ps.into() };
    let (p, sec) = (ps.contains(PRIMARY), ps.contains(SECONDARY));
    if s < -1.0 {
        ps.replace([PRIMARY, SECONDARY], "")
    } else if s == -1.0 || ((s == 0.0 || s == -0.5) && p) {
        ps.replace(SECONDARY, "").replace(PRIMARY, &SECONDARY.to_string())
    } else if (s == 0.0 || s == 0.5 || s == 1.0) && !p && !sec {
        if !ps.chars().any(vowel) { ps.into() } else { restress(&format!("{SECONDARY}{ps}")) }
    } else if s >= 1.0 && !p && sec {
        ps.replace(SECONDARY, &PRIMARY.to_string())
    } else if s > 1.0 && !p && !sec {
        if !ps.chars().any(vowel) { ps.into() } else { restress(&format!("{PRIMARY}{ps}")) }
    } else {
        ps.into()
    }
}

fn stress_weight(ps: &str) -> usize {
    ps.chars().map(|c| if "AIOQWYʤʧ".contains(c) { 2 } else { 1 }).sum()
}

fn last(ps: &str) -> Option<char> {
    ps.chars().last()
}

fn second_last(ps: &str) -> Option<char> {
    ps.chars().rev().nth(1)
}

fn without_last(ps: &str) -> &str {
    ps.char_indices().last().map_or(ps, |(i, _)| &ps[..i])
}

/// Does the next word start with a vowel sound (None: a pause or the end comes first)?
type Ahead = Option<bool>;

pub struct English {
    lex: Lexicon,
}

/// Fold accented Latin letters to plain ones ("café" to "cafe").
fn plain(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => "A",
        'ç' => "c",
        'Ç' => "C",
        'è' | 'é' | 'ê' | 'ë' => "e",
        'È' | 'É' | 'Ê' | 'Ë' => "E",
        'ì' | 'í' | 'î' | 'ï' => "i",
        'Ì' | 'Í' | 'Î' | 'Ï' => "I",
        'ñ' => "n",
        'Ñ' => "N",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => "O",
        'ù' | 'ú' | 'û' | 'ü' => "u",
        'Ù' | 'Ú' | 'Û' | 'Ü' => "U",
        'ý' | 'ÿ' => "y",
        'ß' => "ss",
        'æ' => "ae",
        'Æ' => "AE",
        'œ' => "oe",
        'Œ' => "OE",
        _ => return None,
    })
}

enum Token {
    Word(String),
    Mark(char),
}

/// Words (letters, with ' and - inside) and punctuation marks, each with whether a space follows.
fn tokens(s: &str) -> Vec<(Token, bool)> {
    let mut out: Vec<(Token, bool)> = vec![];
    let mut w = String::new();
    let mut inside_quotes = false;
    let flush = |w: &mut String, out: &mut Vec<(Token, bool)>| {
        let t = w.trim_matches(['\'', '-']);
        if !t.is_empty() {
            out.push((Token::Word(t.to_string()), false));
        }
        w.clear();
    };
    for c in s.chars() {
        if c.is_ascii_alphabetic() || (c == '\'' || c == '-') && !w.is_empty() {
            w.push(c);
            continue;
        }
        if let Some(p) = plain(c) {
            w.push_str(p);
            continue;
        }
        if c.is_ascii_digit() {
            flush(&mut w, &mut out);
            out.push((Token::Word(cardinal(c.to_digit(10).unwrap_or(0) as u64)), true));
            continue;
        }
        flush(&mut w, &mut out);
        if c.is_whitespace() {
            if let Some(t) = out.last_mut() {
                t.1 = true;
            }
            continue;
        }
        let mark = match c {
            '"' => {
                inside_quotes = !inside_quotes;
                if inside_quotes { '“' } else { '”' }
            }
            ';' | ':' | ',' | '.' | '!' | '?' | '—' | '…' | '“' | '”' | '(' | ')' => c,
            _ => continue,
        };
        out.push((Token::Mark(mark), false));
    }
    flush(&mut w, &mut out);
    out
}

impl English {
    /// `lexicon` as written by `english_lexicon`.
    pub fn from_lexicon(lexicon: String) -> English {
        English { lex: Lexicon::new(lexicon) }
    }

    /// From misaki's gold list: (its usual reading, its reading before a pause if it has one).
    fn gold(&self, w: &str) -> Option<(&str, Option<&str>)> {
        self.lex.entries(w).find_map(|e| {
            let mut f = e.split('\t');
            (f.next()? == "g").then(|| (f.next().unwrap_or(""), f.next()))
        })
    }

    fn from(&self, w: &str, src: &str) -> Option<&str> {
        self.lex.entries(w).find_map(|e| {
            let mut f = e.split('\t');
            (f.next()? == src).then(|| f.next().unwrap_or(""))
        })
    }

    fn silver(&self, w: &str) -> Option<&str> {
        self.from(w, "s")
    }

    fn cmu(&self, w: &str) -> Option<&str> {
        self.from(w, "c")
    }

    fn is_known(&self, w: &str) -> bool {
        if self.gold(w).is_some() || self.silver(w).is_some() {
            return true;
        }
        if w.is_empty() || !w.chars().all(|c| c.is_ascii_alphabetic()) {
            return false;
        }
        if w.len() == 1 {
            return true;
        }
        if w == w.to_uppercase() && self.gold(&w.to_lowercase()).is_some() {
            return true;
        }
        w[1..] == w[1..].to_uppercase()
    }

    /// Spelled out, letter by letter, the last letter stressed.
    fn letters(&self, w: &str) -> Option<String> {
        let ps: Option<Vec<&str>> = w
            .chars()
            .filter(|c| c.is_alphabetic())
            .map(|c| self.gold(&c.to_uppercase().to_string()).map(|g| g.0))
            .collect();
        let ps = apply_stress(&ps?.concat(), Some(0.0));
        Some(match ps.rsplit_once(SECONDARY) {
            Some((a, b)) => format!("{a}{PRIMARY}{b}"),
            None => ps,
        })
    }

    fn lookup(&self, w: &str, stress: Option<f32>, ahead: Ahead) -> Option<String> {
        let lower;
        let mut w = w;
        if w == w.to_uppercase() && self.gold(w).is_none() {
            lower = w.to_lowercase();
            w = &lower;
        }
        let ps = match self.gold(w) {
            Some((usual, before_pause)) => Some(if ahead.is_none() { before_pause.unwrap_or(usual) } else { usual }),
            None => self.silver(w),
        };
        match ps {
            Some(ps) if !ps.is_empty() => Some(apply_stress(ps, stress)),
            _ => self.letters(w),
        }
    }

    fn plural(&self, stem: Option<String>) -> Option<String> {
        let stem = stem?;
        let end = last(&stem)?;
        Some(if "ptkfθ".contains(end) {
            stem + "s"
        } else if "szʃʒʧʤ".contains(end) {
            stem + "ᵻz"
        } else {
            stem + "z"
        })
    }

    fn stem_s(&self, w: &str, stress: Option<f32>, ahead: Ahead) -> Option<String> {
        if w.len() < 3 || !w.ends_with('s') {
            return None;
        }
        let stem = if !w.ends_with("ss") && self.is_known(&w[..w.len() - 1]) {
            w[..w.len() - 1].to_string()
        } else if (w.ends_with("'s") || (w.len() > 4 && w.ends_with("es") && !w.ends_with("ies")))
            && self.is_known(&w[..w.len() - 2])
        {
            w[..w.len() - 2].to_string()
        } else if w.len() > 4 && w.ends_with("ies") && self.is_known(&format!("{}y", &w[..w.len() - 3])) {
            format!("{}y", &w[..w.len() - 3])
        } else {
            return None;
        };
        self.plural(self.lookup(&stem, stress, ahead))
    }

    fn stem_ed(&self, w: &str, stress: Option<f32>, ahead: Ahead) -> Option<String> {
        if w.len() < 4 || !w.ends_with('d') {
            return None;
        }
        let stem = if !w.ends_with("dd") && self.is_known(&w[..w.len() - 1]) {
            &w[..w.len() - 1]
        } else if w.len() > 4 && w.ends_with("ed") && !w.ends_with("eed") && self.is_known(&w[..w.len() - 2]) {
            &w[..w.len() - 2]
        } else {
            return None;
        };
        let stem = self.lookup(stem, stress, ahead)?;
        let end = last(&stem)?;
        Some(if "pkfθʃsʧ".contains(end) {
            stem + "t"
        } else if end == 'd' {
            stem + "ᵻd"
        } else if end != 't' {
            stem + "d"
        } else if stem.chars().count() < 2 {
            stem + "ɪd"
        } else if second_last(&stem).is_some_and(|c| TAUS.contains(c)) {
            format!("{}ɾᵻd", without_last(&stem))
        } else {
            stem + "ᵻd"
        })
    }

    fn stem_ing(&self, w: &str, stress: Option<f32>, ahead: Ahead) -> Option<String> {
        if w.len() < 5 || !w.ends_with("ing") {
            return None;
        }
        let base = &w[..w.len() - 3];
        let doubled = {
            let b = base.as_bytes();
            b.len() >= 2 && b[b.len() - 1] == b[b.len() - 2] && b"bcdgklmnprstvxz".contains(&b[b.len() - 1])
        };
        let stem = if w.len() > 5 && self.is_known(base) {
            base.to_string()
        } else if self.is_known(&format!("{base}e")) {
            format!("{base}e")
        } else if w.len() > 5 && (doubled || w.ends_with("cking")) && self.is_known(&w[..w.len() - 4]) {
            w[..w.len() - 4].to_string()
        } else {
            return None;
        };
        let stem = self.lookup(&stem, stress, ahead)?;
        Some(
            if stem.chars().count() > 1
                && last(&stem) == Some('t')
                && second_last(&stem).is_some_and(|c| TAUS.contains(c))
            {
                format!("{}ɾɪŋ", without_last(&stem))
            } else {
                stem + "ɪŋ"
            },
        )
    }

    /// misaki's `get_word`, without its part-of-speech special cases.
    fn known_word(&self, w: &str, stress: Option<f32>, ahead: Ahead) -> Option<String> {
        let wl = w.to_lowercase();
        let mut w = w.to_string();
        let rest_lower = w.get(1..).is_some_and(|r| r == r.to_lowercase());
        if w.len() > 1
            && w.chars().filter(|&c| c != '\'').all(|c| c.is_ascii_alphabetic())
            && w != wl
            && self.gold(&w).is_none()
            && self.silver(&w).is_none()
            && (w == w.to_uppercase() || rest_lower)
            && (self.gold(&wl).is_some()
                || self.silver(&wl).is_some()
                || self.stem_s(&wl, stress, ahead).is_some()
                || self.stem_ed(&wl, stress, ahead).is_some()
                || self.stem_ing(&wl, stress, ahead).is_some())
        {
            w = wl;
        }
        if self.is_known(&w) {
            return self.lookup(&w, stress, ahead);
        }
        if let Some(stem) = w.strip_suffix("s'").map(|s| format!("{s}'s")).filter(|s| self.is_known(s)) {
            return self.lookup(&stem, stress, ahead);
        }
        if let Some(stem) = w.strip_suffix('\'').filter(|s| self.is_known(s)) {
            return self.lookup(stem, stress, ahead);
        }
        self.stem_s(&w, stress, ahead)
            .or_else(|| self.stem_ed(&w, stress, ahead))
            .or_else(|| self.stem_ing(&w, Some(stress.unwrap_or(0.5)), ahead))
    }

    /// The little words whose reading depends on what follows.
    fn special(&self, w: &str, ahead: Ahead) -> Option<String> {
        Some(match w {
            "a" | "A" => "ɐ".into(),
            "an" | "An" | "AN" => "ɐn".into(),
            "I" => format!("{SECONDARY}I"),
            "am" | "Am" if ahead.is_none() || w != "am" => self.gold("am")?.0.into(),
            "am" => "ɐm".into(),
            "AM" | "PM" => self.letters(w)?,
            "to" | "To" | "TO" => match ahead {
                None => self.gold("to")?.0.into(),
                Some(false) => "tə".into(),
                Some(true) => "tʊ".into(),
            },
            "in" | "In" | "IN" => {
                if ahead.is_none() {
                    "ˈɪn".into()
                } else {
                    "ɪn".into()
                }
            }
            "the" | "The" | "THE" => {
                if ahead == Some(true) {
                    "ði".into()
                } else {
                    "ðə".into()
                }
            }
            _ => return None,
        })
    }

    /// A word misaki's lists don't have: CMUdict, else sounded out from its spelling (a short word in capitals is
    /// spelled out).
    fn fallback(&self, w: &str) -> Option<String> {
        let l = w.to_lowercase();
        if let Some(ps) = self.cmu(&l) {
            return Some(ps.into());
        }
        if let Some(stem) = l.strip_suffix("'s").and_then(|s| self.cmu(s)) {
            return self.plural(Some(stem.into()));
        }
        if w.len() <= 4 && w == w.to_uppercase() || !w.chars().any(|c| "aeiouyAEIOUY".contains(c)) {
            return self.letters(w);
        }
        Some(sound_out(&l))
    }

    fn say(&self, w: &str, ahead: Ahead) -> Option<String> {
        if let Some(ps) = self.special(w, ahead) {
            return Some(ps);
        }
        // a short word in capitals that misaki doesn't list that way is an abbreviation: "ID", "TV", "US"
        if (2..=3).contains(&w.len())
            && w.chars().all(|c| c.is_ascii_uppercase())
            && self.gold(w).is_none()
            && let Some(ps) = self.letters(w)
        {
            return Some(ps);
        }
        let stress = if w == w.to_lowercase() {
            None
        } else if w == w.to_uppercase() {
            Some(2.0)
        } else {
            Some(0.5)
        };
        if let Some(ps) = self.known_word(w, stress, ahead) {
            return Some(ps);
        }
        if w.contains('-') {
            return self.compound(w, ahead);
        }
        self.fallback(w)
    }

    /// "thirty-four", "well-known": each part, run together, with no more than half of them keeping their stress.
    fn compound(&self, w: &str, ahead: Ahead) -> Option<String> {
        let parts: Vec<&str> = w.split('-').filter(|p| !p.is_empty()).collect();
        let mut ps = vec![String::new(); parts.len()];
        let mut ahead = ahead;
        for (i, p) in parts.iter().enumerate().rev() {
            ps[i] = self.say(p, ahead)?;
            ahead = next_ahead(&ps[i], ahead);
        }
        let mut idx: Vec<(bool, usize, usize)> = ps
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.is_empty())
            .map(|(i, p)| (p.contains(PRIMARY), stress_weight(p), i))
            .collect();
        if idx.len() == 2 && parts[idx[0].2].chars().count() == 1 {
            let i = idx[1].2;
            ps[i] = apply_stress(&ps[i], Some(-0.5));
        } else if idx.len() >= 2 && idx.iter().filter(|x| x.0).count() > idx.len().div_ceil(2) {
            idx.sort();
            for &(_, _, i) in &idx[..idx.len() / 2] {
                ps[i] = apply_stress(&ps[i], Some(-0.5));
            }
        }
        Some(ps.concat())
    }

    /// The phonemes of text that went through `normalize`, in the voice's alphabet.
    pub fn phonemes(&self, normalized: &str) -> String {
        let toks = tokens(normalized);
        let mut said: Vec<Option<String>> = vec![None; toks.len()];
        let mut ahead: Ahead = None;
        for (i, (t, _)) in toks.iter().enumerate().rev() {
            let ps = match t {
                Token::Mark(m) => Some(m.to_string()),
                Token::Word(w) => self.say(w, ahead),
            };
            if let Some(ps) = &ps {
                ahead = next_ahead(ps, ahead);
            }
            said[i] = ps;
        }
        let mut out = String::new();
        for ((_, space), ps) in toks.iter().zip(said) {
            if let Some(ps) = ps {
                out.push_str(&ps);
                if *space {
                    out.push(' ');
                }
            }
        }
        out.replace('ɾ', "T").replace('ʔ', "t").trim().to_string()
    }
}

/// What a word's phonemes tell the word before it: a vowel or consonant sound next, or a pause.
fn next_ahead(ps: &str, ahead: Ahead) -> Ahead {
    for c in ps.chars() {
        if NON_QUOTE_PUNCTS.contains(c) {
            return None;
        }
        if vowel(c) {
            return Some(true);
        }
        if CONSONANTS.contains(c) {
            return Some(false);
        }
    }
    ahead
}

/// A word no dictionary has, read by English spelling rules, stressed on its first vowel.
fn sound_out(w: &str) -> String {
    const RULES: &[(&str, &str)] = &[
        ("tion", "ʃən"),
        ("sion", "ʒən"),
        ("ture", "ʧəɹ"),
        ("igh", "I"),
        ("tch", "ʧ"),
        ("dge", "ʤ"),
        ("ch", "ʧ"),
        ("sh", "ʃ"),
        ("th", "θ"),
        ("ph", "f"),
        ("ng", "ŋ"),
        ("ck", "k"),
        ("qu", "kw"),
        ("wh", "w"),
        ("gh", ""),
        ("ee", "i"),
        ("ea", "i"),
        ("ie", "i"),
        ("oo", "u"),
        ("ai", "A"),
        ("ay", "A"),
        ("ey", "A"),
        ("ei", "A"),
        ("oa", "O"),
        ("ow", "O"),
        ("ou", "W"),
        ("oi", "Y"),
        ("oy", "Y"),
        ("au", "ɔ"),
        ("aw", "ɔ"),
        ("ar", "ɑɹ"),
        ("er", "əɹ"),
        ("ir", "ɜɹ"),
        ("ur", "ɜɹ"),
        ("or", "ɔɹ"),
    ];
    let c: Vec<char> = w.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    let n = c.len();
    let soft = |i: usize| c.get(i).is_some_and(|ch| "eiy".contains(*ch));
    let is_v = |ch: char| "aeiou".contains(ch);
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        let rest: String = c[i..].iter().collect();
        if let Some((pat, ps)) = RULES.iter().find(|(pat, _)| rest.starts_with(pat)) {
            out.push_str(ps);
            i += pat.chars().count();
            continue;
        }
        let ch = c[i];
        // a vowel, one consonant and a final silent e: the vowel says its name
        let magic = i + 2 == n - 1 && c[n - 1] == 'e' && !is_v(c[i + 1]) && is_v(ch);
        let ps = match ch {
            'e' if i == n - 1 && n > 2 => "",
            'a' if magic => "A",
            'i' if magic => "I",
            'o' if magic => "O",
            'u' if magic => "u",
            'e' if magic => "i",
            'a' => "æ",
            'e' => "ɛ",
            'i' => "ɪ",
            'o' => "ɑ",
            'u' => "ʌ",
            'y' if i == 0 => "j",
            'y' if i == n - 1 => "i",
            'y' => "ɪ",
            'c' if soft(i + 1) => "s",
            'c' | 'k' | 'q' => "k",
            'g' if soft(i + 1) && i + 1 < n - 1 => "ʤ",
            'g' => "ɡ",
            'j' => "ʤ",
            'r' => "ɹ",
            'x' => "ks",
            other => {
                out.push(other);
                ""
            }
        };
        out.push_str(ps);
        // a doubled consonant is one sound
        if i + 1 < n && c[i + 1] == ch && !is_v(ch) {
            i += 1;
        }
        i += 1;
    }
    match out.find(|c: char| vowel(c)) {
        Some(at_) => format!("{}{PRIMARY}{}", &out[..at_], &out[at_..]),
        None => out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_out_like_tts_norm() {
        // Kitten's tts_norm.py on the same text
        for (text, want) in [
            ("It cost $5.99 at the store.", "It cost five dollars and ninety-nine cents at the store."),
            ("Dr. Smith lives on St. Paul St.", "Doctor Smith lives on Saint Paul Street."),
            (
                "The meeting is at 3:45pm on 2026-10-13.",
                "The meeting is at three forty-five PM on October thirteenth, twenty twenty-six.",
            ),
            ("Call 555-0123 ext. 42.", "Call five five five, zero one two, three extension forty-two."),
            ("Call 555-123-4567.", "Call five five five, one two three, four five six seven."),
            ("He ran 5km in 22min.", "He ran five kilometres in twenty-two minutes."),
            ("The temperature is -3°C today.", "The temperature is minus three degrees Celsius today."),
            ("e.g. apples, i.e. fruit, etc.", "for example, apples, that is, fruit, etcetera"),
            (
                "She owns 1,234 books & 7 cats.",
                "She owns one thousand, two hundred and thirty-four books and seven cats.",
            ),
            (
                "Version 2.0.1 fixes 3/4 of the bugs.",
                "Version two point zero point one fixes three quarters of the bugs.",
            ),
            ("Visit https://example.com or email a@b.com.", "Visit link or email email address."),
            (
                "The 3rd of May, 1999 - see pages 10-15.",
                "The third of May, nineteen ninety-nine - see pages ten to fifteen.",
            ),
            ("Wake me at 7am.", "Wake me at seven AM."),
            ("It's 14:30 now", "It's fourteen thirty now"),
            (
                "NASA's budget rose 12% to $24.5B.",
                "NASA's budget rose twelve percent to twenty-four point five billion dollars.",
            ),
        ] {
            assert_eq!(normalize(text), want, "{text}");
        }
    }

    #[test]
    fn stress_moves_to_its_vowel() {
        assert_eq!(apply_stress("hɛlO", Some(2.0)), "hˈɛlO");
        assert_eq!(apply_stress("həlˈO", Some(-0.5)), "həlˌO");
        assert_eq!(apply_stress("həlˈO", None), "həlˈO");
    }

    #[test]
    fn unknown_words_are_sounded_out() {
        assert_eq!(sound_out("zandor"), "zˈændɔɹ");
        assert_eq!(sound_out("bake"), "bˈAk");
        assert_eq!(sound_out("shop"), "ʃˈɑp");
    }

    fn tiny() -> English {
        let lines = [
            "hello\tg\thəlˈO",
            "world\tg\twˈɜɹld",
            "cat\tg\tkˈæt",
            "jump\ts\tʤˈʌmp",
            "to\tg\ttu",
            "am\tg\tæm",
            "I\tg\tˈI",
            "A\tg\tˈA",
            "B\tg\tbˈi",
            "be\tg\tbi\tbˈi",
            "kevin\tc\tkˈɛvən",
        ];
        English::from_lexicon(Lexicon::build(lines.iter().map(|s| s.to_string()).collect()))
    }

    #[test]
    fn words_from_the_lists() {
        let e = tiny();
        assert_eq!(e.phonemes("Hello, world!"), "həlˈO, wˈɜɹld!");
        assert_eq!(e.phonemes("cats jumped"), "kˈæts ʤˈʌmpt");
        assert_eq!(e.phonemes("the cat"), "ðə kˈæt");
        assert_eq!(e.phonemes("to be"), "tə bˈi");
        assert_eq!(e.phonemes("be the cat"), "bi ðə kˈæt");
        assert_eq!(e.phonemes("Kevin"), "kˈɛvən");
        assert_eq!(e.phonemes("AB"), "ˌAbˈi");
        assert_eq!(e.phonemes("BA"), "bˌiˈA", "an abbreviation, though \"ba\" might be a word");
    }
}

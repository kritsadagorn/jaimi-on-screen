//! Skills: little calculators a user makes for their own work ("withholding tax", "commission", "overtime pay"),
//! kept as a short text recipe. The AI writes the recipe from the user's description once (or a person writes it);
//! after that it runs here, exactly, with no AI and nothing sent anywhere. A recipe holds only arithmetic, so it is
//! safe to share: paste it into someone else's Jaimi and it does the same. The guide is docs/skills.md.
//!
//! ```text
//! jaimi-skill 1
//! หัก ณ ที่จ่าย | wht, หักภาษี | บาท
//! ยอดเงิน = ?
//! ประเภท = ? ค่าบริการ/บริการ 3, ค่าโฆษณา/โฆษณา 2, ค่าขนส่ง/ขนส่ง 1
//! [ถ้า {ยอดเงิน} รวม VAT แล้ว]
//! ก่อน VAT = ยอดเงิน / 1.07
//! หัก ณ ที่จ่าย {ประเภท}% = ก่อน VAT × ประเภท%
//! VAT 7% = ก่อน VAT × 7%
//! จ่ายจริง = ก่อน VAT + VAT 7% - หัก ณ ที่จ่าย
//! [ถ้า {ยอดเงิน} ยังไม่รวม VAT]
//! ก่อน VAT = ยอดเงิน
//! ตัวอย่าง: 5000 บริการ = 4859.81
//! ```
//!
//! - The line after the header: name | words that call it | unit.
//! - `label = ?`: a number typed each time (in order). `label = ? option 3, other/its short name 5`: a kind picked by
//!   naming it (the first when none is named). `label = ? 3%`: a rate, 3 % unless the message has one like `5%`.
//! - `label = formula`: a step. Formulas use numbers, earlier labels as written, `+ - × * / ÷ ^ ( )`, `n%` and
//!   `round(x, 2) floor ceil abs min max sqrt`. `{label}` in a label or a heading shows that value.
//! - `[heading]` starts a case. A later case lists only the steps that differ; the others are worked out the same way.
//! - `ตัวอย่าง:` / `check:` a worked example the recipe must agree with. The answer is the last step of the first case
//!   (`คำตอบ:` / `answer:` names another).

use crate::num;

pub const HEADER: &str = "jaimi-skill 1";

/// What the AI is told when it writes a skill from someone's description (the description is the user message).
pub const WRITER: &str = "You turn a person's description of a calculation from their work or life into a Jaimi \
skill: a short recipe the Jaimi app works out exactly, every time. Answer with only the recipe, in this format:

jaimi-skill 1
<name> | <2 or 3 words they type to call it, comma separated> | <unit, like บาท>
<a number they type each time> = ?
<a kind they pick> = ? <option> <number>, <option>/<a short way to say it> <number>
<step> = <formula>
<step> = <formula>
ตัวอย่าง: <what they would type> = <the answer they expect>

Rules:
- Labels, words and options in the person's language. Later formulas use a label exactly as written.
- One `= ?` line for each number typed each time, in the order typed. A `= ? options` line only when a number \
depends on a kind they pick, one option per kind.
- One line per step, so the person sees how it was worked out. The last step is the answer.
- Formulas: numbers, + - × / ( ), labels of earlier lines, and n% for a percent. {label} inside a step's label shows \
that value, like หักภาษี {อัตรา}%.
- To show the same sum for another situation (like with and without VAT), put a heading in [ ] before each case. \
In a later case write only the steps that differ; the rest are worked out the same way.
- Use every rate and number they gave. Write a ตัวอย่าง line only when they gave an example with its result. \
Never ask a question; if something is unclear, pick the usual way.

Example. Description: ค่าคอมขายประกัน ได้ 15% ของเบี้ยปีแรก ประกันสุขภาพได้ 20% แล้วโดนหักภาษี 3% เช่น เบี้ย 10000 \
สุขภาพ ได้ 1940
jaimi-skill 1
ค่าคอมประกัน | ค่าคอม | บาท
เบี้ยปีแรก = ?
ประเภทประกัน = ? ประกันชีวิต/ชีวิต 15, ประกันสุขภาพ/สุขภาพ 20
ค่าคอม {ประเภทประกัน}% = เบี้ยปีแรก × ประเภทประกัน%
หักภาษี 3% = ค่าคอม × 3%
ได้รับจริง = ค่าคอม - หักภาษี 3%
ตัวอย่าง: 10000 สุขภาพ = 1940";

/// Limits that keep a recipe small and quick to check.
const MAX_INPUTS: usize = 8;
const MAX_CHOICES: usize = 4;
const MAX_OPTIONS: usize = 12;
const MAX_CASES: usize = 6;
const MAX_STEPS: usize = 40;
const MAX_FORMULA: usize = 300;

#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    pub name: String,
    pub about: String,
    /// Words that call it, lower-case (its name too).
    pub words: Vec<String>,
    pub unit: String,
    pub decimals: usize,
    /// The numbers typed each time, by label.
    pub inputs: Vec<String>,
    /// Rates with a usual value: a percent in the message (`5%`) takes the place of the first one, and so on.
    pub rates: Vec<Rate>,
    pub choices: Vec<Choice>,
    /// As written: a later case holds only the steps that differ from the first.
    pub cases: Vec<Case>,
    /// The step shown large when it isn't the last of the first case.
    pub answer: Option<String>,
    /// Worked examples it must agree with: what's typed, the answer.
    pub checks: Vec<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rate {
    pub label: String,
    /// In percent: 3 for 3 %.
    pub usual: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    pub options: Vec<Opt>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opt {
    /// The first is its name; the others are shorter ways to say it.
    pub names: Vec<String>,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Case {
    /// May be empty (no heading).
    pub title: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub label: String,
    pub formula: String,
}

/// How a label is referred to in formulas: without its `{value}` parts (and a % right after one), spaces single,
/// lower-case.
fn key(label: &str) -> String {
    let mut out = String::new();
    let mut rest = label;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = match rest[i..].find('}') {
            Some(j) => rest[i + j + 1..].strip_prefix('%').unwrap_or(&rest[i + j + 1..]),
            None => "",
        };
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
}

const ABOUT: [&str; 3] = ["about", "อธิบาย", "เกี่ยวกับ"];
const CHECK: [&str; 2] = ["check", "ตัวอย่าง"];
const ANSWER: [&str; 2] = ["answer", "คำตอบ"];
const DECIMALS: [&str; 2] = ["decimals", "ทศนิยม"];

/// Read a recipe. The error says what's wrong in a way that can go back to the AI (or to a person) to fix.
pub fn parse(text: &str) -> Result<Skill, String> {
    let body = recipe_part(text).ok_or_else(|| format!("it must start with the line `{HEADER}`"))?;
    let mut s = Skill {
        name: String::new(),
        about: String::new(),
        words: vec![],
        unit: String::new(),
        decimals: 2,
        inputs: vec![],
        rates: vec![],
        choices: vec![],
        cases: vec![],
        answer: None,
        checks: vec![],
    };
    let mut named = false;
    for (n, raw) in body.lines().enumerate().skip(1) {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") || line.starts_with("```") {
            continue;
        }
        let at = |m: &str| format!("line {}: {m}", n + 1);
        if !named {
            if line.contains('=') {
                return Err(at("the line after the header is `name | words | unit`"));
            }
            let mut p = line.split('|').map(str::trim);
            s.name = p.next().unwrap_or_default().chars().take(60).collect();
            s.words = p
                .next()
                .unwrap_or_default()
                .split(',')
                .map(|w| w.trim().to_lowercase())
                .filter(|w| !w.is_empty())
                .collect();
            s.unit = p.next().unwrap_or_default().chars().take(12).collect();
            named = true;
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim().to_lowercase();
            let v = v.trim();
            if ABOUT.contains(&k.as_str()) {
                s.about = v.chars().take(200).collect();
                continue;
            }
            if CHECK.contains(&k.as_str()) {
                let (typed, want) =
                    v.rsplit_once('=').ok_or_else(|| at("an example is `ตัวอย่าง: <typed> = <answer>`"))?;
                let want = num::all(&want.replace(',', ""))
                    .first()
                    .copied()
                    .ok_or_else(|| at("an example ends with = and a number"))?;
                if s.checks.len() < 8 {
                    s.checks.push((typed.trim().to_string(), want));
                }
                continue;
            }
            if ANSWER.contains(&k.as_str()) {
                s.answer = Some(key(v));
                continue;
            }
            if DECIMALS.contains(&k.as_str()) {
                s.decimals = v.parse::<usize>().map_err(|_| at("decimals is a number from 0 to 6"))?.min(6);
                continue;
            }
        }
        if let Some(title) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            s.cases.push(Case { title: title.trim().to_string(), steps: vec![] });
            continue;
        }
        let (label, rhs) =
            line.split_once('=').ok_or_else(|| at("a step is `label = formula`, a number typed is `label = ?`"))?;
        let (label, rhs) = (label.trim(), rhs.trim());
        if key(label).is_empty() {
            return Err(at("a line needs a label before the ="));
        }
        if let Some(opts) = rhs.strip_prefix('?') {
            let opts = opts.trim();
            if opts.is_empty() {
                s.inputs.push(label.to_string());
                continue;
            }
            // `= ? 3%`: a rate
            if let Some(n) = opts.strip_suffix('%')
                && let Ok(usual) = n.trim().parse::<f64>()
            {
                s.rates.push(Rate { label: label.to_string(), usual });
                continue;
            }
            let mut options = vec![];
            for o in opts.split(',').map(str::trim).filter(|o| !o.is_empty()) {
                let (names, value) = o
                    .rsplit_once(char::is_whitespace)
                    .ok_or_else(|| at(&format!("the option `{o}` must end with its number, like ธรรมดา 3")))?;
                let value = value
                    .trim_end_matches('%')
                    .parse::<f64>()
                    .map_err(|_| at(&format!("the option `{o}` must end with its number")))?;
                let names: Vec<String> =
                    names.split('/').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect();
                if names.is_empty() {
                    return Err(at("an option needs a name"));
                }
                options.push(Opt { names, value });
            }
            s.choices.push(Choice { label: label.to_string(), options });
            continue;
        }
        if rhs.chars().count() > MAX_FORMULA {
            return Err(at("that formula is too long"));
        }
        if s.cases.is_empty() {
            s.cases.push(Case::default());
        }
        s.cases.last_mut().unwrap().steps.push(Step { label: label.to_string(), formula: rhs.to_string() });
    }
    check(&mut s)?;
    Ok(s)
}

/// A skill written as bare formulas, no header and no AI: `ค่าส่ง = น้ำหนัก × 20 + 30`, `ค่าส่ง: น้ำหนัก × 20 + 30`,
/// or a name on the first line and then one `label = formula` per line (and `ตัวอย่าง:` lines). A name a formula
/// uses that no line defines is a number typed each time, in the order they first appear. None when it isn't that
/// shape or doesn't work out; then the AI can write it from the description.
pub fn quick(text: &str) -> Option<Skill> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let (name, body): (Option<&str>, &[&str]) = match lines.as_slice() {
        [] => return None,
        // "ค่าส่ง: น้ำหนัก × 20 + 30"
        [only] if !only.contains('=') => {
            let (a, b) = only.split_once(':')?;
            return quick(&format!("{} = {}", a.trim(), b.trim()));
        }
        [first, rest @ ..] if !first.contains('=') => (Some(first.trim_end_matches(':').trim()), rest),
        all => (None, all),
    };
    let mut steps: Vec<(String, String)> = vec![];
    let mut checks: Vec<String> = vec![];
    for l in body {
        if let Some((k, v)) = l.split_once(':')
            && CHECK.contains(&k.trim().to_lowercase().as_str())
        {
            checks.push(v.trim().to_string());
            continue;
        }
        let (a, b) = l.split_once('=')?;
        steps.push((a.trim().to_string(), b.trim().to_string()));
    }
    // the names typed: what the formulas use that nothing defines
    let mut known: Vec<(String, f64)> = vec![];
    let mut inputs: Vec<String> = vec![];
    for (label, formula) in &steps {
        if key(label).is_empty() || formula.is_empty() || formula.starts_with('?') {
            return None;
        }
        for _ in 0..=MAX_INPUTS {
            match lex(formula, &known) {
                Ok(_) => break,
                Err(Bad::Unknown(w)) => {
                    let ok = !w.is_empty()
                        && w.chars().count() <= 30
                        && !w.starts_with(|c: char| c.is_ascii_digit())
                        && !w.contains(['=', ':', '[', '{', '?']);
                    if !ok || inputs.len() == MAX_INPUTS {
                        return None;
                    }
                    known.push((key(&w), 1.0));
                    inputs.push(w);
                }
                Err(Bad::Other(_)) => return None,
            }
        }
        known.push((key(label), 1.0));
    }
    if inputs.is_empty() {
        return None;
    }
    let name = match name.filter(|n| !n.is_empty()) {
        Some(n) => n.to_string(),
        None => key_label(&steps.last()?.0),
    };
    let mut text = format!("{HEADER}\n{name}\n");
    for i in &inputs {
        text.push_str(&format!("{i} = ?\n"));
    }
    for (l, f) in &steps {
        text.push_str(&format!("{l} = {f}\n"));
    }
    for c in &checks {
        text.push_str(&format!("check: {c}\n"));
    }
    parse(&text).ok()
}

/// A label as a name: without its `{value}` parts.
fn key_label(label: &str) -> String {
    let k = key(label);
    // keep the case it was written in when nothing was taken out
    if k == label.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase() {
        label.trim().to_string()
    } else {
        k
    }
}

/// The recipe in `text` from its header on (an AI may write a sentence before it).
fn recipe_part(text: &str) -> Option<&str> {
    let i = text.find(HEADER)?;
    Some(text[i..].trim_end().trim_end_matches("```").trim_end())
}

fn check(s: &mut Skill) -> Result<(), String> {
    if s.name.trim().is_empty() {
        return Err("the line after the header needs a name".into());
    }
    let steps: usize = s.cases.iter().map(|c| c.steps.len()).sum();
    if steps == 0 || s.cases[0].steps.is_empty() {
        return Err("it needs at least one step (`label = formula`)".into());
    }
    if s.inputs.len() > MAX_INPUTS
        || s.rates.len() > MAX_CHOICES
        || s.choices.len() > MAX_CHOICES
        || s.cases.len() > MAX_CASES
        || steps > MAX_STEPS
        || s.choices.iter().any(|c| c.options.len() > MAX_OPTIONS)
    {
        return Err(format!(
            "too big: at most {MAX_INPUTS} numbers typed, {MAX_CHOICES} kinds of {MAX_OPTIONS} options, {MAX_CASES} cases, {MAX_STEPS} steps"
        ));
    }
    let name = s.name.to_lowercase();
    if !s.words.contains(&name) {
        s.words.push(name);
    }
    let mut given: Vec<String> = vec![];
    for label in s.inputs.iter().chain(s.rates.iter().map(|r| &r.label)).chain(s.choices.iter().map(|c| &c.label)) {
        let k = key(label);
        if given.contains(&k) {
            return Err(format!("`{label}` is there twice"));
        }
        given.push(k);
    }
    for c in &s.cases {
        let mut seen: Vec<String> = vec![];
        for st in &c.steps {
            let k = key(&st.label);
            if seen.contains(&k) || given.contains(&k) {
                return Err(format!("`{}` is there twice", st.label));
            }
            seen.push(k);
        }
    }
    // every formula reads only what's known by then (tried with sample values)
    let base = sample_values(s);
    for (_, steps) in cases(s) {
        let mut known = base.clone();
        for st in steps {
            let v = eval(&st.formula, &known).map_err(|e| format!("in `{} = {}`: {e}", st.label, st.formula))?;
            known.push((key(&st.label), v));
        }
    }
    if let Some(a) = &s.answer
        && !s.cases[0].steps.iter().any(|st| key(&st.label) == *a)
    {
        return Err(format!("the answer `{a}` is not a step of the first case"));
    }
    Ok(())
}

fn sample_values(s: &Skill) -> Vec<(String, f64)> {
    s.inputs
        .iter()
        .map(|l| (key(l), 1000.0))
        .chain(s.rates.iter().map(|r| (key(&r.label), r.usual)))
        .chain(s.choices.iter().map(|c| (key(&c.label), c.options[0].value)))
        .collect()
}

/// Every case with all its steps: a later case takes the first case's steps, with its own in place of those it
/// names again, and its new ones after.
pub fn cases(s: &Skill) -> Vec<(String, Vec<Step>)> {
    let first = &s.cases[0];
    let mut out = vec![(first.title.clone(), first.steps.clone())];
    for c in &s.cases[1..] {
        let own = |k: &str| c.steps.iter().find(|st| key(&st.label) == k);
        let mut steps: Vec<Step> = first.steps.iter().map(|st| own(&key(&st.label)).unwrap_or(st).clone()).collect();
        steps.extend(c.steps.iter().filter(|st| !first.steps.iter().any(|f| key(&f.label) == key(&st.label))).cloned());
        out.push((c.title.clone(), steps));
    }
    out
}

/// The recipe as text, the way it's saved and shared.
pub fn render(s: &Skill) -> String {
    let thai = s.name.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c));
    let kw = |th: &str, en: &str| if thai { th.to_string() } else { en.to_string() };
    let words: Vec<&str> = s.words.iter().map(String::as_str).filter(|w| *w != s.name.to_lowercase()).collect();
    let mut head = s.name.clone();
    if !words.is_empty() || !s.unit.is_empty() {
        head.push_str(&format!(" | {}", words.join(", ")));
    }
    if !s.unit.is_empty() {
        head.push_str(&format!(" | {}", s.unit));
    }
    let mut out = vec![HEADER.to_string(), head];
    if !s.about.is_empty() {
        out.push(format!("{}: {}", kw("อธิบาย", "about"), s.about));
    }
    if s.decimals != 2 {
        out.push(format!("{}: {}", kw("ทศนิยม", "decimals"), s.decimals));
    }
    for i in &s.inputs {
        out.push(format!("{i} = ?"));
    }
    for r in &s.rates {
        out.push(format!("{} = ? {}%", r.label, num::plain(r.usual)));
    }
    for c in &s.choices {
        let opts: Vec<String> =
            c.options.iter().map(|o| format!("{} {}", o.names.join("/"), num::plain(o.value))).collect();
        out.push(format!("{} = ? {}", c.label, opts.join(", ")));
    }
    for c in &s.cases {
        if !c.title.is_empty() {
            out.push(format!("[{}]", c.title));
        }
        for st in &c.steps {
            out.push(format!("{} = {}", st.label, st.formula));
        }
    }
    if let Some(a) = &s.answer {
        out.push(format!("{}: {a}", kw("คำตอบ", "answer")));
    }
    for (typed, want) in &s.checks {
        out.push(format!("{}: {typed} = {}", kw("ตัวอย่าง", "check"), num::plain(*want)));
    }
    out.join("\n") + "\n"
}

/// What running a skill gave.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The answer, shown large: "จ่ายจริง  4,859.81 บาท".
    pub title: String,
    /// Every case and step, then what was assumed.
    pub body: String,
    /// The bare answer number, for copying.
    pub copy: String,
}

/// The message calls this skill: one of its words is in it.
pub fn called(s: &Skill, text: &str) -> bool {
    let t = text.to_lowercase();
    s.words.iter().any(|w| contains_word(&t, w))
}

fn contains_word(t: &str, w: &str) -> bool {
    if w.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(i) = t[from..].find(w) {
        let (a, b) = (from + i, from + i + w.len());
        // English words stand alone ("wht" isn't in "swhts"); Thai has no spaces between words
        let before = t[..a].chars().next_back().is_none_or(|c| !c.is_ascii_alphanumeric());
        let after = t[b..].chars().next().is_none_or(|c| !c.is_ascii_alphanumeric());
        if !w.is_ascii() || (before && after) {
            return true;
        }
        from = b;
    }
    false
}

/// Run the skill on the message's numbers and words. None when the message lacks the numbers it needs (the caller
/// shows `how_to`).
pub fn run(s: &Skill, text: &str, thai: bool) -> Option<Run> {
    compute(s, text, thai).map(|(_, r)| r)
}

/// The option of `c` named in `t` (the longest name wins: "ค่าโฆษณา" over "โฆษณา"), if any.
fn picked<'a>(c: &'a Choice, t: &str) -> Option<&'a Opt> {
    c.options
        .iter()
        .filter_map(|o| {
            let best = o.names.iter().filter(|n| t.contains(&n.to_lowercase())).map(|n| n.chars().count()).max()?;
            Some((o, best))
        })
        .max_by_key(|(_, n)| *n)
        .map(|(o, _)| o)
}

/// Values by label (as `key` makes them).
type Values = Vec<(String, f64)>;

/// What's typed (inputs from the numbers, choices from the words), keyed by label, and the choices that weren't
/// named. None without enough numbers.
fn given(s: &Skill, t: &str) -> Option<(Values, Vec<String>)> {
    let m = masked(s, t);
    // with rates, a number written as a percent is a rate; the others are the numbers typed
    let percent = |end: usize| {
        let r = m[end..].trim_start();
        ["%", "เปอร์เซ็นต์", "เปอร์เซนต์", "percent"].iter().any(|p| r.starts_with(p))
    };
    let (mut numbers, mut typed_rates) = (vec![], vec![]);
    for (v, _, end) in num::positions(&m) {
        if !s.rates.is_empty() && percent(end) { typed_rates.push(v) } else { numbers.push(v) }
    }
    if numbers.len() < s.inputs.len() {
        return None;
    }
    let mut known: Vec<(String, f64)> = s.inputs.iter().zip(&numbers).map(|(l, n)| (key(l), *n)).collect();
    let mut assumed = vec![];
    for (i, r) in s.rates.iter().enumerate() {
        let v = typed_rates.get(i).copied();
        if v.is_none() {
            assumed.push(r.label.clone());
        }
        known.push((key(&r.label), v.unwrap_or(r.usual)));
    }
    for c in &s.choices {
        let o = picked(c, t);
        if o.is_none() && c.options.len() > 1 {
            assumed.push(c.label.clone());
        }
        known.push((key(&c.label), o.unwrap_or(&c.options[0]).value));
    }
    Some((known, assumed))
}

fn compute(s: &Skill, text: &str, thai: bool) -> Option<(f64, Run)> {
    let t = text.to_lowercase();
    let (base, assumed) = given(s, &t)?;
    let money = |x: f64| fixed(x, s.decimals);
    let mut shown: Vec<(String, String)> = s
        .inputs
        .iter()
        .zip(&base)
        .map(|(l, (_, v))| (key(l), num::fmt(*v)))
        .chain(s.rates.iter().map(|r| &r.label).chain(s.choices.iter().map(|c| &c.label)).map(|l| {
            let v = base.iter().find(|(k, _)| *k == key(l)).map_or(0.0, |x| x.1);
            (key(l), num::plain(v))
        }))
        .collect();
    let mut body = vec![];
    let mut answer: Option<(String, f64)> = None;
    let all = cases(s);
    // one step: the answer alone says it all, so show what it was worked out from
    if all.len() == 1 && all[0].1.len() == 1 {
        for (l, (_, v)) in s.inputs.iter().zip(&base) {
            body.push(format!("{l}  {}", num::fmt(*v)));
        }
    }
    let single = all.len() == 1 && all[0].1.len() == 1;
    for (n, (title, steps)) in all.into_iter().enumerate() {
        let mut known = base.clone();
        let mut lines = vec![];
        for st in &steps {
            let v = eval(&st.formula, &known).unwrap_or(f64::NAN);
            let k = key(&st.label);
            known.push((k.clone(), v));
            shown.retain(|(x, _)| *x != k);
            shown.push((k.clone(), money(v)));
            lines.push((st.label.clone(), v));
            if n == 0 && s.answer.as_ref().is_none_or(|a| *a == k) {
                answer = Some((st.label.clone(), v));
            }
        }
        if !title.is_empty() {
            if n > 0 {
                body.push(String::new());
            }
            body.push(fill(&title, &shown));
        }
        for (label, v) in lines.into_iter().filter(|_| !single) {
            body.push(format!("{}  {}", fill(&label, &shown), with_unit(&money(v), &s.unit)));
        }
    }
    for label in assumed {
        if let Some(r) = s.rates.iter().find(|r| r.label == label) {
            if body.last().is_some_and(|l| !l.is_empty()) {
                body.push(String::new());
            }
            let other = if r.usual == 5.0 { 3 } else { 5 };
            body.push(if thai {
                format!("{}: {}% (พิมพ์อัตราอื่นได้ เช่น {other}%)", r.label, num::plain(r.usual))
            } else {
                format!("{}: {}% (type another, like {other}%)", r.label, num::plain(r.usual))
            });
            continue;
        }
        let c = s.choices.iter().find(|c| c.label == label)?;
        let others: Vec<&str> = c.options[1..].iter().map(|o| o.names[0].as_str()).collect();
        if body.last().is_some_and(|l| !l.is_empty()) {
            body.push(String::new());
        }
        body.push(if thai {
            format!("{}: {} (พิมพ์ {} ถ้าเป็นแบบอื่น)", c.label, c.options[0].names[0], others.join(" หรือ "))
        } else {
            format!("{}: {} (type {} for another)", c.label, c.options[0].names[0], others.join(" or "))
        });
    }
    let (label, v) = answer?;
    Some((
        v,
        Run {
            title: format!("{}  {}", fill_first(&label, s, &base), with_unit(&money(v), &s.unit)),
            body: body.join("\n"),
            copy: if v.is_finite() { format!("{:.*}", s.decimals, v) } else { String::new() },
        },
    ))
}

/// The answer's label with the first case's values (a later case may have changed them in `shown`).
fn fill_first(label: &str, s: &Skill, base: &[(String, f64)]) -> String {
    let shown: Vec<(String, String)> =
        s.inputs
            .iter()
            .map(|l| (key(l), base.iter().find(|(k, _)| *k == key(l)).map_or(String::new(), |x| num::fmt(x.1))))
            .chain(
                s.rates.iter().map(|r| &r.label).chain(s.choices.iter().map(|c| &c.label)).map(|l| {
                    (key(l), base.iter().find(|(k, _)| *k == key(l)).map_or(String::new(), |x| num::plain(x.1)))
                }),
            )
            .collect();
    fill(label, &shown)
}

/// The worked examples agree with the recipe (to its decimals). The error says which one doesn't, what came out
/// instead and every step, so whoever fixes it sees where it went wrong.
pub fn verify(s: &Skill) -> Result<(), String> {
    let tolerance = 0.5 * 10f64.powi(-(s.decimals as i32)) + 1e-9;
    for (typed, want) in &s.checks {
        let Some((v, _)) = compute(s, typed, false) else {
            return Err(format!("the example `{typed}` doesn't have a number for every `= ?` line"));
        };
        if (v - want).abs() <= tolerance {
            continue;
        }
        let (mut known, _) = given(s, &typed.to_lowercase()).unwrap_or_default();
        let mut steps = vec![];
        for st in &cases(s)[0].1 {
            let x = eval(&st.formula, &known).unwrap_or(f64::NAN);
            steps.push(format!("{} = {} = {}", st.label, st.formula, fixed(x, s.decimals)));
            known.push((key(&st.label), x));
        }
        return Err(format!(
            "for `{typed}` the recipe gives {} but it should be {}: fix the formulas. Its steps:\n{}",
            fixed(v, s.decimals),
            fixed(*want, s.decimals),
            steps.join("\n")
        ));
    }
    Ok(())
}

/// How to call it: "wht 5000 ค่าโฆษณา".
pub fn how_to(s: &Skill) -> String {
    let word = s.words.iter().find(|w| **w != s.name.to_lowercase()).unwrap_or(&s.words[0]);
    let mut parts = vec![word.clone()];
    for k in 0..s.inputs.len() {
        parts.push(["5000", "12", "3", "100", "7", "2", "50", "10"][k % 8].into());
    }
    for c in &s.choices {
        if let Some(o) = c.options.get(1).or(c.options.first()) {
            parts.push(o.names[0].clone());
        }
    }
    parts.join(" ")
}

/// The message without its words and option names, so only the user's numbers are left ("เบอร์ 5G").
fn masked(s: &Skill, t: &str) -> String {
    let mut out = t.to_string();
    let mut names: Vec<String> = s
        .words
        .iter()
        .cloned()
        .chain(s.choices.iter().flat_map(|c| c.options.iter().flat_map(|o| o.names.iter().map(|n| n.to_lowercase()))))
        .filter(|w| !w.is_empty())
        .collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    for w in names {
        out = out.replace(&w, &" ".repeat(w.len()));
    }
    out
}

/// `{label}` in a label or a heading becomes its value.
fn fill(label: &str, shown: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut rest = label;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else { break };
        let name = key(&rest[i + 1..i + j]);
        match shown.iter().rev().find(|(k, _)| *k == name) {
            Some((_, v)) => out.push_str(v),
            None => out.push_str(&rest[i..i + j + 1]),
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

fn with_unit(v: &str, unit: &str) -> String {
    if unit.is_empty() { v.to_string() } else { format!("{v} {unit}") }
}

fn fixed(x: f64, decimals: usize) -> String {
    if !x.is_finite() {
        return "-".into();
    }
    let p = 10f64.powi(decimals as i32);
    let r = (x * p).round() / p;
    num::group(&format!("{:.*}", decimals, if r == 0.0 { 0.0 } else { r }))
}

// ------------------------------------------------------------------------------------------------ formulas

const FUNCTIONS: [&str; 7] = ["round", "floor", "ceil", "abs", "min", "max", "sqrt"];

/// Work out a formula. `known` holds labels (as `key` makes them) and their values; a label named again later wins.
/// Only arithmetic: there is nothing else a recipe can do.
pub fn eval(src: &str, known: &[(String, f64)]) -> Result<f64, String> {
    let toks = lex(src, known).map_err(|b| match b {
        Bad::Unknown(w) => format!("`{w}` is not a number typed, a kind picked or an earlier step"),
        Bad::Other(e) => e,
    })?;
    let mut p = Parser { toks, at: 0, depth: 0 };
    let v = p.sum()?;
    if p.at < p.toks.len() {
        return Err(format!("didn't understand `{}`", src.trim()));
    }
    Ok(v)
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Func(String),
    Op(char),
}

const OPS: &str = "+-*/^(),%×÷";

/// Why a formula can't be read: a name nothing defines, or anything else.
enum Bad {
    Unknown(String),
    Other(String),
}

fn lex(src: &str, known: &[(String, f64)]) -> Result<Vec<Tok>, Bad> {
    // Thai digits as 0-9; lower-case ASCII so labels match without case (same length, so positions agree)
    let s: Vec<char> = src
        .chars()
        .map(|c| match c {
            '๐'..='๙' => char::from(b'0' + (c as u32 - '๐' as u32) as u8),
            c => c.to_ascii_lowercase(),
        })
        .collect();
    let mut names: Vec<(Vec<char>, f64)> = vec![];
    for (k, v) in known.iter().rev() {
        let k: Vec<char> = k.chars().collect();
        if !k.is_empty() && !names.iter().any(|(n, _)| *n == k) {
            names.push((k, *v));
        }
    }
    names.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = vec![];
    let mut i = 0;
    'next: while i < s.len() {
        let c = s[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // a label, the longest that fits; an English one stands alone
        for (n, v) in &names {
            if s[i..].starts_with(n) {
                let end = i + n.len();
                let alone = !(word(n[0]) && i > 0 && word(s[i - 1]))
                    && !(word(n[n.len() - 1]) && end < s.len() && word(s[end]));
                if alone {
                    out.push(Tok::Num(*v));
                    i = end;
                    continue 'next;
                }
            }
        }
        if c.is_ascii_digit() || (c == '.' && s.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            loop {
                while i < s.len() && (s[i].is_ascii_digit() || s[i] == '.') {
                    i += 1;
                }
                // 1,000: thousands, but not the comma in round(x,2)
                let three = s.get(i + 1..i + 4).is_some_and(|d| d.iter().all(char::is_ascii_digit));
                if s.get(i) == Some(&',') && three && !s.get(i + 4).is_some_and(char::is_ascii_digit) {
                    i += 1;
                    continue;
                }
                break;
            }
            let t: String = s[start..i].iter().filter(|c| **c != ',').collect();
            out.push(Tok::Num(t.parse().map_err(|_| Bad::Other(format!("`{t}` is not a number")))?));
        } else if OPS.contains(c) {
            out.push(Tok::Op(match c {
                '×' => '*',
                '÷' => '/',
                c => c,
            }));
            i += 1;
        } else {
            // a function, or a name nothing defines
            let start = i;
            while i < s.len()
                && !OPS.contains(s[i])
                && !(s[i].is_whitespace() && s.get(i + 1).is_some_and(|c| OPS.contains(*c)))
            {
                i += 1;
            }
            let w: String = s[start..i].iter().collect::<String>().trim().to_string();
            if FUNCTIONS.contains(&w.as_str()) && s.get(i) == Some(&'(') {
                out.push(Tok::Func(w));
            } else {
                // as it was written (one char for one char)
                return Err(Bad::Unknown(
                    src.chars().skip(start).take(i - start).collect::<String>().trim().to_string(),
                ));
            }
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Tok::Op(op)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn sum(&mut self) -> Result<f64, String> {
        self.depth += 1;
        if self.depth > 40 {
            return Err("the formula is nested too deep".into());
        }
        let mut v = self.product()?;
        loop {
            if self.eat('+') {
                v += self.product()?;
            } else if self.eat('-') {
                v -= self.product()?;
            } else {
                break;
            }
        }
        self.depth -= 1;
        Ok(v)
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut v = self.power()?;
        loop {
            if self.eat('*') {
                v *= self.power()?;
            } else if self.eat('/') {
                v /= self.power()?;
            } else {
                break;
            }
        }
        Ok(v)
    }

    fn power(&mut self) -> Result<f64, String> {
        let base = self.unary()?;
        if self.eat('^') {
            // right to left: 2^3^2 = 2^9
            let e = self.power()?;
            return Ok(base.powf(e));
        }
        Ok(base)
    }

    fn unary(&mut self) -> Result<f64, String> {
        if self.eat('-') {
            return Ok(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        let mut v = self.atom()?;
        // 7% is 0.07, rate% is rate / 100
        while self.eat('%') {
            v /= 100.0;
        }
        Ok(v)
    }

    fn atom(&mut self) -> Result<f64, String> {
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.at += 1;
                Ok(n)
            }
            Some(Tok::Op('(')) => {
                self.at += 1;
                let v = self.sum()?;
                if !self.eat(')') {
                    return Err("a `(` is not closed".into());
                }
                Ok(v)
            }
            Some(Tok::Func(f)) => {
                self.at += 1;
                self.call(&f)
            }
            _ => Err("a formula is missing a number or a label".into()),
        }
    }

    fn call(&mut self, f: &str) -> Result<f64, String> {
        if !self.eat('(') {
            return Err(format!("`{f}` needs ( )"));
        }
        let mut args = vec![self.sum()?];
        while self.eat(',') {
            args.push(self.sum()?);
        }
        if !self.eat(')') {
            return Err(format!("`{f}(` is not closed"));
        }
        let a = args[0];
        Ok(match (f, args.len()) {
            ("round", 1) => a.round(),
            ("round", 2) => {
                let p = 10f64.powi(args[1].clamp(0.0, 10.0) as i32);
                (a * p).round() / p
            }
            ("floor", 1) => a.floor(),
            ("ceil", 1) => a.ceil(),
            ("abs", 1) => a.abs(),
            ("sqrt", 1) => a.sqrt(),
            ("min", _) => args.iter().copied().fold(f64::INFINITY, f64::min),
            ("max", _) => args.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            _ => return Err(format!("`{f}` takes a different number of values")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Withholding tax by kind of payment, on the amount before VAT, for both readings of the amount. The second
    /// case lists only the step that differs.
    const WHT: &str = "Here it is:\n```\njaimi-skill 1\nหัก ณ ที่จ่าย | wht, หักภาษี | บาท\nอธิบาย: หัก ณ ที่จ่ายตามประเภทเงินที่จ่าย\nยอดเงิน = ?\nประเภท = ? ค่าบริการ/บริการ 3, ค่าโฆษณา/โฆษณา 2, ค่าขนส่ง/ขนส่ง 1\n[ถ้า {ยอดเงิน} รวม VAT แล้ว]\nก่อน VAT = ยอดเงิน / 1.07\nหัก ณ ที่จ่าย {ประเภท}% = ก่อน VAT × ประเภท%\nVAT 7% = ก่อน VAT × 7%\nจ่ายจริง = ก่อน VAT + VAT 7% - หัก ณ ที่จ่าย\n[ถ้า {ยอดเงิน} ยังไม่รวม VAT]\nก่อน VAT = ยอดเงิน\nตัวอย่าง: 5000 บริการ = 4,859.81\nตัวอย่าง: 5000 โฆษณา = 4906.54\n```\n";

    #[test]
    fn withholding_with_and_without_vat() {
        let s = parse(WHT).unwrap();
        assert_eq!((s.name.as_str(), s.unit.as_str()), ("หัก ณ ที่จ่าย", "บาท"));
        assert!(called(&s, "wht 5000") && called(&s, "WHT 5,000 โฆษณา") && called(&s, "หักภาษี 5000"));
        assert!(!called(&s, "swhts 5000"));
        let r = run(&s, "wht 5000", true).unwrap();
        assert_eq!(r.title, "จ่ายจริง  4,859.81 บาท");
        assert_eq!(r.copy, "4859.81");
        let want = "ถ้า 5,000 รวม VAT แล้ว
ก่อน VAT  4,672.90 บาท
หัก ณ ที่จ่าย 3%  140.19 บาท
VAT 7%  327.10 บาท
จ่ายจริง  4,859.81 บาท

ถ้า 5,000 ยังไม่รวม VAT
ก่อน VAT  5,000.00 บาท
หัก ณ ที่จ่าย 3%  150.00 บาท
VAT 7%  350.00 บาท
จ่ายจริง  5,200.00 บาท

ประเภท: ค่าบริการ (พิมพ์ ค่าโฆษณา หรือ ค่าขนส่ง ถ้าเป็นแบบอื่น)";
        assert_eq!(r.body, want);
        // another kind, named in the message (the longest name wins)
        let r = run(&s, "wht 5,000 ค่าโฆษณา", true).unwrap();
        assert!(r.body.contains("หัก ณ ที่จ่าย 2%  93.46 บาท"), "{}", r.body);
        assert!(!r.body.contains("พิมพ์"));
        let r = run(&s, "หักภาษี 10700 ขนส่ง", true).unwrap();
        assert!(r.body.contains("หัก ณ ที่จ่าย 1%  100.00 บาท"), "{}", r.body);
        assert_eq!(run(&s, "wht", true), None);
        assert_eq!(how_to(&s), "wht 5000 ค่าโฆษณา");
        assert_eq!(verify(&s), Ok(()));
    }

    #[test]
    fn worked_examples_are_checked() {
        // the AI's slip is caught, and told back with every step so it can be fixed
        let wrong = parse(&WHT.replace("ก่อน VAT × ประเภท%", "ก่อน VAT × ประเภท / 10")).unwrap();
        let e = verify(&wrong).unwrap_err();
        assert!(e.starts_with("for `5000 บริการ` the recipe gives 3,598.13 but it should be 4,859.81"), "{e}");
        assert!(e.contains("\nหัก ณ ที่จ่าย {ประเภท}% = ก่อน VAT × ประเภท / 10 = 1,401.87\n"), "{e}");
        // the writer's own example agrees with its recipe
        let ex = parse(WRITER.split("Description:").nth(1).unwrap()).unwrap();
        assert_eq!(verify(&ex), Ok(()), "{}", render(&ex));
        assert_eq!(run(&ex, "ค่าคอม 10000 สุขภาพ", true).unwrap().title, "ได้รับจริง  1,940.00 บาท");
    }

    #[test]
    fn saved_text_reads_back_the_same() {
        let s = parse(WHT).unwrap();
        let text = render(&s);
        assert!(text.starts_with("jaimi-skill 1\nหัก ณ ที่จ่าย | wht, หักภาษี | บาท\nอธิบาย: "), "{text}");
        assert!(
            text.contains("\n[ถ้า {ยอดเงิน} ยังไม่รวม VAT]\nก่อน VAT = ยอดเงิน\nตัวอย่าง: 5000 บริการ = 4859.81\n"),
            "{text}"
        );
        assert_eq!(parse(&text).unwrap(), s);
        // English keywords and a recipe with no unit or cases
        let tip = parse("jaimi-skill 1\nTip | tip\nBill = ?\nPeople = ?\nTip 10% = Bill * 10%\nEach pays = (Bill + Tip 10%) / People\ncheck: 100 4 = 27.5").unwrap();
        assert_eq!(verify(&tip), Ok(()));
        assert_eq!(parse(&render(&tip)).unwrap(), tip);
    }

    #[test]
    fn mistakes_are_explained() {
        let bad = |body: &str| parse(&format!("jaimi-skill 1\nX | x\n{body}")).unwrap_err();
        assert!(parse("X | x").unwrap_err().contains("jaimi-skill 1"));
        assert!(parse("jaimi-skill 1\nA = ?").unwrap_err().contains("`name | words | unit`"));
        assert!(bad("A = ?").contains("at least one step"));
        assert!(bad("Total = A * 2").contains("`A` is not a number typed"));
        assert!(bad("A = ?\nTotal = A ** 2").contains("missing a number"));
        assert!(
            bad("A = ?\nTotal = A; rm -rf").contains("`; rm` is not a number typed"),
            "{}",
            bad("A = ?\nTotal = A; rm -rf")
        );
        assert!(bad("A = ?\nA = A * 2").contains("`A` is there twice"));
        assert!(bad("Kind = ? small, big 5\nT = Kind").contains("must end with its number"));
        assert!(bad("A = ?\nT = A\nanswer: Z").contains("not a step of the first case"));
        assert!(bad("fetch http://x").contains("a step is `label = formula`"));
    }

    #[test]
    fn rates_have_a_usual_value() {
        let s = parse("jaimi-skill 1\nงานแฟน | งานแฟน | บาท\nยอด = ?\nอัตราหัก = ? 3%\nหัก {อัตราหัก}% = ยอด × อัตราหัก%\nได้รับ = ยอด - หัก\nตัวอย่าง: 1000 = 970\nตัวอย่าง: 1000 5% = 950").unwrap();
        assert_eq!(s.rates, [Rate { label: "อัตราหัก".into(), usual: 3.0 }]);
        assert_eq!(verify(&s), Ok(()));
        let r = run(&s, "งานแฟน 2,000", true).unwrap();
        assert_eq!(r.title, "ได้รับ  1,940.00 บาท");
        assert!(r.body.starts_with("หัก 3%  60.00 บาท"), "{}", r.body);
        assert!(r.body.ends_with("อัตราหัก: 3% (พิมพ์อัตราอื่นได้ เช่น 5%)"), "{}", r.body);
        let r = run(&s, "งานแฟน 2000 5%", true).unwrap();
        assert_eq!(r.title, "ได้รับ  1,900.00 บาท");
        assert!(r.body.starts_with("หัก 5%  100.00 บาท") && !r.body.contains("พิมพ์"), "{}", r.body);
        assert_eq!(run(&s, "งานแฟน 1 เปอร์เซ็นต์ 3000", true).unwrap().title, "ได้รับ  2,970.00 บาท");
        assert_eq!(parse(&render(&s)).unwrap(), s);
    }

    #[test]
    fn quick_skills_need_no_ai() {
        // one line: the names nothing defines are typed, in order
        let s = quick("ค่าส่ง = น้ำหนัก × 20 + 30").unwrap();
        assert_eq!((s.name.as_str(), s.inputs.clone()), ("ค่าส่ง", vec!["น้ำหนัก".to_string()]));
        let r = run(&s, "ค่าส่ง 3", true).unwrap();
        assert_eq!((r.title.as_str(), r.body.as_str()), ("ค่าส่ง  90.00", "น้ำหนัก  3"));
        let s = quick("ค่าโอที: เงินเดือน / 240 × ชั่วโมง × 1.5").unwrap();
        assert_eq!(s.inputs, ["เงินเดือน", "ชั่วโมง"]);
        assert_eq!(run(&s, "ค่าโอที 24,000 10", true).unwrap().title, "ค่าโอที  1,500.00");
        // a name, then steps, with an example that is checked
        let s =
            quick("ภาษีงาน\nก่อน VAT = ยอด / 1.07\nหัก 3% = ก่อน VAT × 3%\nจ่ายจริง = ยอด - หัก 3%\nตัวอย่าง: 5000 = 4859.81")
                .unwrap();
        assert_eq!((s.name.as_str(), s.inputs.clone(), s.checks.len()), ("ภาษีงาน", vec!["ยอด".to_string()], 1));
        assert_eq!(verify(&s), Ok(()));
        let s = quick("Tip\nTip 10% = Bill * 10%\nEach = (Bill + Tip 10%) / People").unwrap();
        assert_eq!(s.inputs, ["Bill", "People"]);
        assert_eq!(run(&s, "tip 100 4", false).unwrap().title, "Each  27.50");
        // a sentence is for the AI
        for t in [
            "ค่าคอมขายประกัน ได้ 15% ของเบี้ยปีแรก",
            "ค่าส่ง = 20 บาทต่อกิโล",
            "commission: 15% of the premium",
            "ภาษี = 7",
            "x = ?",
        ] {
            assert_eq!(quick(t), None, "{t}");
        }
    }

    fn near(a: Result<f64, String>, b: f64) -> bool {
        a.is_ok_and(|a| (a - b).abs() < 1e-9)
    }

    #[test]
    fn formulas() {
        let k = |v: &[(&str, f64)]| v.iter().map(|(a, b)| (a.to_string(), *b)).collect::<Vec<_>>();
        let known = k(&[("ยอด", 10.0), ("ยอดรวม", 50.0), ("rate", 3.0), ("vat 7%", 7.0)]);
        assert!(near(eval("ยอด × (1 + rate%)", &known), 10.3));
        assert_eq!(eval("ยอดรวม - ยอด", &known), Ok(40.0), "the longest label");
        assert_eq!(eval("VAT 7% + 1", &known), Ok(8.0), "a label with a percent in it");
        assert_eq!(eval("2 ^ 3 ^ 2", &known), Ok(512.0));
        assert_eq!(eval("-ยอด + 4", &known), Ok(-6.0));
        assert_eq!(eval("round(10 / 3, 2)", &known), Ok(3.33));
        assert_eq!(eval("round(ยอด/3,2)", &known), Ok(3.33));
        assert_eq!(eval("max(ยอด, 25, rate) - min(1, 2)", &known), Ok(24.0));
        assert!(near(eval("1,000 × 7%", &known), 70.0));
        assert_eq!(eval("๕๐ ÷ 2", &known), Ok(25.0));
        assert!(eval("rates + 1", &known).is_err(), "English labels stand alone");
        assert!(eval("ยอด / 0", &known).unwrap().is_infinite());
        assert!(eval(&"(".repeat(60), &known).is_err());
    }
}

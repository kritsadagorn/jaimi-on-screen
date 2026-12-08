//! A calculator for typed math: `1,250 * 12 + 7%`, `(3+4)^2`, `sqrt 2`, `5!`, `15% of 80`, `30 is what % of 120`,
//! `% change from 80 to 100`, `5 บวก 3 คูณ 2`. `a + b%` adds b percent of a, like a pocket calculator. Angles are in
//! degrees.

use crate::num;
use crate::{Answer, Ctx, Lang, Query};

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let t = normalize(&q.text);
    let t = strip(&t);
    // empty, or a date (1/2/2027): not a sum
    if t.is_empty()
        || (t.split('/').count() == 3 && t.split('/').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
    {
        return None;
    }
    if let Some(a) = percent_phrases(t, ctx.lang) {
        return Some(a);
    }
    let toks = lex(t)?;
    let mut p = Parser { t: &toks, i: 0, ops: 0, div0: false };
    let v = p.expr()?;
    // all of it understood, and at least one thing to work out ("2026" alone is not a sum)
    if p.i != toks.len() || p.ops == 0 {
        return None;
    }
    let shown = pretty(&toks);
    if p.div0 {
        return Some(Answer::new(ctx.lang.pick("Can't divide by zero", "หารด้วยศูนย์ไม่ได้"), shown, ""));
    }
    if !v.is_finite() {
        return Some(Answer::new(ctx.lang.pick("Too big to show", "ตัวเลขใหญ่เกินไป"), shown, ""));
    }
    let a = Answer::new(num::fmt(v), format!("{shown} ="), num::plain(v));
    Some(match recipe(t, v, p.ops, ctx.lang) {
        Some(r) => a.with_recipe(r),
        None => a,
    })
}

/// A sum of two or more operations as a skill: its biggest number is the one typed each time ("5000 / 1.07 × 3%":
/// the 5000). The app checks it gives the same answer before offering it.
fn recipe(t: &str, v: f64, ops: usize, lang: Lang) -> Option<String> {
    if ops < 2 || !v.is_finite() {
        return None;
    }
    let (label, result) = match lang {
        Lang::Th => ("ตัวเลข", "ผลลัพธ์"),
        Lang::En => ("Number", "Result"),
    };
    let (n, start, end) = num::positions(t).into_iter().max_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))?;
    Some(format!(
        "{label} = ?\n{result} = {}{label}{}\ncheck: {} = {}",
        &t[..start],
        &t[end..],
        num::plain(n),
        num::plain(v)
    ))
}

/// Word operators to symbols, percent words to `%`.
fn normalize(t: &str) -> String {
    let mut s = format!(" {t} ");
    for (w, r) in [
        ("เปอร์เซ็นต์", "%"),
        ("เปอร์เซนต์", "%"),
        (" percent", "%"),
        (" per cent", "%"),
        ("multiplied by", "*"),
        ("divided by", "/"),
        ("to the power of", "^"),
        ("square root of", "sqrt "),
        ("รากที่สองของ", "sqrt "),
        ("รากที่สอง", "sqrt "),
        (" squared", "^2"),
        (" cubed", "^3"),
        ("ยกกำลัง", "^"),
        (" plus ", "+"),
        (" minus ", "-"),
        (" times ", "*"),
        (" over ", "/"),
        ("บวก", "+"),
        ("ลบ", "-"),
        ("คูณ", "*"),
        ("หาร", "/"),
        ("ของ", " of "),
    ] {
        s = s.replace(w, r);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Leading "calculate", trailing "= ?" and the like.
fn strip(t: &str) -> &str {
    let mut t = t.trim();
    for p in ["calculate", "calc", "compute", "what is", "what's", "whats", "คำนวณ", "คิดเลข", "="]
    {
        if let Some(r) = t.strip_prefix(p) {
            t = r.trim_start();
        }
    }
    for s in
        ["เท่ากับเท่าไหร่", "เท่ากับเท่าไร", "ได้เท่าไหร่", "ได้เท่าไร", "เท่าไหร่", "เท่าไร", "เท่ากับ", "ได้", "=?", "= ?", "=", "?"]
    {
        if let Some(r) = t.strip_suffix(s) {
            t = r.trim_end();
        }
    }
    t
}

/// `A% of B`, `A is what % of B`, `% change from A to B`.
fn percent_phrases(t: &str, lang: Lang) -> Option<Answer> {
    let eval = |s: &str| -> Option<f64> {
        let toks = lex(s.trim())?;
        let mut p = Parser { t: &toks, i: 0, ops: 0, div0: false };
        let v = p.expr()?;
        (p.i == toks.len() && !p.div0 && v.is_finite()).then_some(v)
    };
    // A is what % of B / A เป็นกี่ % of B
    for mid in ["is what % of", "is what% of", "คิดเป็นกี่ % of", "คิดเป็นกี่% of", "เป็นกี่ % of", "เป็นกี่% of", "กี่ % of", "กี่% of"]
    {
        if let Some((a, b)) = t.split_once(mid) {
            let (Some(a), Some(b)) = (eval(a), eval(b)) else { return None };
            if b == 0.0 {
                return None;
            }
            return Some(Answer::new(
                num::pct(a / b),
                format!("{} / {}", num::fmt(a), num::fmt(b)),
                num::plain((a / b * 10000.0).round() / 100.0),
            ));
        }
    }
    // % change from A to B
    let change = ["% change", "percent change", "% increase", "% decrease", "เปลี่ยนไปกี่ %", "เพิ่มขึ้นกี่ %", "ลดลงกี่ %", "กี่ %"];
    if change.iter().any(|c| t.contains(c)) {
        let from = t.find("from ").map(|i| i + 5).or_else(|| t.find("จาก").map(|i| i + "จาก".len()))?;
        let rest = &t[from..];
        let (a, b) = rest.split_once(" to ").or_else(|| rest.split_once("เป็น")).or_else(|| rest.split_once("ไป"))?;
        let b = b.split(['%', 'ก']).next().unwrap_or(b);
        let (a, b) = (eval(a)?, eval(b.trim())?);
        if a == 0.0 {
            return None;
        }
        let r = (b - a) / a;
        let word = match (r >= 0.0, lang) {
            (true, Lang::En) => "increase",
            (false, Lang::En) => "decrease",
            (true, Lang::Th) => "เพิ่มขึ้น",
            (false, Lang::Th) => "ลดลง",
        };
        return Some(Answer::new(
            format!("{}{}", if r >= 0.0 { "+" } else { "" }, num::pct(r)),
            format!("{} → {} · {word} {}", num::fmt(a), num::fmt(b), num::fmt((b - a).abs())),
            num::plain((r * 10000.0).round() / 100.0),
        ));
    }
    // A% of B
    let (a, b) = t.split_once("% of")?;
    let (a, b) = (eval(a)?, eval(b)?);
    let v = a / 100.0 * b;
    Some(Answer::new(num::fmt(v), format!("{}% × {} =", num::fmt(a), num::fmt(b)), num::plain(v)))
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    /// + - * / ^ % ! and m (mod)
    Op(char),
    Open,
    Close,
    Name(String),
}

fn lex(s: &str) -> Option<Vec<Tok>> {
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        let c = s[i..].chars().next()?;
        if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && s[i + 1..].starts_with(|d: char| d.is_ascii_digit())) {
            let (v, used) = if c == '.' {
                let d = s[i + 1..].bytes().take_while(u8::is_ascii_digit).count();
                (format!("0{}", &s[i..i + 1 + d]).parse().ok()?, 1 + d)
            } else {
                num::lead(&s[i..])?
            };
            let lit = &s.as_bytes()[i..i + used];
            // "081" is a phone number or a code, not an amount
            if lit.len() > 1 && lit[0] == b'0' && lit[1].is_ascii_digit() {
                return None;
            }
            out.push(Tok::Num(v));
            i += used;
            continue;
        }
        let tok = match c {
            '+' | '-' | '/' | '^' | '%' | '!' => Tok::Op(c),
            '*' if s[i + 1..].starts_with('*') => {
                i += 1;
                Tok::Op('^')
            }
            '*' | '×' | '·' => Tok::Op('*'),
            '÷' => Tok::Op('/'),
            '−' => Tok::Op('-'),
            '(' | '[' => Tok::Open,
            ')' | ']' => Tok::Close,
            '√' => Tok::Name("sqrt".into()),
            'π' => Tok::Name("pi".into()),
            c if c.is_ascii_alphabetic() => {
                let mut n = s[i..].bytes().take_while(u8::is_ascii_alphabetic).count();
                // log2 and log10 carry their base in the name
                for base in ["2", "10"] {
                    if &s[i..i + n] == "log"
                        && s[i + n..].starts_with(base)
                        && !s[i + n + base.len()..].starts_with(|c: char| c.is_ascii_digit())
                    {
                        n += base.len();
                    }
                }
                let name = &s[i..i + n];
                i += n;
                out.push(match name {
                    "x" => Tok::Op('*'),
                    "mod" => Tok::Op('m'),
                    "sqrt" | "cbrt" | "abs" | "round" | "floor" | "ceil" | "ln" | "log" | "log2" | "log10" | "sin"
                    | "cos" | "tan" | "asin" | "acos" | "atan" | "pi" | "e" => Tok::Name(name.into()),
                    _ => return None,
                });
                continue;
            }
            _ => return None,
        };
        out.push(tok);
        i += c.len_utf8();
    }
    Some(out)
}

struct Parser<'a> {
    t: &'a [Tok],
    i: usize,
    /// operations seen: a bare number isn't a calculation
    ops: usize,
    div0: bool,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?.0;
        while let Some(Tok::Op(op @ ('+' | '-'))) = self.peek().cloned() {
            self.i += 1;
            self.ops += 1;
            let (r, pct) = self.term()?;
            v = match (op, pct) {
                ('+', true) => v * (1.0 + r),
                ('-', true) => v * (1.0 - r),
                ('+', false) => v + r,
                _ => v - r,
            };
        }
        Some(v)
    }

    /// (value, is a bare percentage like `7%`)
    fn term(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut pct) = self.unary()?;
        loop {
            match self.peek() {
                Some(Tok::Op(op @ ('*' | '/' | 'm'))) => {
                    let op = *op;
                    self.i += 1;
                    self.ops += 1;
                    let r = self.unary()?.0;
                    if op != '*' && r == 0.0 {
                        self.div0 = true;
                    }
                    v = match op {
                        '*' => v * r,
                        '/' => v / r,
                        _ => v.rem_euclid(r),
                    };
                }
                // 2(3+4), 2 sqrt 9, 2pi
                Some(Tok::Open | Tok::Name(_)) => {
                    self.ops += 1;
                    v *= self.unary()?.0;
                }
                _ => return Some((v, pct)),
            }
            pct = false;
        }
    }

    fn unary(&mut self) -> Option<(f64, bool)> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.i += 1;
                let (v, p) = self.unary()?;
                Some((-v, p))
            }
            Some(Tok::Op('+')) => {
                self.i += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Option<(f64, bool)> {
        let (base, pct) = self.postfix()?;
        if self.peek() == Some(&Tok::Op('^')) {
            self.i += 1;
            self.ops += 1;
            let e = self.unary()?.0;
            return Some((base.powf(e), false));
        }
        Some((base, pct))
    }

    fn postfix(&mut self) -> Option<(f64, bool)> {
        let mut v = self.primary()?;
        let mut pct = false;
        loop {
            match self.peek() {
                Some(Tok::Op('%')) => {
                    self.i += 1;
                    v /= 100.0;
                    pct = true;
                }
                Some(Tok::Op('!')) => {
                    self.i += 1;
                    self.ops += 1;
                    v = factorial(v)?;
                    pct = false;
                }
                _ => return Some((v, pct)),
            }
        }
    }

    fn primary(&mut self) -> Option<f64> {
        let tok = self.t.get(self.i)?.clone();
        self.i += 1;
        match tok {
            Tok::Num(v) => Some(v),
            Tok::Open => {
                let v = self.expr()?;
                // a missing ")" at the very end is fine
                if self.peek() == Some(&Tok::Close) {
                    self.i += 1;
                } else if self.i != self.t.len() {
                    return None;
                }
                Some(v)
            }
            Tok::Name(n) if n == "pi" => Some(std::f64::consts::PI),
            Tok::Name(n) if n == "e" => Some(std::f64::consts::E),
            Tok::Name(f) => {
                self.ops += 1;
                let x = self.power()?.0;
                let rad = x.to_radians();
                Some(match f.as_str() {
                    "sqrt" => x.sqrt(),
                    "cbrt" => x.cbrt(),
                    "abs" => x.abs(),
                    "round" => x.round(),
                    "floor" => x.floor(),
                    "ceil" => x.ceil(),
                    "ln" => x.ln(),
                    "log" | "log10" => x.log10(),
                    "log2" => x.log2(),
                    "sin" => clean_trig(rad.sin()),
                    "cos" => clean_trig(rad.cos()),
                    "tan" => clean_trig(rad.tan()),
                    "asin" => x.asin().to_degrees(),
                    "acos" => x.acos().to_degrees(),
                    _ => x.atan().to_degrees(),
                })
            }
            _ => None,
        }
    }
}

/// sin 180 is 0, not 1.2e-16.
fn clean_trig(v: f64) -> f64 {
    if v.abs() < 1e-12 { 0.0 } else { v }
}

fn factorial(v: f64) -> Option<f64> {
    (v >= 0.0 && v.fract() == 0.0 && v <= 170.0).then(|| (1..=v as u64).fold(1.0, |a, k| a * k as f64))
}

/// The sum as it was understood: `1,250 × 12 + 7%`.
fn pretty(toks: &[Tok]) -> String {
    let mut out = String::new();
    for (k, t) in toks.iter().enumerate() {
        let prev_operand = k > 0 && matches!(toks[k - 1], Tok::Num(_) | Tok::Close | Tok::Op('%' | '!'));
        match t {
            Tok::Num(v) => out += &num::fmt(*v),
            Tok::Op('-') if !prev_operand => out.push('-'),
            Tok::Op('%') => out.push('%'),
            Tok::Op('!') => out.push('!'),
            Tok::Op('^') => out.push('^'),
            Tok::Op(o) => {
                out += match o {
                    '*' => " × ",
                    '/' => " ÷ ",
                    'm' => " mod ",
                    '+' => " + ",
                    _ => " − ",
                }
            }
            Tok::Open => out.push('('),
            Tok::Close => out.push(')'),
            Tok::Name(n) if n == "sqrt" => out.push('√'),
            Tok::Name(n) if n == "pi" => out.push('π'),
            Tok::Name(n) => {
                out += n;
                out.push(' ');
            }
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use crate::Lang::{En, Th};
    use crate::testing::*;

    #[test]
    fn a_longer_sum_can_be_kept() {
        let a = ask(Th, "5000 / 1.07 × 3%").unwrap();
        let r = a.recipe.unwrap();
        assert!(r.starts_with("ตัวเลข = ?\nผลลัพธ์ = ตัวเลข"), "{r}");
        let s = crate::skill::parse(&format!("jaimi-skill 1\nภาษีงาน\n{r}")).unwrap();
        assert_eq!(crate::skill::verify(&s), Ok(()));
        assert_eq!(crate::skill::run(&s, "ภาษีงาน 10700", true).unwrap().title, "ผลลัพธ์  300.00");
        let a = ask(En, "24,000 / 240 * 10 * 1.5").unwrap();
        let s = crate::skill::parse(&format!("jaimi-skill 1\nOT\n{}", a.recipe.unwrap())).unwrap();
        assert_eq!(crate::skill::verify(&s), Ok(()));
        assert_eq!(crate::skill::run(&s, "ot 30000", false).unwrap().title, "Result  1,875.00");
        // one operation is short enough to type
        assert_eq!(ask(En, "2 + 2").unwrap().recipe, None);
    }

    #[test]
    fn sums() {
        for (s, want) in [
            ("1+2*3", "7"),
            ("(1+2)*3", "9"),
            ("2^10", "1,024"),
            ("2**3**2", "512"),
            ("-3^2", "-9"),
            ("1,250 * 12", "15,000"),
            ("1,250 x 12 + 7%", "16,050"),
            ("100 - 10%", "90"),
            ("200 * 7%", "14"),
            ("10 / 4", "2.5"),
            ("0.1 + 0.2", "0.3"),
            (".5 * 4", "2"),
            ("sqrt 16 + 1", "5"),
            ("√2", "1.414213562"),
            ("2(3+4)", "14"),
            ("2pi", "6.283185307"),
            ("5!", "120"),
            ("sin 30", "0.5"),
            ("cos 90", "0"),
            ("17 mod 5", "2"),
            ("1.5k * 2", "3,000"),
            ("what is 6 * 7?", "42"),
            ("= 3 × 4 ÷ 2", "6"),
            ("(2+3", "5"),
        ] {
            assert_eq!(title(En, s), want, "{s}");
        }
    }

    #[test]
    fn thai_words() {
        assert_eq!(title(Th, "5 บวก 3 คูณ 2"), "11");
        assert_eq!(title(Th, "คำนวณ 100 หาร 8 เท่ากับเท่าไหร่"), "12.5");
        assert_eq!(title(Th, "2 ยกกำลัง 8"), "256");
        assert_eq!(title(Th, "๑๒ คูณ ๓"), "36");
    }

    #[test]
    fn percentages() {
        assert_eq!(title(En, "15% of 80"), "12");
        assert_eq!(title(Th, "15 เปอร์เซ็นต์ของ 80"), "12");
        assert_eq!(title(En, "30 is what % of 120"), "25%");
        assert_eq!(title(Th, "30 คิดเป็นกี่ % ของ 120"), "25%");
        assert_eq!(title(En, "% change from 80 to 100"), "+25%");
        assert_eq!(title(Th, "ลดลงกี่ % จาก 200 เป็น 150"), "-25%");
    }

    #[test]
    fn leaves_other_things_alone() {
        for s in ["2026", "7%", "081-234-5678", "hello + world", "5 cats + 3", "20:30", "1/2/2027"] {
            assert!(super::run(&crate::Query::new(s), &mut ctx()).is_none(), "{s}");
        }
        assert_eq!(title(En, "1 / 0"), "Can't divide by zero");
    }

    static K: crate::Known = crate::Known { service: None, wake: None, avoid: Vec::new() };

    fn ctx() -> crate::Ctx<'static> {
        let r: &'static mut dyn FnMut() -> u64 = Box::leak(Box::new(|| 4));
        crate::Ctx { lang: En, now: 0, offset: 0, random: r, known: &K }
    }
}

//! Reading and writing numbers the way people type them: `1,250.50`, `1.5k`, `2 แสน`, `๒๕๖๙`.

/// A number at the start of `s` (after spaces): digits with optional thousands commas and a decimal point, then an
/// optional multiplier (`k`, `thousand`, `million`, `พัน`, `หมื่น`, `แสน`, `ล้าน`). Returns (value, bytes used).
pub fn lead(s: &str) -> Option<(f64, usize)> {
    let start = s.len() - s.trim_start().len();
    let b = s.as_bytes();
    let mut i = start;
    let mut digits = String::new();
    let mut seen_dot = false;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_digit() {
            digits.push(c as char);
        } else if c == b',' && !seen_dot && !digits.is_empty() && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
            // a thousands comma: exactly three digits follow
            let run = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            if run != 3 {
                break;
            }
        } else if c == b'.' && !seen_dot && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
            seen_dot = true;
            digits.push('.');
        } else {
            break;
        }
        i += 1;
    }
    if digits.is_empty() {
        return None;
    }
    let mut v: f64 = digits.parse().ok()?;
    let rest = &s[i..];
    let sp = rest.len() - rest.trim_start().len();
    let r = &rest[sp..];
    for (w, m, glued_only) in [
        ("thousand", 1e3, false),
        ("million", 1e6, false),
        ("billion", 1e9, false),
        ("พัน", 1e3, false),
        ("หมื่น", 1e4, false),
        ("แสน", 1e5, false),
        ("ล้าน", 1e6, false),
        ("k", 1e3, true),
    ] {
        if r.starts_with(w) && (!glued_only || sp == 0) && word_end(&r[w.len()..]) {
            v *= m;
            i += sp + w.len();
            break;
        }
    }
    Some((v, i))
}

/// Every number in `s`, in order (see [`lead`]).
pub fn all(s: &str) -> Vec<f64> {
    positions(s).into_iter().map(|p| p.0).collect()
}

/// Every number in `s` with where it is: (value, start, end). A number glued to letters before it (`a5`) is not one.
pub fn positions(s: &str) -> Vec<(f64, usize, usize)> {
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        if !s.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let prev_alnum = s[..i].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '.');
        if !prev_alnum && s.as_bytes()[i].is_ascii_digit() {
            if let Some((v, used)) = lead(&s[i..]) {
                // "-5" stays negative
                let neg =
                    s[..i].ends_with('-') && s[..i.saturating_sub(1)].chars().next_back().is_none_or(|c| c == ' ');
                out.push((if neg { -v } else { v }, i, i + used));
                i += used.max(1);
                continue;
            }
        }
        i += 1;
    }
    out
}

/// English words end at a non-letter; Thai has no spaces between words, so anything may follow it.
pub fn word_end(rest: &str) -> bool {
    rest.chars().next().is_none_or(|c| !c.is_ascii_alphabetic())
}

/// Round to `digits` significant digits (results like 0.1 + 0.2 then read 0.3).
pub fn round_sig(x: f64, digits: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let mag = x.abs().log10().floor() as i32;
    let scale = 10f64.powi(digits - 1 - mag);
    if !scale.is_finite() || scale == 0.0 {
        return x;
    }
    (x * scale).round() / scale
}

/// For reading: thousands commas, up to 10 significant digits, no trailing zeros; very large or small numbers in
/// scientific notation. `1234.5` → `1,234.5`.
pub fn fmt(x: f64) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "?".into()
        } else if x > 0.0 {
            "∞".into()
        } else {
            "-∞".into()
        };
    }
    let x = round_sig(x, 10);
    if x == 0.0 {
        return "0".into();
    }
    if x.abs() >= 1e15 || x.abs() < 1e-6 {
        let s = format!("{x:e}");
        return s.replace("e", " × 10^");
    }
    let plain = plain(x);
    group(&plain)
}

/// For copying: like [`fmt`] without the commas. `1234.5` → `1234.5`.
pub fn plain(x: f64) -> String {
    if !x.is_finite() {
        return fmt(x);
    }
    let x = round_sig(x, 10);
    let mut s = format!("{x:.10}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" { "0".into() } else { s }
}

/// Money: two decimals and thousands commas. `1070` → `1,070.00`.
pub fn money(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    group(&format!("{:.2}", if r == 0.0 { 0.0 } else { r }))
}

/// Money for copying: two decimals, no commas.
pub fn money_plain(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    format!("{:.2}", if r == 0.0 { 0.0 } else { r })
}

/// A whole number with thousands commas; `fmt` for the rest.
pub fn int(x: i64) -> String {
    group(&x.to_string())
}

/// Thousands commas in the integer part of a plain decimal string.
pub fn group(s: &str) -> String {
    let (sign, s) = s.strip_prefix('-').map_or(("", s), |r| ("-", r));
    let (int, frac) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    match frac {
        Some(f) => format!("{sign}{out}.{f}"),
        None => format!("{sign}{out}"),
    }
}

/// A percentage for reading: `0.25` → `25%`, `0.3333` → `33.33%`.
pub fn pct(ratio: f64) -> String {
    let v = (ratio * 10000.0).round() / 100.0;
    format!("{}%", plain(v))
}

/// Thai digits ๐-๙ for 0-9.
pub fn thai_digits(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_digit() { char::from_u32('๐' as u32 + (c as u32 - '0' as u32)).unwrap() } else { c })
        .collect()
}

/// 0-9 for Thai digits.
pub fn arabic_digits(s: &str) -> String {
    s.chars()
        .map(|c| if ('๐'..='๙').contains(&c) { char::from(b'0' + (c as u32 - '๐' as u32) as u8) } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers_as_typed() {
        assert_eq!(lead("1,250.50 baht"), Some((1250.5, 8)));
        assert_eq!(lead("12,34"), Some((12.0, 2)), "not a thousands comma");
        assert_eq!(lead("1.5k"), Some((1500.0, 4)));
        assert_eq!(lead("2 แสน").map(|x| x.0), Some(200_000.0));
        assert_eq!(lead("1.2 ล้าน").map(|x| x.0), Some(1_200_000.0));
        assert_eq!(lead("5 km").map(|x| x.0), Some(5.0), "k needs to be glued");
        assert_eq!(lead("abc"), None);
        assert_eq!(all("from 80 to 100"), vec![80.0, 100.0]);
        assert_eq!(all("ทุน 80 ขาย 1,200"), vec![80.0, 1200.0]);
        assert_eq!(all("a5 then -3"), vec![-3.0]);
    }

    #[test]
    fn writes_numbers_for_people() {
        assert_eq!(fmt(1234.5), "1,234.5");
        assert_eq!(fmt(0.1 + 0.2), "0.3");
        assert_eq!(fmt(-1_000_000.0), "-1,000,000");
        assert_eq!(fmt(2.0 / 3.0), "0.6666666667");
        assert_eq!(plain(1234.5), "1234.5");
        assert_eq!(money(1070.0), "1,070.00");
        assert_eq!(money(-0.001), "0.00");
        assert_eq!(pct(1.0 / 3.0), "33.33%");
        assert_eq!(thai_digits("2569"), "๒๕๖๙");
        assert_eq!(arabic_digits("๒๕๖๙"), "2569");
        assert!(fmt(1e20).contains("10^"));
    }
}

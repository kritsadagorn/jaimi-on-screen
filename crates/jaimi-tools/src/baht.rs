//! Numbers in words. Thai baht text for cheques and receipts (`1,234.50` → หนึ่งพันสองร้อยสามสิบสี่บาทห้าสิบสตางค์, the
//! same as Excel's BAHTTEXT), a Thai reading of any number, and English words (`one thousand two hundred thirty-four`).

use crate::num;
use crate::{Answer, Ctx, Query};

pub(crate) fn run(q: &Query, _ctx: &mut Ctx) -> Option<Answer> {
    let t = q.text.as_str();
    let thai = ["baht text", "bahttext", "ตัวหนังสือ", "เป็นคำ", "คำอ่าน", "อ่านว่า", "อ่านเลข", "บาทถ้วน"];
    let english = ["in words", "to words", "into words", "spell out", "number to words", "write out"];
    let is_thai = thai.iter().any(|w| t.contains(w));
    let is_english = english.iter().any(|w| t.contains(w));
    if !is_thai && !is_english {
        return None;
    }
    let x = num::all(t).into_iter().next()?;
    if x.abs() >= 1e15 {
        return None;
    }
    let money = ["baht", "บาท", "ตัวหนังสือ", "สตางค์", "cheque", "check", "เช็ค"].iter().any(|w| t.contains(w));
    let words = match (is_thai, money) {
        (true, true) => baht_text(x),
        (true, false) => thai_reading(x),
        (false, true) => english_baht(x),
        (false, false) => english_reading(x),
    };
    let shown = if money { num::money(x) } else { num::fmt(x) };
    Some(Answer::new(words.clone(), shown, words))
}

const DIGITS: [&str; 10] = ["ศูนย์", "หนึ่ง", "สอง", "สาม", "สี่", "ห้า", "หก", "เจ็ด", "แปด", "เก้า"];
const PLACES: [&str; 6] = ["", "สิบ", "ร้อย", "พัน", "หมื่น", "แสน"];

/// A whole number in Thai words: 21 ยี่สิบเอ็ด, 101 หนึ่งร้อยเอ็ด, 1,000,000 หนึ่งล้าน, 1,000,000,000,000 หนึ่งล้านล้าน.
pub fn thai_int(n: u64) -> String {
    if n == 0 {
        return DIGITS[0].into();
    }
    thai_millions(n, false)
}

fn thai_millions(n: u64, higher: bool) -> String {
    if n >= 1_000_000 {
        let mut s = thai_millions(n / 1_000_000, higher);
        s.push_str("ล้าน");
        if !n.is_multiple_of(1_000_000) {
            s += &thai_group(n % 1_000_000, true);
        }
        return s;
    }
    thai_group(n, higher)
}

/// Below a million. A final 1 reads เอ็ด when anything comes before it (11, 101, 1,000,001).
fn thai_group(n: u64, higher: bool) -> String {
    let digits = n.to_string();
    let len = digits.len();
    let mut s = String::new();
    for (i, b) in digits.bytes().enumerate() {
        let d = (b - b'0') as usize;
        let pos = len - 1 - i;
        if d == 0 {
            continue;
        }
        match pos {
            0 if d == 1 && (higher || n > 9) => s.push_str("เอ็ด"),
            0 => s.push_str(DIGITS[d]),
            1 => {
                s.push_str(match d {
                    1 => "",
                    2 => "ยี่",
                    _ => DIGITS[d],
                });
                s.push_str("สิบ");
            }
            _ => {
                s.push_str(DIGITS[d]);
                s.push_str(PLACES[pos]);
            }
        }
    }
    s
}

/// Baht and satang, as on a cheque: 1,234.50 → หนึ่งพันสองร้อยสามสิบสี่บาทห้าสิบสตางค์; 100 → หนึ่งร้อยบาทถ้วน.
pub fn baht_text(x: f64) -> String {
    let total = (x.abs() * 100.0).round() as u64;
    let (baht, satang) = (total / 100, total % 100);
    let mut s = String::from(if x < 0.0 && total > 0 { "ลบ" } else { "" });
    if baht == 0 && satang == 0 {
        return "ศูนย์บาทถ้วน".into();
    }
    if baht > 0 {
        s += &thai_int(baht);
        s.push_str("บาท");
    }
    if satang == 0 {
        s.push_str("ถ้วน");
    } else {
        s += &thai_group(satang, false);
        s.push_str("สตางค์");
    }
    s
}

/// Any number read in Thai; decimals digit by digit: 12.05 → สิบสองจุดศูนย์ห้า.
pub fn thai_reading(x: f64) -> String {
    let neg = if x < 0.0 { "ลบ" } else { "" };
    let s = num::plain(x.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = format!("{neg}{}", thai_int(int.parse().unwrap_or(0)));
    if !frac.is_empty() {
        out.push_str("จุด");
        for b in frac.bytes() {
            out.push_str(DIGITS[(b - b'0') as usize]);
        }
    }
    out
}

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const SCALES: [&str; 5] = ["", "thousand", "million", "billion", "trillion"];

/// A whole number in English words: 1234 → one thousand two hundred thirty-four.
pub fn english_int(n: u64) -> String {
    if n == 0 {
        return ONES[0].into();
    }
    let mut groups = vec![];
    let mut n = n;
    while n > 0 {
        groups.push(n % 1000);
        n /= 1000;
    }
    let mut parts = vec![];
    for (i, g) in groups.iter().enumerate().rev() {
        if *g == 0 {
            continue;
        }
        let mut p = under_thousand(*g);
        if i > 0 {
            p.push(' ');
            p.push_str(SCALES[i.min(SCALES.len() - 1)]);
        }
        parts.push(p);
    }
    parts.join(" ")
}

fn under_thousand(n: u64) -> String {
    let (h, r) = (n / 100, n % 100);
    let mut parts = vec![];
    if h > 0 {
        parts.push(format!("{} hundred", ONES[h as usize]));
    }
    if r > 0 {
        parts.push(if r < 20 {
            ONES[r as usize].to_string()
        } else if r % 10 == 0 {
            TENS[(r / 10) as usize].to_string()
        } else {
            format!("{}-{}", TENS[(r / 10) as usize], ONES[(r % 10) as usize])
        });
    }
    parts.join(" ")
}

fn capital(s: String) -> String {
    let mut c = s.chars();
    c.next().map_or(s.clone(), |f| f.to_uppercase().chain(c).collect())
}

/// Any number in English words; decimals digit by digit: 12.05 → Twelve point zero five.
pub fn english_reading(x: f64) -> String {
    let s = num::plain(x.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = String::from(if x < 0.0 { "minus " } else { "" });
    out += &english_int(int.parse().unwrap_or(0));
    if !frac.is_empty() {
        out.push_str(" point");
        for b in frac.bytes() {
            out.push(' ');
            out.push_str(ONES[(b - b'0') as usize]);
        }
    }
    capital(out)
}

/// For a cheque in English: One thousand two hundred thirty-four baht and fifty satang.
pub fn english_baht(x: f64) -> String {
    let total = (x.abs() * 100.0).round() as u64;
    let (baht, satang) = (total / 100, total % 100);
    let mut s = format!("{} baht", english_int(baht));
    if satang > 0 {
        s += &format!(" and {} satang", english_int(satang));
    }
    capital(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang::Th;
    use crate::testing::*;

    #[test]
    fn thai_numbers() {
        for (n, want) in [
            (0, "ศูนย์"),
            (1, "หนึ่ง"),
            (10, "สิบ"),
            (11, "สิบเอ็ด"),
            (20, "ยี่สิบ"),
            (21, "ยี่สิบเอ็ด"),
            (101, "หนึ่งร้อยเอ็ด"),
            (1234, "หนึ่งพันสองร้อยสามสิบสี่"),
            (1_000_000, "หนึ่งล้าน"),
            (1_000_001, "หนึ่งล้านเอ็ด"),
            (11_000_000, "สิบเอ็ดล้าน"),
            (21_500_000, "ยี่สิบเอ็ดล้านห้าแสน"),
            (1_000_000_000_000, "หนึ่งล้านล้าน"),
        ] {
            assert_eq!(thai_int(n), want, "{n}");
        }
    }

    #[test]
    fn baht() {
        assert_eq!(baht_text(1234.5), "หนึ่งพันสองร้อยสามสิบสี่บาทห้าสิบสตางค์");
        assert_eq!(baht_text(100.0), "หนึ่งร้อยบาทถ้วน");
        assert_eq!(baht_text(0.25), "ยี่สิบห้าสตางค์");
        assert_eq!(baht_text(0.0), "ศูนย์บาทถ้วน");
        assert_eq!(baht_text(21.01), "ยี่สิบเอ็ดบาทหนึ่งสตางค์");
        assert_eq!(title(Th, "เขียน 1,234.50 บาท เป็นตัวหนังสือ"), "หนึ่งพันสองร้อยสามสิบสี่บาทห้าสิบสตางค์");
        assert_eq!(title(Th, "12.05 อ่านว่า"), "สิบสองจุดศูนย์ห้า");
    }

    #[test]
    fn english() {
        assert_eq!(english_int(1234), "one thousand two hundred thirty-four");
        assert_eq!(english_int(1_000_000), "one million");
        assert_eq!(english_int(90), "ninety");
        assert_eq!(english_baht(1234.5), "One thousand two hundred thirty-four baht and fifty satang");
        assert_eq!(title(crate::Lang::En, "1234 in words"), "One thousand two hundred thirty-four");
    }
}

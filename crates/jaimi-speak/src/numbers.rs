//! English numbers in words, the way the `num2words` Python package writes them (which is what the English voice
//! was trained on): "one thousand, two hundred and thirty-four", "twenty-first", "nineteen oh-five".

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
const SCALES: [(u64, &str); 6] = [
    (1_000_000_000_000_000_000, "quintillion"),
    (1_000_000_000_000_000, "quadrillion"),
    (1_000_000_000_000, "trillion"),
    (1_000_000_000, "billion"),
    (1_000_000, "million"),
    (1000, "thousand"),
];

fn under_hundred(n: u64) -> String {
    match n {
        0..20 => ONES[n as usize].into(),
        _ if n.is_multiple_of(10) => TENS[(n / 10) as usize].into(),
        _ => format!("{}-{}", TENS[(n / 10) as usize], ONES[(n % 10) as usize]),
    }
}

fn under_thousand(n: u64) -> String {
    match (n / 100, n % 100) {
        (0, r) => under_hundred(r),
        (h, 0) => format!("{} hundred", ONES[h as usize]),
        (h, r) => format!("{} hundred and {}", ONES[h as usize], under_hundred(r)),
    }
}

pub fn cardinal(n: u64) -> String {
    if n < 1000 {
        return under_thousand(n);
    }
    let mut parts: Vec<String> = vec![];
    let mut rest = n;
    for (scale, name) in SCALES {
        if rest >= scale {
            parts.push(format!("{} {name}", under_thousand(rest / scale)));
            rest %= scale;
        }
    }
    let mut out = parts.join(", ");
    if rest > 0 {
        out += if rest < 100 { " and " } else { ", " };
        out += &under_thousand(rest);
    }
    out
}

/// "first", "twenty-second", "one hundredth".
pub fn ordinal(n: u64) -> String {
    let c = cardinal(n);
    let cut = c.rfind([' ', '-']).map_or(0, |i| i + 1);
    let (head, last) = c.split_at(cut);
    let last = match last {
        "one" => "first".to_string(),
        "two" => "second".into(),
        "three" => "third".into(),
        "five" => "fifth".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "twelve" => "twelfth".into(),
        w if w.ends_with('y') => format!("{}ieth", &w[..w.len() - 1]),
        w => format!("{w}th"),
    };
    format!("{head}{last}")
}

/// A year: "nineteen ninety-nine", "twenty twenty-six", "nineteen oh-five", "nineteen hundred"; years like 2005
/// and 1000 as plain numbers.
pub fn year(n: u64) -> String {
    let (high, low) = (n / 100, n % 100);
    if high == 0 || (high % 10 == 0 && low < 10) || high >= 100 {
        return cardinal(n);
    }
    let low = match low {
        0 => "hundred".to_string(),
        1..10 => format!("oh-{}", ONES[low as usize]),
        _ => cardinal(low),
    };
    format!("{} {low}", cardinal(high))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_num2words() {
        assert_eq!(cardinal(0), "zero");
        assert_eq!(cardinal(21), "twenty-one");
        assert_eq!(cardinal(100), "one hundred");
        assert_eq!(cardinal(101), "one hundred and one");
        assert_eq!(cardinal(1001), "one thousand and one");
        assert_eq!(cardinal(1100), "one thousand, one hundred");
        assert_eq!(cardinal(1234), "one thousand, two hundred and thirty-four");
        assert_eq!(cardinal(1_000_050), "one million and fifty");
        assert_eq!(cardinal(2_300_000), "two million, three hundred thousand");
        assert_eq!(ordinal(1), "first");
        assert_eq!(ordinal(22), "twenty-second");
        assert_eq!(ordinal(30), "thirtieth");
        assert_eq!(ordinal(100), "one hundredth");
        assert_eq!(ordinal(13), "thirteenth");
        assert_eq!(year(1999), "nineteen ninety-nine");
        assert_eq!(year(2026), "twenty twenty-six");
        assert_eq!(year(2005), "two thousand and five");
        assert_eq!(year(1905), "nineteen oh-five");
        assert_eq!(year(1900), "nineteen hundred");
        assert_eq!(year(2000), "two thousand");
    }
}

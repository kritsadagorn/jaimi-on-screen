//! Thai text to the phonemes of MakHam's Paradee voice: a port of the MakHamTTS web demo's `normalizer.js`,
//! `tokenizer.js` and `g2p.js` (Apache-2.0, by Wannaphong Phatthiyaphaibun and PyThaiNLP), checked against that
//! code's own output (`tests` below, and `examples/thai_ref.rs` on a longer list).
//!
//! Numbers, times, phone numbers, units and common abbreviations are spelled out in Thai first; the text is then
//! cut into dictionary words (longest match, never ending before a vowel or tone mark), and each word looked up in
//! the voice's 62,000-word pronunciation dictionary. Changes from the original: `ๆ` repeats the word before it (the
//! original repeats everything back to the last space); a minus sign is only read as "ลบ" at the start of a
//! number, not inside "100-200" or "โควิด-19"; times are read the way people say them ("สิบโมงครึ่ง", not
//! "สิบนาฬิกาสามสิบนาที"); and some more English words Jaimi meets are said the Thai way.

use crate::lexicon::Lexicon;
use crate::text::{at, digits, edge, first_of, rewrite, run, text};

const DIGITS: [&str; 10] = ["ศูนย์", "หนึ่ง", "สอง", "สาม", "สี่", "ห้า", "หก", "เจ็ด", "แปด", "เก้า"];

/// English letters as Thai says them.
const LETTERS: [&str; 26] = [
    "เอ",
    "บี",
    "ซี",
    "ดี",
    "อี",
    "เอฟ",
    "จี",
    "เอช",
    "ไอ",
    "เจ",
    "เค",
    "แอล",
    "เอ็ม",
    "เอ็น",
    "โอ",
    "พี",
    "คิว",
    "อาร์",
    "เอส",
    "ที",
    "ยู",
    "วี",
    "ดับเบิลยู",
    "เอ็กซ์",
    "วาย",
    "แซด",
];

const ABBREVIATIONS: &[(&str, &str)] = &[
    // months
    ("ม.ค.", "มกราคม"),
    ("ก.พ.", "กุมภาพันธ์"),
    ("มี.ค.", "มีนาคม"),
    ("เม.ย.", "เมษายน"),
    ("พ.ค.", "พฤษภาคม"),
    ("มิ.ย.", "มิถุนายน"),
    ("ก.ค.", "กรกฎาคม"),
    ("ส.ค.", "สิงหาคม"),
    ("ก.ย.", "กันยายน"),
    ("ต.ค.", "ตุลาคม"),
    ("พ.ย.", "พฤศจิกายน"),
    ("ธ.ค.", "ธันวาคม"),
    // eras
    ("พ.ศ.", "พุทธศักราช"),
    ("ค.ศ.", "คริสต์ศักราช"),
    // titles
    ("น.ส.", "นางสาว"),
    ("นส.", "นางสาว"),
    ("ผศ.", "ผู้ช่วยศาสตราจารย์"),
    ("รศ.", "รองศาสตราจารย์"),
    ("ดร.", "ด็อกเตอร์"),
    ("นพ.", "นายแพทย์"),
    ("พญ.", "แพทย์หญิง"),
    ("ทพ.", "ทันตแพทย์"),
    ("ทพญ.", "ทันตแพทย์หญิง"),
    ("น.สพ.", "นายสัตวแพทย์"),
    ("สพ.ญ.", "สัตวแพทย์หญิง"),
    ("ภก.", "เภสัชกร"),
    ("ภญ.", "เภสัชกรหญิง"),
    ("ทนพ.", "เทคนิคการแพทย์"),
    ("กภ.", "กายภาพบำบัด"),
    // army
    ("พล.อ.", "พลเอก"),
    ("พล.ท.", "พลโท"),
    ("พล.ต.", "พลตรี"),
    ("พ.อ.", "พันเอก"),
    ("พ.ท.", "พันโท"),
    ("พ.ต.", "พันตรี"),
    ("ร.อ.", "ร้อยเอก"),
    ("ร.ท.", "ร้อยโท"),
    ("ร.ต.", "ร้อยตรี"),
    ("จ.ส.อ.", "จ่าสิบเอก"),
    ("จ.ส.ท.", "จ่าสิบโท"),
    ("จ.ส.ต.", "จ่าสิบตรี"),
    ("ส.อ.", "สิบเอก"),
    ("ส.ท.", "สิบโท"),
    ("ส.ต.", "สิบตรี"),
    // police
    ("พล.ต.อ.", "พลตำรวจเอก"),
    ("พล.ต.ท.", "พลตำรวจโท"),
    ("พล.ต.ต.", "พลตำรวจตรี"),
    ("พ.ต.อ.", "พันตำรวจเอก"),
    ("พ.ต.ท.", "พันตำรวจโท"),
    ("พ.ต.ต.", "พันตำรวจตรี"),
    ("ร.ต.อ.", "ร้อยตำรวจเอก"),
    ("ร.ต.ท.", "ร้อยตำรวจโท"),
    ("ร.ต.ต.", "ร้อยตำรวจตรี"),
    ("ด.ต.", "ดาบตำรวจ"),
    // navy
    ("พล.ร.อ.", "พลเรือเอก"),
    ("พล.ร.ท.", "พลเรือโท"),
    ("พล.ร.ต.", "พลเรือตรี"),
    ("น.อ.", "นาวาเอก"),
    ("น.ท.", "นาวาโท"),
    ("น.ต.", "นาวาตรี"),
    ("พ.จ.อ.", "พันจ่าเอก"),
    ("พ.จ.ท.", "พันจ่าโท"),
    ("พ.จ.ต.", "พันจ่าตรี"),
    ("จ.อ.", "จ่าเอก"),
    ("จ.ท.", "จ่าโท"),
    ("จ.ต.", "จ่าตรี"),
    // air force
    ("พล.อ.อ.", "พลอากาศเอก"),
    ("พล.อ.ท.", "พลอากาศโท"),
    ("พล.อ.ต.", "พลอากาศตรี"),
    ("พ.อ.อ.", "พันจ่าอากาศเอก"),
    ("พ.อ.ท.", "พันจ่าอากาศโท"),
    ("พ.อ.ต.", "พันจ่าอากาศตรี"),
    // royal and noble
    ("ม.จ.", "หม่อมเจ้า"),
    ("ม.ร.ว.", "หม่อมราชวงศ์"),
    ("ม.ล.", "หม่อมหลวง"),
    // common
    ("กทม.", "กรุงเทพมหานคร"),
    ("รร.", "โรงเรียน"),
    ("ร.ร.", "โรงเรียน"),
    ("รพ.", "โรงพยาบาล"),
    ("ร.พ.", "โรงพยาบาล"),
    ("บจก.", "บริษัทจำกัด"),
    ("ฯลฯ", "เป็นต้น"),
];

const SYMBOLS: &[(&str, &str)] =
    &[("%", "เปอร์เซ็นต์"), ("°C", "องศาเซลเซียส"), ("°F", "องศาฟาเรนไฮต์"), ("°", "องศา"), ("@", " แอท "), ("/", " ทับ ")];

/// English words in Thai text, said the Thai way (any case). The original's list, and some that come up in
/// Jaimi's answers.
const ENGLISH: &[(&str, &str)] = &[
    ("thb", "บาท"),
    ("usd", "ดอลลาร์"),
    ("eur", "ยูโร"),
    ("vat", "แวต"),
    ("pin", "พิน"),
    ("ram", "แรม"),
    ("wifi", "ไวไฟ"),
    ("otp", "โอทีพี"),
    ("covid", "โควิด"),
    ("fifa", "ฟีฟ่า"),
    ("line", "ไลน์"),
    ("facebook", "เฟซบุ๊ก"),
    ("instagram", "อินสตาแกรม"),
    ("amazon", "อมาซอน"),
    ("twitter", "ทวิตเตอร์"),
    ("google", "กูเกิล"),
    ("youtube", "ยูทูบ"),
    ("tiktok", "ติ๊กต็อก"),
    ("gmail", "จีเมล"),
    ("hotmail", "ฮอตเมล"),
    ("email", "อีเมล"),
    ("com", "คอม"),
    ("net", "เน็ต"),
    ("app", "แอป"),
    ("lazada", "ลาซาด้า"),
    ("shopee", "ช้อปปี้"),
    ("grab", "แกร็บ"),
    ("uber", "อูเบอร์"),
    ("whatsapp", "วอทส์แอป"),
    ("paypal", "เพย์พาล"),
    ("promptpay", "พร้อมเพย์"),
    ("truemoney", "ทรูมันนี่"),
    // added for Jaimi
    ("jaimi", "ไจ๋มิ"),
    ("windows", "วินโดวส์"),
    ("microsoft", "ไมโครซอฟท์"),
    ("chrome", "โครม"),
    ("edge", "เอดจ์"),
    ("excel", "เอ็กเซล"),
    ("word", "เวิร์ด"),
    ("powerpoint", "พาวเวอร์พอยต์"),
    ("zoom", "ซูม"),
    ("bluetooth", "บลูทูธ"),
    ("ok", "โอเค"),
    ("okay", "โอเค"),
    ("online", "ออนไลน์"),
    ("offline", "ออฟไลน์"),
    ("download", "ดาวน์โหลด"),
    ("chatgpt", "แชตจีพีที"),
    ("claude", "คลอด"),
    ("typhoon", "ไต้ฝุ่น"),
    ("iphone", "ไอโฟน"),
    ("android", "แอนดรอยด์"),
    ("netflix", "เน็ตฟลิกซ์"),
    ("spotify", "สปอติฟาย"),
    ("discord", "ดิสคอร์ด"),
    ("github", "กิตฮับ"),
    ("notebook", "โน้ตบุ๊ก"),
    ("password", "พาสเวิร์ด"),
];

const UNITS: &[(&str, &str)] = &[
    ("km", "กิโลเมตร"),
    ("cm", "เซนติเมตร"),
    ("mm", "มิลลิเมตร"),
    ("ml", "มิลลิลิตร"),
    ("kwh", "กิโลวัตต์ชั่วโมง"),
    ("kw", "กิโลวัตต์"),
    ("mb", "เมกะไบต์"),
    ("gb", "กิกะไบต์"),
    ("tb", "เทราไบต์"),
    ("kb", "กิโลไบต์"),
    ("mbps", "เมกะบิตต่อวินาที"),
    ("กม.", "กิโลเมตร"),
    ("ซม.", "เซนติเมตร"),
    ("มม.", "มิลลิเมตร"),
    ("ตร.กม.", "ตารางกิโลเมตร"),
    ("ตร.ม.", "ตารางเมตร"),
    ("ตร.ซม.", "ตารางเซนติเมตร"),
    ("ตร.มม.", "ตารางมิลลิเมตร"),
    ("ตร.ว.", "ตารางวา"),
    ("ลบ.ม.", "ลูกบาศก์เมตร"),
    ("ลบ.ซม.", "ลูกบาศก์เซนติเมตร"),
    ("มล.", "มิลลิลิตร"),
    ("กล.", "กิโลลิตร"),
    ("กก.", "กิโลกรัม"),
    ("มก.", "มิลลิกรัม"),
    ("kg", "กิโลกรัม"),
    ("mg", "มิลลิกรัม"),
];

const EMAIL_SEPARATORS: &[(char, &str)] = &[('@', " แอท "), ('.', " ดอท "), ('-', " ขีด "), ('_', " ขีดล่าง ")];
const EMAIL_WORDS: &[(&str, &str)] = &[
    ("gmail", "จีเมล"),
    ("hotmail", "ฮอตเมล"),
    ("yahoo", "ยาฮู"),
    ("outlook", "เอาต์ลุก"),
    ("com", "คอม"),
    ("net", "เน็ต"),
    ("org", "ออร์ก"),
    ("mail", "เมล"),
    ("email", "อีเมล"),
];

/// A consonant on its own is read by its name.
fn letter_name(c: char) -> Option<&'static str> {
    Some(match c {
        'ก' => "กอ",
        'ข' | 'ฃ' => "ขอ",
        'ค' | 'ฅ' | 'ฆ' => "คอ",
        'ง' => "งอ",
        'จ' => "จอ",
        'ฉ' => "ฉอ",
        'ช' | 'ฌ' => "ชอ",
        'ซ' => "ซอ",
        'ญ' | 'ย' => "ยอ",
        'ฎ' | 'ด' => "ดอ",
        'ฏ' | 'ต' => "ตอ",
        'ฐ' | 'ถ' => "ถอ",
        'ฑ' | 'ฒ' | 'ท' | 'ธ' => "ทอ",
        'ณ' | 'น' => "นอ",
        'บ' => "บอ",
        'ป' => "ปอ",
        'ผ' => "ผอ",
        'ฝ' => "ฝอ",
        'พ' | 'ภ' => "พอ",
        'ฟ' => "ฟอ",
        'ม' => "มอ",
        'ร' => "รอ",
        'ล' | 'ฬ' => "ลอ",
        'ว' => "วอ",
        'ศ' | 'ษ' | 'ส' => "สอ",
        'ห' => "หอ",
        'อ' => "ออ",
        'ฮ' => "ฮอ",
        _ => return None,
    })
}

/// Vowel and tone marks written above or below a consonant: a word can't end just before one.
fn combining(c: char) -> bool {
    matches!(c, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}')
}

fn letter(c: char) -> Option<&'static str> {
    c.is_ascii_alphabetic().then(|| LETTERS[(c.to_ascii_uppercase() as u8 - b'A') as usize])
}

fn digit(c: char) -> &'static str {
    DIGITS[c.to_digit(10).unwrap_or(0) as usize]
}

fn digit_by_digit(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_digit() { digit(c).to_string() } else { c.to_string() }).collect()
}

/// 0 < n < 1,000,000.
fn group(n: u64) -> String {
    let mut out = String::new();
    let mut rest = n;
    for place in [100_000, 10_000, 1000, 100, 10, 1] {
        let d = (rest / place) as usize;
        rest %= place;
        if d == 0 {
            continue;
        }
        match place {
            1 if n > 1 && d == 1 => out.push_str("เอ็ด"),
            1 => out.push_str(DIGITS[d]),
            10 if d == 1 => out.push_str("สิบ"),
            10 if d == 2 => out.push_str("ยี่สิบ"),
            _ => {
                out.push_str(DIGITS[d]);
                out.push_str(match place {
                    10 => "สิบ",
                    100 => "ร้อย",
                    1000 => "พัน",
                    10_000 => "หมื่น",
                    _ => "แสน",
                });
            }
        }
    }
    out
}

/// A whole number in words: millions repeat "ล้าน" (a million million is "ล้านล้าน").
pub fn integer(n: i128) -> String {
    if n == 0 {
        return DIGITS[0].into();
    }
    if n < 0 {
        return format!("ลบ{}", integer(-n));
    }
    let mut parts = vec![];
    let mut rest = n as u128;
    let mut millions = 0;
    while rest > 0 {
        let g = (rest % 1_000_000) as u64;
        rest /= 1_000_000;
        if g > 0 {
            parts.push(format!("{}{}", group(g), "ล้าน".repeat(millions)));
        }
        millions += 1;
    }
    parts.reverse();
    parts.concat()
}

/// Like JavaScript's `parseInt`: the leading digits (and sign), 0 for none.
fn parse_int(s: &str) -> i128 {
    let (neg, s) = s.strip_prefix('-').map_or((false, s), |r| (true, r));
    let d: String = s.chars().take_while(char::is_ascii_digit).take(30).collect();
    let n = d.parse::<i128>().unwrap_or(0);
    if neg { -n } else { n }
}

/// "1250.50" to "หนึ่งพันสองร้อยห้าสิบจุดห้าศูนย์": the decimals digit by digit.
fn decimal(s: &str) -> String {
    match s.split_once('.') {
        Some((int, dec)) => {
            let dec = dec.split('.').next().unwrap_or("");
            format!("{}จุด{}", integer(parse_int(if int.is_empty() { "0" } else { int })), digit_by_digit(dec))
        }
        None => integer(parse_int(s)),
    }
}

/// Seven digits or more are an id (an account, a tracking number): read digit by digit.
fn number_or_id(s: &str) -> String {
    let (neg, raw) = s.strip_prefix('-').map_or((false, s), |r| (true, r));
    let int = raw.split('.').next().unwrap_or(raw);
    if int.len() < 7 {
        return decimal(s);
    }
    let out = match raw.split_once('.') {
        Some((ip, dp)) => format!("{}จุด{}", digit_by_digit(ip), digit_by_digit(dp)),
        None => digit_by_digit(int),
    };
    if neg { format!("ลบ{out}") } else { out }
}

fn email(c: &[char], i: usize) -> Option<(usize, String)> {
    let at_sign = run(c, i, |ch| ch.is_ascii_alphanumeric() || ".-_".contains(ch));
    if at_sign == i || c.get(at_sign) != Some(&'@') {
        return None;
    }
    let mut end = run(c, at_sign + 1, |ch| ch.is_ascii_alphanumeric() || ".-".contains(ch));
    // the longest domain ending in a dot and two letters or more
    while end > at_sign + 1 {
        let tld = c[at_sign + 1..end].iter().rev().take_while(|ch| ch.is_ascii_alphabetic()).count();
        if tld >= 2 && end - tld - 1 > at_sign + 1 && c[end - tld - 1] == '.' {
            return Some((end, email_words(&c[i..end])));
        }
        end -= 1;
    }
    None
}

fn email_words(c: &[char]) -> String {
    let mut out = String::new();
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        if token.is_empty() {
            return;
        }
        let lower = token.to_ascii_lowercase();
        match EMAIL_WORDS.iter().find(|(w, _)| *w == lower) {
            Some((_, said)) => out.push_str(said),
            None => {
                for ch in token.chars() {
                    match (ch.is_ascii_digit(), letter(ch)) {
                        (true, _) => out.push_str(digit(ch)),
                        (_, Some(l)) => out.push_str(l),
                        _ => out.push(ch),
                    }
                }
            }
        }
        token.clear();
    };
    for &ch in c {
        match EMAIL_SEPARATORS.iter().find(|(s, _)| *s == ch) {
            Some((_, said)) => {
                flush(&mut token, &mut out);
                out.push_str(said);
            }
            None => token.push(ch),
        }
    }
    flush(&mut token, &mut out);
    out
}

/// The Thai voice says this English word well: one it has a Thai reading for ("Spotify", "VAT"), or letters and
/// digits it spells the way Thai people do ("AI", "A320", "OK"). Any other word it would spell letter by letter.
pub fn says_english(word: &str) -> bool {
    let w: String = word.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if w.is_empty() || !w.chars().any(|c| c.is_ascii_alphabetic()) {
        return true;
    }
    let low = w.to_ascii_lowercase();
    let letters = w.chars().filter(char::is_ascii_alphabetic).count();
    ENGLISH.iter().any(|(e, _)| *e == low)
        || EMAIL_WORDS.iter().any(|(e, _)| *e == low)
        || (letters <= 5 && w.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
        || (w.chars().any(|c| c.is_ascii_digit()) && letters <= 3)
}

fn english(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) {
        return None;
    }
    let (n, end) = first_of(c, i, ENGLISH, true, |end| edge(c, end))?;
    Some((end, ENGLISH[n].1.into()))
}

fn unit(c: &[char], i: usize) -> Option<(usize, String)> {
    if i == 0 || !c[i - 1].is_ascii_digit() {
        return None;
    }
    let j = run(c, i, char::is_whitespace);
    let (n, end) = first_of(c, j, UNITS, false, |_| true)?;
    Some((end, UNITS[n].1.into()))
}

fn symbol(c: &[char], i: usize) -> Option<(usize, String)> {
    let (n, end) = first_of(c, i, SYMBOLS, false, |_| true)?;
    Some((end, SYMBOLS[n].1.into()))
}

/// "10:30" and "10:30 น." to "สิบโมงครึ่ง". (MakHam reads the clock's way, "สิบนาฬิกาสามสิบนาที".)
fn time(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_digit() {
        return None;
    }
    let h_end = digits(c, i);
    if h_end - i > 2 || c.get(h_end) != Some(&':') || digits(c, h_end + 1) < h_end + 3 {
        return None;
    }
    let mut end = h_end + 3;
    let h = parse_int(&text(&c[i..h_end]));
    let m = parse_int(&text(&c[h_end + 1..end]));
    let j = run(c, end, char::is_whitespace);
    if let Some(e) = at(c, j, "นาฬิกา", false).or_else(|| at(c, j, "น.", false)) {
        end = e;
    }
    if h > 24 || m > 59 {
        return None;
    }
    Some((end, clock(h, m)))
}

/// A time the way people say it: "เจ็ดโมงเช้า", "บ่ายสองโมงครึ่ง", "สองทุ่ม", "ตีห้า", "เที่ยงคืน".
fn clock(h: i128, m: i128) -> String {
    let on_the_hour = m == 0;
    let hour = match h % 24 {
        0 => "เที่ยงคืน".to_string(),
        h @ 1..=5 => format!("ตี{}", integer(h)),
        h @ 6..=11 => format!("{}โมง{}", integer(h), if on_the_hour { "เช้า" } else { "" }),
        12 => "เที่ยง".into(),
        13 => "บ่ายโมง".into(),
        h @ 14..=15 => format!("บ่าย{}โมง", integer(h - 12)),
        h @ 16..=18 => format!("{}โมง{}", integer(h - 12), if on_the_hour { "เย็น" } else { "" }),
        h => format!("{}ทุ่ม", integer(h - 18)),
    };
    match m {
        0 => hour,
        30 => format!("{hour}ครึ่ง"),
        _ => format!("{hour}{}นาที", integer(m)),
    }
}

/// "081-234-5678": digit by digit, a pause between the groups.
fn phone(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_digit() {
        return None;
    }
    let mut groups = vec![];
    let mut j = i;
    for (n, (lo, hi)) in [(2, 4), (3, 4), (3, 4)].into_iter().enumerate() {
        let end = digits(c, j);
        if !(lo..=hi).contains(&(end - j)) {
            return None;
        }
        groups.push(digit_by_digit(&text(&c[j..end])));
        j = end;
        if n < 2 {
            if !matches!(c.get(j), Some('-' | '.')) {
                return None;
            }
            j += 1;
        }
    }
    edge(c, j).then(|| (j, groups.join(" ")))
}

/// Letters and digits together ("A320", "3B", "COVID-19" after the word is gone): each said on its own.
fn letters_and_digits(c: &[char], i: usize) -> Option<(usize, String)> {
    if !edge(c, i) || !c[i].is_ascii_alphanumeric() {
        return None;
    }
    let first_digit = c[i].is_ascii_digit();
    let mut j = run(c, i, |ch| ch.is_ascii_digit() == first_digit && ch.is_ascii_alphanumeric());
    if c.get(j) == Some(&'-') {
        j += 1;
    }
    let next = *c.get(j)?;
    if !next.is_ascii_alphanumeric() || next.is_ascii_digit() == first_digit {
        return None;
    }
    let mut end = run(c, i, |ch| ch.is_ascii_alphanumeric() || ch == '-');
    while c[end - 1] == '-' {
        end -= 1;
    }
    if c.get(end) == Some(&'_') {
        return None;
    }
    let said = c[i..end]
        .iter()
        .map(|&ch| match ch {
            '-' => " ".to_string(),
            d if d.is_ascii_digit() => digit(d).to_string(),
            l => letter(l).unwrap_or_default().to_string(),
        })
        .collect();
    Some((end, said))
}

/// Where a number starts: after a minus sign only at the start of a number (so not in "100-200"), and not right
/// after a letter or digit.
fn number_start(c: &[char], i: usize) -> Option<(bool, usize)> {
    let minus = c[i] == '-' && (i == 0 || c[i - 1].is_whitespace() || "([:=".contains(c[i - 1]));
    let d = if minus { i + 1 } else { i };
    let ok = c.get(d).is_some_and(char::is_ascii_digit) && (minus || edge(c, d));
    ok.then_some((minus, d))
}

/// The decimals of a number from `j` (a dot and digits), if the number may end after them.
fn decimals(c: &[char], j: usize) -> Option<usize> {
    if c.get(j) == Some(&'.') && c.get(j + 1).is_some_and(char::is_ascii_digit) {
        let end = digits(c, j + 1);
        if edge(c, end) {
            return Some(end);
        }
    }
    None
}

/// "1,250.50".
fn comma_number(c: &[char], i: usize) -> Option<(usize, String)> {
    let (minus, d) = number_start(c, i)?;
    let mut j = digits(c, d);
    if j - d > 3 {
        return None;
    }
    let mut groups = 0;
    while c.get(j) == Some(&',') && digits(c, j + 1) == j + 4 {
        j += 4;
        groups += 1;
    }
    if groups == 0 {
        return None;
    }
    let end = match decimals(c, j) {
        Some(e) => e,
        None if edge(c, j) => j,
        None => return None,
    };
    let n: String = c[d..end].iter().filter(|&&ch| ch != ',').collect();
    Some((end, decimal(&format!("{}{n}", if minus { "-" } else { "" }))))
}

fn number(c: &[char], i: usize) -> Option<(usize, String)> {
    let (minus, d) = number_start(c, i)?;
    let j = digits(c, d);
    let end = match decimals(c, j) {
        Some(e) => e,
        None if edge(c, j) => j,
        None => return None,
    };
    let n = text(&c[d..end]);
    Some((end, number_or_id(&format!("{}{n}", if minus { "-" } else { "" }))))
}

fn abbreviation(c: &[char], i: usize) -> Option<(usize, String)> {
    let (n, end) = first_of(c, i, ABBREVIATIONS, false, |_| true)?;
    Some((end, ABBREVIATIONS[n].1.into()))
}

fn latin(c: &[char], i: usize) -> Option<(usize, String)> {
    let end = run(c, i, |ch| ch.is_ascii_alphabetic());
    (end > i).then(|| (end, c[i..end].iter().filter_map(|&ch| letter(ch)).collect()))
}

/// Spell out what isn't Thai words: numbers, times, phone numbers, units, abbreviations, English letters.
pub fn normalize(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| match c {
            '๐'..='๙' => char::from(b'0' + (c as u32 - '๐' as u32) as u8),
            _ => c,
        })
        .collect();
    let mut s = s;
    for rule in
        [email, english, unit, symbol, time, phone, letters_and_digits, comma_number, number, abbreviation, latin]
    {
        s = rewrite(&s, rule);
    }
    s.replace('-', " ")
}

/// The Thai side of the voice: its dictionary.
pub struct Thai {
    lex: Lexicon,
}

impl Thai {
    /// `lexicon` as written by `pack::thai_lexicon`.
    pub fn from_lexicon(lexicon: String) -> Thai {
        Thai { lex: Lexicon::new(lexicon) }
    }

    /// Cut normalised text into words: the longest dictionary word that doesn't end before a vowel or tone mark;
    /// else a run of ASCII letters and digits, or one character with its marks.
    fn words<'a>(&self, text: &'a str) -> Vec<&'a str> {
        let mut out = vec![];
        let mut i = 0;
        while i < text.len() {
            let rest = &text[i..];
            let first = rest.chars().next().unwrap_or(' ');
            let n = if first.is_whitespace() {
                rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len())
            } else if let Some(n) = self.lex.longest(rest, |end| !rest[end..].chars().next().is_some_and(combining)) {
                n
            } else if first.is_ascii_alphanumeric() {
                rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len())
            } else {
                let mut n = first.len_utf8();
                for c in rest[n..].chars() {
                    if !combining(c) {
                        break;
                    }
                    n += c.len_utf8();
                }
                n
            };
            out.push(&rest[..n]);
            i += n;
        }
        out
    }

    /// One word's phonemes: from the dictionary, else a consonant's name, else the longest dictionary pieces
    /// (consonant names and the characters themselves in between); a word with nothing known stays as it is.
    fn word(&self, w: &str) -> String {
        if let Some(p) = self.lex.get(w) {
            return p.into();
        }
        let mut chars = w.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && let Some(p) = letter_name(c).and_then(|n| self.lex.get(n))
        {
            return p.into();
        }
        let at: Vec<usize> = w.char_indices().map(|(i, _)| i).chain([w.len()]).collect();
        let n = at.len() - 1;
        let (mut k, mut known) = (0, false);
        let mut parts = vec![];
        while k < n {
            if let Some((l, p)) = (1..=n - k).rev().find_map(|l| self.lex.get(&w[at[k]..at[k + l]]).map(|p| (l, p))) {
                parts.push(p.to_string());
                known = true;
                k += l;
                continue;
            }
            let c = w[at[k]..].chars().next().unwrap_or(' ');
            match letter_name(c).and_then(|n| self.lex.get(n)) {
                Some(p) => {
                    parts.push(p.into());
                    known = true;
                }
                None => parts.push(c.to_string()),
            }
            k += 1;
        }
        if known { parts.join(" ") } else { w.into() }
    }

    /// The phonemes of text that went through `normalize`.
    pub fn phonemes(&self, normalized: &str) -> String {
        let mut parts: Vec<String> = vec![];
        let mut last: Option<String> = None;
        for w in self.words(normalized) {
            let w = w.trim();
            if w.is_empty() {
                continue;
            }
            if w.chars().all(|c| c == 'ๆ') {
                if let Some(p) = &last {
                    parts.push(p.clone());
                }
                continue;
            }
            let p = self.word(w);
            if w.chars().any(|c| ('\u{0E01}'..='\u{0E2E}').contains(&c)) {
                last = Some(p.clone());
            }
            parts.push(p);
        }
        parts.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_words() {
        assert_eq!(integer(0), "ศูนย์");
        assert_eq!(integer(11), "สิบเอ็ด");
        assert_eq!(integer(21), "ยี่สิบเอ็ด");
        assert_eq!(integer(101), "หนึ่งร้อยเอ็ด");
        assert_eq!(integer(1), "หนึ่ง");
        assert_eq!(integer(2569), "สองพันห้าร้อยหกสิบเก้า");
        assert_eq!(integer(1_000_000), "หนึ่งล้าน");
        assert_eq!(integer(25_000_000), "ยี่สิบห้าล้าน");
        assert_eq!(integer(-5), "ลบห้า");
        assert_eq!(decimal("1250.50"), "หนึ่งพันสองร้อยห้าสิบจุดห้าศูนย์");
        assert_eq!(number_or_id("0812345678"), "ศูนย์แปดหนึ่งสองสามสี่ห้าหกเจ็ดแปด");
    }

    /// The MakHam web demo's `normalize()` on the same text (run with Node.js), but for the time (see `clock`).
    #[test]
    fn normalizes_like_the_original() {
        for (text, want) in [
            ("พรุ่งนี้เตือนไปหาหมอตอน 10:30 นะ", "พรุ่งนี้เตือนไปหาหมอตอน สิบโมงครึ่ง นะ"),
            (
                "ราคา 1,250.50 บาท ลด 15% เหลือ 1,062 บาท",
                "ราคา หนึ่งพันสองร้อยห้าสิบจุดห้าศูนย์ บาท ลด สิบห้าเปอร์เซ็นต์ เหลือ หนึ่งพันหกสิบสอง บาท",
            ),
            (
                "โทร 081-234-5678 หรืออีเมล jaimi@gmail.com",
                "โทร ศูนย์แปดหนึ่ง สองสามสี่ ห้าหกเจ็ดแปด หรืออีเมล เจเอไอเอ็มไอ แอท จีเมล ดอท คอม",
            ),
            ("ปี พ.ศ. 2569 มี 365 วัน", "ปี พุทธศักราช สองพันห้าร้อยหกสิบเก้า มี สามร้อยหกสิบห้า วัน"),
            ("นาฬิกาปลุกดังตอน 6 โมงเช้า", "นาฬิกาปลุกดังตอน หก โมงเช้า"),
            ("ห้อง ๑๒", "ห้อง สิบสอง"),
            ("เดิน 5 km", "เดิน ห้ากิโลเมตร"),
            ("รุ่น A320", "รุ่น เอสามสองศูนย์"),
        ] {
            assert_eq!(normalize(text), want, "{text}");
        }
    }

    #[test]
    fn times_as_people_say_them() {
        for (t, want) in [
            ("0:00", "เที่ยงคืน"),
            ("5:00", "ตีห้า"),
            ("07:00 น.", "เจ็ดโมงเช้า"),
            ("7:15", "เจ็ดโมงสิบห้านาที"),
            ("12:30", "เที่ยงครึ่ง"),
            ("13:00", "บ่ายโมง"),
            ("14:30", "บ่ายสองโมงครึ่ง"),
            ("16:00", "สี่โมงเย็น"),
            ("19:00", "หนึ่งทุ่ม"),
            ("23:59", "ห้าทุ่มห้าสิบเก้านาที"),
        ] {
            assert_eq!(normalize(t), want, "{t}");
        }
        assert_eq!(normalize("1:75"), "หนึ่ง:เจ็ดสิบห้า", "not a time");
    }

    #[test]
    fn minus_only_starts_a_number() {
        assert_eq!(normalize("-5 องศา"), "ลบห้า องศา");
        assert_eq!(normalize("100-200"), "หนึ่งร้อย สองร้อย");
        assert_eq!(normalize("Windows"), "วินโดวส์");
        assert_eq!(normalize("AI"), "เอไอ");
    }

    fn tiny() -> Thai {
        let words =
            [("กิน", "kin→"), ("ข้าว", "kʰaːw↘"), ("มาก", "maːk↘"), ("กอ", "kɔː→"), ("เด็ก", "dek↓"), ("เด", "deː→")];
        Thai::from_lexicon(Lexicon::build(words.iter().map(|(k, v)| format!("{k}\t{v}")).collect()))
    }

    #[test]
    fn words_never_end_before_a_mark() {
        let t = tiny();
        assert_eq!(t.words("กินข้าว มาก"), ["กิน", "ข้าว", " ", "มาก"]);
        // "เด" is a word, but "็" follows it, so it's "เด็ก"
        assert_eq!(t.words("เด็กกิน"), ["เด็ก", "กิน"]);
        assert_eq!(t.words("ab12,ก"), ["ab12", ",", "ก"]);
    }

    #[test]
    fn phonemes_of_words_letters_and_repeats() {
        let t = tiny();
        assert_eq!(t.phonemes("กินข้าวมากๆ"), "kin→ kʰaːw↘ maːk↘ maːk↘");
        assert_eq!(t.phonemes("ก"), "kɔː→");
        assert_eq!(t.phonemes("กินข, x"), "kin→ ข , x");
    }
}

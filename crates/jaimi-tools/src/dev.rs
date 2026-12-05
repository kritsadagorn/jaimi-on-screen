//! Developer helpers: UUID v4, Base64 and URL encoding both ways, Unix timestamps both ways, number bases (hex,
//! binary, octal), and random passwords. Randomness comes from the operating system through [`Ctx::random`].

use crate::dates::{civil, days_from_civil, weekday};
use crate::num;
use crate::{Answer, Ctx, Lang, Query};

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let t = q.text.as_str();
    let lang = ctx.lang;
    if ["uuid", "guid", "uuid4", "uuid v4", "new uuid", "generate uuid", "สร้าง uuid", "สุ่ม uuid"].contains(&t)
    {
        return Some(uuid(ctx));
    }
    if let Some(s) = q.after(&["base64 decode ", "b64 decode ", "decode base64 ", "from base64 ", "ถอด base64 "])
    {
        return Some(base64_decode(s, lang));
    }
    if let Some(s) = q.after(&["base64 encode ", "b64 encode ", "encode base64 ", "to base64 ", "base64 ", "b64 "]) {
        let out = base64(s.as_bytes());
        return Some(Answer::new(out.clone(), lang.pick("Base64", "Base64"), out));
    }
    if let Some(s) = q.after(&["url decode ", "urldecode ", "decode url ", "ถอด url "]) {
        let out = url_decode(s);
        return Some(Answer::new(out.clone(), lang.pick("URL decoded", "ถอดรหัส URL แล้ว"), out));
    }
    if let Some(s) = q.after(&["url encode ", "urlencode ", "encode url ", "percent encode "]) {
        let out = url_encode(s);
        return Some(Answer::new(out.clone(), lang.pick("URL encoded", "เข้ารหัส URL แล้ว"), out));
    }
    timestamp(t, ctx).or_else(|| bases(t)).or_else(|| password(t, ctx))
}

fn uuid(ctx: &mut Ctx) -> Answer {
    let mut b = [0u8; 16];
    for chunk in b.chunks_mut(8) {
        chunk.copy_from_slice(&(ctx.random)().to_le_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x40; // version 4
    b[8] = (b[8] & 0x3f) | 0x80; // RFC 4122 variant
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let id = format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]);
    Answer::new(id.clone(), ctx.lang.pick("UUID v4, random", "UUID v4 แบบสุ่ม"), id)
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Standard or URL-safe Base64, padding optional, spaces ignored.
pub fn base64_bytes(s: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        acc = acc << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits & 0xff) as u8);
        }
    }
    Some(out)
}

fn base64_decode(s: &str, lang: Lang) -> Answer {
    match base64_bytes(s) {
        Some(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Answer::new(text.clone(), lang.pick("Decoded from Base64", "ถอดจาก Base64 แล้ว"), text),
            Err(e) => {
                let bytes = e.into_bytes();
                let hex: Vec<String> = bytes.iter().take(32).map(|b| format!("{b:02x}")).collect();
                let title = match lang {
                    Lang::En => format!("{} bytes, not text", bytes.len()),
                    Lang::Th => format!("{} ไบต์ ไม่ใช่ข้อความ", bytes.len()),
                };
                Answer::new(title, hex.join(" "), hex.concat())
            }
        },
        None => Answer::new(lang.pick("Not Base64", "ไม่ใช่ Base64"), "A–Z a–z 0–9 + / =", ""),
    }
}

pub fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = |c: u8| char::from(c).to_digit(16);
                if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                    continue;
                }
                out.push(b'%');
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `timestamp` (now), `timestamp 1700000000` (seconds or milliseconds), `timestamp 2026-12-25 10:00` (local time).
fn timestamp(t: &str, ctx: &mut Ctx) -> Option<Answer> {
    let words = ["timestamp", "unix time", "unix", "epoch", "ไทม์สแตมป์"];
    let rest = words.iter().find_map(|w| t.strip_prefix(w))?.trim();
    let rest = rest.strip_prefix("of ").or_else(|| rest.strip_prefix("now")).unwrap_or(rest).trim();
    let lang = ctx.lang;
    let off = i64::from(ctx.offset);
    let show = |secs: i64| -> String {
        let wall = secs + off;
        let day = wall.div_euclid(86_400);
        let (y, m, d) = civil(day);
        let s = wall.rem_euclid(86_400);
        let (yu, mu, du) = civil(secs.div_euclid(86_400));
        let su = secs.rem_euclid(86_400);
        const D: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        format!(
            "{y}-{m:02}-{d:02} {:02}:{:02}:{:02} {} ({}) · {yu}-{mu:02}-{du:02} {:02}:{:02}:{:02} UTC",
            s / 3600,
            s % 3600 / 60,
            s % 60,
            lang.pick("your time", "เวลาของคุณ"),
            D[weekday(day) as usize],
            su / 3600,
            su % 3600 / 60,
            su % 60
        )
    };
    if rest.is_empty() {
        return Some(Answer::new(ctx.now.to_string(), show(ctx.now), ctx.now.to_string()));
    }
    // a number: seconds, or milliseconds when it has 13 digits
    if rest.bytes().all(|b| b.is_ascii_digit()) && (9..=13).contains(&rest.len()) {
        let n: i64 = rest.parse().ok()?;
        let secs = if rest.len() >= 12 { n / 1000 } else { n };
        let body = show(secs);
        let title = body.split(" · ").next().unwrap_or_default().to_string();
        return Some(Answer::new(title, body, secs.to_string()));
    }
    // yyyy-mm-dd [hh:mm[:ss]], in local time
    let (date, time) = rest.split_once(' ').unwrap_or((rest, ""));
    let mut p = date.split('-').map(str::parse::<u32>);
    let (y, m, d) = (p.next()?.ok()?, p.next()?.ok()?, p.next()?.ok()?);
    if !(1970..=9999).contains(&y)
        || !(1..=12).contains(&m)
        || d < 1
        || d > u32::from(crate::dates::days_in_month(y as i32, m as u8))
    {
        return None;
    }
    let mut hms = time.split(':').filter(|x| !x.is_empty()).map(str::parse::<i64>);
    let h = hms.next().unwrap_or(Ok(0)).ok()?;
    let mi = hms.next().unwrap_or(Ok(0)).ok()?;
    let s = hms.next().unwrap_or(Ok(0)).ok()?;
    let secs = days_from_civil(y as i32, m as u8, d as u8) * 86_400 + h * 3600 + mi * 60 + s - off;
    Some(Answer::new(secs.to_string(), show(secs), secs.to_string()))
}

/// `hex 255`, `255 to binary`, `0xff`, `0b1010 to hex`, `octal 8`, `decimal 0x1f`.
fn bases(t: &str) -> Option<Answer> {
    let read = |s: &str| -> Option<u64> {
        let s = s.trim().replace('_', "");
        let (digits, radix) = match s.get(..2) {
            Some("0x") => (&s[2..], 16),
            Some("0b") => (&s[2..], 2),
            Some("0o") => (&s[2..], 8),
            _ => (s.as_str(), 10),
        };
        let digits = digits.replace(',', "");
        u64::from_str_radix(&digits, radix).ok()
    };
    let targets: &[(&str, u32)] = &[
        ("hexadecimal", 16),
        ("hex", 16),
        ("binary", 2),
        ("bin", 2),
        ("octal", 8),
        ("decimal", 10),
        ("ฐานสิบหก", 16),
        ("ฐานสอง", 2),
        ("ฐานแปด", 8),
        ("ฐานสิบ", 10),
    ];
    let (n, radix) = 'found: {
        // "hex 255"
        for (w, r) in targets {
            if let Some(rest) = t.strip_prefix(w) {
                if rest.starts_with(' ') {
                    if let Some(n) = read(rest) {
                        break 'found (n, *r);
                    }
                }
            }
        }
        // "255 to hex", "0xff in binary", "255 เป็นฐานสอง"
        for sep in [" to ", " in ", " as ", " เป็น", " แปลงเป็น"] {
            if let Some((a, b)) = t.split_once(sep) {
                let b = b.trim();
                if let Some((_, r)) = targets.iter().find(|(w, _)| b == *w) {
                    if let Some(n) = read(a) {
                        break 'found (n, *r);
                    }
                }
            }
        }
        // a bare 0x / 0b / 0o number: show it in decimal
        if matches!(t.get(..2), Some("0x" | "0b" | "0o")) && !t.contains(' ') {
            if let Some(n) = read(t) {
                break 'found (n, 10);
            }
        }
        return None;
    };
    let in_base = |r: u32| match r {
        16 => format!("0x{n:X}"),
        2 => format!("0b{n:b}"),
        8 => format!("0o{n:o}"),
        _ => num::int(n as i64),
    };
    let body = [10, 16, 2, 8].iter().map(|r| in_base(*r)).collect::<Vec<_>>().join(" = ");
    let copy = match radix {
        16 => format!("{n:X}"),
        2 => format!("{n:b}"),
        8 => format!("{n:o}"),
        _ => n.to_string(),
    };
    Some(Answer::new(in_base(radix), body, copy))
}

/// `password`, `password 24`, `รหัสผ่าน 12 ตัว`: letters, digits and symbols, at least one of each.
fn password(t: &str, ctx: &mut Ctx) -> Option<Answer> {
    let asks = ["password", "passphrase", "รหัสผ่าน", "พาสเวิร์ด"].iter().any(|w| t.contains(w))
        && ["generate", "random", "new", "strong", "make", "create", "สุ่ม", "สร้าง", "ขอ", "ใหม่"]
            .iter()
            .any(|w| t.contains(w))
        || t.starts_with("password")
        || t.starts_with("รหัสผ่าน")
        || t.starts_with("พาสเวิร์ด");
    if !asks {
        return None;
    }
    let len = num::all(t).first().map_or(16.0, |v| *v).clamp(8.0, 128.0) as usize;
    const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const DIGIT: &[u8] = b"23456789";
    const SYMBOL: &[u8] = b"!@#$%^&*-_=+?";
    let all: Vec<u8> = [LOWER, UPPER, DIGIT, SYMBOL].concat();
    // one of each kind for sure, the rest from all of them, then shuffled (Fisher-Yates) so the sure ones can
    // be anywhere
    let mut pw: Vec<u8> =
        [LOWER, UPPER, DIGIT, SYMBOL].iter().map(|set| set[ctx.below(set.len() as u64) as usize]).collect();
    pw.extend((4..len).map(|_| all[ctx.below(all.len() as u64) as usize]));
    for i in (1..pw.len()).rev() {
        let j = ctx.below(i as u64 + 1) as usize;
        pw.swap(i, j);
    }
    let pw = String::from_utf8(pw).unwrap_or_default();
    let body = match ctx.lang {
        Lang::En => format!(
            "{len} characters · made on this device, never saved · easy-to-confuse letters (l, I, O, 0, 1) left out"
        ),
        Lang::Th => format!("{len} ตัว · สร้างในเครื่องนี้ ไม่ได้บันทึกไว้ · ไม่มีตัวที่สับสนง่าย (l, I, O, 0, 1)"),
    };
    Some(Answer::new(pw.clone(), body, pw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang::{En, Th};
    use crate::testing::*;

    #[test]
    fn base64_both_ways() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64("สวัสดี".as_bytes()), "4Liq4Lin4Lix4Liq4LiU4Li1");
        assert_eq!(base64_bytes("Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(base64_bytes("Zm8").unwrap(), b"fo");
        assert_eq!(title(En, "base64 Hello"), "SGVsbG8=");
        assert_eq!(title(En, "base64 decode SGVsbG8="), "Hello");
        assert_eq!(title(En, "base64 decode !!"), "Not Base64");
    }

    #[test]
    fn url_both_ways() {
        assert_eq!(url_encode("a b&c=ไทย"), "a%20b%26c%3D%E0%B9%84%E0%B8%97%E0%B8%A2");
        assert_eq!(url_decode("a%20b+c%3D%E0%B9%84%E0%B8%97%E0%B8%A2"), "a b c=ไทย");
        assert_eq!(url_decode("100%"), "100%");
        assert_eq!(title(En, "url encode a b"), "a%20b");
    }

    #[test]
    fn timestamps() {
        assert_eq!(title(En, "timestamp"), "1796439600");
        assert_eq!(title(En, "timestamp 1796439600"), "2026-12-05 10:00:00 your time (Sat)");
        assert_eq!(title(En, "unix 1796439600000"), "2026-12-05 10:00:00 your time (Sat)");
        assert_eq!(title(En, "timestamp 2026-12-05 10:00"), "1796439600");
    }

    #[test]
    fn number_bases() {
        assert_eq!(title(En, "hex 255"), "0xFF");
        assert_eq!(title(En, "255 to binary"), "0b11111111");
        assert_eq!(title(En, "0xff"), "255");
        assert_eq!(title(Th, "10 เป็นฐานสอง"), "0b1010");
        assert_eq!(title(En, "octal 8"), "0o10");
    }

    #[test]
    fn uuids_and_passwords() {
        let id = title(En, "uuid");
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"));
        let pw = title(En, "password 20");
        assert_eq!(pw.len(), 20);
        assert_eq!(title(Th, "สุ่มรหัสผ่าน 12 ตัว").len(), 12);
        assert_eq!(title(En, "forgot my password"), "<none>");
        // every kind of character, even when the 8 come from a generator that always says the same
        let mut same = || 42u64;
        let mut ctx = Ctx { lang: En, now: 0, offset: 0, random: &mut same };
        let pw = crate::run("password 8", &mut ctx).unwrap().title;
        assert_eq!(pw.len(), 8);
        for set in ["abcdefghijkmnopqrstuvwxyz", "ABCDEFGHJKLMNPQRSTUVWXYZ", "23456789", "!@#$%^&*-_=+?"] {
            assert!(pw.chars().any(|c| set.contains(c)), "{pw} lacks one of {set}");
        }
        // and a generator stuck in the uneven top of its range still gives an answer
        let mut top = || u64::MAX;
        let mut ctx = Ctx { lang: En, now: 0, offset: 0, random: &mut top };
        assert!(crate::run("uuid", &mut ctx).is_some());
    }
}

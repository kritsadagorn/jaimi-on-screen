//! Design helpers: colors between hex, RGB and HSL (`#f5bec8`, `rgb(245, 190, 200)`, `hsl(350 72% 85%)`), WCAG
//! contrast (`contrast #777 #fff`), px / rem / pt (`24px to rem`, `1.5rem to px base 10`), and aspect ratios
//! (`1920x1080`, `16:9 width 1280`).

use crate::num;
use crate::{Answer, Ctx, Lang, Query};

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let t = q.text.as_str();
    let lang = ctx.lang;
    contrast(t, lang).or_else(|| color(t)).or_else(|| css_units(t)).or_else(|| ratio(t, lang))
}

/// Colors in `t`, in order.
fn colors(t: &str) -> Vec<[u8; 3]> {
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        if !t.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let rest = &t[i..];
        let found = if rest.starts_with('#') {
            hex(rest)
        } else if rest.starts_with("rgb") {
            func(rest).and_then(|(v, used)| (v.len() >= 3).then(|| (rgb_of(&v), used)))
        } else if rest.starts_with("hsl") {
            func(rest).and_then(|(v, used)| (v.len() >= 3).then(|| (hsl_to_rgb(v[0], v[1], v[2]), used)))
        } else {
            None
        };
        match found {
            Some((c, used)) => {
                out.push(c);
                i += used.max(1);
            }
            None => i += rest.chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

/// `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa` (alpha ignored): (color, bytes used).
fn hex(s: &str) -> Option<([u8; 3], usize)> {
    let digits = s[1..].bytes().take_while(u8::is_ascii_hexdigit).count();
    let h = &s[1..1 + digits];
    let at = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok();
    let c = match digits {
        3 | 4 => [at(0, 1)? * 17, at(1, 1)? * 17, at(2, 1)? * 17],
        6 | 8 => [at(0, 2)?, at(2, 2)?, at(4, 2)?],
        _ => return None,
    };
    Some((c, 1 + digits))
}

/// `rgb(1, 2, 3)`, `rgba(1 2 3 / 50%)`, `hsl 350 72 85`: (numbers, bytes used).
fn func(s: &str) -> Option<(Vec<f64>, usize)> {
    let name = s.bytes().take_while(u8::is_ascii_alphabetic).count();
    let rest = &s[name..];
    let (inner, used) = match rest.trim_start().strip_prefix('(') {
        Some(r) => {
            let close = r.find(')').unwrap_or(r.len());
            (&r[..close], s.len() - r.len() + close + 1)
        }
        None => (rest, s.len()),
    };
    let v = num::all(inner);
    (!v.is_empty()).then_some((v, used.min(s.len())))
}

fn rgb_of(v: &[f64]) -> [u8; 3] {
    [v[0], v[1], v[2]].map(|x| x.clamp(0.0, 255.0).round() as u8)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [u8; 3] {
    let (h, s, l) = (h.rem_euclid(360.0) / 360.0, (s / 100.0).clamp(0.0, 1.0), (l / 100.0).clamp(0.0, 1.0));
    if s == 0.0 {
        let g = (l * 255.0).round() as u8;
        return [g, g, g];
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f64| {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round() as u8
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}

/// (hue 0-360, saturation %, lightness %), rounded.
fn rgb_to_hsl([r, g, b]: [u8; 3]) -> (i64, i64, i64) {
    let (r, g, b) = (f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0, 0, (l * 100.0).round() as i64);
    }
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((h * 60.0).round() as i64 % 360, (s * 100.0).round() as i64, (l * 100.0).round() as i64)
}

fn hex_of([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn rgb_text([r, g, b]: [u8; 3]) -> String {
    format!("rgb({r}, {g}, {b})")
}

fn hsl_text(c: [u8; 3]) -> String {
    let (h, s, l) = rgb_to_hsl(c);
    format!("hsl({h}, {s}%, {l}%)")
}

fn color(t: &str) -> Option<Answer> {
    let cs = colors(t);
    let [c] = cs.as_slice() else { return None };
    let c = *c;
    // whatever was typed, the answer is the other form
    let (title, body) = if t.contains('#') {
        (rgb_text(c), format!("{} · {}", hex_of(c), hsl_text(c)))
    } else {
        (hex_of(c), format!("{} · {}", rgb_text(c), hsl_text(c)))
    };
    let mut a = Answer::new(title.clone(), body, title);
    a.swatch = Some(u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]));
    Some(a)
}

fn luminance(c: [u8; 3]) -> f64 {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// WCAG 2 contrast ratio, 1 to 21.
pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn contrast(t: &str, lang: Lang) -> Option<Answer> {
    if !["contrast", "คอนทราสต์", "คอนทราส"].iter().any(|w| t.contains(w)) {
        return None;
    }
    let cs = colors(t);
    let [a, b] = cs.get(..2)? else { return None };
    let r = contrast_ratio(*a, *b);
    // WCAG: never round up into a pass
    let shown = num::plain((r * 100.0).floor() / 100.0);
    let verdict = match (lang, r) {
        (Lang::En, r) if r >= 7.0 => "Passes AA and AAA",
        (Lang::En, r) if r >= 4.5 => "Passes AA · AAA needs 7:1",
        (Lang::En, r) if r >= 3.0 => "Large text only · AA needs 4.5:1",
        (Lang::En, _) => "Fails AA · needs 4.5:1, or 3:1 for large text",
        (Lang::Th, r) if r >= 7.0 => "ผ่านทั้ง AA และ AAA",
        (Lang::Th, r) if r >= 4.5 => "ผ่าน AA · AAA ต้อง 7:1",
        (Lang::Th, r) if r >= 3.0 => "ใช้ได้กับตัวใหญ่เท่านั้น · AA ต้อง 4.5:1",
        (Lang::Th, _) => "ไม่ผ่าน AA · ต้อง 4.5:1 หรือ 3:1 สำหรับตัวใหญ่",
    };
    let body = format!("{} / {} · {verdict}", hex_of(*a), hex_of(*b));
    Some(Answer::new(format!("{shown}:1"), body, format!("{shown}:1")))
}

/// `24px to rem`, `1.5rem to px`, `12pt to px`, `16px to pt`, with `base 10` for a root size other than 16px.
fn css_units(t: &str) -> Option<Answer> {
    let (v, used) = num::lead(t)?;
    let rest = t[used..].trim_start();
    let unit =
        ["px", "rem", "em", "pt"].into_iter().find(|u| rest.starts_with(u) && num::word_end(&rest[u.len()..]))?;
    let rest = rest[unit.len()..].trim_start();
    let rest = ["to ", "in ", "as ", "เป็น"].iter().find_map(|c| rest.strip_prefix(c))?.trim_start();
    let to = ["px", "rem", "em", "pt"].into_iter().find(|u| rest.starts_with(u) && num::word_end(&rest[u.len()..]))?;
    if to == unit {
        return None;
    }
    let base = ["base ", "at ", "root ", "ฐาน "]
        .iter()
        .find_map(|w| t.find(w).map(|i| &t[i + w.len()..]))
        .and_then(num::lead)
        .map_or(16.0, |x| x.0);
    if base <= 0.0 {
        return None;
    }
    let px = match unit {
        "rem" | "em" => v * base,
        "pt" => v * 4.0 / 3.0,
        _ => v,
    };
    let out = match to {
        "rem" | "em" => px / base,
        "pt" => px * 0.75,
        _ => px,
    };
    let out = num::round_sig(out, 6);
    let title = format!("{}{to}", num::plain(out));
    let body = if matches!(to, "rem" | "em") || matches!(unit, "rem" | "em") {
        format!("1rem = {}px", num::plain(base))
    } else {
        "1pt = 1.333px · 96 dpi".to_string()
    };
    Some(Answer::new(title.clone(), body, title))
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn ratio(t: &str, lang: Lang) -> Option<Answer> {
    let asks = ["ratio", "aspect", "อัตราส่วน"].iter().any(|w| t.contains(w));
    // 16:9 width 1280
    if let Some((w, h, given)) = scale(t) {
        let (title, body) = match given {
            Side::Width(x) => {
                let y = x * h / w;
                (format!("{} × {}", num::fmt(x), num::fmt(y)), lang.pick("height worked out", "คำนวณความสูงให้แล้ว"))
            }
            Side::Height(y) => {
                let x = y * w / h;
                (format!("{} × {}", num::fmt(x), num::fmt(y)), lang.pick("width worked out", "คำนวณความกว้างให้แล้ว"))
            }
        };
        return Some(Answer::new(title.clone(), format!("{}:{} · {body}", num::plain(w), num::plain(h)), title));
    }
    // 1920x1080
    let mut s = t;
    for p in ["aspect ratio", "ratio", "of", "อัตราส่วน"] {
        s = s.trim_start();
        s = s.strip_prefix(p).unwrap_or(s);
    }
    let s = s.trim();
    let (a, b) =
        s.split_once(['x', '×', ' ']).map(|(a, b)| (a.trim(), b.trim().trim_start_matches(['x', '×']).trim()))?;
    let (w, h): (u64, u64) = (a.parse().ok()?, b.parse().ok()?);
    if w == 0 || h == 0 || (!asks && (w < 240 || h < 240)) {
        return None;
    }
    let g = gcd(w, h);
    let (rw, rh) = (w / g, h / g);
    let r = w as f64 / h as f64;
    const COMMON: [(u64, u64); 13] =
        [(1, 1), (5, 4), (4, 3), (3, 2), (16, 10), (16, 9), (2, 1), (21, 9), (9, 16), (3, 4), (4, 5), (2, 3), (10, 16)];
    let near =
        COMMON.iter().find(|(cw, ch)| ((*cw as f64 / *ch as f64) / r - 1.0).abs() < 0.02 && (*cw, *ch) != (rw, rh));
    let title = match near {
        Some((cw, ch)) if rw > 50 => format!("≈ {cw}:{ch}"),
        _ => format!("{rw}:{rh}"),
    };
    let body = match lang {
        Lang::En => format!("{w} × {h} · {}:1 · {} pixels", num::plain(num::round_sig(r, 4)), num::int((w * h) as i64)),
        Lang::Th => format!("{w} × {h} · {}:1 · {} พิกเซล", num::plain(num::round_sig(r, 4)), num::int((w * h) as i64)),
    };
    let copy = format!("{rw}:{rh}");
    Some(Answer::new(title, body, copy))
}

enum Side {
    Width(f64),
    Height(f64),
}

/// `16:9 width 1280`, `4:3 สูง 600`: (ratio width, ratio height, the side given).
fn scale(t: &str) -> Option<(f64, f64, Side)> {
    let (rw, used) = num::lead(t)?;
    let r = t[used..].strip_prefix(':')?;
    let (rh, used2) = num::lead(r)?;
    let rest = r[used2..].trim();
    if rw <= 0.0 || rh <= 0.0 {
        return None;
    }
    let n = num::all(rest).into_iter().next()?;
    let side = if ["width", "wide", "w ", "กว้าง"].iter().any(|w| rest.contains(w)) {
        Side::Width(n)
    } else if ["height", "tall", "high", "h ", "สูง"].iter().any(|w| rest.contains(w)) {
        Side::Height(n)
    } else {
        return None;
    };
    Some((rw, rh, side))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang::{En, Th};
    use crate::testing::*;

    #[test]
    fn colors_between_forms() {
        assert_eq!(title(En, "#f5bec8"), "rgb(245, 190, 200)");
        assert_eq!(title(En, "#fff"), "rgb(255, 255, 255)");
        assert_eq!(title(En, "rgb(245, 190, 200)"), "#F5BEC8");
        assert_eq!(title(En, "hsl(0, 100%, 50%)"), "#FF0000");
        assert_eq!(hsl_text([245, 190, 200]), "hsl(349, 73%, 85%)");
        assert_eq!(ask(En, "#f5bec8").unwrap().swatch, Some(0xF5BEC8));
    }

    #[test]
    fn contrast() {
        assert_eq!(title(En, "contrast #000 #fff"), "21:1");
        assert_eq!(title(En, "contrast #777 on #fff"), "4.47:1");
        assert!(ask(Th, "คอนทราสต์ #777 #fff").unwrap().body.contains("ตัวใหญ่"));
    }

    #[test]
    fn css_units() {
        assert_eq!(title(En, "24px to rem"), "1.5rem");
        assert_eq!(title(En, "1.5rem to px"), "24px");
        assert_eq!(title(En, "24px to rem base 10"), "2.4rem");
        assert_eq!(title(En, "12pt to px"), "16px");
        assert_eq!(title(Th, "16px เป็น pt"), "12pt");
    }

    #[test]
    fn aspect_ratios() {
        assert_eq!(title(En, "1920x1080"), "16:9");
        assert_eq!(title(En, "1366 x 768"), "≈ 16:9");
        assert_eq!(title(En, "aspect ratio 1080x1350"), "4:5");
        assert_eq!(title(En, "16:9 width 1280"), "1,280 × 720");
        assert_eq!(title(Th, "4:3 สูง 600"), "800 × 600");
        assert_eq!(title(En, "12x3"), "36", "small numbers are a sum");
    }
}

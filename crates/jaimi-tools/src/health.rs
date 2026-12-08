//! Health helpers: BMI with the Asian cut-offs used in Thailand (`bmi 170 65`, `bmi สูง 160 หนัก 52`), and sleep
//! times by 90-minute cycles (`sleep now`, `wake up at 6:30`, `ตื่นตี 5 ควรนอนกี่โมง`).

use crate::clock::{hhmm, time_in};
use crate::num;
use crate::{Answer, Ctx, Lang, Query};

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let t = q.text.as_str();
    bmi(t, ctx.lang).or_else(|| sleep(t, ctx))
}

fn bmi(t: &str, lang: Lang) -> Option<Answer> {
    if !["bmi", "บีเอ็มไอ", "ดัชนีมวลกาย"].iter().any(|w| t.contains(w)) {
        return None;
    }
    let (mut h, mut w) = (None, None);
    let mut loose = vec![];
    for (v, start, end) in num::positions(t) {
        let after = t[end..].trim_start();
        let before = t[..start].trim_end();
        let says_height = ["cm", "ซม", "เซน", "เมตร", "m "].iter().any(|u| after.starts_with(u))
            || after == "m"
            || ["height", "tall", "สูง"].iter().any(|l| before.ends_with(l));
        let says_weight = ["kg", "กก", "กิโล", "kilo"].iter().any(|u| after.starts_with(u))
            || ["weight", "weigh", "หนัก"].iter().any(|l| before.ends_with(l));
        if says_height && h.is_none() {
            h = Some(v);
        } else if says_weight && w.is_none() {
            w = Some(v);
        } else {
            loose.push(v);
        }
    }
    // unmarked numbers: a value under 3 is metres; otherwise the larger is the height, or the first when both
    // could be (people write height first)
    match (h, w, loose.as_slice()) {
        (Some(_), Some(_), _) => {}
        (Some(_), None, [x, ..]) => w = Some(*x),
        (None, Some(_), [x, ..]) => h = Some(*x),
        (None, None, [a, b, ..]) => {
            let (a, b) = (*a, *b);
            let a_is_height = b >= 3.0 && (a < 3.0 || a >= b || (b >= 100.0 && a >= 100.0));
            (h, w) = if a_is_height { (Some(a), Some(b)) } else { (Some(b), Some(a)) };
        }
        _ => return None,
    }
    let (h, w) = (h?, w?);
    let m = if h < 3.0 { h } else { h / 100.0 };
    if !(0.5..=2.8).contains(&m) || !(2.0..=400.0).contains(&w) {
        return None;
    }
    let bmi = w / (m * m);
    let label = match (lang, bmi) {
        (Lang::En, b) if b < 18.5 => "Underweight",
        (Lang::En, b) if b < 23.0 => "Normal",
        (Lang::En, b) if b < 25.0 => "Overweight",
        (Lang::En, b) if b < 30.0 => "Obese, level 1",
        (Lang::En, _) => "Obese, level 2",
        (Lang::Th, b) if b < 18.5 => "น้ำหนักน้อยกว่าเกณฑ์",
        (Lang::Th, b) if b < 23.0 => "ปกติ",
        (Lang::Th, b) if b < 25.0 => "น้ำหนักเกิน",
        (Lang::Th, b) if b < 30.0 => "อ้วนระดับ 1",
        (Lang::Th, _) => "อ้วนระดับ 2",
    };
    let shown = (bmi * 10.0).round() / 10.0;
    let (lo, hi) = (18.5 * m * m, 22.9 * m * m);
    let cm = num::plain((m * 100.0).round());
    let r = |x: f64| num::plain((x * 10.0).round() / 10.0);
    let body = match lang {
        Lang::En => format!("Healthy for {cm} cm: {}–{} kg · Asian cut-offs (18.5–22.9)", r(lo), r(hi)),
        Lang::Th => format!("น้ำหนักที่เหมาะกับส่วนสูง {cm} ซม.: {}–{} กก. · เกณฑ์คนเอเชีย (18.5–22.9)", r(lo), r(hi)),
    };
    Some(Answer::new(format!("{} · {label}", num::plain(shown)), body, num::plain(shown)))
}

/// Minutes most people take to fall asleep.
const FALL: i64 = 15 * 60;
/// One sleep cycle.
const CYCLE: i64 = 90 * 60;

fn sleep(t: &str, ctx: &mut Ctx) -> Option<Answer> {
    // an alarm or a reminder is for the reminders, not for this
    if ["wake me", "ปลุก", "remind", "เตือน", "alarm"].iter().any(|w| t.contains(w)) {
        return None;
    }
    let wake = ["wake", "get up", "ตื่น"].iter().any(|w| t.contains(w));
    let sleep = ["sleep", "bed", "นอน"].iter().any(|w| t.contains(w));
    if !wake && !sleep {
        return None;
    }
    let lang = ctx.lang;
    let at = time_in(t).map(|x| x.0 * 60);
    let now = ["now", "ตอนนี้", "เดี๋ยวนี้"].iter().any(|w| t.contains(w));
    let or = lang.pick("or", "หรือ");
    // "when should I go to bed?" with no time: for when the user said they usually wake up
    let asks_bedtime = [
        "when should i sleep",
        "when should i go to bed",
        "what time should i sleep",
        "what time should i go to bed",
        "bedtime",
        "ควรนอนกี่โมง",
        "นอนกี่โมงดี",
        "ควรนอนตอนไหน",
        "ควรเข้านอนกี่โมง",
        "เข้านอนกี่โมงดี",
    ]
    .iter()
    .any(|w| t.contains(w));
    if asks_bedtime
        && at.is_none()
        && !now
        && let Some((h, m)) = ctx.known.wake
    {
        let w = i64::from(h) * 3600 + i64::from(m) * 60;
        let bed = |k: i64| hhmm(w - FALL - k * CYCLE);
        let body = match lang {
            Lang::En => format!("To wake up at {} as usual: 6 or 5 sleep cycles · 4 cycles: {}", hhmm(w), bed(4)),
            Lang::Th => format!("เพื่อตื่น {} ตามปกติ: นอน 6 หรือ 5 รอบ · 4 รอบ: {}", hhmm(w), bed(4)),
        };
        let mut a = Answer::new(format!("{} {or} {}", bed(6), bed(5)), body, bed(5));
        a.remembered = true;
        return Some(a);
    }
    if wake && let Some(w) = at {
        // when to go to bed for 6 or 5 cycles
        let bed = |k: i64| hhmm(w - FALL - k * CYCLE);
        let title = format!("{} {or} {}", bed(6), bed(5));
        let body = match lang {
            Lang::En => {
                format!("6 or 5 sleep cycles (9 h or 7 h 30 min) and 15 min to fall asleep · 4 cycles: {}", bed(4))
            }
            Lang::Th => format!("นอน 6 หรือ 5 รอบ (9 ชม. หรือ 7 ชม. 30 นาที) รวมเวลาหลับ 15 นาที · 4 รอบ: {}", bed(4)),
        };
        return Some(Answer::new(title, body, bed(5)));
    }
    if sleep && (at.is_some() || now) {
        let start = at.unwrap_or(ctx.now + i64::from(ctx.offset));
        let up = |k: i64| hhmm(start + FALL + k * CYCLE);
        let title = format!("{} {or} {}", up(5), up(6));
        let body = match lang {
            Lang::En => {
                format!("5 or 6 sleep cycles (7 h 30 min or 9 h), counting 15 min to fall asleep · 4 cycles: {}", up(4))
            }
            Lang::Th => format!("นอน 5 หรือ 6 รอบ (7 ชม. 30 นาที หรือ 9 ชม.) รวมเวลาหลับ 15 นาที · 4 รอบ: {}", up(4)),
        };
        return Some(Answer::new(title, body, up(5)));
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::Lang::{En, Th};
    use crate::testing::*;

    #[test]
    fn bmi() {
        assert_eq!(title(En, "bmi 170 65"), "22.5 · Normal");
        assert_eq!(title(En, "bmi 65 170"), "22.5 · Normal");
        assert_eq!(title(En, "bmi 65kg 1.7m"), "22.5 · Normal");
        assert_eq!(title(Th, "bmi สูง 160 หนัก 70"), "27.3 · อ้วนระดับ 1");
        assert_eq!(title(En, "bmi 180 120"), "37 · Obese, level 2");
        assert_eq!(title(En, "what is bmi"), "<none>");
    }

    #[test]
    fn sleep_cycles() {
        assert_eq!(title(En, "wake up at 6:30"), "21:15 or 22:45");
        assert_eq!(title(Th, "ตื่นตี 5 ควรนอนกี่โมง"), "19:45 หรือ 21:15");
        // the test clock says 10:00
        assert_eq!(title(En, "if i sleep now"), "17:45 or 19:15");
        assert_eq!(title(En, "wake me up at 6:30"), "<none>");
        assert_eq!(title(En, "i can't sleep"), "<none>");
        let up = crate::Known { wake: Some((6, 30)), ..Default::default() };
        let a = ask_knowing(Th, "ควรนอนกี่โมง", &up).unwrap();
        assert_eq!((a.title.as_str(), a.remembered), ("21:15 หรือ 22:45", true));
        assert_eq!(title(En, "when should i go to bed"), "<none>", "nothing remembered: no guess");
    }
}

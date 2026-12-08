//! What Jaimi says on the phone, in English and Thai: the same words as the desktop app's catalog
//! (apps/desktop/translations/th), so both read alike.

use jaimi_core::facts::Day;
use jaimi_core::{List, Now, Repeat};

/// English or Thai.
pub fn w(th: bool, en: &str, thai: &str) -> String {
    if th { thai } else { en }.to_string()
}

/// "1 hr 5 min", "1 ชั่วโมง 5 นาที".
pub fn duration(th: bool, secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let mut parts = vec![];
    if h > 0 {
        parts.push(if th { format!("{h} ชั่วโมง") } else { format!("{h} hr") });
    }
    if m > 0 {
        parts.push(if th { format!("{m} นาที") } else { format!("{m} min") });
    }
    if s > 0 || parts.is_empty() {
        parts.push(if th { format!("{s} วินาที") } else { format!("{s} sec") });
    }
    parts.join(" ")
}

/// 0 Monday .. 6 Sunday.
pub fn weekday(th: bool, d: u8) -> &'static str {
    const EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    const TH: [&str; 7] = ["วันจันทร์", "วันอังคาร", "วันพุธ", "วันพฤหัสบดี", "วันศุกร์", "วันเสาร์", "วันอาทิตย์"];
    (if th { TH } else { EN })[usize::from(d.min(6))]
}

pub fn list_name(th: bool, list: List) -> String {
    match list {
        List::Shopping => w(th, "shopping list", "รายการซื้อของ"),
        List::Todo => w(th, "to-do list", "สิ่งที่ต้องทำ"),
    }
}

/// When a reminder rings, in words: "tomorrow at 09:00", "ทุกวันตอน 20:00".
pub fn when(th: bool, n: Now, at: i64, repeat: Repeat) -> String {
    let clock = n.clock(at);
    let (_, mo, dd, ..) = Now { unix: at, offset: n.offset }.local();
    let date = Day::new(dd, mo).map_or(String::new(), |d| d.text(th));
    let day = weekday(th, n.weekday(at));
    match (repeat, th) {
        (Repeat::Daily, false) => format!("every day at {clock}"),
        (Repeat::Daily, true) => format!("ทุกวันตอน {clock}"),
        (Repeat::Weekly, false) => format!("every {day} at {clock}"),
        (Repeat::Weekly, true) => format!("ทุก{day} ตอน {clock}"),
        (Repeat::Yearly, false) => format!("every year on {date}"),
        (Repeat::Yearly, true) => format!("ทุกปีวันที่ {date}"),
        (Repeat::Every { secs }, false) => format!("every {}, from 07:00 to 22:00", duration(th, secs)),
        (Repeat::Every { secs }, true) => format!("ทุก {} ตั้งแต่ 07:00 ถึง 22:00", duration(th, secs)),
        (Repeat::Once, _) => match (n.days_until(at), th) {
            (..=0, false) => format!("at {clock}"),
            (..=0, true) => format!("ตอน {clock}"),
            (1, false) => format!("tomorrow at {clock}"),
            (1, true) => format!("พรุ่งนี้ตอน {clock}"),
            (2..=6, false) => format!("on {day} at {clock}"),
            (2..=6, true) => format!("{day} ตอน {clock}"),
            (_, false) => format!("on {date} at {clock}"),
            (_, true) => format!("{date} ตอน {clock}"),
        },
    }
}

/// The first letter in capitals (English; Thai has none).
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

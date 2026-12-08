//! Small random helpers: flip a coin, roll dice (`roll 2d6`), a random number (`random number 1-100`), pick one from
//! a list (`pick tea, coffee, juice`), and what to eat (`กินอะไรดี`).

use crate::num;
use crate::{Answer, Ctx, Lang, Query};

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let t = q.text.as_str();
    coin(t, ctx).or_else(|| dice(t, ctx)).or_else(|| number(t, ctx)).or_else(|| food(t, ctx)).or_else(|| pick(q, ctx))
}

fn coin(t: &str, ctx: &mut Ctx) -> Option<Answer> {
    let words = [
        "flip a coin",
        "coin flip",
        "flip coin",
        "toss a coin",
        "coin toss",
        "heads or tails",
        "โยนเหรียญ",
        "หัวหรือก้อย",
        "หัวก้อย",
    ];
    if !words.iter().any(|w| t.contains(w)) {
        return None;
    }
    let heads = ctx.below(2) == 0;
    let title = match (ctx.lang, heads) {
        (Lang::En, true) => "Heads",
        (Lang::En, false) => "Tails",
        (Lang::Th, true) => "หัว",
        (Lang::Th, false) => "ก้อย",
    };
    Some(Answer::new(title, ctx.lang.pick("Flipped a coin", "โยนเหรียญแล้ว"), title))
}

/// `2d6`, `d20`: (dice, sides).
fn notation(t: &str) -> Option<(u64, u64)> {
    t.split_whitespace().find_map(|w| {
        let (n, s) = w.split_once('d')?;
        let n = if n.is_empty() { 1 } else { n.parse().ok()? };
        let s: u64 = s.parse().ok()?;
        ((1..=100).contains(&n) && (2..=1000).contains(&s)).then_some((n, s))
    })
}

fn dice(t: &str, ctx: &mut Ctx) -> Option<Answer> {
    let words = ["roll a die", "roll a dice", "roll the dice", "roll dice", "dice", "ลูกเต๋า", "ทอยเต๋า"];
    let nd = notation(t);
    if nd.is_none() && !words.iter().any(|w| t.contains(w)) && t != "roll" {
        return None;
    }
    let (n, sides) = nd.unwrap_or_else(|| {
        let n = num::all(t).first().map_or(1.0, |v| *v).clamp(1.0, 100.0) as u64;
        (n, 6)
    });
    let rolls: Vec<u64> = (0..n).map(|_| ctx.below(sides) + 1).collect();
    let total: u64 = rolls.iter().sum();
    let list = rolls.iter().map(u64::to_string).collect::<Vec<_>>().join(" + ");
    let body = match ctx.lang {
        Lang::En => format!("{n}d{sides}: {list}"),
        Lang::Th => format!("ลูกเต๋า {sides} หน้า {n} ลูก: {list}"),
    };
    Some(Answer::new(total.to_string(), body, total.to_string()))
}

fn number(t: &str, ctx: &mut Ctx) -> Option<Answer> {
    let words = ["random number", "random between", "random from", "pick a number", "สุ่มเลข", "สุ่มตัวเลข"];
    let bare = t.strip_prefix("random ").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
    if !bare && !words.iter().any(|w| t.contains(w)) {
        return None;
    }
    let ns: Vec<i64> =
        num::all(t).into_iter().filter(|v| v.fract() == 0.0 && v.abs() < 1e15).map(|v| v as i64).collect();
    let (lo, hi) = match ns.as_slice() {
        [a, b, ..] => (*a.min(b), *a.max(b)),
        [b] => (1.min(*b), 1.max(*b)),
        [] => (1, 100),
    };
    let v = lo + ctx.below((hi - lo + 1) as u64) as i64;
    let body = match ctx.lang {
        Lang::En => format!("Between {lo} and {hi}"),
        Lang::Th => format!("สุ่มจาก {lo} ถึง {hi}"),
    };
    Some(Answer::new(v.to_string(), body, v.to_string()))
}

#[rustfmt::skip]
const FOOD_EN: &[&str] = &[
    "Pad kra pao with a fried egg", "Tom yum goong", "Som tam and grilled chicken", "Khao man gai", "Pad thai",
    "Green curry with rice", "Khao soi", "Boat noodles", "Fried rice", "Pad see ew", "Larb", "Moo ping and sticky rice",
    "Rice porridge", "Rad na", "Khao kha moo", "Suki", "Shabu", "Mookata", "Sushi", "Ramen", "Pizza", "A big salad",
    "Omelette on rice", "Dim sum", "Bibimbap", "Pho", "A sandwich", "Massaman curry",
];

#[rustfmt::skip]
const FOOD_TH: &[&str] = &[
    "กะเพราหมูสับไข่ดาว", "ต้มยำกุ้ง", "ส้มตำไก่ย่าง", "ข้าวมันไก่", "ผัดไทย", "แกงเขียวหวาน", "ข้าวซอย",
    "ก๋วยเตี๋ยวเรือ", "ข้าวผัด", "ผัดซีอิ๊ว", "ลาบหมู", "หมูปิ้งข้าวเหนียว", "โจ๊ก", "ราดหน้า", "ข้าวขาหมู", "สุกี้",
    "ชาบู", "หมูกระทะ", "ซูชิ", "ราเมน", "พิซซ่า", "สลัด", "ข้าวไข่เจียว", "ติ่มซำ", "บิบิมบับ", "เฝอ", "แซนด์วิช",
    "แกงมัสมั่น",
];

/// What is in each dish (the same order in both lists), as the ids `Known::avoid` uses. Groups (`meat`,
/// `seafood`) are listed too, so "I'm vegetarian" or "allergic to seafood" leave the right dishes out.
#[rustfmt::skip]
const FOOD_HAS: &[&[&str]] = &[
    &["pork", "meat", "eggs", "spicy food"], &["shrimp", "seafood", "spicy food"],
    &["chicken", "meat", "spicy food", "shrimp", "seafood", "peanuts", "nuts"], &["chicken", "meat"],
    &["shrimp", "seafood", "eggs", "peanuts", "nuts"], &["chicken", "meat", "spicy food"],
    &["chicken", "meat", "spicy food", "wheat", "gluten"], &["pork", "beef", "meat", "offal", "spicy food"],
    &["eggs"], &["pork", "meat", "eggs", "soy"], &["pork", "meat", "spicy food"], &["pork", "meat"],
    &["pork", "meat", "eggs"], &["pork", "meat", "soy"], &["pork", "meat", "eggs"], &["meat", "eggs"],
    &["beef", "pork", "meat"], &["pork", "meat"], &["fish", "seafood"], &["pork", "meat", "eggs", "soy", "wheat", "gluten"],
    &["milk", "wheat", "gluten"], &[], &["eggs"], &["pork", "shrimp", "seafood", "meat", "wheat", "gluten"],
    &["beef", "meat", "eggs", "spicy food", "sesame"], &["beef", "meat"], &["wheat", "gluten"],
    &["chicken", "beef", "meat", "peanuts", "nuts"],
];

fn food(t: &str, ctx: &mut Ctx) -> Option<Answer> {
    let words = [
        "what should i eat",
        "what to eat",
        "what do i eat",
        "what should we eat",
        "lunch idea",
        "dinner idea",
        "food idea",
        "กินอะไรดี",
        "ทานอะไรดี",
        "กินไรดี",
    ];
    // "หิวข้าวอะ", "I'm starving": hungry is a question too (not "ไม่หิว", not thirsty)
    let hungry = ["i'm hungry", "im hungry", "i am hungry", "so hungry", "starving", "starved"]
        .iter()
        .any(|w| t.contains(w))
        || (t.contains("หิว") && !["ไม่หิว", "หิวน้ำ", "ไม่ค่อยหิว", "หิวไหม", "หิวมั้ย", "หิวยัง"].iter().any(|w| t.contains(w)));
    if !hungry && !words.iter().any(|w| t.contains(w)) {
        return None;
    }
    let list = match ctx.lang {
        Lang::En => FOOD_EN,
        Lang::Th => FOOD_TH,
    };
    // what the user is allergic to or doesn't eat stays off the plate
    let ok: Vec<&str> = list
        .iter()
        .zip(FOOD_HAS)
        .filter(|(_, has)| !has.iter().any(|x| ctx.known.avoid.iter().any(|a| a == x)))
        .map(|(d, _)| *d)
        .collect();
    let skipped = ok.len() < list.len();
    let Some(&dish) = ok.get(ctx.below(ok.len().max(1) as u64) as usize) else {
        let mut a = Answer::new(
            ctx.lang.pick("Nothing on my list fits", "ในรายการของไจ๋มิไม่มีเมนูที่เข้ากับคุณเลย"),
            ctx.lang.pick("Everything has something you're allergic to or don't eat", "ทุกเมนูมีของที่คุณแพ้หรือไม่กิน"),
            "",
        );
        a.remembered = true;
        return Some(a);
    };
    let body = if skipped {
        ctx.lang.pick(
            "Nothing you're allergic to or don't eat · ask again for another idea",
            "ไม่มีของที่คุณแพ้หรือไม่กิน · ถามอีกครั้งเพื่อสุ่มเมนูใหม่",
        )
    } else {
        ctx.lang.pick("Ask again for another idea", "ถามอีกครั้งเพื่อสุ่มเมนูใหม่")
    };
    let mut a = Answer::new(dish, body, dish);
    a.remembered = skipped;
    Some(a)
}

/// `pick tea, coffee, juice`, `choose pizza or sushi`, `เลือก ชา/กาแฟ`, `สุ่ม แดง, เขียว, ฟ้า`.
fn pick(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let rest = q.after(&[
        "pick one of ",
        "pick one from ",
        "pick from ",
        "pick between ",
        "pick ",
        "choose between ",
        "choose from ",
        "choose ",
        "เลือกระหว่าง ",
        "เลือกให้หน่อย ",
        "เลือก ",
        "สุ่ม ",
    ])?;
    let mut items: Vec<&str> = rest.split([',', '/', '|', '\n', '、']).collect();
    if items.len() < 2 {
        items = rest.split(" or ").flat_map(|x| x.split("หรือ")).collect();
    }
    let polite = ["หน่อย", "ครับ", "ค่ะ", "นะ", "?"];
    let items: Vec<String> = items
        .iter()
        .map(|x| {
            let mut x = x.trim();
            for p in polite {
                x = x.strip_suffix(p).unwrap_or(x).trim_end();
            }
            x.to_string()
        })
        .filter(|x| !x.is_empty())
        .collect();
    if items.len() < 2 {
        return None;
    }
    let chosen = items[ctx.below(items.len() as u64) as usize].clone();
    let body = match ctx.lang {
        Lang::En => format!("From {}: {}", items.len(), items.join(", ")),
        Lang::Th => format!("จาก {} อย่าง: {}", items.len(), items.join(", ")),
    };
    Some(Answer::new(chosen.clone(), body, chosen))
}

#[cfg(test)]
mod tests {
    use crate::Lang::{En, Th};
    use crate::testing::*;

    #[test]
    fn coins_and_dice() {
        assert!(["Heads", "Tails"].contains(&title(En, "flip a coin").as_str()));
        assert!(["หัว", "ก้อย"].contains(&title(Th, "หัวหรือก้อย").as_str()));
        let d: u64 = title(En, "roll a die").parse().unwrap();
        assert!((1..=6).contains(&d));
        let a = ask(En, "roll 3d6").unwrap();
        assert_eq!(a.body.matches('+').count(), 2);
        let t: u64 = a.title.parse().unwrap();
        assert!((3..=18).contains(&t));
        assert_eq!(title(En, "rollback the release"), "<none>");
    }

    #[test]
    fn numbers_and_picks() {
        let n: i64 = title(En, "random number 1-10").parse().unwrap();
        assert!((1..=10).contains(&n));
        let n: i64 = title(Th, "สุ่มเลข 5 ถึง 6").parse().unwrap();
        assert!((5..=6).contains(&n));
        assert!(["tea", "coffee", "juice"].contains(&title(En, "pick tea, coffee, juice").as_str()));
        assert!(["Pizza", "Sushi"].contains(&title(En, "choose Pizza or Sushi").as_str()));
        assert!(["ชา", "กาแฟ"].contains(&title(Th, "เลือก ชา/กาแฟ หน่อย").as_str()));
        assert!(super::FOOD_TH.contains(&title(Th, "เที่ยงนี้กินอะไรดี").as_str()));
        for hungry in ["หิวข้าวอะ", "หิวจัง", "หิวแล้ว"] {
            assert!(super::FOOD_TH.contains(&title(Th, hungry).as_str()), "{hungry}");
        }
        assert!(super::FOOD_EN.contains(&title(En, "I'm starving").as_str()));
        for not_food in ["ไม่หิว", "หิวน้ำ", "เธอหิวไหม"] {
            assert!(!super::FOOD_TH.contains(&title(Th, not_food).as_str()), "{not_food}");
        }
        assert_eq!(super::FOOD_HAS.len(), super::FOOD_EN.len());
        assert_eq!(super::FOOD_TH.len(), super::FOOD_EN.len());
        // allergic to shrimp: never a shrimp dish, whatever the dice say
        let shrimp = crate::Known { avoid: vec!["shrimp".into(), "meat".into()], ..Default::default() };
        for i in 0..40 {
            let a = ask_knowing(En, &format!("what should i eat {i}"), &shrimp).unwrap();
            let k = super::FOOD_EN.iter().position(|d| *d == a.title).unwrap();
            assert!(!super::FOOD_HAS[k].iter().any(|x| *x == "shrimp" || *x == "meat"), "{}", a.title);
        }
        assert_eq!(title(En, "pick me up at 5"), "<none>");
    }
}

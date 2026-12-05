//! Everyday money math: VAT (7 % unless told otherwise, Thailand's rate), withholding tax, a service invoice with both,
//! discounts, splitting a bill (with service charge), profit and margin, loan payments and savings.

use crate::num;
use crate::{Answer, Ctx, Lang, Query};

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let t = q.text.as_str();
    let lang = ctx.lang;
    // a bill to split may mention VAT too: splitting comes first
    split(t, lang)
        .or_else(|| tax(t, lang))
        .or_else(|| discount(t, lang))
        .or_else(|| profit(t, lang))
        .or_else(|| loan(t, lang))
        .or_else(|| savings(t, lang))
}

/// Each number in `t` with where it starts and whether it is a percentage (`7%`, `7 %`, `7 เปอร์เซ็นต์`).
fn numbers(t: &str) -> Vec<(f64, usize, bool)> {
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        if !t.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let prev = t[..i].chars().next_back();
        if t.as_bytes()[i].is_ascii_digit() && !prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == '.') {
            if let Some((v, used)) = num::lead(&t[i..]) {
                let after = t[i + used..].trim_start();
                let pct = after.starts_with('%') || after.starts_with("เปอร์เซ็นต์") || after.starts_with("percent");
                out.push((v, i, pct));
                i += used;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn has(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

/// Where the first of `words` is.
fn find(t: &str, words: &[&str]) -> Option<usize> {
    words.iter().filter_map(|w| t.find(w)).min()
}

/// The number right after one of `words` (filler like "ราคา", "for", ":" skipped).
fn after(t: &str, words: &[&str]) -> Option<f64> {
    words.iter().find_map(|w| {
        let i = t.find(w)? + w.len();
        let mut r = t[i..].trim_start();
        for f in ["ราคา", "ที่", "for", "at", "of", "=", ":"] {
            if let Some(x) = r.strip_prefix(f) {
                r = x.trim_start();
            }
        }
        if !r.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        num::lead(r).map(|x| x.0)
    })
}

/// The number right before one of `units` ("5 ปี", "60 months").
fn before(t: &str, units: &[&str]) -> Option<f64> {
    numbers(t).into_iter().find_map(|(v, i, pct)| {
        if pct {
            return None;
        }
        let (_, used) = num::lead(&t[i..])?;
        let r = t[i + used..].trim_start();
        units.iter().any(|u| r.starts_with(u) && (!u.is_ascii() || num::word_end(&r[u.len()..]))).then_some(v)
    })
}

const VAT: &[&str] = &["vat", "แวต", "แวท", "ภาษีมูลค่าเพิ่ม"];
const WHT: &[&str] = &["หัก ณ ที่จ่าย", "หักณที่จ่าย", "หัก ณที่จ่าย", "withholding", "wht", "หักภาษี"];
/// A company's invoice for a service: + 7 % VAT − 3 % withheld.
const INVOICE: &[&str] = &["invoice", "ใบแจ้งหนี้"];
/// A fee for someone's work: 3 % withheld, VAT only when it's mentioned (a person charging a fee usually isn't
/// registered for VAT).
const FEE: &[&str] = &["ค่าบริการ", "ค่าจ้าง"];

/// VAT, withholding tax, or both.
fn tax(t: &str, lang: Lang) -> Option<Answer> {
    let (vat, wht, invoice, fee) = (has(t, VAT), has(t, WHT), has(t, INVOICE), has(t, FEE));
    if !vat && !wht && !invoice && !fee {
        return None;
    }
    let nums = numbers(t);
    let amount = nums.iter().find(|n| !n.2)?.0;
    // each rate belongs to the nearest keyword
    let (vat_at, wht_at) = (find(t, VAT), find(t, WHT));
    let (mut vr, mut wr) = (7.0, 3.0);
    for (v, i, _) in nums.iter().filter(|n| n.2) {
        let dv = vat_at.map_or(usize::MAX, |a| a.abs_diff(*i));
        let dw = wht_at.map_or(usize::MAX, |a| a.abs_diff(*i));
        if dv <= dw && vat {
            vr = *v;
        } else if wht {
            wr = *v;
        }
    }
    let (vf, wf) = (vr / 100.0, wr / 100.0);
    let p = |x: f64| num::plain(x);
    if (vat && (wht || fee)) || invoice {
        let (v, w) = (amount * vf, amount * wf);
        let total = amount + v - w;
        let body = format!(
            "{} + VAT {}% {} − {} {}% {}",
            num::money(amount),
            p(vr),
            num::money(v),
            lang.pick("withholding", "หัก ณ ที่จ่าย"),
            p(wr),
            num::money(w)
        );
        return Some(Answer::new(num::money(total), body, num::money_plain(total)));
    }
    if wht || fee {
        let w = amount * wf;
        let body = format!("{} {}% = {}", lang.pick("Withholding tax", "หัก ณ ที่จ่าย"), p(wr), num::money(w));
        return Some(Answer::new(num::money(amount - w), body, num::money_plain(amount - w)));
    }
    let included = has(
        t,
        &[
            "ถอด",
            "แยก",
            "included",
            "incl",
            "inclusive",
            "remove",
            "ex vat",
            "exclude",
            "before vat",
            "ก่อน vat",
            "รวมแล้ว",
            "แล้ว",
            "ราคารวม",
        ],
    );
    if included {
        let base = amount / (1.0 + vf);
        let body = format!(
            "VAT {}% = {} · {} {}",
            p(vr),
            num::money(amount - base),
            lang.pick("total", "รวม"),
            num::money(amount)
        );
        return Some(Answer::new(num::money(base), body, num::money_plain(base)));
    }
    let base = amount / (1.0 + vf);
    let body = match lang {
        Lang::En => format!(
            "VAT {}% = {} · if {} already includes VAT: {} + {}",
            p(vr),
            num::money(amount * vf),
            num::money(amount),
            num::money(base),
            num::money(amount - base)
        ),
        Lang::Th => format!(
            "VAT {}% = {} · ถ้า {} รวม VAT แล้ว: ก่อน VAT {} VAT {}",
            p(vr),
            num::money(amount * vf),
            num::money(amount),
            num::money(base),
            num::money(amount - base)
        ),
    };
    Some(Answer::new(num::money(amount * (1.0 + vf)), body, num::money_plain(amount * (1.0 + vf))))
}

/// `20% off 1500`, `ลด 20% 1500`, `1500 ลด 20% แล้วลดอีก 10%`.
fn discount(t: &str, lang: Lang) -> Option<Answer> {
    if !has(t, &["off", "discount", "ส่วนลด", "ลดราคา", "ลด"]) || has(t, &["กี่", "ลดลง", "how much"])
    {
        return None;
    }
    let nums = numbers(t);
    let price = nums.iter().find(|n| !n.2)?.0;
    let pcts: Vec<f64> = nums.iter().filter(|n| n.2).map(|n| n.0).collect();
    if pcts.is_empty() || nums.iter().filter(|n| !n.2).count() != 1 {
        return None;
    }
    let after = pcts.iter().fold(price, |p, r| p * (1.0 - r / 100.0));
    let saved = price - after;
    let body = format!(
        "{} {} ({})",
        lang.pick("You save", "ประหยัด"),
        num::money(saved),
        num::pct(if price == 0.0 { 0.0 } else { saved / price })
    );
    Some(Answer::new(num::money(after), body, num::money_plain(after)))
}

/// `split 1200 by 4`, `หาร 1,200 4 คน`, `แชร์ 3000 5 คน service 10% vat`.
fn split(t: &str, lang: Lang) -> Option<Answer> {
    if !has(t, &["split", "แชร์", "share", "คนละ", "each", "per person", "หาร"]) {
        return None;
    }
    let people = before(t, &["คน", "people", "persons", "person", "ways", "pax"])
        .or_else(|| after(t, &[" by ", " between ", " among "]))?;
    if people < 1.0 || people.fract() != 0.0 {
        return None;
    }
    let nums = numbers(t);
    let amount = nums.iter().find(|n| !n.2 && n.0 != people)?.0;
    let tip = nums.iter().find(|n| n.2).map(|n| n.0);
    let vat = has(t, VAT);
    let mut total = amount;
    let mut parts = vec![];
    if let Some(r) = tip {
        total *= 1.0 + r / 100.0;
        parts.push(format!("+{}%", num::plain(r)));
    }
    if vat {
        total *= 1.07;
        parts.push("+VAT 7%".into());
    }
    let each = total / people;
    let title = match lang {
        Lang::En => format!("{} each", num::money(each)),
        Lang::Th => format!("คนละ {}", num::money(each)),
    };
    let body = match lang {
        Lang::En => format!("{} {} = {} for {} people", num::money(amount), parts.join(" "), num::money(total), people),
        Lang::Th => format!("{} {} = {} หาร {} คน", num::money(amount), parts.join(" "), num::money(total), people),
    }
    .replace("  ", " ");
    Some(Answer::new(title, body, num::money_plain(each)))
}

/// `cost 80 price 120` (profit, margin, markup), `ทุน 80 กำไร 30%` (the price to ask).
fn profit(t: &str, lang: Lang) -> Option<Answer> {
    let cost = after(t, &["ต้นทุน", "ทุน", "cost", "bought", "ซื้อมา"])?;
    if let Some(price) = after(t, &["ราคาขาย", "ขาย", "price", "sell", "sold"]) {
        let profit = price - cost;
        let margin = if price != 0.0 { profit / price } else { 0.0 };
        let markup = if cost != 0.0 { profit / cost } else { 0.0 };
        let body = match lang {
            Lang::En => format!("Margin {} · markup {}", num::pct(margin), num::pct(markup)),
            Lang::Th => format!("กำไรต่อราคาขาย {} · บวกเพิ่มจากทุน {}", num::pct(margin), num::pct(markup)),
        };
        let title = match lang {
            Lang::En => format!("Profit {}", num::money(profit)),
            Lang::Th => format!("กำไร {}", num::money(profit)),
        };
        return Some(Answer::new(title, body, num::money_plain(profit)));
    }
    let r = numbers(t).into_iter().find(|n| n.2)?.0 / 100.0;
    if !has(t, &["margin", "markup", "profit", "กำไร", "บวก"]) || r >= 1.0 {
        return None;
    }
    let with_markup = cost * (1.0 + r);
    let with_margin = cost / (1.0 - r);
    let margin_first = t.contains("margin");
    let (main, other) = if margin_first { (with_margin, with_markup) } else { (with_markup, with_margin) };
    let pr = num::pct(r);
    let body = match (lang, margin_first) {
        (Lang::En, false) => format!("{pr} on top of cost · for a {pr} margin on the price: {}", num::money(other)),
        (Lang::En, true) => format!("{pr} margin on the price · for {pr} on top of cost: {}", num::money(other)),
        (Lang::Th, false) => format!("บวกเพิ่มจากทุน {pr} · ถ้าอยากได้กำไร {pr} ของราคาขาย: {}", num::money(other)),
        (Lang::Th, true) => format!("กำไร {pr} ของราคาขาย · ถ้าบวกเพิ่มจากทุน {pr}: {}", num::money(other)),
    };
    let title = match lang {
        Lang::En => format!("Sell at {}", num::money(main)),
        Lang::Th => format!("ขาย {}", num::money(main)),
    };
    Some(Answer::new(title, body, num::money_plain(main)))
}

/// Monthly payment: `loan 500000 5% 5 years`, `ผ่อนรถ 600,000 ดอกเบี้ย 2.5% 48 งวด` (car loans in Thailand are quoted
/// flat-rate).
fn loan(t: &str, lang: Lang) -> Option<Answer> {
    if !has(t, &["loan", "mortgage", "installment", "ผ่อน", "กู้", "สินเชื่อ"]) {
        return None;
    }
    let nums = numbers(t);
    let rate = nums.iter().find(|n| n.2)?.0 / 100.0;
    let months = before(t, &["months", "month", "เดือน", "งวด", "installments"])
        .or_else(|| before(t, &["years", "year", "yrs", "ปี"]).map(|y| y * 12.0))?;
    if months < 1.0 {
        return None;
    }
    let principal = nums.iter().filter(|n| !n.2).map(|n| n.0).fold(0.0, f64::max);
    if principal <= 0.0 {
        return None;
    }
    let r = rate / 12.0;
    let reducing = if r == 0.0 { principal / months } else { principal * r / (1.0 - (1.0 + r).powf(-months)) };
    let flat = (principal + principal * rate * months / 12.0) / months;
    let car = has(t, &["รถ", "car", "flat", "คงที่"]);
    let (main, other) = if car { (flat, reducing) } else { (reducing, flat) };
    let interest = main * months - principal;
    let title = match lang {
        Lang::En => format!("{} / month", num::money(main)),
        Lang::Th => format!("เดือนละ {}", num::money(main)),
    };
    let body = match (lang, car) {
        (Lang::En, false) => format!(
            "{} payments · interest {} · at a flat rate (car loans): {} / month",
            months,
            num::money(interest),
            num::money(other)
        ),
        (Lang::En, true) => format!(
            "Flat rate, {} payments · interest {} · on a reducing balance: {} / month",
            months,
            num::money(interest),
            num::money(other)
        ),
        (Lang::Th, false) => format!(
            "{} งวด · ดอกเบี้ยรวม {} · ถ้าคิดแบบเงินต้นคงที่ (flat rate อย่างผ่อนรถ): เดือนละ {}",
            months,
            num::money(interest),
            num::money(other)
        ),
        (Lang::Th, true) => format!(
            "ดอกเบี้ยคงที่ (flat rate) {} งวด · ดอกเบี้ยรวม {} · ถ้าคิดแบบลดต้นลดดอก: เดือนละ {}",
            months,
            num::money(interest),
            num::money(other)
        ),
    };
    Some(Answer::new(title, body, num::money_plain(main)))
}

/// `save 1000 a month 5% 10 years`, `ฝาก 100000 ดอกเบี้ย 1.5% 2 ปี` (yearly compounding; monthly for monthly saving).
fn savings(t: &str, lang: Lang) -> Option<Answer> {
    if !has(t, &["deposit", "savings", "save", "invest", "ฝาก", "ออม", "ลงทุน"]) {
        return None;
    }
    let nums = numbers(t);
    let rate = nums.iter().find(|n| n.2)?.0 / 100.0;
    let years = before(t, &["years", "year", "yrs", "ปี"])?;
    let amount = nums.iter().find(|n| !n.2 && n.0 != years)?.0;
    let monthly = has(t, &["a month", "per month", "monthly", "ต่อเดือน", "เดือนละ", "ทุกเดือน"]);
    let (fv, paid) = if monthly {
        let (r, n) = (rate / 12.0, years * 12.0);
        let fv = if r == 0.0 { amount * n } else { amount * ((1.0 + r).powf(n) - 1.0) / r };
        (fv, amount * n)
    } else {
        (amount * (1.0 + rate).powf(years), amount)
    };
    let body = match lang {
        Lang::En => format!("Put in {} · interest {}", num::money(paid), num::money(fv - paid)),
        Lang::Th => format!("ฝากรวม {} · ดอกเบี้ย {}", num::money(paid), num::money(fv - paid)),
    };
    Some(Answer::new(num::money(fv), body, num::money_plain(fv)))
}

#[cfg(test)]
mod tests {
    use crate::Lang::{En, Th};
    use crate::testing::*;

    #[test]
    fn vat_and_withholding() {
        assert_eq!(title(En, "vat 1000"), "1,070.00");
        assert_eq!(title(Th, "ถอด vat 1070"), "1,000.00");
        assert_eq!(title(Th, "แวท 10% 500"), "550.00");
        assert_eq!(title(Th, "หัก ณ ที่จ่าย 10,000"), "9,700.00");
        assert_eq!(title(En, "wht 5% 2000"), "1,900.00");
        assert_eq!(title(Th, "ใบแจ้งหนี้ 10000"), "10,400.00");
        assert_eq!(title(En, "invoice 10000 vat 7% wht 3%"), "10,400.00");
        assert_eq!(title(En, "invoice 10,000"), "10,400.00");
        // a fee: withheld, and VAT only when asked for
        assert_eq!(title(Th, "ค่าจ้าง 10,000 หัก ณ ที่จ่าย 3%"), "9,700.00");
        assert_eq!(title(Th, "ค่าจ้าง 10,000"), "9,700.00");
        assert_eq!(title(Th, "ค่าบริการ 10,000 vat 7% หัก ณ ที่จ่าย 3%"), "10,400.00");
    }

    #[test]
    fn discounts_and_bills() {
        assert_eq!(title(En, "20% off 1500"), "1,200.00");
        assert_eq!(title(Th, "1500 ลด 20% แล้วลดอีก 10%"), "1,080.00");
        assert_eq!(title(En, "split 1200 by 4"), "300.00 each");
        assert_eq!(title(Th, "หาร 1,200 4 คน"), "คนละ 300.00");
        assert_eq!(title(Th, "แชร์ 3000 5 คน service 10% vat"), "คนละ 706.20");
    }

    #[test]
    fn profit_loans_and_savings() {
        assert_eq!(title(En, "cost 80 price 120"), "Profit 40.00");
        assert_eq!(title(Th, "ทุน 80 กำไร 30%"), "ขาย 104.00");
        assert_eq!(title(En, "cost 70 margin 30%"), "Sell at 100.00");
        assert_eq!(title(En, "loan 500000 5% 5 years"), "9,435.62 / month");
        assert_eq!(title(Th, "ผ่อนรถ 600,000 ดอกเบี้ย 2.5% 48 งวด"), "เดือนละ 13,750.00");
        assert_eq!(title(Th, "ฝาก 100000 ดอกเบี้ย 1.5% 2 ปี"), "103,022.50");
        assert_eq!(title(En, "save 1000 a month 0% 2 years"), "24,000.00");
    }
}

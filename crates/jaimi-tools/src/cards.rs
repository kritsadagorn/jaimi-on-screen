//! A worked-out answer as cards, for any screen: a body that is a table of steps ("label  value" lines, a heading
//! over each case, blank lines between cases) becomes one card a case, its last row (the result) in bold, the first
//! case marked as the one the big answer comes from when there are several. Any other body stays text.

/// One case of an answer, or a line of text between them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub heading: String,
    /// (label, value, strong)
    pub rows: Vec<(String, String, bool)>,
    pub text: String,
    /// The case the big answer comes from.
    pub main: bool,
}

/// "label  value": a row of a worked-out answer.
fn pair(l: &str) -> Option<(&str, &str)> {
    l.trim_start().split_once("  ").filter(|(a, b)| !a.trim().is_empty() && !b.trim().is_empty())
}

/// The cards of `body`; none when it isn't a table of steps (two rows at least).
pub fn cards(body: &str) -> Vec<Card> {
    let lines: Vec<&str> = body.lines().map(str::trim_end).collect();
    if lines.iter().filter(|l| pair(l).is_some()).count() < 2 {
        return vec![];
    }
    let mut out: Vec<Card> = vec![];
    let mut cur: Option<Card> = None;
    for (i, l) in lines.iter().enumerate() {
        if l.trim().is_empty() {
            out.extend(cur.take());
            continue;
        }
        if let Some((label, value)) = pair(l) {
            cur.get_or_insert_with(Card::default).rows.push((label.trim().into(), value.trim().into(), false));
            continue;
        }
        // a line over rows is their heading; any other is text of its own
        out.extend(cur.take());
        if lines.get(i + 1).is_some_and(|n| pair(n).is_some()) {
            cur = Some(Card { heading: l.trim().into(), ..Card::default() });
        } else {
            out.push(Card { text: l.trim().into(), ..Card::default() });
        }
    }
    out.extend(cur);
    let cases = out.iter().filter(|c| !c.rows.is_empty()).count();
    let mut first = true;
    for c in &mut out {
        c.main = !c.rows.is_empty() && cases > 1 && std::mem::take(&mut first);
        if c.rows.len() > 1
            && let Some(last) = c.rows.last_mut()
        {
            last.2 = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worked_out_answers_read_as_cards() {
        let body = "ถ้า 5,000.00 ยังไม่รวม VAT\nก่อน VAT  5,000.00\nหัก ณ ที่จ่าย 3%  150.00\nVAT 7%  350.00\nยอดสุทธิ  5,200.00\n\n\
                    ถ้า 5,000.00 รวม VAT แล้ว\nก่อน VAT  4,672.90\nยอดสุทธิ  4,859.81\n\nอัตราหัก: 3% (พิมพ์อัตราอื่นได้ เช่น 5%)";
        let c = cards(body);
        assert_eq!(c.len(), 3);
        assert_eq!((c[0].heading.as_str(), c[0].main), ("ถ้า 5,000.00 ยังไม่รวม VAT", true));
        assert_eq!(c[0].rows[1], ("หัก ณ ที่จ่าย 3%".into(), "150.00".into(), false));
        assert_eq!(c[0].rows[3], ("ยอดสุทธิ".into(), "5,200.00".into(), true));
        assert!(!c[1].main && c[1].rows[1].2);
        assert_eq!((c[2].rows.len(), c[2].text.as_str()), (0, "อัตราหัก: 3% (พิมพ์อัตราอื่นได้ เช่น 5%)"));
        // one case: no card stands out; a value with its unit stays whole
        let c = cards("ก่อน VAT  4,672.90 บาท\nVAT 7%  327.10 บาท");
        assert_eq!(c.len(), 1);
        assert!(!c[0].main && c[0].rows[1] == ("VAT 7%".into(), "327.10 บาท".into(), true));
        // anything else is shown as it is
        assert!(cards("10,000.00 + VAT 7% 700.00 = 10,700.00 · if it includes VAT: 9,345.79").is_empty());
        assert!(cards("หัก ณ ที่จ่าย 3% = 300.00").is_empty());
    }
}

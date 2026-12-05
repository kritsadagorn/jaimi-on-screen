//! Turning free text into a memory keyword, and the privacy filter every write goes through (MASTER.md rule 6).

/// Why a keyword was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Empty,
    Email,
    Link,
    LongNumber,
    /// Health, religion, politics, sexuality, ... : never learned on its own, only stored when the user asks.
    Sensitive,
}

/// Which file a keyword is headed for: learned on its own (fav, words) or asked for by the user (note).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Learned,
    UserAsked,
}

const MAX_WORDS: usize = 3;
const MAX_CHARS: usize = 32;

/// Normalize to the memory form: trimmed, lower-case ASCII, words joined by `_`, at most 3 words and 32
/// characters, only letters, digits, Thai, `_`, `-`, `:` and `.` kept.
pub fn normalize(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| c.is_whitespace() || c == '_')
        .map(|w| w.chars().filter(|&c| keep(c)).flat_map(char::to_lowercase).collect::<String>())
        .filter(|w| !w.is_empty())
        .take(MAX_WORDS)
        .collect();
    let joined: String = words.join("_").chars().take(MAX_CHARS).collect();
    let joined = joined.trim_matches(['_', '-', '.', ':']).to_string();
    (!joined.is_empty()).then_some(joined)
}

fn keep(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | ':' | '.') || ('\u{0E00}'..='\u{0E7F}').contains(&c)
}

/// The privacy filter. Contact details and long numbers are refused everywhere; sensitive topics are refused
/// unless the user asked for them to be remembered.
pub fn check(text: &str, origin: Origin) -> Result<(), Refusal> {
    let lower = text.to_lowercase();
    if lower.trim().is_empty() {
        return Err(Refusal::Empty);
    }
    if lower.contains('@') {
        return Err(Refusal::Email);
    }
    if lower.contains("://") || lower.contains("www.") || has_domain(&lower) {
        return Err(Refusal::Link);
    }
    if longest_digit_run(&lower) >= 6 {
        return Err(Refusal::LongNumber);
    }
    if origin == Origin::Learned && SENSITIVE.iter().any(|s| lower.contains(s)) {
        return Err(Refusal::Sensitive);
    }
    Ok(())
}

/// Normalize, then filter.
pub fn accept(text: &str, origin: Origin) -> Result<String, Refusal> {
    check(text, origin)?;
    let k = normalize(text).ok_or(Refusal::Empty)?;
    check(&k, origin)?;
    Ok(k)
}

fn longest_digit_run(s: &str) -> usize {
    let (mut best, mut run) = (0, 0);
    for c in s.chars() {
        // Arabic and Thai digits; spaces, dashes and dots inside a number don't break it (081-234-5678)
        if c.is_ascii_digit() || ('๐'..='๙').contains(&c) {
            run += 1;
            best = best.max(run);
        } else if !matches!(c, ' ' | '-' | '.') {
            run = 0;
        }
    }
    best
}

fn has_domain(s: &str) -> bool {
    [".com", ".net", ".org", ".co.th", ".go.th", ".ac.th", ".io", ".me"].iter().any(|d| s.contains(d))
}

/// Best-effort topic list (Thai and English stems). The AI compressor is also told not to return these.
const SENSITIVE: &[&str] = &[
    // health
    "โรค",
    "ป่วย",
    "มะเร็ง",
    "เบาหวาน",
    "ซึมเศร้า",
    "จิตเวช",
    "ตั้งครรภ์",
    "แพ้",
    "hiv",
    "cancer",
    "diabet",
    "depress",
    "pregnan",
    "therapy",
    "medication",
    "allerg",
    // religion
    "ศาสนา",
    "พุทธ",
    "คริสต์",
    "อิสลาม",
    "มุสลิม",
    "religio",
    "christian",
    "muslim",
    "islam",
    "buddhis",
    // politics
    "การเมือง",
    "พรรค",
    "เลือกตั้ง",
    "politic",
    "election",
    // sexuality
    "เพศวิถี",
    "เกย์",
    "เลสเบี้ยน",
    "ไบเซ็ก",
    "lgbt",
    "gay",
    "lesbian",
    "bisexual",
    "transgender",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes() {
        assert_eq!(normalize("  นิยาย สืบสวน ").as_deref(), Some("นิยาย_สืบสวน"));
        assert_eq!(normalize("Rust Programming!").as_deref(), Some("rust_programming"));
        assert_eq!(normalize("a b c d e").as_deref(), Some("a_b_c"));
        assert_eq!(normalize("ตื่น 06:00").as_deref(), Some("ตื่น_06:00"));
        assert_eq!(normalize("!!!"), None);
    }

    #[test]
    fn refuses_contact_details() {
        assert_eq!(check("me@example.com", Origin::UserAsked), Err(Refusal::Email));
        assert_eq!(check("เบอร์แม่ 081-234-5678", Origin::UserAsked), Err(Refusal::LongNumber));
        assert_eq!(check("บัตร ๑๒๓๔๕๖๗", Origin::UserAsked), Err(Refusal::LongNumber));
        assert_eq!(check("https://x.y", Origin::UserAsked), Err(Refusal::Link));
        assert_eq!(check("shop.co.th", Origin::Learned), Err(Refusal::Link));
        assert!(check("ตื่น 06:00", Origin::UserAsked).is_ok());
        assert!(check("ปี 2026", Origin::Learned).is_ok());
    }

    #[test]
    fn sensitive_only_when_learned() {
        assert_eq!(check("แพ้ กุ้ง", Origin::Learned), Err(Refusal::Sensitive));
        assert!(check("แพ้ กุ้ง", Origin::UserAsked).is_ok());
        assert_eq!(accept("Election news", Origin::Learned), Err(Refusal::Sensitive));
        assert_eq!(accept("หนังสือ", Origin::Learned).as_deref(), Ok("หนังสือ"));
    }
}

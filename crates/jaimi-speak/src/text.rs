//! Small tools for rewriting text a character at a time, the way the voices' text normalisers (written with
//! regular expressions in Python and JavaScript) do, without a regular expression engine in the app.

/// Rewrite `s`: at each character, `rule` may claim the characters `i..end` and give what replaces them. Like a
/// global regex replace, matching resumes after a replaced span.
pub(crate) fn rewrite(s: &str, mut rule: impl FnMut(&[char], usize) -> Option<(usize, String)>) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 16);
    let mut i = 0;
    while i < c.len() {
        match rule(&c, i) {
            Some((end, rep)) if end > i => {
                out.push_str(&rep);
                i = end;
            }
            _ => {
                out.push(c[i]);
                i += 1;
            }
        }
    }
    out
}

/// A regex `\w` character without Unicode: letters, digits and `_` of ASCII.
pub(crate) fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A `\b` of ASCII regexes (as in JavaScript): between a word character and anything else.
pub(crate) fn edge(c: &[char], i: usize) -> bool {
    let before = i > 0 && word(c[i - 1]);
    let after = i < c.len() && word(c[i]);
    before != after
}

/// Where the run of characters from `i` for which `f` holds ends.
pub(crate) fn run(c: &[char], i: usize, f: impl Fn(char) -> bool) -> usize {
    let mut j = i;
    while j < c.len() && f(c[j]) {
        j += 1;
    }
    j
}

pub(crate) fn digits(c: &[char], i: usize) -> usize {
    run(c, i, |c| c.is_ascii_digit())
}

/// Does `pat` come at `i`? With `fold`, ASCII letters match in either case.
pub(crate) fn at(c: &[char], i: usize, pat: &str, fold: bool) -> Option<usize> {
    let mut j = i;
    for p in pat.chars() {
        let q = *c.get(j)?;
        if !(q == p || fold && q.eq_ignore_ascii_case(&p)) {
            return None;
        }
        j += 1;
    }
    Some(j)
}

pub(crate) fn text(c: &[char]) -> String {
    c.iter().collect()
}

/// The longest of `words` at `i` after which `ok(end)` holds: its index and where it ends (like a regex
/// alternation of the words, longest first).
pub(crate) fn first_of(
    c: &[char],
    i: usize,
    words: &[(&str, &str)],
    fold: bool,
    ok: impl Fn(usize) -> bool,
) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for (n, (w, _)) in words.iter().enumerate() {
        if let Some(end) = at(c, i, w, fold)
            && best.is_none_or(|(_, e)| end > e)
            && ok(end)
        {
            best = Some((n, end));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_replaces_left_to_right() {
        let out = rewrite("a1b22", |c, i| c[i].is_ascii_digit().then(|| (digits(c, i), "#".into())));
        assert_eq!(out, "a#b#");
    }

    #[test]
    fn edges_are_ascii_only() {
        let c: Vec<char> = "ราคา1 a1".chars().collect();
        assert!(edge(&c, 4), "a Thai letter is not a word character to \\b");
        assert!(!edge(&c, 7));
        assert!(edge(&c, 8));
    }

    #[test]
    fn longest_of_several() {
        let c: Vec<char> = "kwh".chars().collect();
        assert_eq!(first_of(&c, 0, &[("kw", ""), ("kwh", "")], false, |_| true), Some((1, 3)));
        assert_eq!(first_of(&c, 0, &[("kw", ""), ("kwh", "")], false, |e| e < 3), Some((0, 2)));
        assert_eq!(at(&c, 0, "KW", true), Some(2));
        assert_eq!(at(&c, 0, "KW", false), None);
    }
}

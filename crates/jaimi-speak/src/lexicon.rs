//! A pronunciation list kept as one sorted text, a line per entry: `word<TAB>rest`. It costs little more memory
//! than the file itself and is searched by halving, which also finds the longest word at the start of a text.
//!
//! The lists are written in this form when the voice pack is installed (`build`), from the JSON they come in.

pub(crate) struct Lexicon {
    text: String,
    /// Where each line starts, in order.
    starts: Vec<u32>,
}

impl Lexicon {
    /// `text` as `build` writes it.
    pub fn new(text: String) -> Lexicon {
        let mut starts = Vec::with_capacity(text.len() / 24);
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            if !line.trim_end().is_empty() {
                starts.push(at as u32);
            }
            at += line.len();
        }
        Lexicon { text, starts }
    }

    /// One text out of `word<TAB>rest` lines, sorted so that `new` can search it. A tab sorts before any letter,
    /// so whole lines in byte order are words in byte order.
    pub fn build(mut lines: Vec<String>) -> String {
        lines.retain(|l| !l.contains('\n') && l.contains('\t'));
        lines.sort_unstable();
        lines.dedup();
        let mut out = lines.join("\n");
        out.push('\n');
        out
    }

    pub fn len(&self) -> usize {
        self.starts.len()
    }

    fn line(&self, i: usize) -> &str {
        let start = self.starts[i] as usize;
        let rest = &self.text[start..];
        rest.split('\n').next().unwrap_or("")
    }

    fn key(&self, i: usize) -> &str {
        let line = self.line(i);
        line.split('\t').next().unwrap_or(line)
    }

    /// What follows the tab, for each line of `word`.
    pub fn entries<'a>(&'a self, word: &str) -> impl Iterator<Item = &'a str> + use<'a> {
        let lo = self.lower_bound(word, 0, self.len());
        let mut hi = lo;
        while hi < self.len() && self.key(hi) == word {
            hi += 1;
        }
        (lo..hi).map(move |i| self.line(i).split_once('\t').map_or("", |(_, rest)| rest))
    }

    /// The first entry of `word`.
    pub fn get(&self, word: &str) -> Option<&str> {
        self.entries(word).next()
    }

    /// The first line in `lo..hi` whose word isn't before `word`.
    fn lower_bound(&self, word: &str, lo: usize, hi: usize) -> usize {
        let (mut lo, mut hi) = (lo, hi);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.key(mid) < word {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// The byte length of the longest word at the start of `text` for which `ok(length)` holds.
    pub fn longest(&self, text: &str, ok: impl Fn(usize) -> bool) -> Option<usize> {
        let (mut lo, mut hi) = (0, self.len());
        let mut best = None;
        for (i, c) in text.char_indices() {
            let end = i + c.len_utf8();
            let prefix = &text[..end];
            lo = self.lower_bound(prefix, lo, hi);
            // the words starting with `prefix` come first from `lo` on
            let (mut a, mut b) = (lo, hi);
            while a < b {
                let mid = (a + b) / 2;
                if self.key(mid).starts_with(prefix) {
                    a = mid + 1;
                } else {
                    b = mid;
                }
            }
            hi = a;
            if lo == hi {
                break;
            }
            if self.key(lo) == prefix && ok(end) {
                best = Some(end);
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(words: &[(&str, &str)]) -> Lexicon {
        Lexicon::new(Lexicon::build(words.iter().map(|(k, v)| format!("{k}\t{v}")).collect()))
    }

    #[test]
    fn finds_words_and_all_their_lines() {
        let l = lex(&[("b", "2"), ("a", "1"), ("ab", "3"), ("a", "0"), ("abc", "4")]);
        assert_eq!(l.len(), 5);
        assert_eq!(l.entries("a").collect::<Vec<_>>(), ["0", "1"]);
        assert_eq!(l.get("ab"), Some("3"));
        assert_eq!(l.get("abcd"), None);
        assert_eq!(l.get(""), None);
        assert!(l.get("b").is_some() && l.get("c").is_none());
    }

    #[test]
    fn longest_word_at_the_start() {
        let l = lex(&[("กา", "1"), ("กาแฟ", "2"), ("กาแฟดำ", "3"), ("ข", "4")]);
        assert_eq!(l.longest("กาแฟดำร้อน", |_| true), Some("กาแฟดำ".len()));
        assert_eq!(l.longest("กาแฟเย็น", |_| true), Some("กาแฟ".len()));
        assert_eq!(l.longest("กาแฟดำ", |n| n != "กาแฟดำ".len()), Some("กาแฟ".len()));
        assert_eq!(l.longest("ค", |_| true), None);
        assert_eq!(l.longest("", |_| true), None);
    }
}

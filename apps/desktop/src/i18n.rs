//! Languages. English is the default and the source text; other languages come from gettext catalogs,
//! `translations/<code>/LC_MESSAGES/jaimi.po`. One catalog serves both the Slint UI (`@tr("…")` in `ui/`) and
//! text made in Rust (`tr!("…")` here). `scripts/i18n.py` gathers new texts into the catalogs; the test below
//! fails when one is left untranslated. CONTRIBUTING.md has the steps for adding a language.

use std::sync::atomic::{AtomicU8, Ordering};

include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Th,
}

impl Lang {
    /// In the order the settings list them.
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Th];

    /// The catalog folder's name, and what `config.toml` stores.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Th => "th",
        }
    }

    /// Unknown codes fall back to English.
    pub fn from_code(code: &str) -> Lang {
        Lang::ALL.into_iter().find(|l| l.code() == code).unwrap_or_default()
    }

    /// The language's own name, as a language picker shows it.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Th => "ไทย",
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Lang {
    Lang::ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

/// Switch to `lang`. Slint updates every `@tr` text on its own; the app fills in again what it wrote itself.
/// Call after the first window exists (Slint keeps its translations per process, starting with the first window).
pub fn set(lang: Lang) {
    CURRENT.store(Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0) as u8, Ordering::Relaxed);
    let _ = slint::select_bundled_translation(if lang == Lang::En { "" } else { lang.code() });
}

/// `msgid` in the current language: itself in English, or while it has no translation yet.
pub fn text(msgid: &'static str) -> &'static str {
    let lang = current();
    if lang == Lang::En {
        return msgid;
    }
    CATALOGS
        .iter()
        .find(|(code, _)| *code == lang.code())
        .and_then(|(_, pairs)| pairs.binary_search_by(|(id, _)| (*id).cmp(msgid)).ok().map(|i| pairs[i].1))
        .unwrap_or(msgid)
}

/// Fill `{}` (in order) or `{0}`, `{1}`… (by position) with `args`; `{{` and `}}` are literal braces. Translators
/// may reorder the arguments with the numbered form.
pub fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(template.len() + 16 * args.len());
    let mut next = 0;
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                let mut digits = String::new();
                while let Some(d) = chars.next_if(char::is_ascii_digit) {
                    digits.push(d);
                }
                if chars.next_if_eq(&'}').is_none() {
                    out.push('{');
                    out.push_str(&digits);
                    continue;
                }
                let i = digits.parse().unwrap_or_else(|_| {
                    next += 1;
                    next - 1
                });
                if let Some(a) = args.get(i) {
                    let _ = write!(out, "{a}");
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// Text in the user's language: `tr!("Saved")` is a `&'static str`; with arguments, `tr!("Done at {}", time)`
/// fills them in (see [`fill`]) and gives a `String`. The first argument must be a string literal, the English text,
/// so `scripts/i18n.py` can find it.
#[macro_export]
macro_rules! tr {
    ($msgid:literal) => {
        $crate::i18n::text($msgid)
    };
    ($msgid:literal, $($arg:expr),+ $(,)?) => {
        $crate::i18n::fill($crate::i18n::text($msgid), &[$(&$arg as &dyn ::std::fmt::Display),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn fills_in_order_by_position_and_keeps_braces() {
        assert_eq!(fill("{} of {}", &[&3, &"5"]), "3 of 5");
        assert_eq!(fill("{1} ก่อน {0}", &[&"a", &"b"]), "b ก่อน a");
        assert_eq!(fill("{{x}} {}", &[&"y"]), "{x} y");
        assert_eq!(fill("{} {}", &[&"only"]), "only ");
        assert_eq!(fill("{oops", &[]), "{oops");
    }

    /// The text of every `marker"…"` string literal in `src` (escapes `\"`, `\\`, `\n` resolved), also when
    /// rustfmt put the literal on the next line. The marker must start a word: the `tr!(` in `include_str!(` is not
    /// one.
    fn literals(src: &str, marker: &str) -> Vec<String> {
        let mut out = vec![];
        let mut rest = src;
        while let Some(i) = rest.find(marker) {
            let starts_word = !rest[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
            rest = rest[i + marker.len()..].trim_start();
            if !starts_word || !rest.starts_with('"') {
                continue;
            }
            rest = &rest[1..];
            let mut s = String::new();
            let mut chars = rest.char_indices();
            while let Some((_, c)) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.next() {
                        Some((_, 'n')) => s.push('\n'),
                        Some((_, o)) => s.push(o),
                        None => {}
                    },
                    c => s.push(c),
                }
            }
            out.push(s);
        }
        out
    }

    fn files(dir: &Path, ext: &str, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, ext, out);
            } else if p.extension().is_some_and(|e| e == ext) {
                out.push(p);
            }
        }
    }

    /// Without comment lines (docs show `tr!` examples).
    fn code(src: &str) -> String {
        src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
    }

    fn placeholders(s: &str) -> usize {
        s.replace("{{", "").matches('{').count()
    }

    /// Every text the app shows has a translation in every catalog, with as many placeholders as the English.
    #[test]
    fn every_text_is_translated() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut found = vec![];
        let (mut rs, mut slint) = (vec![], vec![]);
        files(&root.join("src"), "rs", &mut rs);
        files(&root.join("ui"), "slint", &mut slint);
        for p in rs {
            let src = std::fs::read_to_string(&p).unwrap();
            // the tests' own examples aren't app text
            let src = src.split("#[cfg(test)]").next().unwrap_or("");
            found.extend(literals(&code(src), "tr!("));
        }
        for p in slint {
            found.extend(literals(&code(&std::fs::read_to_string(&p).unwrap()), "@tr("));
        }
        found.sort();
        found.dedup();
        assert!(found.len() > 50, "found only {} texts", found.len());
        let mut missing = vec![];
        for (code, pairs) in CATALOGS {
            for msgid in &found {
                match pairs.binary_search_by(|(id, _)| (*id).cmp(msgid.as_str())) {
                    Ok(i) if placeholders(pairs[i].1) == placeholders(msgid) => {}
                    Ok(_) => missing.push(format!("{code}: placeholders differ: {msgid:?}")),
                    Err(_) => missing.push(format!("{code}: {msgid:?}")),
                }
            }
        }
        assert!(missing.is_empty(), "untranslated (run scripts/i18n.py, then translate):\n{}", missing.join("\n"));
    }
}

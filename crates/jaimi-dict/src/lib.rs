//! Jaimi's offline dictionary.
//!
//! A pack is one file: a small index kept in RAM and deflate-compressed blocks of sorted `key\tvalue` lines read
//! from disk one at a time, so a 100,000-word dictionary costs a few KB of memory until you look something up.
//!
//! ```text
//! "JDCT1\n"
//! u32 section count
//! per section: [u8; 2] name ("th" | "en"), u32 block count, then per block:
//!     u16 key length, key bytes (first key in the block), u64 offset, u32 compressed length
//! blocks: raw deflate of "key\tfield\tfield...\n" lines, sorted by key; one key never spans two blocks
//! ```
//!
//! Section `th` maps Thai words to `pos \t english \t romanization`; section `en` maps English words and short
//! phrases to `pos \t thai \t the full english gloss`.

use std::cell::RefCell;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: &[u8; 6] = b"JDCT1\n";
/// Uncompressed bytes per block; a lookup inflates one block.
const BLOCK: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Th,
    En,
}

impl Lang {
    fn section(self) -> [u8; 2] {
        match self {
            Lang::Th => *b"th",
            Lang::En => *b"en",
        }
    }
}

/// Thai if the word has any Thai letter, else English.
pub fn detect(word: &str) -> Lang {
    if word.chars().any(is_thai) { Lang::Th } else { Lang::En }
}

fn is_thai(c: char) -> bool {
    ('\u{0E00}'..='\u{0E7F}').contains(&c)
}

/// One sense of a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Part of speech as written in the source (`n.`, `v.`, `adj.` ...), may be empty.
    pub pos: String,
    /// The translation: English for a Thai word, Thai for an English one.
    pub text: String,
    /// Romanization (Thai words) or the full English gloss (English words).
    pub extra: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lookup {
    /// The key that matched (may be shorter than what was asked: a longest-prefix match on Thai, a base form on
    /// English).
    pub word: String,
    pub lang: Lang,
    pub hits: Vec<Hit>,
}

struct BlockRef {
    first: String,
    offset: u64,
    clen: u32,
}

struct Section {
    name: [u8; 2],
    blocks: Vec<BlockRef>,
}

pub struct Dict {
    file: RefCell<File>,
    sections: Vec<Section>,
    /// (section, block) of the last inflated block, and its text.
    cache: RefCell<Option<(usize, usize, String)>>,
}

impl Dict {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Dict> {
        let mut f = File::open(path)?;
        let mut magic = [0; 6];
        f.read_exact(&mut magic)?;
        if &magic != MAGIC {
            return Err(bad("not a Jaimi dictionary pack"));
        }
        let mut sections = vec![];
        for _ in 0..read_u32(&mut f)? {
            let mut name = [0; 2];
            f.read_exact(&mut name)?;
            let n = read_u32(&mut f)? as usize;
            let mut blocks = Vec::with_capacity(n);
            for _ in 0..n {
                let mut len = [0; 2];
                f.read_exact(&mut len)?;
                let mut key = vec![0; u16::from_le_bytes(len) as usize];
                f.read_exact(&mut key)?;
                let mut off = [0; 8];
                f.read_exact(&mut off)?;
                blocks.push(BlockRef {
                    first: String::from_utf8(key).map_err(|_| bad("index key is not UTF-8"))?,
                    offset: u64::from_le_bytes(off),
                    clen: read_u32(&mut f)?,
                });
            }
            sections.push(Section { name, blocks });
        }
        Ok(Dict { file: RefCell::new(f), sections, cache: RefCell::new(None) })
    }

    /// Look a word up in the direction its script implies. Thai falls back to the longest known prefix (Thai
    /// has no spaces, so a selection often runs past the word); English falls back to simple base forms.
    pub fn lookup(&self, word: &str) -> io::Result<Option<Lookup>> {
        let lang = detect(word);
        match lang {
            Lang::Th => {
                let w: String = word.trim().chars().filter(|c| !c.is_whitespace() && *c != '\u{200b}').collect();
                let chars: Vec<char> = w.chars().collect();
                for n in (1..=chars.len()).rev() {
                    let key: String = chars[..n].iter().collect();
                    let hits = self.exact(lang, &key)?;
                    if !hits.is_empty() {
                        return Ok(Some(Lookup { word: key, lang, hits }));
                    }
                }
                Ok(None)
            }
            Lang::En => {
                let w = normalize_en(word);
                for key in base_forms(&w) {
                    let hits = self.exact(lang, &key)?;
                    if !hits.is_empty() {
                        return Ok(Some(Lookup { word: key, lang, hits }));
                    }
                }
                Ok(None)
            }
        }
    }

    /// Every sense stored under exactly `key`.
    pub fn exact(&self, lang: Lang, key: &str) -> io::Result<Vec<Hit>> {
        let Some(s) = self.sections.iter().position(|s| s.name == lang.section()) else {
            return Ok(vec![]);
        };
        let blocks = &self.sections[s].blocks;
        // the last block whose first key is <= key
        let b = blocks.partition_point(|b| b.first.as_str() <= key);
        if b == 0 || key.is_empty() {
            return Ok(vec![]);
        }
        self.with_block(s, b - 1, |text| {
            text.lines()
                .filter_map(|l| l.strip_prefix(key)?.strip_prefix('\t'))
                .map(|rest| {
                    let mut f = rest.split('\t');
                    let mut next = || f.next().unwrap_or("").to_string();
                    Hit { pos: next(), text: next(), extra: next() }
                })
                .collect()
        })
    }

    fn with_block<T>(&self, s: usize, b: usize, f: impl FnOnce(&str) -> T) -> io::Result<T> {
        let mut cache = self.cache.borrow_mut();
        if !matches!(&*cache, Some((cs, cb, _)) if *cs == s && *cb == b) {
            let r = &self.sections[s].blocks[b];
            let mut packed = vec![0; r.clen as usize];
            let mut file = self.file.borrow_mut();
            file.seek(SeekFrom::Start(r.offset))?;
            file.read_exact(&mut packed)?;
            let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, BLOCK * 64)
                .map_err(|_| bad("broken block"))?;
            let text = String::from_utf8(raw).map_err(|_| bad("block is not UTF-8"))?;
            *cache = Some((s, b, text));
        }
        Ok(f(&cache.as_ref().unwrap().2))
    }
}

/// Lowercase, trim punctuation around the word, collapse inner spaces.
pub fn normalize_en(s: &str) -> String {
    s.trim_matches(|c: char| !c.is_alphanumeric())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace('’', "'")
}

/// The word itself, then plausible base forms (plural, past, -ing, -ly, possessive), most likely first.
fn base_forms(w: &str) -> Vec<String> {
    let mut out = vec![w.to_string()];
    let mut push = |s: String| {
        if s.len() >= 2 && !out.contains(&s) {
            out.push(s);
        }
    };
    if let Some(s) = w.strip_suffix("'s") {
        push(s.into());
    }
    if let Some(s) = w.strip_suffix("ies") {
        push(format!("{s}y"));
    }
    if let Some(s) = w.strip_suffix("es") {
        push(s.into());
    }
    if let Some(s) = w.strip_suffix('s') {
        push(s.into());
    }
    if let Some(s) = w.strip_suffix("ied") {
        push(format!("{s}y"));
    }
    if let Some(s) = w.strip_suffix("ed") {
        push(s.into());
        push(format!("{s}e"));
        push(undouble(s));
    }
    if let Some(s) = w.strip_suffix("ing") {
        push(s.into());
        push(format!("{s}e"));
        push(undouble(s));
    }
    if let Some(s) = w.strip_suffix("ly") {
        push(s.into());
    }
    out
}

/// "stopp" -> "stop"
fn undouble(s: &str) -> String {
    let b = s.as_bytes();
    if b.len() >= 2 && b[b.len() - 1] == b[b.len() - 2] { s[..s.len() - 1].to_string() } else { s.to_string() }
}

/// Builds a pack from `(key, value)` lines per section. Keys may repeat (one line per sense) and keep the order
/// they were added in within the same key.
#[derive(Default)]
pub struct Builder {
    th: Vec<(String, String)>,
    en: Vec<(String, String)>,
}

impl Builder {
    pub fn add(&mut self, lang: Lang, key: &str, fields: &[&str]) {
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ").trim().to_string();
        let key = clean(key);
        if key.is_empty() {
            return;
        }
        let value = fields.iter().map(|f| clean(f)).collect::<Vec<_>>().join("\t");
        match lang {
            Lang::Th => self.th.push((key, value)),
            Lang::En => self.en.push((key, value)),
        }
    }

    pub fn write(mut self, path: impl AsRef<Path>) -> io::Result<()> {
        type Section = ([u8; 2], Vec<(String, Vec<u8>)>);
        let mut sections: Vec<Section> = vec![];
        for (name, lines) in [(*b"th", &mut self.th), (*b"en", &mut self.en)] {
            lines.sort_by(|a, b| a.0.cmp(&b.0)); // stable: senses keep their order
            sections.push((name, blocks(lines)));
        }
        let mut index = vec![];
        index.extend_from_slice(MAGIC);
        index.extend_from_slice(&(sections.len() as u32).to_le_bytes());
        let index_len = index.len()
            + sections.iter().map(|(_, bs)| 6 + bs.iter().map(|(k, _)| 2 + k.len() + 12).sum::<usize>()).sum::<usize>();
        let mut offset = index_len as u64;
        let mut data = vec![];
        for (name, bs) in &sections {
            index.extend_from_slice(name);
            index.extend_from_slice(&(bs.len() as u32).to_le_bytes());
            for (first, packed) in bs {
                index.extend_from_slice(&(first.len() as u16).to_le_bytes());
                index.extend_from_slice(first.as_bytes());
                index.extend_from_slice(&offset.to_le_bytes());
                index.extend_from_slice(&(packed.len() as u32).to_le_bytes());
                offset += packed.len() as u64;
                data.extend_from_slice(packed);
            }
        }
        debug_assert_eq!(index.len(), index_len);
        let mut f = File::create(path)?;
        f.write_all(&index)?;
        f.write_all(&data)?;
        f.sync_all()
    }
}

/// Cut sorted lines into compressed blocks without splitting a key.
fn blocks(lines: &[(String, String)]) -> Vec<(String, Vec<u8>)> {
    let mut out = vec![];
    let mut raw = String::new();
    let mut first = String::new();
    for (i, (k, v)) in lines.iter().enumerate() {
        if raw.is_empty() {
            first = k.clone();
        }
        raw.push_str(k);
        raw.push('\t');
        raw.push_str(v);
        raw.push('\n');
        let key_ends = lines.get(i + 1).is_none_or(|(n, _)| n != k);
        if key_ends && raw.len() >= BLOCK {
            out.push((first.clone(), miniz_oxide::deflate::compress_to_vec(raw.as_bytes(), 9)));
            raw.clear();
        }
    }
    if !raw.is_empty() {
        out.push((first, miniz_oxide::deflate::compress_to_vec(raw.as_bytes(), 9)));
    }
    out
}

fn read_u32(f: &mut File) -> io::Result<u32> {
    let mut b = [0; 4];
    f.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(name: &str, b: Builder) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("jaimi-dict-{name}-{}.jdict", std::process::id()));
        b.write(&p).unwrap();
        p
    }

    #[test]
    fn thai_and_english_round_trip() {
        let mut b = Builder::default();
        b.add(Lang::Th, "แมว", &["n.", "cat", "maēo"]);
        b.add(Lang::Th, "แมว", &["n.", "kitty", "maēo"]);
        b.add(Lang::Th, "หนังสือ", &["n.", "book", "nangseū"]);
        b.add(Lang::En, "cat", &["n.", "แมว", "cat ; kitty"]);
        b.add(Lang::En, "stop", &["v.", "หยุด", "stop"]);
        b.add(Lang::En, "city", &["n.", "เมือง", "city"]);
        let p = pack("rt", b);
        let d = Dict::open(&p).unwrap();

        let l = d.lookup("แมว").unwrap().unwrap();
        assert_eq!((l.word.as_str(), l.lang, l.hits.len()), ("แมว", Lang::Th, 2));
        assert_eq!(l.hits[1].text, "kitty", "senses keep their order");

        let l = d.lookup("หนังสือเล่มนี้").unwrap().unwrap();
        assert_eq!(l.word, "หนังสือ", "longest Thai prefix");

        assert_eq!(d.lookup("Cats,").unwrap().unwrap().hits[0].text, "แมว");
        assert_eq!(d.lookup("stopped").unwrap().unwrap().word, "stop");
        assert_eq!(d.lookup("cities").unwrap().unwrap().word, "city");
        assert_eq!(d.lookup("zebra").unwrap(), None);
        assert_eq!(d.lookup("").unwrap(), None);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn many_blocks_never_split_a_key() {
        let mut b = Builder::default();
        for i in 0..20_000 {
            let k = format!("w{i:05}");
            b.add(Lang::En, &k, &["n.", "ก", &"x".repeat(i % 7)]);
            b.add(Lang::En, &k, &["v.", "ข", ""]);
        }
        let p = pack("blocks", b);
        let d = Dict::open(&p).unwrap();
        assert!(d.sections[1].blocks.len() > 5);
        for i in [0, 1, 4_321, 12_000, 19_999] {
            let hits = d.exact(Lang::En, &format!("w{i:05}")).unwrap();
            assert_eq!(hits.len(), 2, "w{i:05}");
        }
        assert!(d.exact(Lang::En, "w20000").unwrap().is_empty());
        assert!(d.exact(Lang::En, "a").unwrap().is_empty(), "before the first key");
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn rejects_other_files() {
        let p = std::env::temp_dir().join(format!("jaimi-dict-bad-{}", std::process::id()));
        std::fs::write(&p, b"hello world").unwrap();
        assert!(Dict::open(&p).is_err());
        std::fs::remove_file(p).unwrap();
    }
}

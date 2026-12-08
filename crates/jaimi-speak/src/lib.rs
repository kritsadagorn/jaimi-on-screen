//! Jaimi's own voices: text to speech on the computer, with nothing sent anywhere.
//!
//! - Thai: Paradee, from MakHamTTS (Apache-2.0, by Wannaphong Phatthiyaphaibun / PyThaiNLP), a small Kokoro-style
//!   model (8 MB, int8).
//! - English: the ten voices of Kitten TTS 2 nano (Apache-2.0, by KittenML), 17 MB, with misaki's pronunciation
//!   lists (Apache-2.0, by hexgrad) and CMUdict.
//!
//! Both run on ONNX Runtime (MIT, by Microsoft), loaded from the DLL the voice pack brings, so the app itself
//! carries none of it. Text is cut into chunks (a sentence or a few), so the first one can be heard while the
//! rest are made. "Cute" is the voice made higher by resampling (see `audio::raise`).

pub mod audio;
pub mod english;
mod lexicon;
mod numbers;
pub mod pack;
mod text;
pub mod thai;

use ort::session::Session;
use ort::value::Tensor;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Thai,
    English,
}

/// An English voice: its key in the voice file, its name, and whether it's a woman's.
pub const ENGLISH_VOICES: [(&str, &str, bool); 10] = [
    ("serena", "Serena", true),
    ("grace", "Grace", true),
    ("iris", "Iris", true),
    ("eleanor", "Eleanor", true),
    ("martha", "Martha", true),
    ("edith", "Edith", true),
    ("danny", "Danny", false),
    ("max", "Max", false),
    ("vincent", "Vincent", false),
    ("otis", "Otis", false),
];

/// The most phonemes in one chunk: what the models take at most (512 with the edge tokens), and what Kitten's
/// training lists mostly stayed under.
const THAI_MAX: usize = 400;
const ENGLISH_MAX: usize = 350;
/// The first chunk is kept short, so speaking starts soon.
const FIRST_MAX: usize = 140;
/// Quiet between chunks, in seconds.
const GAP: f32 = 0.15;
/// Kitten's end-of-text token ("…").
const END_TOKEN: i64 = 10;

/// A piece of text to synthesize in one go.
#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub lang: Lang,
    pub phonemes: String,
    /// The first of its text: no pause before it, and its start isn't trimmed.
    pub first: bool,
}

/// How to speak.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// An English voice's key (`ENGLISH_VOICES`).
    pub english_voice: String,
    /// 1 is the voice's own speed.
    pub speed: f32,
    /// How much higher than the voice's own (1 = as it is).
    pub pitch: f32,
}

impl Default for Style {
    fn default() -> Self {
        Style { english_voice: ENGLISH_VOICES[0].0.into(), speed: 1.0, pitch: 1.0 }
    }
}

struct ThaiVoice {
    front: thai::Thai,
    vocab: HashMap<char, i64>,
    session: Session,
}

struct EnglishVoice {
    front: english::English,
    vocab: HashMap<char, i64>,
    session: Session,
    /// Each voice's style vectors, one per text length (rows of 256), read when first used.
    styles: HashMap<String, (usize, Vec<f32>)>,
}

/// The voices, loaded as they're first needed.
pub struct Speaker {
    dir: PathBuf,
    threads: usize,
    thai: Option<ThaiVoice>,
    english: Option<EnglishVoice>,
}

static RUNTIME: OnceLock<Result<(), String>> = OnceLock::new();

/// Load ONNX Runtime from `dll` (once for the whole app).
fn runtime(dll: &Path) -> Result<(), String> {
    RUNTIME
        .get_or_init(|| {
            let builder = ort::init_from(dll).map_err(|e| format!("ONNX Runtime: {e}"))?;
            builder.with_name("jaimi").commit();
            // Keep the runtime's environment for good. Otherwise, once the last voice is unloaded, `ort` releases
            // it on the way out, after the library has already torn itself down: a crash at exit.
            let env = ort::environment::Environment::current().map_err(|e| format!("ONNX Runtime: {e}"))?;
            std::mem::forget(env);
            Ok(())
        })
        .clone()
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Symbol to id, from a JSON object.
fn vocab(json: &serde_json::Value) -> HashMap<char, i64> {
    json.as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| {
            let mut c = k.chars();
            match (c.next(), c.next(), v.as_i64()) {
                (Some(ch), None, Some(id)) => Some((ch, id)),
                _ => None,
            }
        })
        .collect()
}

/// One array of float32 out of a `.npy` file: (its shape, its values).
fn npy(bytes: &[u8]) -> Result<(Vec<usize>, Vec<f32>), String> {
    if bytes.len() < 10 || &bytes[..6] != b"\x93NUMPY" {
        return Err("not a .npy file".into());
    }
    let (header_len, at) = match bytes[6] {
        1 => (u16::from_le_bytes([bytes[8], bytes[9]]) as usize, 10),
        _ => (u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize, 12),
    };
    let header = std::str::from_utf8(&bytes[at..at + header_len]).map_err(err)?;
    if !header.contains("'<f4'") || header.contains("'fortran_order': True") {
        return Err(format!("unexpected array: {header}"));
    }
    let shape_text = header.split("'shape': (").nth(1).and_then(|s| s.split(')').next()).ok_or("no shape")?;
    let shape: Vec<usize> = shape_text.split(',').filter_map(|d| d.trim().parse().ok()).collect();
    let data = &bytes[at + header_len..];
    let count: usize = shape.iter().product();
    if data.len() < count * 4 {
        return Err("array cut short".into());
    }
    let values = data[..count * 4].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    Ok((shape, values))
}

/// Cut a phoneme string longer than `max` at spaces.
fn wrap(ps: &str, max: usize) -> Vec<String> {
    let mut out = vec![];
    let mut rest: Vec<char> = ps.chars().collect();
    while rest.len() > max {
        let cut = rest[..max].iter().rposition(|&c| c == ' ').filter(|&c| c > 0).unwrap_or(max);
        out.push(rest[..cut].iter().collect::<String>().trim().to_string());
        rest = rest[cut..].to_vec();
        while rest.first() == Some(&' ') {
            rest.remove(0);
        }
    }
    if !rest.is_empty() {
        out.push(rest.into_iter().collect());
    }
    out
}

/// Pieces of phonemes (sentences, phrases) into chunks: the first piece on its own when it's short enough to
/// start quickly, then as many as fit in `max`.
/// `text` cut where it changes language: a run of English words with one the Thai voice can't say goes to the
/// English voice (with the numbers and punctuation inside it); everything else stays Thai.
pub fn split_languages(text: &str) -> Vec<(Lang, String)> {
    let thai = |w: &str| w.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c));
    if !thai(text) {
        return vec![(Lang::English, text.to_string())];
    }
    let latin = |w: &str| w.chars().any(|c| c.is_ascii_alphabetic());
    let words: Vec<&str> = text.split_whitespace().collect();
    // English runs: Latin words, with numbers and marks between them
    let mut kind = vec![Lang::Thai; words.len()];
    let mut i = 0;
    while i < words.len() {
        if thai(words[i]) || !latin(words[i]) {
            i += 1;
            continue;
        }
        let mut j = i;
        let mut last = i;
        while j < words.len() && !thai(words[j]) {
            if latin(words[j]) {
                last = j;
            }
            j += 1;
        }
        if words[i..=last].iter().any(|w| latin(w) && !thai::says_english(w)) {
            kind[i..=last].fill(Lang::English);
        }
        i = last + 1;
    }
    let mut out: Vec<(Lang, String)> = vec![];
    for (w, k) in words.iter().zip(kind) {
        match out.last_mut() {
            Some((lang, s)) if *lang == k => {
                s.push(' ');
                s.push_str(w);
            }
            _ => out.push((k, w.to_string())),
        }
    }
    out
}

fn pack(lang: Lang, pieces: Vec<String>, max: usize) -> Vec<Chunk> {
    let mut chunks: Vec<String> = vec![];
    let mut cur = String::new();
    for piece in pieces.iter().flat_map(|p| wrap(p, max)) {
        let len = |s: &str| s.chars().count();
        let limit = if chunks.is_empty() { FIRST_MAX } else { max };
        if !cur.is_empty() && len(&cur) + 1 + len(&piece) > limit {
            chunks.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(&piece);
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
    chunks.into_iter().enumerate().map(|(i, phonemes)| Chunk { lang, phonemes, first: i == 0 }).collect()
}

/// English sentences: cut after . ! ? … followed by a space.
fn sentences(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    let b: Vec<(usize, char)> = s.char_indices().collect();
    for w in b.windows(2) {
        let ((i, c), (j, next)) = (w[0], w[1]);
        if ".!?…".contains(c) && next.is_whitespace() {
            out.push(s[start..=i + c.len_utf8() - 1].trim());
            start = j;
        }
    }
    out.push(s[start..].trim());
    out.retain(|p| !p.is_empty());
    out
}

impl Speaker {
    /// The voice pack in `dir` (see `pack`). ONNX Runtime is loaded now; each voice when first used.
    pub fn new(dir: &Path) -> Result<Speaker, String> {
        runtime(&pack::runtime_path(dir))?;
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        Ok(Speaker { dir: dir.to_path_buf(), threads: (cores / 2).clamp(1, 4), thai: None, english: None })
    }

    fn session(&self, model: &Path) -> Result<Session, String> {
        let b = Session::builder().map_err(err)?;
        let b = b.with_intra_threads(self.threads).map_err(err)?;
        // don't keep cores busy waiting for work between chunks
        let mut b = b.with_intra_op_spinning(false).map_err(err)?;
        b.commit_from_file(model).map_err(|e| format!("{}: {e}", model.display()))
    }

    fn thai(&mut self) -> Result<&mut ThaiVoice, String> {
        if self.thai.is_none() {
            let dir = self.dir.join(pack::THAI_DIR);
            let config: serde_json::Value = serde_json::from_str(&read(&dir.join("config.json"))?).map_err(err)?;
            self.thai = Some(ThaiVoice {
                front: thai::Thai::from_lexicon(read(&dir.join(pack::LEXICON))?),
                vocab: vocab(&config["vocab"]),
                session: self.session(&dir.join(pack::THAI_MODEL))?,
            });
        }
        Ok(self.thai.as_mut().expect("just loaded"))
    }

    fn english(&mut self) -> Result<&mut EnglishVoice, String> {
        if self.english.is_none() {
            let dir = self.dir.join(pack::ENGLISH_DIR);
            let symbols: serde_json::Value = serde_json::from_str(&read(&dir.join("vocab.json"))?).map_err(err)?;
            self.english = Some(EnglishVoice {
                front: english::English::from_lexicon(read(&dir.join(pack::LEXICON))?),
                vocab: vocab(&symbols),
                session: self.session(&dir.join(pack::ENGLISH_MODEL))?,
                styles: HashMap::new(),
            });
        }
        Ok(self.english.as_mut().expect("just loaded"))
    }

    /// Thai text with English in it: the Thai parts in the Thai voice, and English the Thai voice can't say (it
    /// would spell "love" letter by letter) in the English voice. Text with no Thai is all English.
    pub fn chunks_mixed(&mut self, text: &str) -> Result<Vec<Chunk>, String> {
        let mut out: Vec<Chunk> = vec![];
        for (lang, part) in split_languages(text) {
            out.extend(self.chunks(&part, lang)?);
        }
        for (i, c) in out.iter_mut().enumerate() {
            c.first = i == 0;
        }
        Ok(out)
    }

    /// `text` as the chunks to speak, in order.
    pub fn chunks(&mut self, text: &str, lang: Lang) -> Result<Vec<Chunk>, String> {
        Ok(match lang {
            Lang::Thai => {
                let v = self.thai()?;
                let norm = thai::normalize(text);
                let pieces = norm.split_whitespace().map(|p| v.front.phonemes(p)).filter(|p| !p.is_empty()).collect();
                pack(lang, pieces, THAI_MAX)
            }
            Lang::English => {
                let v = self.english()?;
                let norm = english::normalize(text);
                let pieces =
                    sentences(&norm).into_iter().map(|s| v.front.phonemes(s)).filter(|p| !p.is_empty()).collect();
                pack(lang, pieces, ENGLISH_MAX)
            }
        })
    }

    /// One chunk's sound (24 kHz), a short pause first unless it's the first.
    pub fn render(&mut self, chunk: &Chunk, style: &Style) -> Result<Vec<f32>, String> {
        let k = style.pitch.clamp(0.8, 1.5);
        let speed = (style.speed / k).clamp(0.3, 3.0);
        let mut wave = match chunk.lang {
            Lang::Thai => self.render_thai(&chunk.phonemes, speed)?,
            Lang::English => self.render_english(&chunk.phonemes, &style.english_voice, speed, chunk.first)?,
        };
        audio::fade(&mut wave, (audio::RATE / 200) as usize);
        let mut out = if chunk.first { vec![] } else { vec![0.0; (GAP * audio::RATE as f32) as usize] };
        out.extend(audio::raise(&wave, k));
        Ok(out)
    }

    fn render_thai(&mut self, phonemes: &str, speed: f32) -> Result<Vec<f32>, String> {
        let v = self.thai()?;
        let mut ids: Vec<i64> = vec![0];
        ids.extend(phonemes.chars().filter_map(|c| v.vocab.get(&c).copied()).take(510));
        ids.push(0);
        let n = ids.len();
        let out = v
            .session
            .run(ort::inputs![
                "input_ids" => Tensor::from_array(([1usize, n], ids)).map_err(err)?,
                "speed" => Tensor::from_array(([1usize], vec![speed])).map_err(err)?,
            ])
            .map_err(err)?;
        let (_, wave) = out["waveform"].try_extract_tensor::<f32>().map_err(err)?;
        Ok(wave.iter().map(|v| v.clamp(-1.0, 1.0)).collect())
    }

    fn render_english(&mut self, phonemes: &str, voice: &str, speed: f32, first: bool) -> Result<Vec<f32>, String> {
        let dir = self.dir.join(pack::ENGLISH_DIR);
        let v = self.english()?;
        let key = if ENGLISH_VOICES.iter().any(|(k, _, _)| *k == voice) { voice } else { ENGLISH_VOICES[0].0 };
        if !v.styles.contains_key(key) {
            let file = std::fs::File::open(dir.join(pack::ENGLISH_STYLES)).map_err(err)?;
            let mut zip = jaimi_fetch::zip::Zip::open(std::io::BufReader::new(file))?;
            let (shape, values) = npy(&zip.read(&format!("{key}.npy"))?)?;
            if shape.len() != 2 || shape[1] != 256 {
                return Err(format!("unexpected voice shape {shape:?}"));
            }
            v.styles.insert(key.to_string(), (shape[0], values));
        }
        let (rows, styles) = &v.styles[key];
        let mut ids: Vec<i64> = vec![0];
        ids.extend(phonemes.chars().filter_map(|c| v.vocab.get(&c).copied()).take(500));
        ids.extend([END_TOKEN, 0]);
        let n = ids.len();
        let row = (n - 1).min(rows - 1);
        let style = styles[row * 256..(row + 1) * 256].to_vec();
        let out = v
            .session
            .run(ort::inputs![
                "input_ids" => Tensor::from_array(([1usize, n], ids)).map_err(err)?,
                "style" => Tensor::from_array(([1usize, 256], style)).map_err(err)?,
                "speed" => Tensor::from_array(([1usize], vec![speed])).map_err(err)?,
            ])
            .map_err(err)?;
        let (_, wave) = out["waveform"].try_extract_tensor::<f32>().map_err(err)?;
        let (_, dur) = out["durations"].try_extract_tensor::<i64>().map_err(err)?;
        let w: Vec<f32> = wave.iter().map(|v| v.clamp(-1.0, 1.0)).collect();
        // as Kitten does: cut the frames of the start token (but the first chunk's) and of the end token
        let total: i64 = dur.iter().sum();
        let per_frame = ((w.len() as f64 / total.max(1) as f64).round() as usize).max(1);
        let lead = if first { 0 } else { (*dur.first().unwrap_or(&0) - 1).max(0) as usize * per_frame };
        let trail = (*dur.last().unwrap_or(&0) - 1).max(0) as usize * per_frame;
        Ok(if lead + trail + per_frame < w.len() { w[lead..w.len() - trail].to_vec() } else { w })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thai_and_english_each_in_their_own_voice() {
        use Lang::{English as E, Thai as T};
        let split = split_languages;
        // words the Thai voice says well stay Thai
        assert_eq!(
            split("ฟังเพลงใน Spotify กับ YouTube ราคา 5,000 บาท VAT 7%"),
            [(T, "ฟังเพลงใน Spotify กับ YouTube ราคา 5,000 บาท VAT 7%".into())]
        );
        assert_eq!(split("ถาม AI ได้ OK ไหม"), [(T, "ถาม AI ได้ OK ไหม".into())]);
        // the rest goes to the English voice, numbers inside it too
        assert_eq!(split("I love you มาก"), [(E, "I love you".into()), (T, "มาก".into())]);
        assert_eq!(
            split("นัดไว้ Meeting at 3pm with the team. แล้วก็กินข้าว"),
            [(T, "นัดไว้".into()), (E, "Meeting at 3pm with the team.".into()), (T, "แล้วก็กินข้าว".into())]
        );
        assert_eq!(
            split("เพลง Shape of You ของ Ed Sheeran"),
            [(T, "เพลง".into()), (E, "Shape of You".into()), (T, "ของ".into()), (E, "Ed Sheeran".into())]
        );
        // no Thai at all: English
        assert_eq!(split("Hello there, 5 minutes left"), [(E, "Hello there, 5 minutes left".into())]);
    }

    #[test]
    fn long_phonemes_are_cut_at_spaces() {
        assert_eq!(wrap("aa bb cc", 5), ["aa", "bb cc"]);
        assert_eq!(wrap("aaaaaa", 4), ["aaaa", "aa"]);
        assert_eq!(wrap("ab", 4), ["ab"]);
    }

    #[test]
    fn chunks_start_short_then_fill_up() {
        let pieces: Vec<String> = (0..10).map(|_| "x".repeat(60)).collect();
        let c = pack(Lang::Thai, pieces, 200);
        assert_eq!(c.iter().map(|c| c.phonemes.len()).collect::<Vec<_>>(), [121, 182, 182, 121]);
        assert!(c[0].first && !c[1].first);
    }

    #[test]
    fn sentences_end_at_marks_before_spaces() {
        assert_eq!(sentences("Hi. It's 3.5 now! Ok? Yes"), ["Hi.", "It's 3.5 now!", "Ok?", "Yes"]);
        assert_eq!(sentences("Hello…  bye"), ["Hello…", "bye"]);
    }

    #[test]
    fn reads_npy() {
        let mut b = b"\x93NUMPY\x01\x00".to_vec();
        let header = "{'descr': '<f4', 'fortran_order': False, 'shape': (2, 2), }";
        b.extend((header.len() as u16).to_le_bytes());
        b.extend(header.as_bytes());
        for v in [1.0f32, 2.0, 3.0, 4.0] {
            b.extend(v.to_le_bytes());
        }
        assert_eq!(npy(&b).unwrap(), (vec![2, 2], vec![1.0, 2.0, 3.0, 4.0]));
    }
}

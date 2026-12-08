//! The voice pack: ONNX Runtime and the two voices, where they come from, and getting them onto the computer.
//! Every file is pinned by its SHA-256 (see `jaimi-fetch`). Nothing is downloaded until the user asks.
//!
//! - ONNX Runtime 1.22.1 (MIT, Microsoft): its library, from the official Python package on PyPI (the package is
//!   a zip; only the library and its license notes are kept). Not a newer one: from 1.24 on, loading the English
//!   model takes about four times as long (five seconds instead of one and a half on a fast PC).
//! - Thai, Paradee: the model, its settings and its 62,000-word pronunciation dictionary, from the MakHamTTS
//!   repository at a fixed commit.
//! - English, Kitten TTS 2 nano: the model, the ten voices and the symbol list from its Hugging Face page at a
//!   fixed revision; misaki's pronunciation lists from its repository at a fixed commit; CMUdict as converted by
//!   Kitten.
//!
//! The pronunciation lists come as JSON and are rewritten here into the sorted text the app searches
//! (`lexicon.txt`), so loading a voice later doesn't parse 10 MB of JSON.

pub use jaimi_fetch::File;
use jaimi_fetch::{download, partial, zip::Zip};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub const RUNTIME_DIR: &str = "runtime";
pub const THAI_DIR: &str = "th";
pub const ENGLISH_DIR: &str = "en";
pub const LEXICON: &str = "lexicon.txt";
pub const THAI_MODEL: &str = "paradee_thai_int8.onnx";
pub const ENGLISH_MODEL: &str = "kitten_tts_2_nano_en.onnx";
pub const ENGLISH_STYLES: &str = "voices_en.npz";
/// Written last: the pack is complete.
const READY: &str = "ready";

/// ONNX Runtime's library in the package, and where it goes.
#[cfg(windows)]
const RUNTIME_LIB: (&str, &str) = ("onnxruntime/capi/onnxruntime.dll", "onnxruntime.dll");
#[cfg(not(windows))]
const RUNTIME_LIB: (&str, &str) = ("onnxruntime/capi/libonnxruntime.so.1.22.1", "libonnxruntime.so");
const RUNTIME_NOTES: [(&str, &str); 2] =
    [("onnxruntime/LICENSE", "LICENSE.txt"), ("onnxruntime/ThirdPartyNotices.txt", "ThirdPartyNotices.txt")];

#[cfg(windows)]
pub const RUNTIME: File = File {
    name: "onnxruntime-1.22.1-cp313-cp313-win_amd64.whl",
    url: "https://files.pythonhosted.org/packages/4c/06/9c765e66ad32a7e709ce4cb6b95d7eaa9cb4d92a6e11ea97c20ffecaf765/onnxruntime-1.22.1-cp313-cp313-win_amd64.whl",
    sha256: "70980d729145a36a05f74b573435531f55ef9503bcda81fc6c3d6b9306199982",
    size: 12_690_841,
};
/// Linux (for development: the app is for Windows).
#[cfg(not(windows))]
pub const RUNTIME: File = File {
    name: "onnxruntime-1.22.1-cp313-cp313-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl",
    url: "https://files.pythonhosted.org/packages/87/9d/45a995437879c18beff26eacc2322f4227224d04c6ac3254dce2e8950190/onnxruntime-1.22.1-cp313-cp313-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl",
    sha256: "b0c37070268ba4e02a1a9d28560cd00cd1e94f0d4f275cbef283854f861a65fa",
    size: 16_475_427,
};

macro_rules! makham {
    ($name:literal) => {
        concat!(
            "https://raw.githubusercontent.com/wannaphong/MakHamTTS/237958fb966f46caecd1de423a366be6903e60eb/webdemo/",
            $name
        )
    };
}
macro_rules! kitten {
    ($name:literal) => {
        concat!(
            "https://huggingface.co/KittenML/kitten-tts-2-nano/resolve/0843ae614780b04e4260c91b601e374c4b81250d/",
            $name
        )
    };
}
macro_rules! misaki {
    ($name:literal) => {
        concat!(
            "https://raw.githubusercontent.com/hexgrad/misaki/fba1236595f2d2bf21d414ba6e57d25256afada3/misaki/data/",
            $name
        )
    };
}

pub const THAI_FILES: [File; 2] = [
    File {
        name: THAI_MODEL,
        url: makham!("paradee_thai_int8.onnx"),
        sha256: "ad179a2c11b54b1185e84d9c0b759a57058588405620f12163084aaad250813d",
        size: 8_461_438,
    },
    File {
        name: "config.json",
        url: makham!("config.json"),
        sha256: "a2ae826e6314519bf534340a5c0af32319109314437789e5dab62dc976fc581d",
        size: 2_686,
    },
];
const THAI_DICT: File = File {
    name: "dict.json",
    url: makham!("dict.json"),
    sha256: "8730ec3a76a9ebaff13cd44aab22e889774cb93ee700f3ca0212495e25e85bf3",
    size: 3_215_410,
};

pub const ENGLISH_FILES: [File; 3] = [
    File {
        name: ENGLISH_MODEL,
        url: kitten!("kitten_tts_2_nano_en.onnx"),
        sha256: "3a63a18b3f5cb1dbd99d7f53cb60fdb995e23a21e98d21f9f32d378668dab98e",
        size: 17_364_795,
    },
    File {
        name: ENGLISH_STYLES,
        url: kitten!("voices_en.npz"),
        sha256: "8dd673489b0130f23dd32d8c8b7cd49cf454cad029eaa6f0cd8c0f386c374e3e",
        size: 5_224_846,
    },
    File {
        name: "vocab.json",
        url: kitten!("vocab.json"),
        sha256: "f96ba7baac25095152c28d9d23bca33685cd7411aad802f9fb1c9a3d2b06d046",
        size: 1_313,
    },
];
/// misaki's gold and silver lists, then CMUdict.
const ENGLISH_LISTS: [File; 3] = [
    File {
        name: "us_gold.json",
        url: misaki!("us_gold.json"),
        sha256: "dc414872a49a28ae6c141463d502fd945f3b2fde040484fdc47d00cc4612686f",
        size: 3_000_469,
    },
    File {
        name: "us_silver.json",
        url: misaki!("us_silver.json"),
        sha256: "de8f67be911bb6c659187b4a65fd966b6a30e56350e0f790d763210b053ac475",
        size: 3_099_517,
    },
    File {
        name: "cmu_misaki_us.json",
        url: kitten!("g2p/cmu_misaki_us.json"),
        sha256: "ae564e1a76df3501058a5ec99d135d016759c9475042fb6c3811374daee1ef04",
        size: 3_418_388,
    },
];

/// Words misaki's lists don't have that Jaimi says a lot.
const OWN_WORDS: [(&str, &str); 1] = [("jaimi", "ʤˈAmi")];

/// Where ONNX Runtime's library is (`JAIMI_ONNXRUNTIME` overrides it, for development).
pub fn runtime_path(dir: &Path) -> PathBuf {
    match std::env::var_os("JAIMI_ONNXRUNTIME") {
        Some(p) => PathBuf::from(p),
        None => dir.join(RUNTIME_DIR).join(RUNTIME_LIB.1),
    }
}

fn all_files() -> impl Iterator<Item = (&'static str, &'static File)> {
    std::iter::once((RUNTIME_DIR, &RUNTIME))
        .chain(THAI_FILES.iter().chain([&THAI_DICT]).map(|f| (THAI_DIR, f)))
        .chain(ENGLISH_FILES.iter().chain(&ENGLISH_LISTS).map(|f| (ENGLISH_DIR, f)))
}

/// Bytes to download.
pub fn download_size() -> u64 {
    all_files().map(|(_, f)| f.size).sum()
}

/// Is the pack on the computer, complete, in `dir`?
pub fn installed(dir: &Path) -> bool {
    dir.join(READY).is_file()
        && runtime_path(dir).is_file()
        && THAI_FILES.iter().all(|f| dir.join(THAI_DIR).join(f.name).is_file())
        && ENGLISH_FILES.iter().all(|f| dir.join(ENGLISH_DIR).join(f.name).is_file())
        && [THAI_DIR, ENGLISH_DIR].iter().all(|d| dir.join(d).join(LEXICON).is_file())
}

/// Download, check and prepare the pack in `dir`. `progress(done, total)` is called as bytes arrive; setting
/// `cancel` stops it (and leaves nothing half done behind).
pub fn install(dir: &Path, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), String> {
    let r = try_install(dir, progress, cancel);
    if r.is_err() {
        remove(dir);
    }
    r
}

fn try_install(dir: &Path, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let _ = fs::remove_file(dir.join(READY));
    let total = download_size();
    let mut done = 0u64;
    for (sub, f) in all_files() {
        let d = dir.join(sub);
        fs::create_dir_all(&d).map_err(io)?;
        download(f, &d.join(f.name), &mut |n| progress(done + n, total), cancel)?;
        done += f.size;
    }
    // ONNX Runtime out of its package
    let rt = dir.join(RUNTIME_DIR);
    let wheel = rt.join(RUNTIME.name);
    let mut zip = Zip::open(std::io::BufReader::new(fs::File::open(&wheel).map_err(io)?))?;
    for (from, to) in std::iter::once(RUNTIME_LIB).chain(RUNTIME_NOTES) {
        let bytes = zip.read(from)?;
        let path = rt.join(to);
        // the library may still be loaded from an earlier install (it stays loaded until the app closes, and
        // Windows won't replace it meanwhile): the same bytes there are fine
        if fs::read(&path).ok().as_deref() != Some(&bytes[..]) {
            fs::write(&path, bytes).map_err(io)?;
        }
    }
    drop(zip);
    let _ = fs::remove_file(&wheel);
    // the pronunciation lists, as searchable text
    let th = dir.join(THAI_DIR);
    let dict = fs::read_to_string(th.join(THAI_DICT.name)).map_err(io)?;
    fs::write(th.join(LEXICON), thai_lexicon(&dict)?).map_err(io)?;
    let _ = fs::remove_file(th.join(THAI_DICT.name));
    let en = dir.join(ENGLISH_DIR);
    let read = |f: &File| fs::read_to_string(en.join(f.name)).map_err(io);
    let lists = english_lexicon(&read(&ENGLISH_LISTS[0])?, &read(&ENGLISH_LISTS[1])?, &read(&ENGLISH_LISTS[2])?)?;
    fs::write(en.join(LEXICON), lists).map_err(io)?;
    for f in &ENGLISH_LISTS {
        let _ = fs::remove_file(en.join(f.name));
    }
    fs::write(dir.join(READY), RUNTIME.sha256).map_err(io)?;
    progress(total, total);
    Ok(())
}

/// Delete the pack's files (and its folders, when nothing else is in them).
pub fn remove(dir: &Path) {
    for (sub, f) in all_files() {
        let p = dir.join(sub).join(f.name);
        let _ = fs::remove_file(&p);
        let _ = fs::remove_file(partial(&p));
    }
    for (_, to) in std::iter::once(RUNTIME_LIB).chain(RUNTIME_NOTES) {
        let _ = fs::remove_file(dir.join(RUNTIME_DIR).join(to));
    }
    for sub in [THAI_DIR, ENGLISH_DIR] {
        let _ = fs::remove_file(dir.join(sub).join(LEXICON));
    }
    let _ = fs::remove_file(dir.join(READY));
    for sub in [RUNTIME_DIR, THAI_DIR, ENGLISH_DIR] {
        let _ = fs::remove_dir(dir.join(sub));
    }
    let _ = fs::remove_dir(dir);
}

type Map = serde_json::Map<String, serde_json::Value>;

fn parse(json: &str) -> Result<Map, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// The Thai dictionary (`{"word": "phonemes"}`) as lexicon text: `word<TAB>phonemes`.
pub fn thai_lexicon(dict: &str) -> Result<String, String> {
    let lines = parse(dict)?.iter().filter_map(|(k, v)| Some(format!("{k}\t{}", v.as_str()?))).collect();
    Ok(crate::lexicon::Lexicon::build(lines))
}

/// Python's `str.capitalize`.
fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect(),
        None => String::new(),
    }
}

/// misaki's `grow_dictionary`: each lowercase word also capitalized, each capitalized one also lowercase (the
/// list's own entries win).
fn grow(d: &Map) -> Vec<(String, &serde_json::Value)> {
    let mut out: Vec<(String, &serde_json::Value)> = vec![];
    for (k, v) in d {
        if k.chars().count() < 2 {
            continue;
        }
        let lower = k.to_lowercase();
        let other = if *k == lower {
            Some(capitalize(k)).filter(|c| c != k)
        } else if *k == capitalize(&lower) {
            Some(lower)
        } else {
            None
        };
        if let Some(o) = other.filter(|o| !d.contains_key(o)) {
            out.push((o, v));
        }
    }
    out.extend(d.iter().map(|(k, v)| (k.clone(), v)));
    out
}

/// misaki's lists and CMUdict as lexicon text: `word<TAB>g|s|c<TAB>phonemes[<TAB>before a pause]`.
pub fn english_lexicon(gold: &str, silver: &str, cmu: &str) -> Result<String, String> {
    let mut gold = parse(gold)?;
    for (w, ps) in OWN_WORDS {
        gold.entry(w.to_string()).or_insert(ps.into());
    }
    let (silver, cmu) = (parse(silver)?, parse(cmu)?);
    let mut lines = vec![];
    for (k, v) in grow(&gold) {
        match v {
            serde_json::Value::String(ps) => lines.push(format!("{k}\tg\t{ps}")),
            serde_json::Value::Object(o) => {
                // "ID", "US", "IT": misaki spells these out when they're nouns (it knows from their part of speech),
                // which in capitals they nearly always are; left out, they're spelled out (`English::say`)
                let caps = k.chars().count() > 1 && k.chars().all(|c| c.is_ascii_uppercase());
                if caps && o.get("NOUN").is_some_and(|v| v.is_null()) {
                    continue;
                }
                let Some(usual) = o.get("DEFAULT").and_then(|v| v.as_str()) else { continue };
                match o.get("None").and_then(|v| v.as_str()) {
                    Some(pause) => lines.push(format!("{k}\tg\t{usual}\t{pause}")),
                    None => lines.push(format!("{k}\tg\t{usual}")),
                }
            }
            _ => {}
        }
    }
    for (k, v) in grow(&silver) {
        if let Some(ps) = v.as_str() {
            lines.push(format!("{k}\ts\t{ps}"));
        }
    }
    for (k, v) in &cmu {
        if let Some(ps) = v.as_str() {
            lines.push(format!("{k}\tc\t{ps}"));
        }
    }
    Ok(crate::lexicon::Lexicon::build(lines))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_pinned() {
        for (_, f) in all_files() {
            assert!(f.url.starts_with("https://"), "{}", f.url);
            assert!(f.url.ends_with(f.name), "{}", f.url);
            assert_eq!(f.sha256.len(), 64);
            assert!(f.size > 1000);
        }
        let mb = download_size() / 1_000_000;
        assert!((50..80).contains(&mb), "{mb} MB");
    }

    #[test]
    fn english_lists_grow_like_misaki() {
        let text = english_lexicon(
            r#"{"hello": "həlˈO", "Bob": "bˈɑb", "be": {"DEFAULT": "bi", "None": "bˈi"}, "a": "A",
                "ID": {"DEFAULT": "ˈɪd", "NOUN": null}}"#,
            r#"{"windows": "wˈɪndOz"}"#,
            r#"{"kevin": "kˈɛvən"}"#,
        )
        .unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines.contains(&"Hello\tg\thəlˈO"));
        assert!(lines.contains(&"bob\tg\tbˈɑb"));
        assert!(lines.contains(&"be\tg\tbi\tbˈi"));
        assert!(lines.contains(&"Windows\ts\twˈɪndOz"));
        assert!(lines.contains(&"kevin\tc\tkˈɛvən"));
        assert!(lines.contains(&"Jaimi\tg\tʤˈAmi"));
        assert!(!lines.iter().any(|l| l.starts_with("A\t")), "one letter isn't grown");
        assert!(!lines.iter().any(|l| l.starts_with("ID\t")), "spelled out instead");
    }

    #[test]
    fn an_empty_folder_is_not_a_pack() {
        let dir = std::env::temp_dir().join(format!("jaimi-speak-test-{}", std::process::id()));
        assert!(!installed(&dir));
        fs::create_dir_all(dir.join(THAI_DIR)).unwrap();
        fs::write(dir.join(READY), "x").unwrap();
        assert!(!installed(&dir));
        remove(&dir);
        assert!(!dir.exists());
    }
}

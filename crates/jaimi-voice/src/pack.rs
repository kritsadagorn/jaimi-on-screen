//! A voice pack: the files a language's speech model needs, where they come from, and getting them onto the
//! computer. Every file is pinned by its SHA-256, so what runs is exactly what was checked when Jaimi was released;
//! a changed file upstream is an error, not a surprise (see `jaimi-fetch`).
//!
//! The Thai pack is Typhoon ASR Edge (weights under CC BY-SA 4.0, by the Typhoon team at SCB 10X):
//! - the checkpoint, from the model's own page on Hugging Face (133 MB), turned into `model.safetensors` here and
//!   then deleted;
//! - `config.json`, `vocab.json`, `tokenizer.json`: the model's settings and word pieces as the `typhoon-asr`
//!   engine's export writes them, from the engine's repository at a fixed commit (80 KB).
//!
//! Nothing is downloaded until the user asks for voice typing.

use crate::nemo;
pub use jaimi_fetch::File;
use jaimi_fetch::{download, partial};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

/// A language's speech model.
pub struct Pack {
    /// The folder it lives in, under the app's voice folder.
    pub id: &'static str,
    /// Language code (`th`).
    pub lang: &'static str,
    /// Files used as they are.
    pub files: &'static [File],
    /// The checkpoint, turned into `model.safetensors` and deleted.
    pub checkpoint: File,
}

/// A file of the `typhoon-asr` engine's repository, at the commit these hashes were taken from.
macro_rules! engine {
    ($name:literal) => {
        concat!(
            "https://raw.githubusercontent.com/pongib/typhoon-asr-inference/",
            "0974c697eea4070981d3eb13adced1e06113a1d3/models/typhoon-asr-edge/",
            $name
        )
    };
}

/// Thai: Typhoon ASR Edge.
pub const THAI: Pack = Pack {
    id: "typhoon-asr-edge",
    lang: "th",
    files: &[
        File {
            name: "config.json",
            url: engine!("config.json"),
            sha256: "b4db5767e8d2b81215966e0676901c3c0c0ca3b3f27a33072b136ea36b627419",
            size: 1_330,
        },
        File {
            name: "vocab.json",
            url: engine!("vocab.json"),
            sha256: "c524fa728033dd2c1d88dbecda90706582eabbb28b4370a41381cd2705c7dfdc",
            size: 29_149,
        },
        File {
            name: "tokenizer.json",
            url: engine!("tokenizer.json"),
            sha256: "2468eed7cc48d209e2d1afb5c8a18a234321107766a6893d538672091e5f46ea",
            size: 46_585,
        },
    ],
    checkpoint: File {
        name: "typhoon_asr_edge.nemo",
        url: "https://huggingface.co/typhoon-ai/typhoon-asr-edge/resolve/main/typhoon_asr_edge.nemo",
        sha256: "5a66e44bf6467c91ca01898cd166c7c57dc1482f5da66026fc87102fd78aa3b9",
        size: 133_335_040,
    },
};

/// Written last: the pack is complete.
const READY: &str = "ready";

impl Pack {
    /// Bytes to download.
    pub fn download_size(&self) -> u64 {
        self.checkpoint.size + self.files.iter().map(|f| f.size).sum::<u64>()
    }

    /// Is it on the computer, complete, in `dir`?
    pub fn installed(&self, dir: &Path) -> bool {
        dir.join(READY).is_file()
            && dir.join("model.safetensors").is_file()
            && self.files.iter().all(|f| dir.join(f.name).is_file())
    }

    /// Download, check and prepare the pack in `dir`. `progress(done, total)` is called as bytes arrive; setting
    /// `cancel` stops it (and leaves nothing half done behind).
    pub fn install(&self, dir: &Path, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), String> {
        let r = self.try_install(dir, progress, cancel);
        if r.is_err() {
            self.remove(dir);
        }
        r
    }

    fn try_install(&self, dir: &Path, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), String> {
        let io = |e: std::io::Error| e.to_string();
        fs::create_dir_all(dir).map_err(io)?;
        let _ = fs::remove_file(dir.join(READY));
        let total = self.download_size();
        let mut done = 0u64;
        for f in self.files {
            let path = dir.join(f.name);
            download(f, &path, &mut |n| progress(done + n, total), cancel)?;
            done += f.size;
        }
        let nemo = dir.join(self.checkpoint.name);
        download(&self.checkpoint, &nemo, &mut |n| progress(done + n, total), cancel)?;
        let prepared = nemo::export_weights(&nemo, &dir.join("model.safetensors"));
        let _ = fs::remove_file(&nemo);
        prepared?;
        fs::write(dir.join(READY), self.checkpoint.sha256).map_err(io)?;
        progress(total, total);
        Ok(())
    }

    /// Delete the pack's files (and the folder, when nothing else is in it).
    pub fn remove(&self, dir: &Path) {
        for f in self.files.iter().chain([&self.checkpoint]) {
            let _ = fs::remove_file(dir.join(f.name));
            let _ = fs::remove_file(partial(&dir.join(f.name)));
        }
        for name in [READY, "model.safetensors", "model.part"] {
            let _ = fs::remove_file(dir.join(name));
        }
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_point_at_the_pinned_files() {
        for f in THAI.files {
            assert!(f.url.starts_with("https://raw.githubusercontent.com/pongib/"), "{}", f.url);
            assert!(f.url.ends_with(f.name), "{}", f.url);
            assert_eq!(f.sha256.len(), 64);
        }
        assert!(THAI.checkpoint.url.ends_with(THAI.checkpoint.name));
        assert_eq!(THAI.download_size(), 133_335_040 + 1_330 + 29_149 + 46_585);
    }

    #[test]
    fn an_empty_folder_is_not_a_pack() {
        let dir = std::env::temp_dir().join(format!("jaimi-voice-test-{}", std::process::id()));
        assert!(!THAI.installed(&dir));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(READY), "x").unwrap();
        assert!(!THAI.installed(&dir), "the ready mark alone isn't enough");
        THAI.remove(&dir);
        assert!(!dir.exists());
    }
}

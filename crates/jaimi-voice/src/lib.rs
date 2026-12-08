//! Voice typing for Jaimi: speech to text on the user's own computer, nothing sent anywhere.
//!
//! Thai uses Typhoon ASR Edge (33M parameters, by the Typhoon team at SCB 10X), run by the `typhoon-asr` engine
//! (plain Rust, CPU only). The model isn't shipped with Jaimi: the voice pack (`pack.rs`) downloads the official
//! checkpoint once, checks it, and turns it into the engine's format here (`nemo.rs`), so there is nothing to
//! install and no Python.
//!
//! | file        | what                                                                    |
//! |-------------|-------------------------------------------------------------------------|
//! | `pack.rs`   | which files make a voice pack, where they come from, download and check |
//! | `nemo.rs`   | a NeMo checkpoint into `model.safetensors`                              |
//! | `pickle.rs` | the small part of Python's pickle format a PyTorch checkpoint uses      |
//! | `listen.rs` | when someone has started and finished speaking (for the microphone)     |

mod listen;
mod nemo;
mod pack;
mod pickle;

pub use listen::{Heard, Listen};
pub use nemo::export_weights;
pub use pack::{Pack, THAI};

use std::path::Path;

/// The sample rate the recognizer wants (mono f32).
pub const SAMPLE_RATE: u32 = 16_000;

/// A loaded speech model. Loading takes about a second and some 0.4 GB of memory, so the app loads it when the
/// microphone opens and drops it when voice typing hasn't been used for a while.
pub struct Recognizer {
    model: typhoon_asr::Model,
}

impl Recognizer {
    /// Load a prepared model directory (`config.json`, `vocab.json`, `tokenizer.json`, `model.safetensors`).
    pub fn load(dir: &Path) -> Result<Self, String> {
        let model = typhoon_asr::Model::load(dir).map_err(|e| format!("{e:#}"))?;
        Ok(Recognizer { model })
    }

    /// What was said in `samples` (mono, 16 kHz, -1..1), as plain text.
    pub fn transcribe(&self, samples: &[f32]) -> Result<String, String> {
        if samples.len() < SAMPLE_RATE as usize / 10 {
            return Ok(String::new());
        }
        let t = self.model.transcribe(samples).map_err(|e| format!("{e:#}"))?;
        Ok(t.text.trim().to_string())
    }
}

/// A WAV file as mono 16 kHz samples (for trying things without a microphone).
pub fn read_wav(path: &Path) -> Result<Vec<f32>, String> {
    typhoon_asr::read_wav_16k(path).map_err(|e| format!("{e:#}"))
}

/// Use at most `n` threads for recognition (call before the first `Recognizer::load`). Returns how many it will use.
pub fn set_threads(n: usize) -> usize {
    typhoon_asr::pool::init(n.max(1))
}

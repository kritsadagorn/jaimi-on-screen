//! `config.toml` in the data folder: what the user chose, nothing else. API keys are not here (they live in
//! Windows Credential Manager).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// The interface language: "en" (the default) or "th". See src/i18n.rs.
    pub language: String,
    pub theme: String,
    /// Where the orb floats (top-left, physical pixels); unset = bottom right of the main screen.
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// Tucked into a screen edge: "", "left", "right", "top" or "bottom".
    pub dock: String,
    /// Position along that edge (physical pixels).
    pub dock_at: i32,
    /// Do not disturb: Jaimi sleeps; reminders still show, without sound.
    pub quiet: bool,
    /// Hidden from the screen (the tray icon brings it back).
    pub hidden: bool,
    /// Learn from use (fav, habit, words).
    pub learn: bool,
    /// Send fav and note with AI questions.
    pub share_memory: bool,
    /// Pick up what the user says about themselves in passing (an allergy, a birthday, a name) into note.txt.
    pub notice: bool,
    pub speak_answers: bool,
    /// The voices to read aloud with (Windows' voice id; empty = the first one in that language).
    pub voice_th: String,
    pub voice_en: String,
    /// Reading speed: 1 is normal.
    pub speech_rate: f64,
    /// Voice pitch: 1 is the voice's own; higher sounds brighter and cuter.
    pub voice_pitch: f64,
    /// Out on the screen and left alone for a few seconds: go back into the nearest edge.
    pub auto_tuck: bool,
    /// Frosted glass: a blurred copy of what's behind the panel and bubbles (kept in memory while they're open).
    pub glass_blur: bool,
    /// Frames per second while Jaimi moves (peek, pop out, dial, glow): 24, 30, 60 or 120.
    pub fps: u32,
    /// A short chime when Jaimi opens.
    pub start_sound: bool,
    /// What plays in other apps: the song under the dial, headphones while it plays.
    pub music: bool,
    /// The hello bubble (which offers to open with Windows) was shown once.
    pub welcomed: bool,
    pub ai: Ai,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Ai {
    /// "" (off), "local" (on this computer), "claude" or "openai"
    pub provider: String,
    /// The model on this computer (`jaimi_llm::local::MODELS`); empty = the first.
    pub local_model: String,
    /// empty = the provider's default
    pub model: String,
    /// OpenAI-compatible only, e.g. http://localhost:11434/v1 for Ollama
    pub base_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            language: "en".into(),
            theme: "pink".into(),
            x: None,
            y: None,
            dock: String::new(),
            dock_at: 0,
            quiet: false,
            hidden: false,
            learn: true,
            share_memory: true,
            notice: true,
            speak_answers: false,
            voice_th: String::new(),
            voice_en: String::new(),
            speech_rate: 1.0,
            voice_pitch: 1.0,
            auto_tuck: true,
            glass_blur: true,
            fps: 60,
            start_sound: true,
            music: true,
            welcomed: false,
            ai: Ai::default(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Config {
        std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        let Ok(text) = toml::to_string(self) else { return };
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, format!("# Jaimi settings. Safe to edit while Jaimi is closed.\n{text}")).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
}

/// Where everything lives.
pub struct Dirs {
    pub data: PathBuf,
}

impl Dirs {
    pub fn new(data: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&data);
        Dirs { data }
    }
    pub fn config(&self) -> PathBuf {
        self.data.join("config.toml")
    }
    pub fn memory(&self) -> PathBuf {
        self.data.join("memory")
    }
    pub fn reminders(&self) -> PathBuf {
        self.data.join("reminders.txt")
    }
    pub fn notes(&self) -> PathBuf {
        self.data.join("notes.txt")
    }
    pub fn lists(&self) -> PathBuf {
        self.data.join("lists.txt")
    }
    /// The user's own skills, one recipe file each (`jaimi_tools::skill`).
    pub fn skills(&self) -> PathBuf {
        self.data.join("skills")
    }
    /// The first dictionary pack found next to the program or in the data folder.
    pub fn dictionary(&self) -> Option<PathBuf> {
        let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        [exe_dir.clone(), exe_dir.join("dict"), self.data.join("dict")]
            .iter()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flat_map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect::<Vec<_>>())
            .find(|p| p.extension().is_some_and(|e| e == "jdict"))
    }
}

/// Write via a temp file and rename.
pub fn write_atomic(path: &Path, text: &str) {
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(tmp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() {
        let dir = std::env::temp_dir().join(format!("jaimi-config-{}", std::process::id()));
        let d = Dirs::new(dir.clone());
        assert_eq!(Config::load(&d.config()), Config::default(), "missing file");
        let c = Config {
            theme: "mint".into(),
            dock: "bottom".into(),
            ai: Ai { provider: "claude".into(), ..Ai::default() },
            ..Config::default()
        };
        c.save(&d.config());
        assert_eq!(Config::load(&d.config()), c);
        std::fs::write(d.config(), "theme = 3\n").unwrap();
        assert_eq!(Config::load(&d.config()), Config::default(), "broken file");
        std::fs::write(d.config(), "theme = \"sky\"\n").unwrap();
        assert_eq!(Config::load(&d.config()).theme, "sky", "partial file keeps defaults");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

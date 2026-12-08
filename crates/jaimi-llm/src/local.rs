//! AI on the user's own computer: no account, no key, nothing leaves the machine. Two parts, both downloaded only
//! when the user asks, both pinned by SHA-256 (see `jaimi-fetch`):
//!
//! - the engine: `llama-server` from llama.cpp's official Windows CPU build (MIT, by ggml-org), the few files of its
//!   release zip the server needs, about 40 MB unpacked;
//! - a model, a GGUF file from Hugging Face (see `MODELS`).
//!
//! Jaimi starts the server when the user first asks something, on 127.0.0.1 only, on a free port, with a one-time
//! key, and talks to it like any OpenAI-compatible service. The server is stopped after a while without questions,
//! and with Jaimi.

use jaimi_fetch::{File, download, partial, zip::Zip};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// A model Jaimi can run.
pub struct Model {
    /// Kept in the config.
    pub id: &'static str,
    /// Shown in settings.
    pub name: &'static str,
    pub file: File,
    /// Who made it and under which license, for the credits.
    pub credit: &'static str,
}

/// From the best at Thai to the lightest. The first is the default.
pub const MODELS: &[Model] = &[
    Model {
        id: "typhoon2.5-4b",
        name: "Typhoon 2.5 4B",
        file: File {
            name: "typhoon2.5-qwen3-4b-q4_k_m.gguf",
            url: "https://huggingface.co/typhoon-ai/typhoon2.5-qwen3-4b-gguf/resolve/\
                  386874d02430a544367cb0878687f8983751bbd2/typhoon2.5-qwen3-4b-q4_k_m.gguf",
            sha256: "b365302922688f3a3c9ac8e3c00ab97a152cac0cdbf4eb5a734ecb483ae3e511",
            size: 2_497_276_128,
        },
        credit: "Typhoon 2.5 (Qwen3 4B) by Typhoon, SCB 10X, Apache-2.0",
    },
    Model {
        id: "qwen3.5-2b",
        name: "Qwen3.5 2B",
        file: File {
            name: "Qwen3.5-2B-Q4_K_M.gguf",
            url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/\
                  f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf",
            sha256: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
            size: 1_280_835_840,
        },
        credit: "Qwen3.5 2B by Qwen (GGUF by Unsloth), Apache-2.0",
    },
    Model {
        id: "qwen3.5-0.8b",
        name: "Qwen3.5 0.8B",
        file: File {
            name: "Qwen3.5-0.8B-Q4_K_M.gguf",
            url: "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/\
                  6ab461498e2023f6e3c1baea90a8f0fe38ab64d0/Qwen3.5-0.8B-Q4_K_M.gguf",
            sha256: "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517",
            size: 532_517_120,
        },
        credit: "Qwen3.5 0.8B by Qwen (GGUF by Unsloth), Apache-2.0",
    },
];

pub fn model(id: &str) -> &'static Model {
    MODELS.iter().find(|m| m.id == id).unwrap_or(&MODELS[0])
}

/// llama.cpp's Windows CPU build.
pub const ENGINE: File = File {
    name: "llama-b13016-bin-win-cpu-x64.zip",
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13016/llama-b13016-bin-win-cpu-x64.zip",
    sha256: "7e207a3cc9308f053f217bbf8b4f073625cff47bc48a54e6cf1132afb2a892aa",
    size: 25_630_132,
};

/// The engine version, the name of its folder.
pub const ENGINE_VERSION: &str = "llama-b13016";

/// What `llama-server.exe` loads from the zip: its own DLLs (read from their import tables), and every
/// `ggml-cpu-*.dll`, of which ggml picks the one that suits the processor when it starts.
fn engine_wants(name: &str) -> bool {
    matches!(
        name,
        "llama-server.exe"
            | "llama-server-impl.dll"
            | "llama-common.dll"
            | "llama.dll"
            | "mtmd.dll"
            | "ggml.dll"
            | "ggml-base.dll"
            | "libomp.dll"
            | "LICENSE-LLVM-OpenMP"
    ) || (name.starts_with("ggml-cpu-") && name.ends_with(".dll"))
}

/// Written last: the engine folder is complete.
const READY: &str = "ready";

/// Where the AI lives: `<root>/<engine version>/` and `<root>/models/`.
pub struct Place {
    pub root: PathBuf,
}

impl Place {
    pub fn engine_dir(&self) -> PathBuf {
        self.root.join(ENGINE_VERSION)
    }

    pub fn model_path(&self, m: &Model) -> PathBuf {
        self.root.join("models").join(m.file.name)
    }

    /// The server program: `JAIMI_LLAMA_SERVER` when set (a build of one's own, say with GPU support), else the
    /// downloaded engine on Windows, else `llama-server` from the PATH.
    pub fn server(&self) -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("JAIMI_LLAMA_SERVER").map(PathBuf::from) {
            return p.is_file().then_some(p);
        }
        if cfg!(windows) {
            let d = self.engine_dir();
            return d.join(READY).is_file().then(|| d.join("llama-server.exe"));
        }
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).map(|d| d.join("llama-server")).find(|p| p.is_file())
    }

    /// Does this computer need the engine downloaded?
    pub fn needs_engine(&self) -> bool {
        cfg!(windows) && self.server().is_none()
    }

    pub fn has_model(&self, m: &Model) -> bool {
        self.model_path(m).is_file()
    }

    pub fn ready(&self, m: &Model) -> bool {
        self.server().is_some() && self.has_model(m)
    }

    /// Bytes still to download for `m`.
    pub fn download_size(&self, m: &Model) -> u64 {
        let engine = if self.needs_engine() { ENGINE.size } else { 0 };
        let model = if self.has_model(m) { 0 } else { m.file.size };
        engine + model
    }

    /// Get what `m` still needs: the engine (Windows) and the model. `progress(done, total)` as bytes arrive;
    /// `cancel` stops it and leaves no half-done files.
    pub fn install(&self, m: &Model, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), String> {
        let total = self.download_size(m);
        let mut done = 0u64;
        if self.needs_engine() {
            let dir = self.engine_dir();
            let r = install_engine(&dir, &mut |n| progress(done + n, total), cancel);
            if r.is_err() {
                let _ = remove_dir(&dir);
            }
            r?;
            done += ENGINE.size;
        }
        if !self.has_model(m) {
            let path = self.model_path(m);
            fs::create_dir_all(path.parent().expect("models folder")).map_err(|e| e.to_string())?;
            download(&m.file, &path, &mut |n| progress(done + n, total), cancel)?;
        }
        progress(total, total);
        Ok(())
    }

    /// Delete a model; with the last one, the engine and the whole folder go too.
    pub fn remove(&self, m: &Model) {
        let path = self.model_path(m);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(partial(&path));
        if MODELS.iter().any(|o| self.has_model(o)) {
            return;
        }
        let _ = fs::remove_dir(self.root.join("models"));
        let _ = remove_dir(&self.engine_dir());
        let _ = fs::remove_dir(&self.root);
    }
}

/// Download the engine zip, check it, unpack what the server needs, delete the zip.
fn install_engine(dir: &Path, progress: &mut dyn FnMut(u64), cancel: &AtomicBool) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    fs::create_dir_all(dir).map_err(io)?;
    let _ = fs::remove_file(dir.join(READY));
    let zip_path = dir.join(ENGINE.name);
    download(&ENGINE, &zip_path, progress, cancel)?;
    let unpacked = (|| {
        let mut zip = Zip::open(fs::File::open(&zip_path).map_err(io)?)?;
        let names: Vec<String> = zip.names().filter(|n| engine_wants(n)).map(String::from).collect();
        if !names.iter().any(|n| n == "llama-server.exe") {
            return Err("the engine zip has no llama-server.exe".to_string());
        }
        for n in names {
            let bytes = zip.read(&n)?;
            fs::write(dir.join(&n), bytes).map_err(io)?;
        }
        Ok(())
    })();
    let _ = fs::remove_file(&zip_path);
    unpacked?;
    fs::write(dir.join(READY), ENGINE.sha256).map_err(io)
}

/// Remove a folder of plain files (the engine's), without touching anything below it.
fn remove_dir(dir: &Path) -> std::io::Result<()> {
    for e in fs::read_dir(dir)?.flatten() {
        if e.file_type().is_ok_and(|t| t.is_file()) {
            let _ = fs::remove_file(e.path());
        }
    }
    fs::remove_dir(dir)
}

/// How the server is started.
pub struct Launch {
    pub port: u16,
    /// A fresh key for this run: other programs on the computer can't use the server.
    pub key: String,
    pub threads: usize,
    /// Tokens of conversation the server keeps room for.
    pub context: u32,
}

impl Launch {
    pub fn new() -> Self {
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
        Launch {
            port: free_port().unwrap_or(18_731),
            key: random_key(),
            // writing is limited by memory speed: past 4 threads it barely helps, and the rest stay free for the user
            threads: (threads / 2).clamp(1, 4),
            context: 4096,
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    /// The command line for `server` running `model`.
    pub fn command(&self, server: &Path, model: &Path) -> Command {
        let mut c = Command::new(server);
        c.arg("--model")
            .arg(model)
            .args(["--host", "127.0.0.1", "--port", &self.port.to_string()])
            .args(["--api-key", &self.key])
            .args(["--ctx-size", &self.context.to_string()])
            .args(["--threads", &self.threads.to_string()])
            // one conversation at a time, no thinking out loud first, no web page, no extra prompt cache in RAM
            .args(["--parallel", "1", "--reasoning", "off", "--no-webui", "--cache-ram", "0", "--no-warmup"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(dir) = server.parent() {
            c.current_dir(dir);
        }
        c
    }
}

impl Default for Launch {
    fn default() -> Self {
        Self::new()
    }
}

/// What `wait_ready` says when Windows couldn't load the engine because the Microsoft Visual C++ runtime it is built
/// with is missing (most computers have it; a fresh Windows may not).
pub const NEEDS_VC_RUNTIME: &str = "needs-vc-runtime";

/// Where Microsoft offers that runtime.
pub const VC_RUNTIME_URL: &str = "https://aka.ms/vs/17/release/vc_redist.x64.exe";

/// Wait until the server has loaded the model and answers. Gives up when it exits or after `limit`.
pub fn wait_ready(port: u16, child: &mut Child, limit: Duration) -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .http_status_as_error(false)
        .build()
        .into();
    let url = format!("http://127.0.0.1:{port}/health");
    let start = Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            // STATUS_DLL_NOT_FOUND: the only DLLs it needs from outside its folder are Windows' own and the runtime
            if status.code().map(|c| c as u32) == Some(0xC000_0135) {
                return Err(NEEDS_VC_RUNTIME.into());
            }
            return Err(format!("the AI engine stopped ({status})"));
        }
        if agent.get(&url).call().is_ok_and(|r| r.status() == 200) {
            return Ok(());
        }
        if start.elapsed() > limit {
            return Err("the AI engine took too long to start".into());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn free_port() -> Option<u16> {
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).ok()?;
    l.local_addr().ok().map(|a| a.port())
}

fn random_key() -> String {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 24];
    if ring::rand::SystemRandom::new().fill(&mut b).is_err() {
        // never seen; still unguessable enough for a server that only listens on this computer
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        b[..16].copy_from_slice(&t.to_le_bytes());
    }
    jaimi_fetch::hex(&b)
}

/// What a small model writes that Jaimi doesn't want to show: emoji (and the joiners that build them), and, when
/// the user didn't write any, Chinese or Japanese characters that slip into Thai or English answers.
pub fn clean(answer: &str, question: &str) -> String {
    let cjk = |c: char| matches!(c as u32, 0x3000..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xFF01..=0xFF60);
    let asked_cjk = question.chars().any(cjk);
    let mut out = String::with_capacity(answer.len());
    for c in answer.chars() {
        let emoji =
            matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x200D | 0x20E3);
        if emoji {
            continue;
        }
        if cjk(c) && !asked_cjk {
            // the Chinese full stop and comma are the usual ones; keep the sentence readable
            match c {
                '。' => out.push('.'),
                '，' | '、' => out.push(','),
                '！' => out.push('!'),
                '？' => out.push('?'),
                _ => {}
            }
            continue;
        }
        out.push(c);
    }
    // what the removals left behind: spaces before punctuation, doubled spaces, empty lines at the ends
    let mut tidy = out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
    for l in &mut tidy {
        for p in [".", ",", "!", "?"] {
            *l = l.replace(&format!(" {p}"), p);
        }
    }
    tidy.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_pinned() {
        for m in MODELS {
            assert!(m.file.url.starts_with("https://huggingface.co/"), "{}", m.file.url);
            assert!(m.file.url.ends_with(m.file.name), "{}", m.file.url);
            assert!(!m.file.url.contains(' '), "{}", m.file.url);
            assert_eq!(m.file.sha256.len(), 64, "{}", m.id);
        }
        assert!(ENGINE.url.ends_with(ENGINE.name));
        assert_eq!(model("nope").id, MODELS[0].id);
        assert_eq!(model("qwen3.5-0.8b").file.size, 532_517_120);
    }

    #[test]
    fn the_engine_files_the_server_needs() {
        for n in ["llama-server.exe", "llama.dll", "ggml-base.dll", "ggml-cpu-haswell.dll", "ggml-cpu-x64.dll"] {
            assert!(engine_wants(n), "{n}");
        }
        for n in ["llama-cli.exe", "llama-bench.exe", "ggml-rpc.dll", "llama-tts.exe", "ggml-cpu-x64.pdb"] {
            assert!(!engine_wants(n), "{n}");
        }
    }

    #[test]
    fn the_server_listens_only_here_with_its_own_key() {
        let l = Launch::new();
        assert_eq!(l.key.len(), 48);
        assert_ne!(l.key, Launch::new().key);
        assert!((1..=4).contains(&l.threads));
        let c = l.command(Path::new("/opt/llama/llama-server"), Path::new("/m/a.gguf"));
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].clone());
        assert_eq!(after("--host").as_deref(), Some("127.0.0.1"));
        assert_eq!(after("--api-key"), Some(l.key.clone()));
        assert_eq!(after("--model").as_deref(), Some("/m/a.gguf"));
        assert_eq!(after("--reasoning").as_deref(), Some("off"));
        assert!(args.iter().any(|a| a == "--no-webui"));
        assert_eq!(l.base_url(), format!("http://127.0.0.1:{}/v1", l.port));
    }

    #[test]
    fn nothing_installed_in_an_empty_folder() {
        let p = Place { root: std::env::temp_dir().join(format!("jaimi-ai-test-{}", std::process::id())) };
        let m = &MODELS[2];
        assert!(!p.has_model(m));
        let engine = if cfg!(windows) { ENGINE.size } else { 0 };
        assert_eq!(p.download_size(m), engine + m.file.size);
        fs::create_dir_all(p.root.join("models")).unwrap();
        fs::write(p.model_path(m), b"x").unwrap();
        assert!(p.has_model(m));
        assert_eq!(p.download_size(m), engine);
        p.remove(m);
        assert!(!p.root.exists());
    }

    #[test]
    fn emoji_and_stray_chinese_go() {
        assert_eq!(clean("ได้เลย! 😊 ไปกัน🍳", "หิว"), "ได้เลย! ไปกัน");
        assert_eq!(clean("กินข้าวแล้วนอนเลย睡不着。", "นอนไม่หลับ"), "กินข้าวแล้วนอนเลย.");
        assert_eq!(clean("Sure ✨ !", "hi"), "Sure!");
        assert_eq!(clean("❤️ love", "hi"), "love");
        // asked about Chinese: keep it
        assert_eq!(clean("你好 means hello", "你好 แปลว่าอะไร"), "你好 means hello");
        assert_eq!(clean("บรรทัดแรก\n\nบรรทัดสอง 🌙", "x"), "บรรทัดแรก\n\nบรรทัดสอง");
    }
}

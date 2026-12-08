//! Linux and others, for development: winit draws the windows; services are minimal.

use super::{Hotkey, Kind, MenuItem, Rect};
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub fn init() -> Result<(), Box<dyn std::error::Error>> {
    // winit's Wayland backend can't place windows; XWayland can
    // SAFETY: called first thing in main, before any other thread exists
    unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    slint::BackendSelector::new().backend_name("winit".into()).select()?;
    Ok(())
}

pub fn next_window(_: Kind) {}
pub fn single_instance() -> bool {
    true
}
pub fn start_services(_tip: &str) -> Vec<(Hotkey, bool)> {
    Hotkey::ALL.iter().map(|h| (*h, false)).collect()
}

/// Screen size from JAIMI_SCREEN ("1920x1080"), default 1920x1080.
pub fn work_area(_near: (i32, i32)) -> Rect {
    let (w, h) = std::env::var("JAIMI_SCREEN")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1920, 1080));
    Rect { left: 0, top: 0, right: w, bottom: h - 40 }
}

pub fn scale_at(_: (i32, i32)) -> f32 {
    1.0
}
pub fn cursor() -> Option<(i32, i32)> {
    None
}
pub fn raise(_: &slint::Window) {}
pub fn set_frame_rate(_: u32) {}
pub fn prefers_dark() -> bool {
    std::env::var("JAIMI_LIGHT").is_err()
}
pub fn capture(_: Rect) -> Option<Vec<u8>> {
    None
}
pub fn focus(_: &slint::Window) {}

/// Nothing covers a window here.
pub fn is_covered(_: &slint::Window) -> bool {
    false
}
pub fn menu(_items: &[MenuItem]) -> Option<u32> {
    None
}
pub fn copy_selection(done: impl FnOnce(Option<String>) + 'static) {
    done(None)
}
pub fn clipboard_text() -> Option<String> {
    None
}
pub fn set_clipboard_text(_: &str) {}
pub fn busy() -> bool {
    false
}
pub fn chime() {}

pub fn media_key(_: jaimi_core::Media) -> bool {
    false
}
/// Development: `JAIMI_FAKE_SONG="title|artist|app"` pretends that plays, to see the music UI on Linux.
pub fn watch_music(on: bool) {
    let Ok(fake) = std::env::var("JAIMI_FAKE_SONG") else { return };
    let mut f = fake.split('|').map(str::to_string);
    let now = super::NowPlaying {
        title: f.next().unwrap_or_default(),
        artist: f.next().unwrap_or_default(),
        app: f.next().unwrap_or_default(),
        playing: true,
        cover: None,
    };
    let ev = super::OsEvent::Music(on.then_some(now));
    slint::Timer::single_shot(std::time::Duration::from_millis(300), move || super::emit(ev));
}
pub fn music_press(_: jaimi_core::Media) -> bool {
    false
}

/// Development: a pretend volume, so the music ring's wheel can be tried on Linux.
pub fn music_volume(by: f32) -> bool {
    use std::sync::atomic::{AtomicU32, Ordering};
    static LEVEL: AtomicU32 = AtomicU32::new(50);
    let now = (LEVEL.load(Ordering::Relaxed) as f32 + by * 100.0).clamp(0.0, 100.0);
    LEVEL.store(now as u32, Ordering::Relaxed);
    let _ = slint::invoke_from_event_loop(move || super::emit(super::OsEvent::Volume(now as u8)));
    true
}
pub fn play_wav(_: &'static [u8]) {}
pub fn paste_text(_: &str) {}

pub fn open(path: &str) {
    let _ = Command::new("xdg-open").arg(path).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

pub fn autostart() -> bool {
    false
}
pub fn set_autostart(_: bool) {}

pub fn secret(name: &str) -> Option<String> {
    let var = match name {
        "claude" => "ANTHROPIC_API_KEY",
        _ => "OPENAI_API_KEY",
    };
    std::env::var(var).ok().filter(|k| !k.is_empty())
}
pub fn set_secret(_: &str, _: &str) -> bool {
    false
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("jaimi")
}

/// Big files that can be downloaded again (voice packs).
pub fn local_data_dir() -> PathBuf {
    data_dir()
}

pub fn local_offset() -> i32 {
    // SAFETY: plain libc calls on stack values
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm.tm_gmtoff as i32
    }
}

/// No sound here: keeps the time the sound would take, so speaking ends when it would have (development only).
pub struct SoundOut {
    rate: u32,
    until: std::time::Instant,
}

impl SoundOut {
    pub fn open(rate: u32) -> Result<SoundOut, String> {
        Ok(SoundOut { rate, until: std::time::Instant::now() })
    }
    pub fn play(&mut self, samples: &[f32]) {
        let start = self.until.max(std::time::Instant::now());
        self.until = start + std::time::Duration::from_secs_f64(samples.len() as f64 / f64::from(self.rate));
    }
    pub fn busy(&mut self) -> bool {
        std::time::Instant::now() < self.until
    }
    pub fn stop(&mut self) {
        self.until = std::time::Instant::now();
    }
}

pub fn shutdown() {}

/// Programs Jaimi starts: nothing to hide or tie here (development only).
pub fn quiet_child(_: &mut std::process::Command) {}
pub fn tie_to_app(_: &std::process::Child) {}

pub fn fatal(msg: &str) {
    eprintln!("{msg}");
}

/// No microphone here. `JAIMI_FAKE_MIC=clip.wav` (mono 16 kHz) plays a recording as if someone spoke into one, in
/// real time, with a little quiet before and after: for working on voice typing away from Windows.
pub struct Mic {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Mic {
    pub fn start(mut on_sound: impl FnMut(&[f32]) -> bool + Send + 'static) -> Result<Mic, String> {
        use std::sync::atomic::Ordering;
        let path = std::env::var_os("JAIMI_FAKE_MIC").ok_or("no microphone")?;
        let clip = jaimi_voice::read_wav(std::path::Path::new(&path))?;
        let quiet = vec![0.0f32; 8_000];
        let sound: Vec<f32> = quiet.iter().chain(&clip).chain(&quiet).chain(&quiet).chain(&quiet).copied().collect();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            for chunk in sound.chunks(1_600) {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if flag.load(Ordering::Relaxed) || !on_sound(chunk) {
                    break;
                }
            }
        });
        Ok(Mic { stop, thread: Some(thread) })
    }

    pub fn stop(mut self) {
        self.close();
    }

    fn close(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.close();
    }
}

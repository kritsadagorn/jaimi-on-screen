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
pub fn play_wav(_: &'static [u8]) {}
pub fn paste_text(_: &str) {}

pub fn open(path: &str) {
    let _ = Command::new("xdg-open").arg(path).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
pub fn open_voice_settings() {}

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

pub fn local_offset() -> i32 {
    // SAFETY: plain libc calls on stack values
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm.tm_gmtoff as i32
    }
}

/// (Thai voice, English voice)
pub fn voices() -> (bool, bool) {
    let ok = Command::new("espeak-ng").arg("--version").stdout(Stdio::null()).status().is_ok();
    (ok, ok)
}

/// Returns false when there's no voice for this text.
pub fn speak(text: &str, id: u64) -> bool {
    let voice = if super::has_thai(text) { "th" } else { "en" };
    let child = Command::new("espeak-ng").args(["-v", voice, text]).stdout(Stdio::null()).spawn();
    match child {
        Ok(mut c) => {
            std::thread::spawn(move || {
                let _ = c.wait();
                let _ = slint::invoke_from_event_loop(move || super::emit(super::OsEvent::SpeechDone(id)));
            });
            true
        }
        Err(_) => false,
    }
}
pub fn stop_speaking() {
    let _ = Command::new("pkill").arg("espeak-ng").status();
}

pub fn shutdown() {}

pub fn fatal(msg: &str) {
    eprintln!("{msg}");
}

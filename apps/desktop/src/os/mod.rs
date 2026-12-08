//! Everything that talks to the operating system. Windows is the real target; other systems get just enough
//! to develop the UI (winit draws the windows, most services are no-ops).

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use other::*;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Which of Jaimi's windows the next Slint component creates. Decides focus behavior and scaling on Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Jaimi and its dial. Never takes focus, always scale 1 (the app sizes it in physical pixels for crisp pixel
    /// art).
    Stage,
    /// Never takes focus.
    Bubble,
    /// Takes keyboard focus; drops "always on top" while another app is active.
    Panel,
}

/// How to read aloud with Jaimi's voices: the chosen ones (empty = the first in that language), the speed and the
/// pitch (1 = the voice's own).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpeechPrefs {
    pub thai: String,
    pub english: String,
    pub rate: f64,
    pub pitch: f64,
}

/// Physical screen rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

// the development stub (not Windows) never produces most of these
/// Things the OS tells the app, delivered on the UI thread outside any other callback.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum OsEvent {
    Hotkey(Hotkey),
    TrayClick,
    TrayMenu,
    /// Another copy of Jaimi was started; this one should show itself.
    Summoned,
    /// A panel window lost focus.
    Deactivated(Kind),
    SpeechDone(u64),
    /// The song playing in some app changed, or stopped (None: nothing that says what it plays).
    Music(Option<NowPlaying>),
    /// The computer's volume after the music ring changed it, in percent (0 when muted).
    Volume(u8),
    /// Windows is signing out or shutting down: save now, there's no later.
    Quit,
}

/// Side of the square cover picture in `NowPlaying` (px).
pub const COVER: u32 = 64;

/// What an app (Spotify, a browser tab, ...) says it is playing.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct NowPlaying {
    pub title: String,
    /// may be empty (a video with no channel name)
    pub artist: String,
    /// the app, as people call it: "Spotify", "Chrome"
    pub app: String,
    /// playing (not paused or stopped)
    pub playing: bool,
    /// the cover, `COVER` x `COVER` RGBA, when the app gives one
    pub cover: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hotkey {
    /// Ctrl+Alt+J: open the panel to ask
    Ask,
    /// Ctrl+Alt+D: look up the selected word
    Lookup,
    /// Ctrl+Alt+S: read the selected text aloud (again: stop)
    Speak,
    /// Ctrl+Alt+K: the selected text was typed with the wrong keyboard layout (Thai / English): type it again
    Fix,
    /// Ctrl+Alt+Space: voice typing (again: stop listening)
    Talk,
}

impl Hotkey {
    pub const ALL: [Hotkey; 5] = [Hotkey::Ask, Hotkey::Lookup, Hotkey::Speak, Hotkey::Fix, Hotkey::Talk];
    pub fn label(self) -> &'static str {
        match self {
            Hotkey::Ask => "Ctrl+Alt+J",
            Hotkey::Lookup => "Ctrl+Alt+D",
            Hotkey::Speak => "Ctrl+Alt+S",
            Hotkey::Fix => "Ctrl+Alt+K",
            Hotkey::Talk => "Ctrl+Alt+Space",
        }
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn key(self) -> u8 {
        match self {
            Hotkey::Ask => b'J',
            Hotkey::Lookup => b'D',
            Hotkey::Speak => b'S',
            Hotkey::Fix => b'K',
            // the virtual-key code of the space bar
            Hotkey::Talk => b' ',
        }
    }
}

/// A native menu entry.
#[cfg_attr(not(windows), allow(dead_code))]
pub enum MenuItem {
    Item { id: u32, text: String, checked: bool },
    Sub { text: String, items: Vec<MenuItem> },
    Separator,
}

impl MenuItem {
    pub fn item(id: u32, text: impl Into<String>) -> Self {
        MenuItem::Item { id, text: text.into(), checked: false }
    }
    pub fn check(id: u32, text: impl Into<String>, checked: bool) -> Self {
        MenuItem::Item { id, text: text.into(), checked }
    }
}

type Handler = Rc<dyn Fn(OsEvent)>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

pub fn on_event(f: impl Fn(OsEvent) + 'static) {
    HANDLER.with(|h| *h.borrow_mut() = Some(Rc::new(f)));
}

/// Hand an event to the app on the next turn of the event loop, never from inside a window procedure.
pub(crate) fn emit(ev: OsEvent) {
    if let Some(h) = HANDLER.with(|h| h.borrow().clone()) {
        slint::Timer::single_shot(Duration::ZERO, move || h(ev));
    }
}

/// Hand an event to the app right now (only from plain message handlers, never inside a Slint callback).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn emit_now(ev: OsEvent) {
    if let Some(h) = HANDLER.with(|h| h.borrow().clone()) {
        h(ev);
    }
}

/// 64 random bits from the operating system's secure generator (passwords and UUIDs are made from these).
pub fn random_u64() -> u64 {
    let mut b = [0u8; 8];
    if getrandom::getrandom(&mut b).is_err() {
        // never expected; still better than a fixed value
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        return (t as u64) ^ (t >> 64) as u64 ^ u64::from(std::process::id()).rotate_left(32);
    }
    u64::from_le_bytes(b)
}

/// Thai letters present?
pub fn has_thai(s: &str) -> bool {
    s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

//! Voice typing: speak instead of typing. The microphone opens only while Jaimi is listening (the button in the
//! speech bubble, the dial's microphone, Ctrl+Alt+Space), stops by itself after a pause, and what was said is
//! written into the box by jaimi-voice, on this computer, to check and send. The sound lives in memory until then
//! and is never kept or sent anywhere.
//!
//! The speech model is a one-time download (the Thai voice pack, about 133 MB, into the local app data folder). It
//! is loaded when the microphone opens and let go after a few minutes without use, since it holds some 0.4 GB.

use super::*;
use jaimi_voice::{Heard, Listen, Recognizer, THAI};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The speech model is let go after this long without voice typing.
const VOICE_IDLE: Duration = Duration::from_secs(3 * 60);

/// Loaded once, shared with the worker threads that transcribe; `None` when unloaded.
static RECOGNIZER: Mutex<Option<Arc<Recognizer>>> = Mutex::new(None);

/// What the microphone heard, filled on its thread.
#[derive(Default)]
struct Captured {
    samples: Vec<f32>,
    listen: Listen,
}

#[derive(Default)]
pub(super) struct Voice {
    mic: Option<os::Mic>,
    captured: Option<Arc<Mutex<Captured>>>,
    /// set while the voice pack downloads: setting it cancels
    installing: Option<Arc<AtomicBool>>,
    /// download progress, 0 to 100
    percent: u32,
    /// counts microphone sessions, so word from one that has ended can't stop the next
    session: u32,
}

/// Where voice packs live: local (not roaming) app data, since they're big and can always be downloaded again.
fn pack_dir() -> PathBuf {
    os::local_data_dir().join("voice").join(THAI.id)
}

/// The loaded model, loading it first if needed (on the calling thread: never the UI's).
fn recognizer() -> Result<Arc<Recognizer>, String> {
    let mut r = RECOGNIZER.lock().map_err(|_| "voice typing stopped working")?;
    if let Some(m) = r.as_ref() {
        return Ok(m.clone());
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4);
    jaimi_voice::set_threads(threads);
    let m = Arc::new(Recognizer::load(&pack_dir())?);
    *r = Some(m.clone());
    Ok(m)
}

impl App {
    pub(super) fn voice_ready(&self) -> bool {
        THAI.installed(&pack_dir())
    }

    /// The microphone button, the dial's microphone, or Ctrl+Alt+Space: start listening, or stop and write it down.
    pub(super) fn toggle_voice(&self) {
        if self.flags.listening.get() {
            self.finish_listening(false);
        } else {
            self.start_listening();
        }
    }

    fn start_listening(&self) {
        if self.flags.transcribing.get() {
            return;
        }
        if !self.flags.panel_open.get() {
            self.open_panel(0);
        }
        if !self.voice_ready() {
            self.offer_voice_pack();
            return;
        }
        // load the model while the user speaks, so it's ready when they stop
        std::thread::spawn(|| {
            let _ = recognizer();
        });
        let captured = Arc::new(Mutex::new(Captured::default()));
        let shared = captured.clone();
        let session = {
            let mut v = self.voice.borrow_mut();
            v.session = v.session.wrapping_add(1);
            v.session
        };
        let mic = os::Mic::start(move |chunk| {
            let (heard, level) = {
                let Ok(mut c) = shared.lock() else { return false };
                c.samples.extend_from_slice(chunk);
                let heard = c.listen.push(chunk);
                (heard, c.listen.level())
            };
            let _ = slint::invoke_from_event_loop(move || with_app(|a| a.voice_heard(session, heard, level)));
            !matches!(heard, Heard::Done | Heard::Nothing)
        });
        match mic {
            Ok(mic) => {
                let mut v = self.voice.borrow_mut();
                v.mic = Some(mic);
                v.captured = Some(captured);
                drop(v);
                self.voice_timer.stop();
                self.flags.listening.set(true);
                self.learn("voice");
                self.show_voice_state();
            }
            Err(_) => self.reply(tr!("I can't open a microphone. Is one plugged in and turned on?")),
        }
    }

    /// The microphone's latest tenth of a second, on the UI thread.
    fn voice_heard(&self, session: u32, heard: Heard, level: f32) {
        if !self.flags.listening.get() || self.voice.borrow().session != session {
            return;
        }
        if let Some(p) = self.panel.get() {
            p.set_mic_level(level);
            p.set_heard_speech(heard == Heard::Speaking);
        }
        match heard {
            Heard::Done => self.finish_listening(false),
            Heard::Nothing => self.finish_listening(true),
            _ => {}
        }
    }

    /// Close the microphone and write down what was said (`nothing`: the pause detection heard no speech at all).
    fn finish_listening(&self, nothing: bool) {
        let (mic, captured) = {
            let mut v = self.voice.borrow_mut();
            (v.mic.take(), v.captured.take())
        };
        if let Some(m) = mic {
            m.stop();
        }
        self.flags.listening.set(false);
        let Some(captured) = captured else {
            self.show_voice_state();
            return;
        };
        let Captured { samples, listen } = std::mem::take(&mut *captured.lock().unwrap_or_else(|e| e.into_inner()));
        let silent = samples.iter().all(|s| s.abs() < 1e-6);
        // stopped by hand before the pause detection heard speech: try all of it, unless it was plain quiet
        let range = listen.speech(samples.len()).or_else(|| (!nothing && !silent).then_some(0..samples.len()));
        let Some(range) = range else {
            self.show_voice_state();
            if silent {
                self.say(ChatLine {
                    body: tr!("The microphone gave me only silence. Check that Windows lets apps use it.").into(),
                    link: "mic-privacy".into(),
                    link_label: tr!("Microphone settings").into(),
                    ..Default::default()
                });
            } else {
                self.reply(tr!("I didn't hear anything. Press the microphone and speak."));
            }
            self.voice_unload_later();
            return;
        };
        self.flags.transcribing.set(true);
        self.show_voice_state();
        std::thread::spawn(move || {
            let text = recognizer().and_then(|r| r.transcribe(&samples[range]));
            let _ = slint::invoke_from_event_loop(move || with_app(|a| a.voice_text(text)));
        });
    }

    /// Stop listening and throw away what was heard (the bubble closed).
    pub(super) fn cancel_listening(&self) {
        let mic = {
            let mut v = self.voice.borrow_mut();
            v.captured = None;
            v.mic.take()
        };
        if let Some(m) = mic {
            m.stop();
            self.flags.listening.set(false);
            self.show_voice_state();
            self.voice_unload_later();
        }
    }

    fn voice_text(&self, text: Result<String, String>) {
        self.flags.transcribing.set(false);
        self.show_voice_state();
        self.voice_unload_later();
        match text {
            Ok(t) if !t.is_empty() => {
                let Some(p) = self.panel.get() else { return };
                let draft = p.get_draft();
                let draft = if draft.trim().is_empty() { t } else { format!("{} {t}", draft.trim_end()) };
                p.set_draft(draft.into());
                if self.flags.panel_open.get() {
                    p.invoke_focus_ask();
                }
            }
            Ok(_) => self.reply(tr!("I couldn't make out any words. Try again a little closer to the microphone.")),
            Err(e) => self.reply(tr!("Voice typing didn't work: {}", e)),
        }
    }

    /// Let the speech model go after a while without voice typing.
    fn voice_unload_later(&self) {
        self.voice_timer.start(TimerMode::SingleShot, VOICE_IDLE, || {
            std::thread::spawn(|| {
                if let Ok(mut r) = RECOGNIZER.lock() {
                    *r = None;
                }
            });
        });
    }

    /// The bubble's microphone button, its hint, and Jaimi's pose, from what voice typing is doing.
    fn show_voice_state(&self) {
        if let Some(p) = self.panel.get() {
            p.set_listening(self.flags.listening.get());
            p.set_transcribing(self.flags.transcribing.get());
            if !self.flags.listening.get() {
                p.set_mic_level(0.0);
                p.set_heard_speech(false);
            }
            p.set_voice_hint(self.voice_hint().into());
        }
        self.refresh_state();
    }

    fn voice_hint(&self) -> String {
        let v = self.voice.borrow();
        if v.installing.is_some() { tr!("Getting voice typing ready, {}%", v.percent) } else { String::new() }
    }

    /// Voice typing needs its pack first: say so in the bubble, with the button to get it.
    fn offer_voice_pack(&self) {
        if self.voice.borrow().installing.is_some() {
            self.reply(tr!(
                "Voice typing is still downloading ({}%). I'll say when it's ready.",
                self.voice.borrow().percent
            ));
            return;
        }
        self.say(ChatLine {
            body: tr!(
                "To speak instead of typing, I need a Thai speech model once: {} MB. It runs on this computer; nothing you say leaves it.",
                THAI.download_size() / 1_000_000
            )
            .into(),
            link: "voice-download".into(),
            link_label: tr!("Download").into(),
            ..Default::default()
        });
    }

    /// Download and prepare the voice pack, in the background.
    pub(super) fn install_voice(&self) {
        if self.voice.borrow().installing.is_some() || self.voice_ready() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut v = self.voice.borrow_mut();
            v.installing = Some(cancel.clone());
            v.percent = 0;
        }
        self.reply(tr!("Downloading the Thai speech model. I'll say when voice typing is ready."));
        self.show_voice_state();
        self.fill_voice_settings();
        std::thread::spawn(move || {
            let mut last = 0;
            let r = THAI.install(
                &pack_dir(),
                &mut |done, total| {
                    let pct = (done * 100 / total.max(1)) as u32;
                    if pct != last {
                        last = pct;
                        let _ = slint::invoke_from_event_loop(move || with_app(|a| a.voice_progress(pct)));
                    }
                },
                &cancel,
            );
            let cancelled = cancel.load(Ordering::Relaxed);
            let _ = slint::invoke_from_event_loop(move || with_app(|a| a.voice_installed(r, cancelled)));
        });
    }

    fn voice_progress(&self, percent: u32) {
        self.voice.borrow_mut().percent = percent;
        self.show_voice_state();
        self.fill_voice_settings();
    }

    fn voice_installed(&self, r: Result<(), String>, cancelled: bool) {
        self.voice.borrow_mut().installing = None;
        self.show_voice_state();
        self.fill_voice_settings();
        match r {
            Ok(()) => {
                self.reply(tr!("Voice typing is ready. Press the microphone, speak, and I'll write it down."));
                self.player.borrow_mut().once("happy");
                if !self.flags.panel_open.get() {
                    self.show_bubble("", tr!("Voice typing is ready"), "", &[], BubbleFor::Info);
                }
            }
            Err(_) if cancelled => {}
            Err(e) => self.reply(tr!("The speech model didn't finish downloading: {}", e)),
        }
    }

    /// The settings page's voice typing buttons: "download", "cancel", "remove".
    pub(super) fn voice_pack(&self, what: &str) {
        match what {
            "download" => self.install_voice(),
            "cancel" => {
                if let Some(c) = &self.voice.borrow().installing {
                    c.store(true, Ordering::Relaxed);
                }
            }
            "remove" => {
                self.cancel_listening();
                if let Ok(mut r) = RECOGNIZER.lock() {
                    *r = None;
                }
                THAI.remove(&pack_dir());
                self.fill_voice_settings();
            }
            _ => {}
        }
    }

    pub(super) fn fill_voice_settings(&self) {
        let Some(p) = self.panel.get() else { return };
        let (state, text) = if self.voice.borrow().installing.is_some() {
            (1, tr!("Downloading the Thai speech model, {}%", self.voice.borrow().percent))
        } else if self.voice_ready() {
            (
                2,
                tr!("Thai is ready. Speech is turned into text on this computer; nothing you say is kept or sent.")
                    .to_string(),
            )
        } else {
            (
                0,
                tr!(
                    "Speak instead of typing (Thai for now). Needs a one-time download of {} MB; then it works offline.",
                    THAI.download_size() / 1_000_000
                ),
            )
        };
        p.set_typing_state(state);
        p.set_typing_status(text.into());
    }
}

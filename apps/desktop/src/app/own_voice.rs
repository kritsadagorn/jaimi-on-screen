//! Jaimi's own voices (jaimi-speak): a cute Thai voice and ten English ones, made on this computer, for reading
//! aloud without the voices Windows has. A one-time download (about 57 MB, into the local app data folder).
//!
//! A worker thread owns the voices and the speakers: it makes the sound a few sentences at a time and plays each
//! piece as soon as it's ready. The voices are loaded when first needed and let go after a few minutes of quiet,
//! since together they hold some 200 MB.

use super::*;
use jaimi_speak::{ENGLISH_VOICES, Speaker, Style, pack};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

/// The voices are let go after this long without speaking.
const IDLE: Duration = Duration::from_secs(4 * 60);
/// How the settings name these voices: `own:thai`, `own:<english voice>`.
const PREFIX: &str = "own:";

/// What the worker should be saying: the speech id, 0 for nothing. Changing it stops what's playing.
static WANTED: AtomicU64 = AtomicU64::new(0);
static TX: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();

enum Msg {
    Say(Job),
    /// Let go of the voices now (they're about to be deleted); answers when done.
    Unload(Sender<()>),
}

struct Job {
    text: String,
    style: Style,
    id: u64,
}

#[derive(Default)]
pub(super) struct OwnVoice {
    /// set while the pack downloads: setting it cancels
    installing: Option<Arc<AtomicBool>>,
    /// download progress, 0 to 100
    percent: u32,
}

/// What the pack weighs, in MB.
pub(crate) fn download_mb() -> u64 {
    pack::download_size() / 1_000_000
}

/// Where the pack lives: local (not roaming) app data, since it's big and can always be downloaded again.
fn dir() -> PathBuf {
    os::local_data_dir().join("speak")
}

pub(super) fn ready() -> bool {
    pack::installed(&dir())
}

/// A voice in the settings' lists: its id and its label.
pub(crate) type Listed = (String, String);

/// The voices for the settings' lists, Thai and English.
pub(crate) fn voices() -> (Vec<Listed>, Vec<Listed>) {
    let mine = |name: &str| format!("{name} ({})", tr!("Jaimi's own"));
    let thai = vec![(format!("{PREFIX}thai"), mine("Paradee"))];
    let english = ENGLISH_VOICES
        .iter()
        .map(|(key, name, female)| {
            let who = if *female { tr!("female") } else { tr!("male") };
            (format!("{PREFIX}{key}"), mine(&format!("{name}, {who}")))
        })
        .collect();
    (thai, english)
}

/// Start saying `text`; `SpeechDone(id)` follows when it ends, or `own_voice_failed` if the voices can't run.
pub(super) fn speak(text: &str, prefs: &os::SpeechPrefs, id: u64) {
    let english_voice = prefs.english.strip_prefix(PREFIX).unwrap_or_default();
    let style = Style {
        english_voice: if english_voice.is_empty() { ENGLISH_VOICES[0].0.into() } else { english_voice.into() },
        speed: prefs.rate.clamp(0.5, 2.0) as f32,
        // the settings' tones (1, 1.15, 1.3) are for Windows' pitch control; made higher by resampling, these
        // voices sound right with about half as much
        pitch: (1.0 + (prefs.pitch.clamp(1.0, 1.5) - 1.0) * 0.55) as f32,
    };
    WANTED.store(id, Ordering::SeqCst);
    send(Msg::Say(Job { text: text.into(), style, id }));
}

fn send(msg: Msg) {
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("jaimi-own-voice".into()).spawn(move || worker(rx)).expect("voice thread");
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap().send(msg);
}

pub(super) fn stop() {
    WANTED.store(0, Ordering::SeqCst);
}

/// Stop and let go of the voices, waiting (a little) until they're unloaded.
fn unload() {
    stop();
    if TX.get().is_some() {
        let (tx, rx) = channel();
        send(Msg::Unload(tx));
        let _ = rx.recv_timeout(Duration::from_secs(3));
    }
}

fn worker(rx: Receiver<Msg>) {
    let mut speaker: Option<Speaker> = None;
    let mut out: Option<os::SoundOut> = None;
    loop {
        let job = match rx.recv_timeout(IDLE) {
            Ok(Msg::Say(job)) => job,
            Ok(Msg::Unload(done)) => {
                speaker = None;
                out = None;
                let _ = done.send(());
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {
                speaker = None;
                out = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if WANTED.load(Ordering::SeqCst) != job.id {
            continue;
        }
        let r = say(&job, &mut speaker, &mut out);
        if r.is_err() {
            speaker = None;
        }
        let id = job.id;
        let _ = slint::invoke_from_event_loop(move || match r {
            Ok(()) => os::emit(os::OsEvent::SpeechDone(id)),
            Err(e) => with_app(|a| a.own_voice_failed(id, e)),
        });
    }
}

/// Make and play `job` a piece at a time, until it's done or something else is wanted.
fn say(job: &Job, speaker: &mut Option<Speaker>, out: &mut Option<os::SoundOut>) -> Result<(), String> {
    let still = || WANTED.load(Ordering::SeqCst) == job.id;
    if speaker.is_none() {
        *speaker = Some(Speaker::new(&dir())?);
    }
    let sp = speaker.as_mut().expect("just made");
    // Thai in the Thai voice, English it can't say in the English one
    let chunks = sp.chunks_mixed(&job.text)?;
    if out.is_none() {
        *out = Some(os::SoundOut::open(jaimi_speak::audio::RATE)?);
    }
    let o = out.as_mut().expect("just opened");
    for c in &chunks {
        if !still() {
            break;
        }
        let wave = sp.render(c, &job.style)?;
        o.play(&wave);
    }
    while still() && o.busy() {
        std::thread::sleep(Duration::from_millis(40));
    }
    o.stop();
    Ok(())
}

impl App {
    /// Jaimi can read aloud: its voices are on the computer and haven't failed since it started.
    pub(super) fn can_speak(&self) -> bool {
        self.own_voice_error.borrow().is_empty() && ready()
    }

    /// The voices couldn't run (a broken download, a missing Windows part): say why. Reading aloud stays off until
    /// the voices are downloaded again or Jaimi restarts.
    fn own_voice_failed(&self, id: u64, e: String) {
        if self.flags.speaking.get() != id {
            return;
        }
        self.flags.speaking.set(0);
        self.refresh_state();
        *self.own_voice_error.borrow_mut() = e.clone();
        // Windows can't load the library when one of the files it needs is missing (error 126): with ONNX
        // Runtime, that's the Visual C++ runtime
        let why = if e.contains("os error 126") {
            tr!("Jaimi's own voice needs the Microsoft Visual C++ runtime: {}", jaimi_llm::local::VC_RUNTIME_URL)
        } else {
            tr!("Jaimi's own voice didn't start: {}", e)
        };
        self.show_bubble("", &why, "", &[], BubbleFor::Info);
    }

    fn own_voice_hint(&self) -> String {
        let v = self.own_voice.borrow();
        if v.installing.is_some() { tr!("Getting Jaimi's voices ready, {}%", v.percent) } else { String::new() }
    }

    /// Download and prepare the pack, in the background.
    pub(super) fn install_own_voice(&self) {
        if self.own_voice.borrow().installing.is_some() || ready() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut v = self.own_voice.borrow_mut();
            v.installing = Some(cancel.clone());
            v.percent = 0;
        }
        self.fill_own_voice();
        std::thread::spawn(move || {
            let mut last = 0;
            let r = pack::install(
                &dir(),
                &mut |done, total| {
                    let pct = (done * 100 / total.max(1)) as u32;
                    if pct != last {
                        last = pct;
                        let _ = slint::invoke_from_event_loop(move || with_app(|a| a.own_voice_progress(pct)));
                    }
                },
                &cancel,
            );
            let cancelled = cancel.load(Ordering::Relaxed);
            let _ = slint::invoke_from_event_loop(move || with_app(|a| a.own_voice_installed(r, cancelled)));
        });
    }

    fn own_voice_progress(&self, percent: u32) {
        self.own_voice.borrow_mut().percent = percent;
        self.fill_own_voice();
    }

    fn own_voice_installed(&self, r: Result<(), String>, cancelled: bool) {
        self.own_voice.borrow_mut().installing = None;
        self.own_voice_error.borrow_mut().clear();
        self.fill_voices();
        self.fill_own_voice();
        match r {
            Ok(()) => {
                self.player.borrow_mut().once("happy");
                if self.flags.panel_open.get() {
                    self.preview_in_language();
                } else {
                    self.show_bubble("", tr!("Jaimi's own voice is ready"), "", &[], BubbleFor::Info);
                }
            }
            Err(_) if cancelled => {}
            Err(e) => {
                if let Some(p) = self.panel.get() {
                    p.set_own_voice_status(tr!("Jaimi's voices didn't finish downloading: {}", e).into());
                }
            }
        }
    }

    /// The settings page's buttons: "download", "cancel", "remove".
    pub(super) fn own_voice_pack(&self, what: &str) {
        match what {
            "download" => self.install_own_voice(),
            "cancel" => {
                if let Some(c) = &self.own_voice.borrow().installing {
                    c.store(true, Ordering::Relaxed);
                }
            }
            "remove" => {
                self.stop_speaking();
                unload();
                // ONNX Runtime's library stays loaded until Jaimi closes, so Windows keeps that one file until then
                pack::remove(&dir());
                self.fill_voices();
                self.fill_own_voice();
            }
            _ => {}
        }
    }

    pub(super) fn fill_own_voice(&self) {
        let Some(p) = self.panel.get() else { return };
        let mb = download_mb();
        let (state, text) = if self.own_voice.borrow().installing.is_some() {
            (1, self.own_voice_hint())
        } else if ready() {
            (2, tr!("Ready. The sound is made on this computer; nothing is sent anywhere.").to_string())
        } else {
            (0, tr!("Cute voices that read Thai and English on this computer. A one-time download of {} MB.", mb))
        };
        p.set_own_voice_state(state);
        p.set_own_voice_status(text.into());
    }
}

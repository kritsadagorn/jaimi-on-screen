//! Read aloud with the voices Windows already has (WinRT SpeechSynthesizer, the same voices as Narrator).
//! A worker thread owns the synthesizer and the player; the UI thread only sends it commands.

use super::super::{OsEvent, emit, has_thai};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use windows::Foundation::TypedEventHandler;
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::HSTRING;

enum Cmd {
    Speak(String, u64),
    Stop,
    Voices(Sender<(bool, bool)>),
}

static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
static VOICES: OnceLock<(bool, bool)> = OnceLock::new();

fn send(cmd: Cmd) {
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("jaimi-speech".into()).spawn(move || worker(rx)).expect("speech thread");
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap().send(cmd);
}

/// (a Thai voice is installed, an English voice is installed)
pub fn voices() -> (bool, bool) {
    *VOICES.get_or_init(|| {
        let (tx, rx) = channel();
        send(Cmd::Voices(tx));
        rx.recv().unwrap_or((false, false))
    })
}

/// Start reading `text` aloud; `SpeechDone(id)` follows when it ends. Returns false when no installed voice
/// speaks the text's language.
pub fn speak(text: &str, id: u64) -> bool {
    let (th, en) = voices();
    if if has_thai(text) { !th } else { !en } {
        return false;
    }
    send(Cmd::Speak(text.to_string(), id));
    true
}

pub fn stop_speaking() {
    send(Cmd::Stop);
}

fn worker(rx: std::sync::mpsc::Receiver<Cmd>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut current: Option<MediaPlayer> = None;
    let stop = |p: Option<MediaPlayer>| {
        if let Some(p) = p {
            let _ = p.Pause();
            let _ = p.Close();
        }
    };
    for cmd in rx {
        match cmd {
            Cmd::Voices(reply) => {
                let _ = reply.send(scan().unwrap_or((false, false)));
            }
            Cmd::Stop => stop(current.take()),
            Cmd::Speak(text, id) => {
                stop(current.take());
                match play(&text, id) {
                    Ok(p) => current = Some(p),
                    Err(_) => done(id),
                }
            }
        }
    }
}

fn languages() -> windows::core::Result<Vec<String>> {
    Ok(SpeechSynthesizer::AllVoices()?
        .into_iter()
        .filter_map(|v| v.Language().ok())
        .map(|l| l.to_string().to_lowercase())
        .collect())
}

fn scan() -> windows::core::Result<(bool, bool)> {
    let langs = languages()?;
    Ok((langs.iter().any(|l| l.starts_with("th")), langs.iter().any(|l| l.starts_with("en"))))
}

fn play(text: &str, id: u64) -> windows::core::Result<MediaPlayer> {
    let synth = SpeechSynthesizer::new()?;
    let want = if has_thai(text) { "th" } else { "en" };
    let voice = SpeechSynthesizer::AllVoices()?
        .into_iter()
        .find(|v| v.Language().is_ok_and(|l| l.to_string().to_lowercase().starts_with(want)));
    if let Some(v) = voice {
        synth.SetVoice(&v)?;
    }
    let stream = synth.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.join()?;
    let source = MediaSource::CreateFromStream(&stream, &stream.ContentType()?)?;
    let player = MediaPlayer::new()?;
    player.SetSource(&source)?;
    player.MediaEnded(&TypedEventHandler::new(move |_, _| {
        done(id);
        Ok(())
    }))?;
    player.Play()?;
    Ok(player)
}

fn done(id: u64) {
    let _ = slint::invoke_from_event_loop(move || emit(OsEvent::SpeechDone(id)));
}

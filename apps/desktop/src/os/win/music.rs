//! What is playing in any app (Spotify, a YouTube tab, Media Player, ...): the media sessions Windows shows above the
//! volume slider. A worker thread watches them and tells the app when the song or play/pause changes; the app sends
//! play/pause, next and previous back. Nothing about it is kept or sent anywhere.

use super::super::{COVER, NowPlaying, OsEvent, emit};
use super::media_key;
use jaimi_core::Media;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapBounds, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Props,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::core::RuntimeType;

enum Cmd {
    Look,
    Press(Media),
    /// Change the computer's volume by this much (0 to 1 is all of it).
    Volume(f32),
    Stop,
}

static TX: OnceLock<Mutex<Option<Sender<Cmd>>>> = OnceLock::new();

fn tx() -> &'static Mutex<Option<Sender<Cmd>>> {
    TX.get_or_init(|| Mutex::new(None))
}

/// Start (or stop) watching what plays. While on, `OsEvent::Music` comes each time it changes.
pub fn watch_music(on: bool) {
    let mut slot = tx().lock().unwrap();
    if on {
        if slot.is_none() {
            let (s, r) = channel();
            let me = s.clone();
            let started = std::thread::Builder::new().name("jaimi-music".into()).spawn(move || worker(r, me));
            if started.is_ok() {
                *slot = Some(s);
            }
        }
    } else if let Some(s) = slot.take() {
        let _ = s.send(Cmd::Stop);
    }
}

/// Play/pause, next or previous in the app that is playing, without waiting for it. When that app doesn't take it,
/// the media key is pressed instead. False when nothing is being watched (the caller presses the key itself).
pub fn music_press(m: Media) -> bool {
    let Some(s) = tx().lock().unwrap().clone() else { return false };
    s.send(Cmd::Press(m)).is_ok()
}

/// Turn the computer's volume up or down by `by` (0 to 1 is all of it), without waiting; the app hears the new level
/// as `OsEvent::Volume`. False when nothing is being watched.
pub fn music_volume(by: f32) -> bool {
    let Some(s) = tx().lock().unwrap().clone() else { return false };
    s.send(Cmd::Volume(by)).is_ok()
}

/// The volume of the speakers or headphones in use: changed by `by`, in whole steps of 2 %; louder also unmutes.
/// None when there's no sound device.
fn change_volume(by: f32) -> Option<f32> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let v: IAudioEndpointVolume =
            devices.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()?;
        let now = v.GetMasterVolumeLevelScalar().ok()?;
        let level = ((now + by) * 50.0).round().clamp(0.0, 50.0) / 50.0;
        if level != now {
            v.SetMasterVolumeLevelScalar(level, std::ptr::null()).ok()?;
        }
        if by > 0.0 && v.GetMute().ok()?.as_bool() {
            let _ = v.SetMute(false, std::ptr::null());
        }
        Some(if v.GetMute().ok()?.as_bool() { 0.0 } else { level })
    }
}

fn worker(rx: Receiver<Cmd>, me: Sender<Cmd>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Ok(manager) = Manager::RequestAsync().and_then(|op| op.join()) else { return };
    let _ = manager.CurrentSessionChanged(&look(&me));
    let _ = manager.SessionsChanged(&look(&me));
    // the session being watched, with its two event tokens
    let mut watched: Option<(Session, i64, i64)> = None;
    let mut last: Option<NowPlaying> = None;
    // the cover is decoded once a song
    let mut cover_of = String::new();
    let mut cover: Option<Vec<u8>> = None;
    let mut timeout = Duration::ZERO;
    loop {
        let cmd = match rx.recv_timeout(timeout) {
            Ok(c) => c,
            // a slow look now and then, for apps that don't say when they change
            Err(RecvTimeoutError::Timeout) => Cmd::Look,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        timeout = Duration::from_secs(10);
        match cmd {
            Cmd::Stop => break,
            Cmd::Look => {}
            other => {
                run(&manager, other);
                continue;
            }
        }
        // a burst of events comes at a song change: look once for all of them (and do what else came meanwhile)
        let mut stop = false;
        while let Ok(c) = rx.try_recv() {
            match c {
                Cmd::Look => {}
                Cmd::Stop => stop = true,
                other => run(&manager, other),
            }
        }
        if stop {
            break;
        }
        let session = pick(&manager);
        let same = match (&session, &watched) {
            (Some(s), Some((w, ..))) => s == w,
            (None, None) => true,
            _ => false,
        };
        if !same {
            if let Some((w, a, b)) = watched.take() {
                let _ = w.RemoveMediaPropertiesChanged(a);
                let _ = w.RemovePlaybackInfoChanged(b);
            }
            if let Some(s) = &session
                && let (Ok(a), Ok(b)) = (s.MediaPropertiesChanged(&look(&me)), s.PlaybackInfoChanged(&look(&me)))
            {
                watched = Some((s.clone(), a, b));
            }
        }
        let now = session.as_ref().and_then(|s| read(s, &mut cover_of, &mut cover));
        if now != last {
            last = now.clone();
            let _ = slint::invoke_from_event_loop(move || emit(OsEvent::Music(now)));
        }
    }
    if let Some((w, a, b)) = watched {
        let _ = w.RemoveMediaPropertiesChanged(a);
        let _ = w.RemovePlaybackInfoChanged(b);
    }
    let _ = slint::invoke_from_event_loop(|| emit(OsEvent::Music(None)));
}

/// An event handler that asks the worker to look again.
fn look<A: RuntimeType + 'static, B: RuntimeType + 'static>(me: &Sender<Cmd>) -> TypedEventHandler<A, B> {
    let me = me.clone();
    TypedEventHandler::new(move |_, _| {
        let _ = me.send(Cmd::Look);
        Ok(())
    })
}

/// The session to show: the one playing (Windows' current one first), else Windows' current one.
fn pick(manager: &Manager) -> Option<Session> {
    let current = manager.GetCurrentSession().ok();
    let playing =
        |s: &Session| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|st| st == Status::Playing);
    if current.as_ref().is_some_and(playing) {
        return current;
    }
    let others = manager.GetSessions().ok()?;
    others.into_iter().find(playing).or(current)
}

fn read(s: &Session, cover_of: &mut String, cover: &mut Option<Vec<u8>>) -> Option<NowPlaying> {
    let props = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = props.Title().ok()?.to_string().trim().to_string();
    if title.is_empty() {
        return None;
    }
    let artist = props
        .Artist()
        .ok()
        .map(|a| a.to_string())
        .filter(|a| !a.trim().is_empty())
        .or_else(|| props.AlbumArtist().ok().map(|a| a.to_string()))
        .unwrap_or_default();
    let playing = s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|st| st == Status::Playing);
    let app = app_name(&s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default());
    let key = format!("{app}\n{title}\n{artist}");
    if *cover_of != key {
        // a browser sets the picture a moment after the title: try again on the next change if it isn't there yet
        *cover = thumbnail(&props);
        if cover.is_some() {
            *cover_of = key;
        }
    }
    Some(NowPlaying { title, artist: artist.trim().to_string(), app, playing, cover: cover.clone() })
}

/// The cover, cut to a square from the middle and made `COVER` px a side: RGBA.
fn thumbnail(props: &Props) -> Option<Vec<u8>> {
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.join().ok()?;
    let (w, h) = (decoder.OrientedPixelWidth().ok()?, decoder.OrientedPixelHeight().ok()?);
    if w == 0 || h == 0 {
        return None;
    }
    let side = w.min(h);
    let (sw, sh) = ((w * COVER).div_ceil(side), (h * COVER).div_ceil(side));
    let t = BitmapTransform::new().ok()?;
    t.SetScaledWidth(sw).ok()?;
    t.SetScaledHeight(sh).ok()?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant).ok()?;
    t.SetBounds(BitmapBounds { X: (sw - COVER) / 2, Y: (sh - COVER) / 2, Width: COVER, Height: COVER }).ok()?;
    let pixels = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Rgba8,
            BitmapAlphaMode::Straight,
            &t,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )
        .ok()?
        .join()
        .ok()?
        .DetachPixelData()
        .ok()?;
    (pixels.len() == (COVER * COVER * 4) as usize).then(|| pixels.to_vec())
}

/// A button or the wheel on the music ring.
fn run(manager: &Manager, cmd: Cmd) {
    match cmd {
        Cmd::Press(m) => {
            if !press(manager, m) {
                media_key(m);
            }
        }
        Cmd::Volume(by) => {
            if let Some(level) = change_volume(by) {
                let percent = (level * 100.0).round() as u8;
                let _ = slint::invoke_from_event_loop(move || emit(OsEvent::Volume(percent)));
            }
        }
        Cmd::Look | Cmd::Stop => {}
    }
}

fn press(manager: &Manager, m: Media) -> bool {
    let Some(s) = pick(manager) else { return false };
    let op = match m {
        Media::PlayPause => s.TryTogglePlayPauseAsync(),
        Media::Next => s.TrySkipNextAsync(),
        Media::Previous => s.TrySkipPreviousAsync(),
        // the volume is the computer's, not the app's
        _ => return false,
    };
    op.and_then(|o| o.join()).unwrap_or(false)
}

/// The app a session belongs to, as people call it: "Spotify", "Chrome", "YouTube Music".
fn app_name(id: &str) -> String {
    let low = id.to_lowercase();
    for (part, name) in [
        ("spotify", "Spotify"),
        ("chrome", "Chrome"),
        ("msedge", "Edge"),
        ("firefox", "Firefox"),
        ("308046b0af4a39cb", "Firefox"),
        ("opera", "Opera"),
        ("brave", "Brave"),
        ("vivaldi", "Vivaldi"),
        ("zunemusic", "Media Player"),
        ("applemusic", "Apple Music"),
        ("itunes", "iTunes"),
        ("tidal", "TIDAL"),
        ("deezer", "Deezer"),
        ("amazonmusic", "Amazon Music"),
        ("youtube", "YouTube Music"),
        ("foobar", "foobar2000"),
        ("aimp", "AIMP"),
        ("musicbee", "MusicBee"),
        ("vlc", "VLC"),
        ("joox", "JOOX"),
    ] {
        if low.contains(part) {
            return name.into();
        }
    }
    // "Something.exe", "Publisher.App_hash!App": the readable part
    let base = id.rsplit(['\\', '!']).next().unwrap_or(id);
    let base = base.strip_suffix(".exe").or_else(|| base.strip_suffix(".EXE")).unwrap_or(base);
    base.split('_').next().unwrap_or(base).rsplit('.').next().unwrap_or(base).to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_names() {
        assert_eq!(super::app_name("Spotify.exe"), "Spotify");
        assert_eq!(super::app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(super::app_name("Chrome"), "Chrome");
        assert_eq!(super::app_name("308046B0AF4A39CB"), "Firefox");
        assert_eq!(super::app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "Media Player");
        assert_eq!(super::app_name("C:\\Apps\\Winamp.exe"), "Winamp");
    }
}

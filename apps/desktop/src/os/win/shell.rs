//! Windows services: the hidden host window (tray icon, hotkeys, menus), clipboard and the selected text,
//! start with Windows, the API key in Credential Manager, and small helpers.

use super::super::{Hotkey, MenuItem, OsEvent, Rect, emit, emit_now};
use super::wide;
use std::cell::Cell;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, SYSTEMTIME, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
    OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    RegisterHotKey, SendInput, UnregisterHotKey, VK_CONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RMENU,
    VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, QUERY_USER_NOTIFICATION_STATE,
    SHQueryUserNotificationState, Shell_NotifyIconW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const HOST_CLASS: &str = "JaimiHost";
const WM_APP_TRAY: u32 = WM_APP + 10;
const WM_APP_SUMMON: u32 = WM_APP + 11;
const CF_UNICODETEXT: u32 = 13;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

thread_local! {
    static HOST: Cell<HWND> = const { Cell::new(null_mut()) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static TIP: Cell<[u16; 128]> = const { Cell::new([0; 128]) };
}

fn host() -> HWND {
    HOST.with(Cell::get)
}

/// One Jaimi at a time. A second start pokes the first (which shows itself) and returns false.
pub fn single_instance() -> bool {
    unsafe {
        let name = wide("Local\\Jaimi.SingleInstance");
        let m = CreateMutexW(null(), 1, name.as_ptr());
        if GetLastError() == windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS {
            let class = wide(HOST_CLASS);
            let other = FindWindowW(class.as_ptr(), null());
            if !other.is_null() {
                PostMessageW(other, WM_APP_SUMMON, 0, 0);
            }
            return false;
        }
        let _ = m; // never closed: Windows releases it when the process exits
    }
    true
}

pub(super) fn create_host() {
    unsafe {
        let class = wide(HOST_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(host_proc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        // a real (never shown) top-level window: message-only windows miss the TaskbarCreated broadcast
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        HOST.with(|h| h.set(hwnd));
        let tc = wide("TaskbarCreated");
        TASKBAR_CREATED.with(|t| t.set(RegisterWindowMessageW(tc.as_ptr())));
    }
}

/// Tray icon and global hotkeys. Returns which hotkeys could be registered (another app may own one).
pub fn start_services(tip: &str) -> Vec<(Hotkey, bool)> {
    let mut t = [0u16; 128];
    for (d, s) in t.iter_mut().zip(tip.encode_utf16().take(127)) {
        *d = s;
    }
    TIP.with(|c| c.set(t));
    add_tray();
    Hotkey::ALL
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let ok = unsafe {
                RegisterHotKey(host(), i as i32 + 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, h.key() as u32) != 0
            };
            (*h, ok)
        })
        .collect()
}

pub fn shutdown() {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = host();
        nid.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &nid);
        for i in 1..=Hotkey::ALL.len() as i32 {
            UnregisterHotKey(host(), i);
        }
    }
}

fn add_tray() {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = host();
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_APP_TRAY;
        // resource 1 is jaimi.ico, embedded by build.rs
        nid.hIcon = LoadImageW(
            GetModuleHandleW(null()),
            1 as _,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR,
        ) as HICON;
        if nid.hIcon.is_null() {
            nid.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        nid.szTip = TIP.with(Cell::get);
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            if let Some(h) = Hotkey::ALL.get(wp.wrapping_sub(1)) {
                emit(OsEvent::Hotkey(*h));
            }
            0
        }
        WM_APP_TRAY => {
            match (lp & 0xffff) as u32 {
                WM_LBUTTONUP => emit(OsEvent::TrayClick),
                WM_RBUTTONUP | WM_CONTEXTMENU => emit(OsEvent::TrayMenu),
                _ => {}
            }
            0
        }
        WM_APP_SUMMON => {
            emit(OsEvent::Summoned);
            0
        }
        // "End task" in Task Manager, taskkill: leave tidily (settings saved, tray icon removed)
        WM_CLOSE => {
            let _ = slint::quit_event_loop();
            0
        }
        WM_ENDSESSION if wp != 0 => {
            emit_now(OsEvent::Quit);
            0
        }
        m if m != 0 && m == TASKBAR_CREATED.with(Cell::get) => {
            add_tray(); // Explorer restarted
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

/// The work area (screen minus taskbar) of the monitor nearest to a point.
pub fn work_area(near: (i32, i32)) -> Rect {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: near.0, y: near.1 }, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let r = mi.rcWork;
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }
}

/// Display scale (1.0 = 96 dpi) of the monitor nearest to a point.
pub fn scale_at(near: (i32, i32)) -> f32 {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: near.0, y: near.1 }, MONITOR_DEFAULTTONEAREST);
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (x as f32 / 96.0).max(1.0)
    }
}

pub fn cursor() -> Option<(i32, i32)> {
    let mut p = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
}

/// A native popup menu at the pointer. Returns the chosen id.
pub fn menu(items: &[MenuItem]) -> Option<u32> {
    fn build(items: &[MenuItem]) -> HMENU {
        unsafe {
            let m = CreatePopupMenu();
            for it in items {
                match it {
                    MenuItem::Item { id, text, checked } => {
                        let t = wide(text);
                        let flags = MF_STRING | if *checked { MF_CHECKED } else { 0 };
                        AppendMenuW(m, flags, *id as usize, t.as_ptr());
                    }
                    MenuItem::Sub { text, items } => {
                        let t = wide(text);
                        AppendMenuW(m, MF_POPUP, build(items) as usize, t.as_ptr());
                    }
                    MenuItem::Separator => {
                        AppendMenuW(m, MF_SEPARATOR, 0, null());
                    }
                }
            }
            m
        }
    }
    let (x, y) = cursor()?;
    unsafe {
        let m = build(items);
        SetForegroundWindow(host()); // so the menu closes when clicking elsewhere
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, x, y, 0, host(), null());
        PostMessageW(host(), WM_NULL, 0, 0);
        DestroyMenu(m);
        (id > 0).then_some(id as u32)
    }
}

fn open_clipboard() -> bool {
    for _ in 0..8 {
        if unsafe { OpenClipboard(host()) } != 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

pub fn clipboard_text() -> Option<String> {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 || !open_clipboard() {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let mut out = None;
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let mut n = 0;
                while *p.add(n) != 0 {
                    n += 1;
                }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

pub fn set_clipboard_text(text: &str) {
    let w = wide(text);
    unsafe {
        if !open_clipboard() {
            return;
        }
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        if !h.is_null() {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(h);
                SetClipboardData(CF_UNICODETEXT, h);
            }
        }
        CloseClipboard();
    }
}

fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Press a media key for the user: play/pause, next, volume. Whatever is playing gets it (Spotify, a browser).
pub fn media_key(m: jaimi_core::Media) -> bool {
    use jaimi_core::Media;
    let vk: u16 = match m {
        Media::PlayPause => 0xB3,
        Media::Next => 0xB0,
        Media::Previous => 0xB1,
        Media::Mute => 0xAD,
        Media::VolumeDown => 0xAE,
        Media::VolumeUp => 0xAF,
    };
    // the volume keys move by 2 % a press
    let presses = if matches!(m, Media::VolumeUp | Media::VolumeDown) { 5 } else { 1 };
    let mut inputs = vec![];
    for _ in 0..presses {
        let (mut down, mut up) = (key_input(vk, false), key_input(vk, true));
        // KEYEVENTF_EXTENDEDKEY
        unsafe {
            down.Anonymous.ki.dwFlags |= 1;
            up.Anonymous.ki.dwFlags |= 1;
        }
        inputs.extend([down, up]);
    }
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    sent as usize == inputs.len()
}

/// The text selected in the app the user is in: press Ctrl+C for them, wait for the clipboard to change,
/// read it, and put back what the clipboard held before (when that was text). `None` if nothing was selected.
pub fn copy_selection(done: impl FnOnce(Option<String>) + 'static) {
    let before = unsafe { GetClipboardSequenceNumber() };
    let saved = clipboard_text();
    let mut inputs = vec![];
    // let go of the hotkey's Alt/Shift/Win first, or the app sees Ctrl+Alt+C
    for vk in [VK_MENU, VK_LMENU, VK_RMENU, VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN] {
        if unsafe { GetAsyncKeyState(vk as i32) } < 0 {
            inputs.push(key_input(vk, true));
        }
    }
    inputs.extend([key_input(VK_CONTROL, false), key_input(b'C' as u16, false), key_input(b'C' as u16, true)]);
    inputs.push(key_input(VK_CONTROL, true));
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    poll_clipboard(before, saved, 16, Box::new(done));
}

fn poll_clipboard(before: u32, saved: Option<String>, tries: u32, done: Box<dyn FnOnce(Option<String>)>) {
    slint::Timer::single_shot(Duration::from_millis(25), move || {
        if unsafe { GetClipboardSequenceNumber() } != before {
            let got = clipboard_text().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            if let Some(s) = saved {
                set_clipboard_text(&s);
            }
            done(got)
        } else if tries == 0 {
            done(None)
        } else {
            poll_clipboard(before, saved, tries - 1, done)
        }
    });
}

/// A full-screen app, game or presentation is in front.
pub fn busy() -> bool {
    let mut s: QUERY_USER_NOTIFICATION_STATE = 0;
    unsafe { SHQueryUserNotificationState(&mut s) };
    // QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE
    matches!(s, 2..=4)
}

/// The Windows reminder sound (whatever the user picked for "Reminder" in Sound settings).
pub fn chime() {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC};
    let alias = wide("Notification.Reminder");
    unsafe { PlaySoundW(alias.as_ptr(), null_mut(), SND_ALIAS | SND_ASYNC) };
}

/// Play a WAV file held in memory, without waiting. The bytes must outlive the sound, hence `'static`.
pub fn play_wav(wav: &'static [u8]) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    unsafe { PlaySoundW(wav.as_ptr().cast(), null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

/// Type `text` into the app in front, over its selection: through the clipboard (Ctrl+V), which gets back what it
/// held before (when that was text) a moment later.
pub fn paste_text(text: &str) {
    let saved = clipboard_text();
    set_clipboard_text(text);
    let mut inputs = vec![];
    for vk in [VK_MENU, VK_LMENU, VK_RMENU, VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN] {
        if unsafe { GetAsyncKeyState(vk as i32) } < 0 {
            inputs.push(key_input(vk, true));
        }
    }
    inputs.extend([key_input(VK_CONTROL, false), key_input(b'V' as u16, false), key_input(b'V' as u16, true)]);
    inputs.push(key_input(VK_CONTROL, true));
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    if let Some(s) = saved {
        slint::Timer::single_shot(Duration::from_millis(400), move || set_clipboard_text(&s));
    }
}

pub fn open(target: &str) {
    let op = wide("open");
    let t = wide(target);
    unsafe { ShellExecuteW(null_mut(), op.as_ptr(), t.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

/// Windows is set to dark mode for apps.
pub fn prefers_dark() -> bool {
    let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let name = wide("AppsUseLightTheme");
    let (mut v, mut size) = (1u32, 4u32);
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut v as *mut u32).cast(),
            &mut size,
        )
    };
    r == 0 && v == 0
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
}

pub fn autostart() -> bool {
    let key = wide(RUN_KEY);
    let name = wide("Jaimi");
    let mut size = 0u32;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size)
            == 0
    }
}

pub fn set_autostart(on: bool) {
    let key = wide(RUN_KEY);
    let name = wide("Jaimi");
    unsafe {
        if on {
            // --autostart: started with Windows (Jaimi waits for the desktop to settle before saying hello)
            let v = wide(&format!("\"{}\" --autostart", exe()));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                v.as_ptr().cast(),
                (v.len() * 2) as u32,
            );
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}

fn target(name: &str) -> Vec<u16> {
    wide(&format!("Jaimi/{name}"))
}

/// An API key from Windows Credential Manager (then the usual environment variable).
pub fn secret(name: &str) -> Option<String> {
    let t = target(name);
    let stored = unsafe {
        let mut c: *mut CREDENTIALW = null_mut();
        if CredReadW(t.as_ptr(), CRED_TYPE_GENERIC, 0, &mut c) != 0 && !c.is_null() {
            let blob = std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize);
            let s = String::from_utf8_lossy(blob).into_owned();
            CredFree(c.cast());
            Some(s)
        } else {
            None
        }
    };
    let env = match name {
        "claude" => "ANTHROPIC_API_KEY",
        _ => "OPENAI_API_KEY",
    };
    stored.or_else(|| std::env::var(env).ok()).filter(|k| !k.trim().is_empty())
}

/// Store (or, with an empty key, delete) an API key in Credential Manager.
pub fn set_secret(name: &str, key: &str) -> bool {
    let t = target(name);
    unsafe {
        if key.is_empty() {
            return CredDeleteW(t.as_ptr(), CRED_TYPE_GENERIC, 0) != 0;
        }
        let user = wide("jaimi");
        let mut c: CREDENTIALW = std::mem::zeroed();
        c.Type = CRED_TYPE_GENERIC;
        c.TargetName = t.as_ptr() as *mut u16;
        c.CredentialBlobSize = key.len() as u32;
        c.CredentialBlob = key.as_ptr() as *mut u8;
        c.Persist = CRED_PERSIST_LOCAL_MACHINE;
        c.UserName = user.as_ptr() as *mut u16;
        CredWriteW(&c, 0) != 0
    }
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Jaimi")
}

/// Big files that can be downloaded again (voice packs): `%LOCALAPPDATA%\Jaimi`, which doesn't roam.
pub fn local_data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map_or_else(data_dir, |p| p.join("Jaimi"))
}

/// Seconds east of UTC right now (follows daylight saving and the user's settings).
pub fn local_offset() -> i32 {
    fn secs(t: &SYSTEMTIME) -> i64 {
        let days = jaimi_core::schedule::days_from_civil(t.wYear as i32, t.wMonth as u8, t.wDay as u8);
        days * 86_400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64
    }
    unsafe {
        let mut local: SYSTEMTIME = std::mem::zeroed();
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut local);
        windows_sys::Win32::System::SystemInformation::GetSystemTime(&mut utc);
        let diff = secs(&local) - secs(&utc);
        ((diff as f64 / 900.0).round() * 900.0) as i32
    }
}

/// The one message box Jaimi ever shows: it could not start.
pub fn fatal(msg: &str) {
    let text = wide(msg);
    let title = wide("Jaimi");
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING) };
}

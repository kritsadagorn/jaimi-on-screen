//! Windows: a small Slint platform of our own. Every Jaimi window is a layered Win32 window; Slint's software
//! renderer draws into a premultiplied RGBA buffer and `UpdateLayeredWindow` shows it with per-pixel alpha.
//! That gives truly transparent windows (no black box), keeps transparent pixels click-through, and loads no
//! OpenGL driver, which is most of what made the first build use 130 MB.

mod child;
mod mic;
mod music;
mod shell;
mod sound;

pub use child::{quiet_child, tie_to_app};
pub use mic::Mic;
pub use music::{music_press, music_volume, watch_music};
pub use shell::*;
pub use sound::SoundOut;

use super::{Kind, OsEvent, emit};
use slint::platform::software_renderer::{PremultipliedRgbaColor, SoftwareRenderer};
use slint::platform::{
    EventLoopProxy, Key, Platform, PointerEventButton, Renderer, WindowAdapter, WindowEvent, WindowProperties,
};
use slint::{
    EventLoopError, LogicalPosition, PhysicalPosition, PhysicalSize, PlatformError, Window, WindowPosition, WindowSize,
};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ptr::{null, null_mut};
use std::rc::{Rc, Weak};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    HBITMAP, HDC, HGDIOBJ, ScreenToClient, SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_BACK,
    VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_INSERT, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR,
    VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "JaimiWindow";
/// Thread message: run the closures queued by `invoke_from_event_loop`.
const WM_APP_WAKE: u32 = WM_APP + 1;
const WM_APP_QUIT: u32 = WM_APP + 2;
/// (in windows-sys it lives in the Controls module, too big a feature for one constant)
const WM_MOUSELEAVE: u32 = 0x02A3;

static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);
static QUIT: AtomicBool = AtomicBool::new(false);
/// Time between frames while something moves (microseconds).
static FRAME_US: AtomicU32 = AtomicU32::new(1_000_000 / 60);
static QUEUE: Mutex<VecDeque<Box<dyn FnOnce() + Send>>> = Mutex::new(VecDeque::new());

thread_local! {
    static WINDOWS: RefCell<Vec<Rc<WinWindow>>> = const { RefCell::new(Vec::new()) };
    static NEXT_KIND: Cell<Kind> = const { Cell::new(Kind::Panel) };
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn init() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let class = wide(CLASS);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        MAIN_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
    }
    shell::create_host();
    slint::platform::set_platform(Box::new(WinPlatform { start: Instant::now() }))?;
    Ok(())
}

/// The next Slint component created gets a window of this kind.
pub fn next_window(kind: Kind) {
    NEXT_KIND.with(|k| k.set(kind));
}

fn find(window: &slint::Window) -> Option<Rc<WinWindow>> {
    WINDOWS.with(|ws| ws.borrow().iter().find(|w| std::ptr::eq(&w.window, window)).cloned())
}

fn by_hwnd(hwnd: HWND) -> Option<Rc<WinWindow>> {
    WINDOWS.with(|ws| ws.borrow().iter().find(|w| w.hwnd == hwnd).cloned())
}

/// Put this window above Jaimi's other windows (after any pending show).
pub fn raise(window: &slint::Window) {
    if let Some(w) = find(window) {
        w.want_raise.set(true);
    }
}

/// Give this window keyboard focus once it's shown.
pub fn focus(window: &slint::Window) {
    if let Some(w) = find(window) {
        w.want_focus.set(true);
    }
}

/// Whether another program's window sits over a good part of `window` (the bubble steps behind whatever the user
/// clicked next, so it can be open and out of sight).
pub fn is_covered(window: &slint::Window) -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GW_HWNDPREV, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, WS_EX_TRANSPARENT,
    };
    let Some(w) = find(window) else { return false };
    if !w.visible.get() {
        return false;
    }
    let rect = |h: HWND| {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetWindowRect(h, &mut r) };
        r
    };
    let me = rect(w.hwnd);
    let area = i64::from(me.right - me.left) * i64::from(me.bottom - me.top);
    if area <= 0 {
        return false;
    }
    let ours = unsafe { GetCurrentProcessId() };
    // the windows above the bubble, nearest first
    let mut h = unsafe { GetWindow(w.hwnd, GW_HWNDPREV) };
    while !h.is_null() {
        let shown = unsafe { IsWindowVisible(h) != 0 && IsIconic(h) == 0 };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        // click-through overlays and hidden app windows (other desktops, suspended apps) don't hide anything
        let see_through = unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 };
        let mut cloaked = 0u32;
        unsafe {
            DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), size_of::<u32>() as u32)
        };
        if shown && pid != ours && !see_through && cloaked == 0 {
            let o = rect(h);
            let wide = i64::from(me.right.min(o.right) - me.left.max(o.left)).max(0);
            let tall = i64::from(me.bottom.min(o.bottom) - me.top.max(o.top)).max(0);
            if wide * tall * 4 > area {
                return true;
            }
        }
        h = unsafe { GetWindow(h, GW_HWNDPREV) };
    }
    false
}

/// A copy of the screen inside `r` (physical pixels), RGBA. Only for frosted glass behind a card that is about to
/// open: it stays in memory while the card is open and is never saved or sent anywhere.
pub fn capture(r: super::Rect) -> Option<Vec<u8>> {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDC, ReleaseDC, SRCCOPY, SelectObject,
    };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h; // top-down rows
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut out = None;
        if !bmp.is_null() {
            let old = SelectObject(dc, bmp);
            if BitBlt(dc, 0, 0, w, h, screen, r.left, r.top, SRCCOPY) != 0 {
                // SAFETY: the DIB holds w*h 32-bit pixels (BGRX)
                let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                let mut v = Vec::with_capacity(src.len());
                for p in src.as_chunks::<4>().0 {
                    v.extend_from_slice(&[p[2], p[1], p[0], 255]);
                }
                out = Some(v);
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        out
    }
}

/// Frames per second while something moves (Jaimi popping out, the dial opening, a glow fading).
pub fn set_frame_rate(fps: u32) {
    FRAME_US.store(1_000_000 / fps.clamp(10, 240), Ordering::Relaxed);
}

/// Waits shorter than Windows' usual 15.6 ms tick: a plain 16 ms wait really takes about 31 ms, which made
/// animations run at about 30 fps whatever was asked. A high-resolution waitable timer (Windows 10 1803 and
/// later) wakes on time without raising the timer resolution for the whole system.
struct Waiter {
    timer: windows_sys::Win32::Foundation::HANDLE,
}

impl Waiter {
    fn new() -> Self {
        use windows_sys::Win32::System::Threading::CreateWaitableTimerExW;
        const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 2;
        const TIMER_ALL_ACCESS: u32 = 0x1F0003;
        let timer =
            unsafe { CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS) };
        Waiter { timer }
    }

    /// Sleep until a message arrives or `d` has passed (None = until a message).
    fn wait(&self, d: Option<Duration>) {
        use windows_sys::Win32::System::Threading::SetWaitableTimer;
        unsafe {
            match d {
                Some(d) if d.is_zero() => {}
                Some(d) if d < Duration::from_millis(250) && !self.timer.is_null() => {
                    // relative due time in 100 ns units (negative = relative)
                    let due = -((d.as_micros() as i64) * 10).max(1);
                    if SetWaitableTimer(self.timer, &due, 0, None, null(), 0) != 0 {
                        MsgWaitForMultipleObjectsEx(1, &self.timer, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                    } else {
                        MsgWaitForMultipleObjectsEx(0, null(), d.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                    }
                }
                Some(d) => {
                    let ms = d.as_millis().min(INFINITE as u128 - 1) as u32;
                    MsgWaitForMultipleObjectsEx(0, null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
                None => {
                    MsgWaitForMultipleObjectsEx(0, null(), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
            }
        }
    }
}

struct WinPlatform {
    start: Instant,
}

impl Platform for WinPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let kind = NEXT_KIND.with(|k| k.replace(Kind::Panel));
        let w = WinWindow::new(kind)?;
        WINDOWS.with(|ws| ws.borrow_mut().push(w.clone()));
        Ok(w)
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        let waiter = Waiter::new();
        let mut last_frame = Instant::now();
        loop {
            slint::platform::update_timers_and_animations();
            let windows = WINDOWS.with(|ws| ws.borrow().clone());
            let started = Instant::now();
            let mut drew = false;
            for w in &windows {
                drew |= w.present_if_dirty();
            }
            if drew {
                last_frame = started;
            }
            for w in &windows {
                w.apply_visibility();
            }
            for w in &windows {
                w.apply_order();
            }
            let frame = Duration::from_micros(FRAME_US.load(Ordering::Relaxed) as u64);
            let wait = if windows.iter().any(|w| w.visible.get() && w.window.has_active_animations()) {
                // the next frame, counted from the start of the last one
                Some(frame.saturating_sub(last_frame.elapsed()))
            } else if windows.iter().any(|w| w.visible.get() && w.dirty.get()) {
                Some(Duration::ZERO)
            } else {
                slint::platform::duration_until_next_timer_update()
            };
            drop(windows);
            waiter.wait(wait);
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        return Ok(());
                    }
                    if msg.hwnd.is_null() {
                        match msg.message {
                            WM_APP_WAKE => run_queue(),
                            WM_APP_QUIT => QUIT.store(true, Ordering::SeqCst),
                            _ => {}
                        }
                        continue;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            run_queue();
            if QUIT.swap(false, Ordering::SeqCst) {
                return Ok(());
            }
        }
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Proxy))
    }

    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }

    fn click_interval(&self) -> Duration {
        Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)
    }

    fn set_clipboard_text(&self, text: &str, clipboard: slint::platform::Clipboard) {
        if clipboard == slint::platform::Clipboard::DefaultClipboard {
            shell::set_clipboard_text(text);
        }
    }

    fn clipboard_text(&self, clipboard: slint::platform::Clipboard) -> Option<String> {
        (clipboard == slint::platform::Clipboard::DefaultClipboard).then(shell::clipboard_text).flatten()
    }
}

fn run_queue() {
    loop {
        let job = QUEUE.lock().unwrap().pop_front();
        match job {
            Some(f) => f(),
            None => break,
        }
    }
}

struct Proxy;

impl EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        QUIT.store(true, Ordering::SeqCst);
        unsafe { PostThreadMessageW(MAIN_THREAD.load(Ordering::SeqCst), WM_APP_QUIT, 0, 0) };
        Ok(())
    }

    fn invoke_from_event_loop(&self, event: Box<dyn FnOnce() + Send>) -> Result<(), EventLoopError> {
        QUEUE.lock().unwrap().push_back(event);
        unsafe { PostThreadMessageW(MAIN_THREAD.load(Ordering::SeqCst), WM_APP_WAKE, 0, 0) };
        Ok(())
    }
}

/// A 32-bit top-down DIB the window's pixels are copied into.
struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: usize,
    h: usize,
}

impl Dib {
    fn ensure(&mut self, w: usize, h: usize) -> bool {
        if self.w == w && self.h == h && !self.bits.is_null() {
            return true;
        }
        self.free();
        unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                },
                ..std::mem::zeroed()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                return false;
            }
            self.dc = CreateCompatibleDC(null_mut());
            self.old = SelectObject(self.dc, bitmap);
            self.bitmap = bitmap;
            self.bits = bits.cast();
            (self.w, self.h) = (w, h);
        }
        true
    }

    fn free(&mut self) {
        unsafe {
            if !self.dc.is_null() {
                SelectObject(self.dc, self.old);
                DeleteDC(self.dc);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
        self.dc = null_mut();
        self.bitmap = null_mut();
        self.bits = null_mut();
        (self.w, self.h) = (0, 0);
    }
}

pub(crate) struct WinWindow {
    window: Window,
    renderer: SoftwareRenderer,
    hwnd: HWND,
    kind: Kind,
    size: Cell<PhysicalSize>,
    pos: Cell<PhysicalPosition>,
    scale: Cell<f32>,
    visible: Cell<bool>,
    dirty: Cell<bool>,
    moved: Cell<bool>,
    want_show: Cell<bool>,
    want_hide: Cell<bool>,
    want_raise: Cell<bool>,
    want_focus: Cell<bool>,
    tracking: Cell<bool>,
    surrogate: Cell<u16>,
    buf: RefCell<Vec<PremultipliedRgbaColor>>,
    dib: RefCell<Dib>,
}

impl WinWindow {
    fn new(kind: Kind) -> Result<Rc<Self>, PlatformError> {
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        if kind != Kind::Panel {
            ex |= WS_EX_NOACTIVATE;
        }
        let class = wide(CLASS);
        let title = wide("Jaimi");
        let hwnd = unsafe {
            CreateWindowExW(
                ex,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(PlatformError::Other("CreateWindowExW failed".into()));
        }
        let scale = if kind == Kind::Stage { 1.0 } else { unsafe { GetDpiForWindow(hwnd) as f32 / 96.0 }.max(1.0) };
        let w = Rc::new_cyclic(|weak: &Weak<WinWindow>| WinWindow {
            window: Window::new(weak.clone()),
            renderer: SoftwareRenderer::new(),
            hwnd,
            kind,
            size: Cell::new(PhysicalSize::new(1, 1)),
            pos: Cell::new(PhysicalPosition::new(0, 0)),
            scale: Cell::new(scale),
            visible: Cell::new(false),
            dirty: Cell::new(true),
            moved: Cell::new(false),
            want_show: Cell::new(false),
            want_hide: Cell::new(false),
            want_raise: Cell::new(false),
            want_focus: Cell::new(false),
            tracking: Cell::new(false),
            surrogate: Cell::new(0),
            buf: RefCell::new(vec![]),
            dib: RefCell::new(Dib {
                dc: null_mut(),
                bitmap: null_mut(),
                old: null_mut(),
                bits: null_mut(),
                w: 0,
                h: 0,
            }),
        });
        w.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        Ok(w)
    }

    fn logical(&self, lp: LPARAM) -> LogicalPosition {
        let (x, y) = ((lp & 0xffff) as i16 as f32, ((lp >> 16) & 0xffff) as i16 as f32);
        let s = self.scale.get();
        LogicalPosition::new(x / s, y / s)
    }

    fn apply_size(&self, size: PhysicalSize) {
        let size = PhysicalSize::new(size.width.max(1), size.height.max(1));
        if size == self.size.get() {
            return;
        }
        // the new size reaches the screen with the next frame (UpdateLayeredWindow sets size, place and pixels
        // at once, so a window growing to the left never shows a frame in the wrong place)
        self.size.set(size);
        self.window.dispatch_event(WindowEvent::Resized { size: size.to_logical(self.scale.get()) });
        self.dirty.set(true);
    }

    /// Draw and show the window if anything changed. True when it drew.
    fn present_if_dirty(&self) -> bool {
        if !self.visible.get() {
            return false;
        }
        if !self.dirty.replace(false) {
            if self.moved.replace(false) {
                let p = self.pos.get();
                unsafe {
                    SetWindowPos(self.hwnd, null_mut(), p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)
                };
            }
            return false;
        }
        self.moved.set(false);
        let size = self.size.get();
        let (w, h) = (size.width as usize, size.height as usize);
        let mut buf = self.buf.borrow_mut();
        buf.clear();
        buf.resize(w * h, PremultipliedRgbaColor::default());
        self.renderer.render(&mut buf, w);
        let mut dib = self.dib.borrow_mut();
        if !dib.ensure(w, h) {
            return false;
        }
        // SAFETY: the DIB holds exactly w*h 32-bit pixels
        let dst = unsafe { std::slice::from_raw_parts_mut(dib.bits, w * h) };
        for (d, p) in dst.iter_mut().zip(buf.iter()) {
            *d = (p.alpha as u32) << 24 | (p.red as u32) << 16 | (p.green as u32) << 8 | p.blue as u32;
        }
        let pos = self.pos.get();
        let dst_pt = POINT { x: pos.x, y: pos.y };
        let src_pt = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: w as i32, cy: h as i32 };
        let blend = windows_sys::Win32::Graphics::Gdi::BLENDFUNCTION {
            BlendOp: 0, // AC_SRC_OVER
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1, // AC_SRC_ALPHA
        };
        unsafe {
            UpdateLayeredWindow(self.hwnd, null_mut(), &dst_pt, &sz, dib.dc, &src_pt, 0, &blend, ULW_ALPHA);
        }
        true
    }

    /// Show or hide. Runs for every window before `apply_order`, so a raise isn't undone by a later show.
    fn apply_visibility(&self) {
        unsafe {
            if self.want_hide.replace(false) && !self.visible.get() {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            if self.want_show.replace(false) && self.visible.get() {
                let cmd = if self.kind == Kind::Panel { SW_SHOW } else { SW_SHOWNOACTIVATE };
                ShowWindow(self.hwnd, cmd);
                // a window shown again keeps its old place in the stack: bring it to the front
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    fn apply_order(&self) {
        unsafe {
            if self.want_raise.replace(false) && self.visible.get() {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            if self.want_focus.replace(false) && self.visible.get() {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                SetForegroundWindow(self.hwnd);
            }
        }
    }

    fn key(&self, text: slint::SharedString, down: bool, repeat: bool) {
        let ev = match (down, repeat) {
            (true, false) => WindowEvent::KeyPressed { text },
            (true, true) => WindowEvent::KeyPressRepeated { text },
            (false, _) => WindowEvent::KeyReleased { text },
        };
        self.window.dispatch_event(ev);
    }
}

impl Drop for WinWindow {
    fn drop(&mut self) {
        self.dib.get_mut().free();
        unsafe { DestroyWindow(self.hwnd) };
    }
}

impl WindowAdapter for WinWindow {
    fn window(&self) -> &Window {
        &self.window
    }

    fn set_visible(&self, visible: bool) -> Result<(), PlatformError> {
        self.visible.set(visible);
        // shown and hidden by the event loop: a shown window gets its first frame before it appears (no stale
        // pixels), and the activation messages that hiding sends never arrive in the middle of a Slint callback
        self.dirty.set(visible);
        self.want_show.set(visible);
        self.want_hide.set(!visible);
        Ok(())
    }

    fn position(&self) -> Option<PhysicalPosition> {
        Some(self.pos.get())
    }

    fn set_position(&self, position: WindowPosition) {
        let p = position.to_physical(self.scale.get());
        if self.pos.replace(p) != p {
            // applied with the next frame, together with any new size
            self.moved.set(true);
        }
    }

    fn set_size(&self, size: WindowSize) {
        self.apply_size(size.to_physical(self.scale.get()));
    }

    fn size(&self) -> PhysicalSize {
        self.size.get()
    }

    fn request_redraw(&self) {
        self.dirty.set(true);
    }

    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }

    fn update_window_properties(&self, properties: WindowProperties<'_>) {
        let want = properties.layout_constraints().preferred;
        let s = self.scale.get();
        self.apply_size(PhysicalSize::new((want.width * s).round() as u32, (want.height * s).round() as u32));
    }
}

fn special_key(vk: u16) -> Option<Key> {
    Some(match vk {
        VK_BACK => Key::Backspace,
        VK_TAB => Key::Tab,
        VK_RETURN => Key::Return,
        VK_ESCAPE => Key::Escape,
        VK_DELETE => Key::Delete,
        VK_SHIFT => Key::Shift,
        VK_CONTROL => Key::Control,
        VK_MENU => Key::Alt,
        VK_LEFT => Key::LeftArrow,
        VK_RIGHT => Key::RightArrow,
        VK_UP => Key::UpArrow,
        VK_DOWN => Key::DownArrow,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_INSERT => Key::Insert,
        _ => return None,
    })
}

fn held(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(w) = by_hwnd(hwnd) else {
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    };
    let button = |b| (b, w.logical(lp));
    let pointer = match msg {
        WM_LBUTTONDOWN | WM_LBUTTONUP => Some(button(PointerEventButton::Left)),
        WM_RBUTTONDOWN | WM_RBUTTONUP => Some(button(PointerEventButton::Right)),
        WM_MBUTTONDOWN | WM_MBUTTONUP => Some(button(PointerEventButton::Middle)),
        _ => None,
    };
    match msg {
        WM_MOUSEMOVE => {
            if !w.tracking.replace(true) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe { TrackMouseEvent(&mut t) };
            }
            w.window.dispatch_event(WindowEvent::PointerMoved { position: w.logical(lp) });
            0
        }
        WM_MOUSELEAVE => {
            w.tracking.set(false);
            w.window.dispatch_event(WindowEvent::PointerExited);
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (button, position) = pointer.unwrap();
            unsafe { SetCapture(hwnd) };
            w.window.dispatch_event(WindowEvent::PointerPressed { position, button });
            0
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
            let (button, position) = pointer.unwrap();
            unsafe { ReleaseCapture() };
            w.window.dispatch_event(WindowEvent::PointerReleased { position, button });
            0
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let mut pt = POINT { x: (lp & 0xffff) as i16 as i32, y: ((lp >> 16) & 0xffff) as i16 as i32 };
            unsafe { ScreenToClient(hwnd, &mut pt) };
            let s = w.scale.get();
            let delta = ((wp >> 16) & 0xffff) as i16 as f32 / 120.0 * 48.0;
            let (delta_x, delta_y) = if msg == WM_MOUSEWHEEL { (0.0, delta) } else { (-delta, 0.0) };
            w.window.dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(pt.x as f32 / s, pt.y as f32 / s),
                delta_x,
                delta_y,
            });
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let repeat = down && (lp >> 30) & 1 != 0;
            let vk = wp as u16;
            if let Some(k) = special_key(vk) {
                w.key(k.into(), down, repeat);
                return 0;
            }
            // Ctrl+letter shortcuts (copy, paste, select all...) arrive as control characters in WM_CHAR
            if held(VK_CONTROL) && !held(VK_MENU) && (b'A' as u16..=b'Z' as u16).contains(&vk) {
                w.key(((vk as u8).to_ascii_lowercase() as char).to_string().into(), down, repeat);
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_CHAR => {
            let c = wp as u16;
            if c < 0x20 || c == 0x7f {
                return 0; // handled as keys above
            }
            let text = if (0xD800..0xDC00).contains(&c) {
                w.surrogate.set(c);
                return 0;
            } else if (0xDC00..0xE000).contains(&c) {
                String::from_utf16_lossy(&[w.surrogate.replace(0), c])
            } else {
                String::from_utf16_lossy(&[c])
            };
            w.key(text.clone().into(), true, false);
            w.key(text.into(), false, false);
            0
        }
        WM_ACTIVATE => {
            let active = (wp & 0xffff) as u32 != WA_INACTIVE;
            w.window.dispatch_event(WindowEvent::WindowActiveChanged(active));
            if !active {
                for k in [Key::Control, Key::Shift, Key::Alt] {
                    w.key(k.into(), false, false);
                }
                if w.kind == Kind::Panel {
                    // stay open but step behind whatever the user went to
                    unsafe { SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
                }
                emit(OsEvent::Deactivated(w.kind));
            }
            0
        }
        WM_DPICHANGED if w.kind != Kind::Stage => {
            let old = w.scale.get();
            let new = ((wp & 0xffff) as f32 / 96.0).max(1.0);
            if (new - old).abs() > f32::EPSILON {
                let logical = w.size.get().to_logical(old);
                w.scale.set(new);
                w.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: new });
                w.apply_size(PhysicalSize::new(
                    (logical.width * new).round() as u32,
                    (logical.height * new).round() as u32,
                ));
            }
            0
        }
        WM_DPICHANGED => 0,
        WM_CLOSE => {
            w.window.dispatch_event(WindowEvent::CloseRequested);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

//! Win32 host. The window procedure only queues input or answers synchronous
//! non-client requests. It never reenters the Rust application during a mutable
//! borrow, even if a resize, clipboard call or a shell drop pumps messages.
use crate::{
    engine::{self, Engine, Status},
    files::wide,
    render::Renderer,
    settings::{self, P, Settings, tr},
    ui::{App, Location, Modifiers, WindowOp},
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    ffi::OsString,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{self, null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{
            Com::CoTaskMemFree, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*,
            Power::*, Registry::*,
        },
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{GUID, w},
};

const CLASS: *const u16 = w!("BettererPlayer.Rust.Window");
const TEXT_FORMAT: u32 = 13; // CF_UNICODETEXT
const MOUSE_LEAVE: u32 = 0x02a3;
#[derive(Default, Clone, Copy)]
struct Mode {
    mini: bool,
    full: bool,
    hidden: bool,
    cursor: u8,
}
enum Event {
    Repaint,
    Resize(bool),
    Settings,
    Quit,
    Cancel,
    Leave,
    Media(u32),
    Mouse(u32, i32, i32, Modifiers),
    Wheel(f32, i32, i32, Modifiers),
    Key(u16, Modifiers, bool),
    Char(u16),
    Files(Vec<String>),
}
thread_local! {
    static EVENTS:RefCell<VecDeque<Event>>=const{RefCell::new(VecDeque::new())};
    static MODE:Cell<Mode>=Cell::new(Mode{cursor:1,..Mode::default()});
}
fn post(event: Event) {
    EVENTS.with_borrow_mut(|q| {
        if let (Some(Event::Mouse(WM_MOUSEMOVE, ..)), Event::Mouse(WM_MOUSEMOVE, ..)) =
            (q.back(), &event)
        {
            q.pop_back();
        }
        q.push_back(event)
    })
}
fn modifiers() -> Modifiers {
    unsafe {
        Modifiers {
            ctrl: GetKeyState(VK_CONTROL as i32) < 0,
            shift: GetKeyState(VK_SHIFT as i32) < 0,
            alt: GetKeyState(VK_MENU as i32) < 0,
        }
    }
}
fn coords(value: LPARAM) -> (i32, i32) {
    (value as i16 as i32, (value >> 16) as i16 as i32)
}
fn monitor(hwnd: HWND) -> MONITORINFO {
    let mut m = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
    }
    m
}
fn cursor(id: u8) {
    unsafe {
        let ptr = match id {
            0 => null_mut(),
            2 => LoadCursorW(null_mut(), IDC_IBEAM),
            3 => LoadCursorW(null_mut(), IDC_HAND),
            _ => LoadCursorW(null_mut(), IDC_ARROW),
        };
        SetCursor(ptr);
    }
}
fn hit_test(hwnd: HWND, l: LPARAM) -> isize {
    let mode = MODE.get();
    unsafe {
        if !mode.full && IsZoomed(hwnd) == 0 {
            let (x, y) = coords(l);
            let mut p = POINT { x, y };
            ScreenToClient(hwnd, &mut p);
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let edge = (5 * GetDpiForWindow(hwnd) / 96) as i32;
            return match (
                p.x < edge,
                p.x >= r.right - edge,
                p.y < edge,
                p.y >= r.bottom - edge,
            ) {
                (true, _, true, _) => HTTOPLEFT,
                (_, true, true, _) => HTTOPRIGHT,
                (true, _, _, true) => HTBOTTOMLEFT,
                (_, true, _, true) => HTBOTTOMRIGHT,
                (true, _, _, _) => HTLEFT,
                (_, true, _, _) => HTRIGHT,
                (_, _, true, _) => HTTOP,
                (_, _, _, true) => HTBOTTOM,
                _ => HTCLIENT,
            } as isize;
        }
    }
    HTCLIENT as isize
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // All pointer payloads are copied during this callback while owned by Win32.
    unsafe {
        match msg {
            WM_WINDOWPOSCHANGING if MODE.get().hidden && lp != 0 => {
                (*(lp as *mut WINDOWPOS)).flags &= !SWP_SHOWWINDOW;
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            WM_NCCALCSIZE => {
                if wp != 0 && lp != 0 && !MODE.get().full && IsZoomed(hwnd) != 0 {
                    (*(lp as *mut NCCALCSIZE_PARAMS)).rgrc[0] = monitor(hwnd).rcWork;
                }
            }
            WM_NCHITTEST => return hit_test(hwnd, lp),
            WM_GETMINMAXINFO if lp != 0 => {
                let d = GetDpiForWindow(hwnd) as f32 / 96.;
                let (w, h) = if MODE.get().mini {
                    (300., 169.)
                } else {
                    (640., 420.)
                };
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                    x: (w * d) as i32,
                    y: (h * d) as i32,
                }
            }
            WM_ERASEBKGND => return 1,
            WM_CLOSE | WM_DESTROY => post(Event::Quit),
            WM_SIZE => post(Event::Resize(wp as u32 == SIZE_MINIMIZED)),
            WM_DPICHANGED if lp != 0 => {
                let r = *(lp as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                post(Event::Resize(false));
            }
            WM_SETTINGCHANGE => post(Event::Settings),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut p);
                EndPaint(hwnd, &p);
                post(Event::Repaint);
            }
            engine::FRAME_READY => {}
            WM_SETCURSOR if lp as u16 == HTCLIENT as u16 => {
                cursor(MODE.get().cursor);
                return 1;
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEMOVE => {
                let (x, y) = coords(lp);
                post(Event::Mouse(msg, x, y, modifiers()));
            }
            WM_MOUSEWHEEL => {
                let (x, y) = coords(lp);
                let mut p = POINT { x, y };
                ScreenToClient(hwnd, &mut p);
                post(Event::Wheel(
                    (wp >> 16) as i16 as f32 / 120.,
                    p.x,
                    p.y,
                    modifiers(),
                ))
            }
            MOUSE_LEAVE => post(Event::Leave),
            WM_CAPTURECHANGED | WM_CANCELMODE => post(Event::Cancel),
            WM_SYSKEYDOWN if wp == VK_F4 as usize => return DefWindowProcW(hwnd, msg, wp, lp),
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                post(Event::Key(wp as u16, modifiers(), lp & (1 << 30) != 0))
            }
            WM_CHAR => post(Event::Char(wp as u16)),
            WM_SYSCHAR => {}
            WM_APPCOMMAND => {
                let code = ((lp >> 16) & 0xfff) as u32;
                if matches!(code, 11..=14 | 46 | 47) {
                    post(Event::Media(code));
                    return 1;
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            WM_DROPFILES => {
                let drop = wp as HDROP;
                let n = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
                let mut files = vec![];
                let mut buf = vec![0; 32768];
                for i in 0..n.min(30000) {
                    let len = DragQueryFileW(drop, i, buf.as_mut_ptr(), buf.len() as u32) as usize;
                    if len > 0 && len < buf.len() {
                        files.push(String::from_utf16_lossy(&buf[..len]))
                    }
                }
                DragFinish(drop);
                post(Event::Files(files));
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    0
}

struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
pub fn copy(hwnd: usize, s: &str) -> bool {
    if hwnd == 0 {
        return false;
    }
    let data = wide(s);
    unsafe {
        if OpenClipboard(hwnd as HWND) == 0 {
            return false;
        }
        let _guard = Clipboard;
        let h = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        if h.is_null() {
            return false;
        }
        let dst = GlobalLock(h);
        if dst.is_null() {
            GlobalFree(h);
            return false;
        }
        ptr::copy_nonoverlapping(data.as_ptr(), dst.cast(), data.len());
        GlobalUnlock(h);
        if EmptyClipboard() == 0 || SetClipboardData(TEXT_FORMAT, h).is_null() {
            GlobalFree(h);
            return false;
        }
        true
    }
}
pub fn paste(hwnd: usize) -> Option<String> {
    if hwnd == 0 {
        return None;
    }
    unsafe {
        if OpenClipboard(hwnd as HWND) == 0 {
            return None;
        }
        let _guard = Clipboard;
        let h = GetClipboardData(TEXT_FORMAT);
        if h.is_null() {
            return None;
        }
        let p = GlobalLock(h);
        if p.is_null() {
            return None;
        }
        let text = std::slice::from_raw_parts(p.cast::<u16>(), (GlobalSize(h) / 2).min(32768));
        let end = text.iter().position(|&n| n == 0).unwrap_or(text.len());
        let result = String::from_utf16_lossy(&text[..end]);
        GlobalUnlock(h);
        Some(result)
    }
}
fn known(id: &GUID) -> PathBuf {
    unsafe {
        let mut path = null_mut();
        if SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut path) < 0
            || path.is_null()
        {
            return PathBuf::new();
        }
        let mut n = 0;
        while *path.add(n) != 0 {
            n += 1;
        }
        let s = OsString::from_wide(std::slice::from_raw_parts(path, n));
        CoTaskMemFree(path.cast());
        s.into()
    }
}
pub(crate) fn local_data() -> PathBuf {
    known(&FOLDERID_LocalAppData)
}

fn locations() -> Location {
    let videos = known(&FOLDERID_Videos);
    let music = known(&FOLDERID_Music);
    let places = vec![
        ("Videos".into(), videos.clone()),
        ("Music".into(), music.clone()),
        ("Downloads".into(), known(&FOLDERID_Downloads)),
        ("Desktop".into(), known(&FOLDERID_Desktop)),
        ("Documents".into(), known(&FOLDERID_Documents)),
        ("This PC".into(), PathBuf::new()),
    ];
    Location {
        videos,
        music,
        places,
        pictures: known(&FOLDERID_Pictures),
    }
}
fn system_preferences(app: &mut App) {
    unsafe {
        let mut light = 0u32;
        let mut size = 4;
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            ptr::from_mut(&mut light).cast(),
            &mut size,
        );
        let mut motion = 1i32;
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            ptr::from_mut(&mut motion).cast(),
            0,
        );
        app.system_light = light != 0;
        app.system_motion = motion != 0;
        app.dirty = true;
    }
}

// The executable has two resource groups. Load per-window copies at the
// current DPI. WM_SETICON does not take ownership of these handles.
struct OwnedIcon(HICON);

impl OwnedIcon {
    fn load(text_only: bool, dpi: u32, metric: SYSTEM_METRICS_INDEX) -> Result<Self> {
        unsafe {
            let size = GetSystemMetricsForDpi(metric, dpi);
            let image = LoadImageW(
                GetModuleHandleW(null()),
                icon_resource(text_only),
                IMAGE_ICON,
                size,
                size,
                0,
            );
            ensure!(
                !image.is_null(),
                "LoadImageW: {}",
                std::io::Error::last_os_error()
            );
            Ok(Self(image))
        }
    }
}

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0);
        }
    }
}

fn icon_resource(text_only: bool) -> *const u16 {
    (1 + usize::from(text_only)) as *const u16
}

struct WindowIcons {
    text_only: bool,
    dpi: u32,
    small: OwnedIcon,
    large: OwnedIcon,
}

impl WindowIcons {
    fn apply(hwnd: HWND, text_only: bool, dpi: u32) -> Result<Self> {
        let icons = Self {
            text_only,
            dpi,
            small: OwnedIcon::load(text_only, dpi, SM_CXSMICON)?,
            large: OwnedIcon::load(text_only, dpi, SM_CXICON)?,
        };
        unsafe {
            SendMessageW(
                hwnd,
                WM_SETICON,
                ICON_SMALL as usize,
                icons.small.0 as isize,
            );
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icons.large.0 as isize);
        }
        Ok(icons)
    }
}

struct Host {
    hwnd: HWND,
    icons: Option<WindowIcons>,
    placement: WINDOWPLACEMENT,
    style: isize,
    inside: bool,
    high: Option<u16>,
    minimized: bool,
    title: String,
    execution: u32,
}
impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
            DestroyWindow(self.hwnd);
            UnregisterClassW(CLASS, GetModuleHandleW(null()));
        }
        EVENTS.with_borrow_mut(VecDeque::clear);
    }
}
impl Host {
    fn new(prefs: &Settings, hidden: bool) -> Result<Self> {
        MODE.set(Mode {
            cursor: 1,
            hidden,
            ..Mode::default()
        });
        unsafe {
            let instance = GetModuleHandleW(null());
            let icon = LoadIconW(instance, icon_resource(prefs.on(P::TextIcon)));
            ensure!(!icon.is_null(), "Cannot load the Betterer Player icon");
            let cls = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                hInstance: instance,
                lpfnWndProc: Some(procedure),
                hIcon: icon,
                hIconSm: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: CLASS,
                ..Default::default()
            };
            ensure!(
                RegisterClassExW(&cls) != 0,
                "RegisterClassExW: {}",
                std::io::Error::last_os_error()
            );
            let mut work = RECT::default();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, ptr::from_mut(&mut work).cast(), 0);
            let scale = GetDpiForSystem() as f32 / 96.;
            let w = ((prefs[P::WinW] as f32 * scale) as i32).min(work.right - work.left - 20);
            let h = ((prefs[P::WinH] as f32 * scale) as i32).min(work.bottom - work.top - 20);
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW,
                CLASS,
                w!("Betterer Player"),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                work.left + (work.right - work.left - w) / 2,
                work.top + (work.bottom - work.top - h) / 2,
                w,
                h,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            ensure!(
                !hwnd.is_null(),
                "CreateWindowExW: {}",
                std::io::Error::last_os_error()
            );
            let host = Self {
                hwnd,
                icons: None,
                placement: WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                },
                style: 0,
                inside: false,
                high: None,
                minimized: false,
                title: String::new(),
                execution: ES_CONTINUOUS,
            };
            host.round();
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_NOACTIVATE,
            );
            DragAcceptFiles(hwnd, 1);
            Ok(host)
        }
    }
    fn round(&self) {
        let set = |attribute: i32, value: u32| unsafe {
            DwmSetWindowAttribute(self.hwnd, attribute as u32, ptr::from_ref(&value).cast(), 4)
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        set(
            DWMWA_WINDOW_CORNER_PREFERENCE,
            if MODE.get().full {
                DWMWCP_DONOTROUND
            } else {
                DWMWCP_ROUND
            } as u32,
        );
        set(DWMWA_BORDER_COLOR, 0xfffffffe);
    }
    fn pin(&self, top: bool) {
        unsafe {
            SetWindowPos(
                self.hwnd,
                if top { HWND_TOPMOST } else { HWND_NOTOPMOST },
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
    }
    fn sync_icons(&mut self, prefs: &Settings) -> Result<()> {
        let text_only = prefs.on(P::TextIcon);
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if self
            .icons
            .as_ref()
            .is_none_or(|i| i.dpi != dpi || i.text_only != text_only)
        {
            // Install both new handles before releasing the previous pair.
            self.icons = Some(WindowIcons::apply(self.hwnd, text_only, dpi)?);
        }
        Ok(())
    }
    fn resize(&mut self, app: &mut App, g: &mut Renderer) -> Result<()> {
        self.sync_icons(&app.prefs)?;
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut r);
            app.maximized = IsZoomed(self.hwnd) != 0;
            app.resize(
                g,
                r.right.max(0) as u32,
                r.bottom.max(0) as u32,
                GetDpiForWindow(self.hwnd) as f32 / 96.,
            )
        }
    }
    fn mode(&mut self, app: &mut App, full: bool, mini: bool) {
        let hwnd = self.hwnd;
        unsafe {
            if app.mini || app.full {
                let full = app.full;
                app.mode(false, false);
                MODE.set(Mode {
                    full: false,
                    mini: false,
                    ..MODE.get()
                });
                if full {
                    SetWindowLongPtrW(hwnd, GWL_STYLE, self.style & !(WS_MAXIMIZE as isize));
                }
                if app.testing {
                    self.placement.showCmd = SW_HIDE as u32
                }
                SetWindowPlacement(hwnd, &self.placement);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_NOACTIVATE,
                );
            }
            if full || mini {
                let m = monitor(hwnd);
                GetWindowPlacement(hwnd, &mut self.placement);
                self.style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                if IsZoomed(hwnd) != 0 && !app.testing {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                app.mode(full, mini);
                MODE.set(Mode {
                    full,
                    mini,
                    ..MODE.get()
                });
                if full {
                    let r = m.rcMonitor;
                    let style =
                        (self.style as u32 & !(WS_OVERLAPPEDWINDOW | WS_MAXIMIZE)) | WS_POPUP;
                    SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
                    SetWindowPos(
                        hwnd,
                        HWND_TOP,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOOWNERZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE,
                    );
                } else {
                    let work = m.rcWork;
                    let w = (458 * GetDpiForWindow(hwnd) / 96) as i32;
                    let h = w * 9 / 16;
                    SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        work.right - w - 26,
                        work.bottom - h - 26,
                        w,
                        h,
                        SWP_NOACTIVATE,
                    );
                }
            }
        }
        self.pin(mini || app.prefs.on(P::AlwaysTop));
        self.round()
    }
    fn remember_size(&self, app: &mut App) {
        if !app.prefs.on(P::RememberSize) {
            for k in [P::WinW, P::WinH, P::Maximize] {
                app.prefs.set(k, k.spec().1)
            }
            return;
        }
        let mut placement = self.placement;
        if !app.full && !app.mini {
            unsafe {
                GetWindowPlacement(self.hwnd, &mut placement);
            }
        }
        let scale = unsafe { GetDpiForWindow(self.hwnd) } as f32 / 96.;
        let r = placement.rcNormalPosition;
        if r.right > r.left && r.bottom > r.top {
            app.prefs
                .set(P::WinW, ((r.right - r.left) as f32 / scale).round() as i32);
            app.prefs
                .set(P::WinH, ((r.bottom - r.top) as f32 / scale).round() as i32);
        }
        app.prefs.set(
            P::Maximize,
            i32::from(placement.showCmd == SW_SHOWMAXIMIZED as u32),
        );
    }
    fn operations(&mut self, app: &mut App, g: &mut Renderer) -> Result<()> {
        for op in std::mem::take(&mut app.ops) {
            match op {
                WindowOp::Close => app.quit = true,
                WindowOp::Minimize => unsafe {
                    ShowWindow(self.hwnd, SW_MINIMIZE);
                },
                WindowOp::Maximize if app.full || app.mini => self.mode(app, false, false),
                WindowOp::Maximize => unsafe {
                    ShowWindow(
                        self.hwnd,
                        if app.maximized {
                            SW_RESTORE
                        } else {
                            SW_MAXIMIZE
                        },
                    );
                },
                WindowOp::Fullscreen => self.mode(app, !app.full, false),
                WindowOp::Mini => self.mode(app, false, !app.mini),
                WindowOp::Top(value) => self.pin(value || app.mini),
                WindowOp::Redraw => {}
            }
            if matches!(op, WindowOp::Redraw | WindowOp::Fullscreen | WindowOp::Mini) {
                self.resize(app, g)?
            }
        }
        let title = app.caption_changed();
        if self.title != title {
            unsafe {
                SetWindowTextW(self.hwnd, wide(&title).as_ptr());
            }
            self.title = title
        }
        let execution = if app.playing_video() {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
        } else if app.playing() {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        if execution != self.execution && !app.testing {
            self.execution = execution;
            unsafe {
                SetThreadExecutionState(execution);
            }
        }
        let next = app.hint_cursor();
        if MODE.get().cursor != next {
            MODE.set(Mode {
                cursor: next,
                ..MODE.get()
            });
            if self.inside && !app.testing {
                cursor(next)
            }
        }
        Ok(())
    }
}

impl Host {
    fn dispatch(&mut self, app: &mut App, g: &mut Renderer, event: Event) -> Result<()> {
        let d = g.dpi;
        match event {
            Event::Quit => app.quit = true,
            Event::Repaint => app.dirty = true,
            Event::Media(cmd) => app.media_key(cmd),
            Event::Settings => system_preferences(app),
            Event::Leave => {
                self.inside = false;
                app.leave()
            }
            Event::Cancel => app.cancel_drag(),
            Event::Resize(min) => {
                self.minimized = min;
                if min {
                    if app.playing() && app.prefs.on(P::PauseMin) {
                        app.minimized_pause = true;
                        app.pause(true)
                    }
                } else {
                    if app.minimized_pause {
                        app.minimized_pause = false;
                        app.pause(false)
                    }
                    self.resize(app, g)?
                }
            }
            Event::Wheel(delta, x, y, m) => app.wheel(delta, x as f32 / d, y as f32 / d, m),
            Event::Mouse(msg, x, y, m) => {
                let (x, y) = (x as f32 / d, y as f32 / d);
                unsafe {
                    match msg {
                        WM_MOUSEMOVE => {
                            if !self.inside {
                                let mut track = TRACKMOUSEEVENT {
                                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                                    dwFlags: TME_LEAVE,
                                    hwndTrack: self.hwnd,
                                    ..Default::default()
                                };
                                TrackMouseEvent(&mut track);
                                self.inside = true;
                            }
                            app.pointer(g, x, y)
                        }
                        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                            if app.caption(x, y)
                                && (!app.mini || y < 50. && x > 44. && x < g.area().w - 44.)
                            {
                                if msg == WM_LBUTTONDBLCLK {
                                    app.ops.push(WindowOp::Maximize)
                                } else if !app.testing {
                                    ReleaseCapture();
                                    SendMessageW(
                                        self.hwnd,
                                        WM_NCLBUTTONDOWN,
                                        HTCAPTION as usize,
                                        GetMessagePos() as isize,
                                    );
                                }
                            } else {
                                if !app.testing {
                                    SetFocus(self.hwnd);
                                    SetCapture(self.hwnd);
                                }
                                app.mouse_down(g, x, y, m, msg == WM_LBUTTONDBLCLK)
                            }
                        }
                        WM_LBUTTONUP => {
                            app.mouse_up(g, x, y);
                            if GetCapture() == self.hwnd {
                                ReleaseCapture();
                            }
                        }
                        WM_RBUTTONUP => app.context(x, y),
                        _ => {}
                    }
                }
            }
            Event::Key(v, m, repeat) => app.key(g, v, m, repeat, self.hwnd as usize),
            Event::Char(unit) => {
                if (0xd800..=0xdbff).contains(&unit) {
                    self.high = Some(unit)
                } else {
                    let units = self.high.take().into_iter().chain([unit]);
                    for ch in char::decode_utf16(units).flatten() {
                        app.character(ch)
                    }
                }
            }
            Event::Files(files) => app.open_files(files, false),
        }
        Ok(())
    }
    fn pump(&mut self, app: &mut App, g: &mut Renderer) -> Result<()> {
        app.clock();
        let mut msg = MSG::default();
        for _ in 0..512 {
            if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                break;
            }
            if msg.message == WM_QUIT {
                app.quit = true;
                break;
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        while let Some(event) = EVENTS.with_borrow_mut(VecDeque::pop_front) {
            self.dispatch(app, g, event)?;
            if app.quit {
                return Ok(());
            }
        }
        app.update(g)?;
        self.operations(app, g)?;
        if self
            .icons
            .as_ref()
            .is_none_or(|i| i.text_only != app.prefs.on(P::TextIcon))
        {
            self.sync_icons(&app.prefs)?;
        }
        if app.dirty && !self.minimized {
            app.render(g)?
        }
        Ok(())
    }
    fn verify(&mut self, app: &mut App, g: &mut Renderer) -> Result<()> {
        app.system_motion = false;
        // Exercise both icon resources while this window stays hidden.
        let current = |hwnd| unsafe {
            [ICON_SMALL, ICON_BIG].map(|kind| SendMessageW(hwnd, WM_GETICON, kind as usize, 0))
        };
        for text_only in [true, false] {
            let previous = current(self.hwnd);
            app.prefs.set(P::TextIcon, i32::from(text_only));
            app.dirty = true;
            self.pump(app, g)?;
            let icons = self.icons.as_ref().context("Missing window icons")?;
            let shown = current(self.hwnd);
            ensure!(
                g.text_icon == text_only
                    && icons.text_only == text_only
                    && shown == [icons.small.0 as isize, icons.large.0 as isize]
                    && shown[0] != previous[0]
                    && shown[1] != previous[1],
                "Window icon switch failed"
            );
        }
        let deadline = Instant::now() + Duration::from_secs(12);
        let mut stage = 0;
        while stage < 7 {
            self.pump(app, g)?;
            ensure!(
                unsafe { IsWindowVisible(self.hwnd) } == 0,
                "Test window became visible"
            );
            ensure!(app.state.status != Status::Error, "{}", app.state.error);
            ensure!(
                Instant::now() < deadline,
                "Window test timeout at stage {stage}"
            );
            if app.verify_view(stage) && (stage > 0 || g.frame.is_some()) {
                let key = |key, ctrl, alt| {
                    post(Event::Key(
                        key,
                        Modifiers {
                            ctrl,
                            shift: false,
                            alt,
                        },
                        false,
                    ))
                };
                let click = |x: f32, y: f32| {
                    for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
                        post(Event::Mouse(
                            message,
                            (x * g.dpi) as i32,
                            (y * g.dpi) as i32,
                            Modifiers::default(),
                        ));
                    }
                };
                match stage {
                    0 => click(65., 20.),
                    1 => click(92., 70.),
                    2 => {
                        key(VK_ESCAPE, false, false);
                        key(VK_P, true, false)
                    }
                    3 => {
                        key(VK_ESCAPE, false, false);
                        key(VK_L, true, false)
                    }
                    4 => click(g.area().w - 127., g.area().h - 27.),
                    5 => key(VK_ESCAPE, false, false),
                    _ => {}
                }
                stage += 1;
            } else {
                std::thread::sleep(Duration::from_millis(8))
            }
        }
        self.mode(app, true, false);
        self.resize(app, g)?;
        self.pump(app, g)?;
        ensure!(
            app.full && unsafe { IsWindowVisible(self.hwnd) } == 0,
            "Full screen state"
        );
        self.mode(app, false, true);
        self.resize(app, g)?;
        self.pump(app, g)?;
        ensure!(
            app.mini && !app.full && unsafe { IsWindowVisible(self.hwnd) } == 0,
            "Mini player state"
        );
        self.mode(app, false, false);
        self.resize(app, g)?;
        self.pump(app, g)?;
        ensure!(!app.mini && !app.full, "Restored window state");
        Ok(())
    }
}

pub fn run(
    dir: Option<&Path>,
    profile: Option<PathBuf>,
    files: Vec<String>,
    warp: bool,
    welcome: bool,
    test: bool,
) -> Result<()> {
    let mut prefs = if test {
        Settings::default()
    } else if let Some(path) = profile {
        Settings::load(path)
    } else {
        let app_data = local_data();
        ensure!(
            app_data.is_absolute(),
            "{}",
            tr("Cannot locate the user profile.")
        );
        Settings::load(app_data.join("BettererPlayer"))
    };
    if test {
        prefs.set(P::Welcome, 1);
        prefs.dir = std::env::temp_dir().join(format!("bp-isolated-{}", fastrand::u64(..)))
    }
    if welcome {
        prefs.set(P::Welcome, 0)
    }
    settings::language(prefs[P::Language]);
    let mut host = Host::new(&prefs, test)?;
    let handle = host.hwnd as usize;
    // Graphics and libVLC have no initialization dependency on each other.
    let (engine, graphics) = std::thread::scope(|scope| -> Result<_> {
        let worker = scope.spawn(move || {
            let _com = engine::Apartment::new();
            Engine::new(dir, test, handle)
        });
        let graphics = Renderer::new(Some(handle), warp);
        let engine = worker
            .join()
            .map_err(|_| anyhow::anyhow!("Playback initialization failed"))??;
        Ok((engine, graphics?))
    })?;
    let mut engine = engine;
    engine.gpu_available = !graphics.software();
    let mut app = App::new(prefs, locations(), engine, test);
    let mut g = Some(graphics);
    system_preferences(&mut app);
    host.resize(&mut app, g.as_mut().unwrap())?;
    app.start(files);
    if test {
        return host.verify(&mut app, g.as_mut().unwrap());
    }
    unsafe {
        ShowWindow(
            host.hwnd,
            if app.prefs.on(P::Maximize) {
                SW_SHOWMAXIMIZED
            } else {
                SW_SHOWNORMAL
            },
        );
    }
    while !app.quit {
        let graphics = g.as_mut().unwrap();
        if let Err(e) = host.pump(&mut app, graphics) {
            if graphics.software() {
                return Err(e).context("Rendering failed");
            }
            // A driver reset invalidates all bitmaps. Release the old flip
            // chain before binding a WARP device to this same window.
            let frame = graphics.frame.clone();
            app.reset_graphics();
            drop(g.take());
            let mut fallback = Renderer::new(Some(handle), true)?;
            host.resize(&mut app, &mut fallback)?;
            if let Some(frame) = frame
                && frame.surface.is_none()
            {
                fallback.upload(frame)?
            }
            g = Some(fallback);
            continue;
        }
        if app.quit {
            break;
        }
        let delay = if host.minimized { 80 } else { app.wait_ms() };
        if delay != 0 {
            let result = unsafe {
                MsgWaitForMultipleObjectsEx(0, null(), delay, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            };
            if result == WAIT_FAILED {
                bail!("{}", std::io::Error::last_os_error())
            }
        }
    }
    host.remember_size(&mut app);
    app.finish();
    Ok(())
}

pub fn report(error: &anyhow::Error) {
    let text = wide(&format!(
        "{}{error:#}",
        tr("The player could not start.\n\n")
    ));
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            w!("Betterer Player"),
            MB_OK | MB_ICONERROR,
        );
    }
}

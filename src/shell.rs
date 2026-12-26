// SPDX-License-Identifier: GPL-3.0-or-later
//! Win32 shell. The window procedure only queues state changes, so COM callbacks
//! and nested Windows message loops never re-enter the application model.
use crate::{
    desktop::{self, Screen},
    prefs::Preferences,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    mem::size_of,
    sync::{
        atomic::{AtomicIsize, AtomicU32, Ordering},
        mpsc::{self, Receiver, Sender},
        OnceLock,
    },
};
use windows::{
    core::{w, BOOL, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
const CLASS: PCWSTR = w!("Exavier.Rust.Window.v4");
const TRAY_ID: u32 = 9;
const TRAY: u32 = WM_APP + 13;
const DISPATCH: u32 = WM_APP + 14;
const REOPEN: u32 = WM_APP + 15;
static TASKBAR: AtomicU32 = AtomicU32::new(u32::MAX);
static PANEL: AtomicIsize = AtomicIsize::new(0);
static QUEUE: OnceLock<Sender<Event>> = OnceLock::new();
#[derive(Clone, Copy, Hash, Debug, PartialEq, Eq)]
#[repr(isize)]
pub enum Kind {
    Panel = 1,
    Settings,
    Island,
    Command,
    Reader,
}
impl Kind {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "panel" => Self::Panel,
            "settings" => Self::Settings,
            "island" => Self::Island,
            "command" => Self::Command,
            "reader" => Self::Reader,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Settings => "settings",
            Self::Island => "island",
            Self::Command => "command",
            Self::Reader => "reader",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Panel => "Exavier",
            Self::Settings => "Exavier Settings",
            Self::Island => "Exavier Island",
            Self::Command => "Exavier Command Bar",
            Self::Reader => "Exavier Teleprompter",
        }
    }
    unsafe fn from_window(h: HWND) -> Option<Self> {
        Some(match GetWindowLongPtrW(h, GWLP_USERDATA) {
            1 => Self::Panel,
            2 => Self::Settings,
            3 => Self::Island,
            4 => Self::Command,
            5 => Self::Reader,
            _ => return None,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Launch {
    Default,
    Panel,
    Settings,
    Quick,
    Command,
    Sound,
    Agents,
    Reader,
    Quit,
}
impl Launch {
    pub fn parse(arg: &str) -> Self {
        match arg {
            "--panel" | "--show" => Self::Panel,
            "--settings" => Self::Settings,
            "--quick" => Self::Quick,
            "--command" => Self::Command,
            "--sound" | "--spotify" => Self::Sound,
            "--ai" => Self::Agents,
            "--reader" => Self::Reader,
            "--quit" => Self::Quit,
            _ => Self::Default,
        }
    }
    fn from_id(id: usize) -> Option<Self> {
        [
            Self::Default,
            Self::Panel,
            Self::Settings,
            Self::Quick,
            Self::Command,
            Self::Sound,
            Self::Agents,
            Self::Reader,
            Self::Quit,
        ]
        .get(id)
        .copied()
    }
}
pub enum Event {
    Action(Kind, Value),
    DroppedFiles(Vec<std::path::PathBuf>),
    Data(&'static str, Value),
    CalendarReady(u64, Result<crate::ical::Agenda, String>),
    Feedback(String, bool),
    Balloon(String, String),
    Resize(Kind),
    Moved(Kind),
    FinishedDrag(Kind),
    Close(Kind),
    Focus(Kind, bool),
    Tick,
    TrayClick(bool),
    Taskbar,
    Display,
    Key(i32),
    Reopen(Launch),
    Quit,
}
pub fn send(event: Event) {
    if let Some(q) = QUEUE.get() {
        if q.send(event).is_ok() {
            let h = PANEL.load(Ordering::Relaxed);
            if h != 0 {
                unsafe {
                    let _ = PostMessageW(Some(HWND(h as _)), DISPATCH, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
}
pub fn init() -> Result<Receiver<Event>> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let (tx, rx) = mpsc::channel();
        if QUEUE.set(tx).is_err() {
            bail!("Exavier is already running.")
        }
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS,
            lpfnWndProc: Some(procedure),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance), PCWSTR(1 as _))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))?,
            style: CS_DBLCLKS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_thread().into());
        }
        TASKBAR.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );
        Ok(rx)
    }
}
pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire(test: bool, launch: Launch) -> Result<Option<Self>> {
        unsafe {
            let name = if test {
                w!("Local\\Exavier.Desktop.Test.v4")
            } else {
                w!("Local\\Exavier.Desktop.v4")
            };
            let mutex = CreateMutexW(None, false, name)?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(mutex);
                // The first WebView2 environment can take a moment to start. Wait
                // for its panel so a second shortcut never silently disappears.
                if test {
                    bail!("A separate native test is already running.")
                }
                for _ in 0..100 {
                    if let Ok(h) = FindWindowW(CLASS, w!("Exavier")) {
                        let _ = AllowSetForegroundWindow(desktop::pid(h));
                        PostMessageW(Some(h), REOPEN, WPARAM(launch as usize), LPARAM(0))?;
                        return Ok(None);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                bail!("Exavier is still starting. Try the shortcut again in a moment.");
            }
            if launch == Launch::Quit {
                let _ = CloseHandle(mutex);
                return Ok(None);
            }
            Ok(Some(Self(mutex)))
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == DISPATCH {
        return LRESULT(0);
    }
    let Some(k) = Kind::from_window(h) else {
        return DefWindowProcW(h, m, w, l);
    };
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_CLOSE => {
            send(Event::Close(k));
            return LRESULT(0);
        }
        WM_QUERYENDSESSION => return LRESULT(1),
        WM_ENDSESSION if w.0 != 0 => send(Event::Quit),
        WM_GETMINMAXINFO if matches!(k, Kind::Settings | Kind::Reader) => {
            let mm = &mut *(l.0 as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(h).max(96) as i32;
            mm.ptMinTrackSize = if k == Kind::Settings {
                POINT {
                    x: 475 * dpi / 96,
                    y: 385 * dpi / 96,
                }
            } else {
                POINT {
                    x: 410 * dpi / 96,
                    y: 195 * dpi / 96,
                }
            };
            return LRESULT(0);
        }
        WM_SIZE if w.0 == SIZE_MINIMIZED as usize && k == Kind::Panel => send(Event::Close(k)),
        WM_SIZE if w.0 != SIZE_MINIMIZED as usize => {
            send(Event::Resize(k));
        }
        WM_MOVE => send(Event::Moved(k)),
        WM_EXITSIZEMOVE => send(Event::FinishedDrag(k)),
        WM_ACTIVATE => send(Event::Focus(k, w.0 & 0xffff != WA_INACTIVE as usize)),
        WM_DISPLAYCHANGE => {
            if k == Kind::Panel {
                send(Event::Display)
            }
        }
        WM_SETTINGCHANGE if k == Kind::Panel && w.0 == SPI_SETWORKAREA.0 as usize => {
            send(Event::Display)
        }
        WM_DPICHANGED => {
            if l.0 != 0 {
                let _ = desktop::place(h, *(l.0 as *const RECT));
            }
            send(Event::Resize(k));
            return LRESULT(0);
        }
        WM_TIMER if w.0 == TRAY_ID as usize => {
            send(Event::Tick);
            return LRESULT(0);
        }
        WM_HOTKEY => {
            send(Event::Key(w.0 as i32));
            return LRESULT(0);
        }
        TRAY => {
            match l.0 as u32 & 0xffff {
                WM_LBUTTONUP => send(Event::TrayClick(false)),
                WM_RBUTTONUP => send(Event::TrayClick(true)),
                _ => (),
            }
            return LRESULT(0);
        }
        REOPEN if k == Kind::Panel => {
            if let Some(action) = Launch::from_id(w.0) {
                send(Event::Reopen(action));
            }
            return LRESULT(0);
        }
        x if k == Kind::Panel && x == TASKBAR.load(Ordering::Relaxed) => send(Event::Taskbar),
        _ => (),
    }
    DefWindowProcW(h, m, w, l)
}
pub fn create(kind: Kind, p: &Preferences) -> Result<HWND> {
    unsafe {
        let mut style = WS_POPUP | WS_CLIPCHILDREN;
        let mut extra = WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let s = Screen::point(desktop::cursor());
        let (w, h) = match kind {
            Kind::Settings => {
                style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
                extra = WS_EX_APPWINDOW;
                (904, 696)
            }
            Kind::Reader => {
                style |= WS_THICKFRAME;
                if !p.always_on_top {
                    extra = WS_EX_TOOLWINDOW
                };
                (710, 292)
            }
            Kind::Panel => (p.width as i32, 612),
            Kind::Command => (548, 360),
            Kind::Island => (186, 35),
        };
        let r = s.center(s.px(w), s.px(h));
        let title = if kind == Kind::Panel
            && cfg!(debug_assertions)
            && std::env::args().any(|s| s == "--smoke")
        {
            "Exavier (Test)"
        } else {
            kind.title()
        };
        let hwnd = CreateWindowExW(
            extra,
            CLASS,
            &HSTRING::from(title),
            style,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            Some(HINSTANCE(GetModuleHandleW(None)?.0)),
            None,
        )?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, kind as isize);
        if kind == Kind::Panel {
            PANEL.store(hwnd.0 as isize, Ordering::Relaxed);
            SetTimer(Some(hwnd), TRAY_ID as usize, 170, None);
        }
        style_frame(hwnd, kind, p);
        Ok(hwnd)
    }
}
pub fn style_frame(hwnd: HWND, kind: Kind, p: &Preferences) {
    let rgb = if kind == Kind::Reader {
        None
    } else {
        p.solid_rgb(kind == Kind::Island)
    };
    let dark = rgb.map_or(p.theme != "light", |rgb| {
        let [r, g, b] = rgb.map(|n| {
            let v = n as f64 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        r * 0.2126 + g * 0.7152 + b * 0.0722 <= 0.179
    });
    unsafe {
        if kind == Kind::Settings {
            let caption = rgb.map_or(u32::MAX, |[r, g, b]| u32::from_le_bytes([r, g, b, 0]));
            let text = rgb.map_or(u32::MAX, |_| if dark { 0xffffff } else { 0 });
            // Windows 10 safely ignores unsupported caption attributes.
            for (attribute, value) in [(DWMWA_CAPTION_COLOR, caption), (DWMWA_TEXT_COLOR, text)] {
                let _ = DwmSetWindowAttribute(hwnd, attribute, (&value as *const u32).cast(), 4);
            }
        }
        let on = BOOL::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&on as *const BOOL).cast(),
            4,
        );
    }
}
pub fn round(hwnd: HWND, kind: Kind, radial: bool) {
    if !matches!(kind, Kind::Panel | Kind::Command | Kind::Island) {
        return;
    }
    unsafe {
        let mut r = RECT::default();
        if GetClientRect(hwnd, &mut r).is_err() || r.right <= 0 || r.bottom <= 0 {
            return;
        }
        let dp = GetDpiForWindow(hwnd) as i32;
        let d = if radial {
            r.right.min(r.bottom)
        } else {
            (match kind {
                Kind::Island => 48,
                Kind::Panel => 34,
                _ => 28,
            } * dp
                / 96)
                .min(r.bottom)
        };
        let region = CreateRoundRectRgn(0, 0, r.right + 1, r.bottom + 1, d, d);
        if SetWindowRgn(hwnd, Some(region), true) == 0 {
            let _ = DeleteObject(region.into());
        }
    }
}
pub fn drag(hwnd: HWND) {
    unsafe {
        let _ = ReleaseCapture();
        let point = desktop::cursor();
        let position = LPARAM(((point.x as u16 as u32) | ((point.y as u16 as u32) << 16)) as isize);
        let _ = SendMessageW(
            hwnd,
            WM_NCLBUTTONDOWN,
            Some(WPARAM(HTCAPTION as usize)),
            Some(position),
        );
    }
}
pub fn belongs(hwnd: HWND) -> bool {
    !hwnd.0.is_null() && desktop::pid(hwnd) == std::process::id()
}
pub fn update_top(hwnd: HWND, on: bool) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}
fn wide_copy(dst: &mut [u16], s: &str) {
    let n = dst.len().saturating_sub(1);
    dst.fill(0);
    for (out, c) in dst.iter_mut().take(n).zip(s.encode_utf16()) {
        *out = c;
    }
}
pub struct Tray {
    data: NOTIFYICONDATAW,
    tip: String,
    present: bool,
    mark: HICON,
    meter: Option<(u8, String, crate::tray_meter::Badge)>,
}
impl Tray {
    pub fn new(h: HWND) -> Result<Self> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let tray = LoadImageW(
                Some(instance),
                PCWSTR(2 as _),
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            )?;
            let icon = HICON(tray.0);
            let data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as _,
                hWnd: h,
                uID: TRAY_ID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: TRAY,
                hIcon: icon,
                ..Default::default()
            };
            let mut this = Self {
                data,
                tip: "Exavier".into(),
                present: false,
                mark: icon,
                meter: None,
            };
            this.add();
            Ok(this)
        }
    }
    pub fn add(&mut self) {
        unsafe {
            wide_copy(&mut self.data.szTip, &self.tip);
            self.present = Shell_NotifyIconW(NIM_ADD, &self.data).as_bool();
        }
    }
    pub fn metric(&mut self, p: &Preferences, data: &Value) {
        let value = match p.tray_icon.as_str() {
            "memory" if p.active("monitorMemory") => data["memory"].as_u64(),
            "cpu" if p.active("monitorCPU") => data["cpu"].as_u64(),
            "battery" if p.active("monitorPower") => data["power"]["battery"].as_u64(),
            _ => None,
        }
        .map(|v| v.min(100) as u8);
        if self.meter.as_ref().map(|(v, c, _)| (*v, c.as_str()))
            == value.map(|v| (v, p.accent.as_str()))
        {
            return;
        }
        let new = value.and_then(|v| {
            crate::tray_meter::render(v, &p.accent).map(|icon| (v, p.accent.clone(), icon))
        });
        self.data.hIcon = new.as_ref().map_or(self.mark, |m| m.2 .0);
        let mut d = self.data;
        d.uFlags = NIF_ICON;
        if unsafe { !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() } {
            self.present = false
        }
        self.meter = new;
    }
    pub fn tooltip(&mut self, tip: String) {
        unsafe {
            if !self.present {
                self.add()
            }
            if self.tip == tip {
                return;
            }
            self.tip = tip;
            wide_copy(&mut self.data.szTip, &self.tip);
            let mut d = self.data;
            d.uFlags = NIF_TIP;
            if !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() {
                self.present = false
            }
        }
    }
    pub fn notify(&self, title: &str, text: &str) {
        unsafe {
            let mut d = self.data;
            d.uFlags = NIF_INFO;
            d.dwInfoFlags = NIIF_INFO;
            wide_copy(&mut d.szInfoTitle, title);
            wide_copy(&mut d.szInfo, text);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }
    pub fn anchor(&self) -> Option<POINT> {
        unsafe {
            let id = NOTIFYICONIDENTIFIER {
                cbSize: size_of::<NOTIFYICONIDENTIFIER>() as _,
                hWnd: self.data.hWnd,
                uID: TRAY_ID,
                ..Default::default()
            };
            let r = Shell_NotifyIconGetRect(&id).ok()?;
            if r.right <= r.left || r.bottom <= r.top {
                return None;
            }
            Some(POINT {
                x: (r.left + r.right) / 2,
                y: (r.top + r.bottom) / 2,
            })
        }
    }
    pub fn menu(&self, p: &Preferences) -> Result<i32> {
        unsafe {
            let menu = CreatePopupMenu()?;
            for (id, name, key) in [
                (1, "Open Exavier", ""),
                (2, "Settings…", ""),
                (3, "Dynamic Island", "notch"),
                (4, "Quick panel", "quickLauncher"),
                (5, "Command bar", "commandBar"),
                (9, "Radial menu", "radialMenu"),
                (6, "AI usage", "notchAgents"),
                (7, "Teleprompter", "teleprompter"),
                (8, "Quit Exavier", ""),
            ] {
                if !key.is_empty()
                    && !(p.active(key) || key == "notchAgents" && p.installed.contains(key))
                {
                    continue;
                }
                if matches!(id, 3 | 8) {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                AppendMenuW(menu, MF_STRING, id, &HSTRING::from(name))?;
            }
            let pt = desktop::cursor();
            let _ = SetForegroundWindow(self.data.hWnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN,
                pt.x,
                pt.y,
                None,
                self.data.hWnd,
                None,
            )
            .0;
            let _ = PostMessageW(Some(self.data.hWnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            Ok(cmd)
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
            let _ = KillTimer(Some(self.data.hWnd), TRAY_ID as usize);
            PANEL.store(0, Ordering::Relaxed);
        }
    }
}
fn parse_key(s: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut flags = MOD_NOREPEAT;
    let mut vk = None;
    for piece in s.split('+') {
        match piece {
            "Ctrl" => flags |= MOD_CONTROL,
            "Shift" => flags |= MOD_SHIFT,
            "Alt" => flags |= MOD_ALT,
            "Space" if vk.is_none() => vk = Some(VK_SPACE.0 as u32),
            s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() && vk.is_none() => {
                vk = Some(s.as_bytes()[0].to_ascii_uppercase() as u32)
            }
            _ => return None,
        }
    }
    if !flags.contains(MOD_CONTROL) && !flags.contains(MOD_ALT) {
        return None;
    }
    Some((flags, vk?))
}
pub fn hotkeys(h: HWND, p: &Preferences) -> Value {
    unsafe {
        for i in 1..=7 {
            let _ = UnregisterHotKey(Some(h), i);
        }
        let mut state = json!({});
        for (id, key, s, active) in [
            (1, "trayShortcut", &p.tray_shortcut, true),
            (
                2,
                "quickShortcut",
                &p.quick_shortcut,
                p.active("quickLauncher"),
            ),
            (
                3,
                "searchShortcut",
                &p.search_shortcut,
                p.active("commandBar"),
            ),
            (4, "micShortcut", &p.mic_shortcut, p.active("micMute")),
            (
                5,
                "layoutShortcut",
                &p.layout_shortcut,
                p.active("windowLayout"),
            ),
            (
                6,
                "switcherShortcut",
                &p.switcher_shortcut,
                p.active("switcher"),
            ),
            (
                7,
                "radialShortcut",
                &p.radial_shortcut,
                p.active("radialMenu"),
            ),
        ] {
            if s.is_empty() || !active {
                continue;
            }
            state[key] =
                json!(parse_key(s).is_some_and(|(m, k)| RegisterHotKey(Some(h), id, m, k).is_ok()));
        }
        state
    }
}
pub fn event_loop(mut f: impl FnMut(Event) -> bool, rx: Receiver<Event>) -> Result<()> {
    unsafe {
        let mut m = MSG::default();
        loop {
            let ret = GetMessageW(&mut m, None, 0, 0).0;
            if ret <= 0 {
                break;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            for _ in 0..128 {
                let Ok(e) = rx.try_recv() else { break };
                if !f(e) {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}
pub fn report(error: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(error),
            w!("Exavier"),
            MB_OK | MB_ICONERROR,
        );
    }
}
pub fn open(target: &str) -> Result<()> {
    unsafe {
        if target.is_empty() || target.contains('\0') {
            bail!("Choose a valid destination.")
        }
        let r = ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(target),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        (r.0 as isize > 32)
            .then_some(())
            .context("Windows could not open this destination.")?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepted_routes_are_closed_and_round_trip() {
        for name in [
            "--panel",
            "--settings",
            "--quick",
            "--command",
            "--spotify",
            "--ai",
            "--reader",
            "--quit",
            "something else",
        ] {
            let value = Launch::parse(name);
            assert_eq!(Launch::from_id(value as usize), Some(value));
        }
        assert_eq!(Launch::from_id(usize::MAX), None);
        assert_eq!(Launch::parse("not a command"), Launch::Default);
    }
    #[test]
    fn no_plain_typing_shortcuts() {
        assert!(parse_key("X").is_none() && parse_key("Shift+X").is_none());
        assert!(parse_key("Ctrl+Alt+Space").is_some());
        assert!(parse_key("Ctrl+X+Y").is_none() && parse_key("Alt+Tab").is_none());
    }
}

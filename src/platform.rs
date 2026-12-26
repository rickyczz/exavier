// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{desktop, prefs::Preferences, shell};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    ffi::OsString,
    fs,
    mem::size_of,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr,
    time::{Instant, UNIX_EPOCH},
};
use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Devices::Display::*,
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            Com::CoTaskMemFree,
            DataExchange::*,
            Memory::*,
            Ole::{CF_HDROP, CF_UNICODETEXT},
            Registry::*,
        },
        UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

pub fn choose(h: HWND, save_as: Option<&str>, kind: &str) -> Option<PathBuf> {
    unsafe {
        let (label, patterns, extension) = match kind {
            "convert-json" => ("JSON array", "*.json", "json"),
            "convert-csv" => ("Comma-separated values", "*.csv", "csv"),
            "convert-tsv" => ("Tab-separated values", "*.tsv", "tsv"),
            "convert-txt" => ("Plain text", "*.txt", "txt"),
            "convert-rtf" => ("Rich text", "*.rtf", "rtf"),
            "convert-md" => ("Markdown", "*.md", "md"),
            "convert-html" => ("HTML page", "*.html", "html"),
            "calendar" => ("iCalendar", "*.ics", "ics"),
            "jsonl" => ("Session log", "*.jsonl", "jsonl"),
            "database" => ("OpenCode database", "*.db;*.sqlite;*.sqlite3", "db"),
            "json" => ("Exavier settings", "*.json", "json"),
            "text" => ("Text or Markdown", "*.txt;*.md;*.textream", "txt"),
            "video" => ("Video", "*.mp4;*.mov;*.m4v;*.mkv;*.webm;*.avi", "mp4"),
            "mp4" => ("MP4 video", "*.mp4", "mp4"),
            "webm" => ("WebM video", "*.webm", "webm"),
            "gif" => ("Animated GIF", "*.gif", "gif"),
            "png" => ("PNG image", "*.png", "png"),
            "jpeg" => ("JPEG image", "*.jpg;*.jpeg", "jpg"),
            "webp" => ("WebP image", "*.webp", "webp"),
            _ => ("Files", "*.*", ""),
        };
        let filter: Vec<u16> = format!("{label}\0{patterns}\0All files\0*.*\0\0")
            .encode_utf16()
            .collect();
        let ext = HSTRING::from(extension);
        let mut buf = vec![0u16; 32768];
        if let Some(name) = save_as {
            for (o, c) in buf.iter_mut().take(220).zip(name.encode_utf16()) {
                *o = c;
            }
        }
        let mut dlg = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: h,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            nFilterIndex: 1,
            lpstrFile: PWSTR(buf.as_mut_ptr()),
            nMaxFile: buf.len() as u32,
            lpstrDefExt: PCWSTR(ext.as_ptr()),
            Flags: OFN_EXPLORER
                | OFN_PATHMUSTEXIST
                | OFN_NOCHANGEDIR
                | OFN_DONTADDTORECENT
                | if save_as.is_some() {
                    OFN_OVERWRITEPROMPT
                } else {
                    OFN_FILEMUSTEXIST
                },
            ..Default::default()
        };
        let ok = if save_as.is_some() {
            GetSaveFileNameW(&mut dlg)
        } else {
            GetOpenFileNameW(&mut dlg)
        };
        if !ok.as_bool() {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0)?;
        Some(PathBuf::from(OsString::from_wide(&buf[..n])))
    }
}
pub fn small_file(path: &Path, max: u64) -> Result<Vec<u8>> {
    ensure!(
        path.is_file() && path.metadata()?.len() <= max,
        "Choose a file under {} KB.",
        max / 1024
    );
    Ok(fs::read(path)?)
}
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
pub fn startup() -> bool {
    unsafe {
        let mut size = 0;
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            w!("Exavier"),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
            && size > 2
    }
}
pub fn set_startup(enabled: bool) -> Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            RUN,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let r = if enabled {
            let mut val: Vec<u16> = vec![34];
            val.extend(std::env::current_exe()?.as_os_str().encode_wide());
            val.extend("\"\0".encode_utf16());
            RegSetValueExW(
                key,
                w!("Exavier"),
                Some(0),
                REG_SZ,
                Some(std::slice::from_raw_parts(
                    val.as_ptr().cast(),
                    val.len() * 2,
                )),
            )
        } else {
            RegDeleteValueW(key, w!("Exavier"))
        };
        let _ = RegCloseKey(key);
        if r != ERROR_FILE_NOT_FOUND {
            r.ok()?
        }
        Ok(())
    }
}
pub fn downloads_dir() -> Result<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None)?;
        let r = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(r))
    }
}
pub fn downloads() -> Result<(Vec<PathBuf>, Value)> {
    let mut entries = fs::read_dir(downloads_dir()?)?
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            if !m.is_file()
                || e.file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("desktop.ini")
            {
                return None;
            }
            Some((
                m.modified()
                    .ok()?
                    .duration_since(UNIX_EPOCH)
                    .ok()?
                    .as_secs(),
                m.len(),
                e.path(),
            ))
        })
        .collect::<Vec<_>>();
    entries.sort_by_key(|x| std::cmp::Reverse(x.0));
    entries.truncate(24);
    let display=Value::Array(entries.iter().map(|(time,n,p)|json!({"name":p.file_name().unwrap_or_default().to_string_lossy(),"time":time,"size":n})).collect());
    Ok((entries.into_iter().map(|e| e.2).collect(), display))
}
/// Select a path in Explorer. Never execute files dragged to a shelf or in Downloads.
pub fn reveal(path: &Path) -> Result<()> {
    unsafe {
        if !path.exists() {
            bail!("The file is no longer there.")
        }
        let mut pidl = ptr::null_mut();
        SHParseDisplayName(&HSTRING::from(path.as_os_str()), None, &mut pidl, 0, None)?;
        let r = SHOpenFolderAndSelectItems(pidl, None, 0);
        CoTaskMemFree(Some(pidl.cast()));
        r?;
        Ok(())
    }
}
// Query only the Windows protocol association. Neither player needs an
// account token in Exavier. Never request a playlist or song from a service.
pub(crate) fn spotify_desktop_available() -> bool {
    [
        ASSOCSTR_PROGID,
        ASSOCSTR_FRIENDLYAPPNAME,
        ASSOCSTR_EXECUTABLE,
    ]
    .iter()
    .any(|key| {
        let mut count = 0;
        let status = unsafe {
            AssocQueryStringW(
                ASSOCF_IS_PROTOCOL,
                *key,
                w!("spotify"),
                PCWSTR::null(),
                None,
                &mut count,
            )
        };
        status.is_ok() && count > 1
    })
}

// Resolve the route *before* committing the selection. A failed protocol
// launch must never leave a web player filtered out as 'Spotify only'.
pub(crate) fn open_spotify(
    try_desktop: bool,
    mut launch: impl FnMut(&str) -> Result<()>,
) -> Result<&'static str> {
    if try_desktop && launch("spotify:").is_ok() {
        return Ok("spotify");
    }
    launch("https://open.spotify.com/")?;
    Ok("current")
}

#[test]
fn spotify_browser_and_failed_launch_routes() {
    let mut attempts = Vec::new();
    let route = open_spotify(true, |uri| {
        attempts.push(uri.to_string());
        Ok(())
    })
    .unwrap();
    assert_eq!(route, "spotify");
    assert_eq!(attempts, ["spotify:"]);
    attempts.clear();
    let route = open_spotify(true, |uri| {
        attempts.push(uri.to_string());
        ensure!(!uri.starts_with("spotify:"), "No desktop handler");
        Ok(())
    })
    .unwrap();
    assert_eq!(route, "current");
    assert_eq!(attempts, ["spotify:", "https://open.spotify.com/"]);
    attempts.clear();
    let route = open_spotify(false, |uri| {
        attempts.push(uri.to_string());
        Ok(())
    })
    .unwrap();
    assert_eq!(route, "current");
    assert_eq!(attempts, ["https://open.spotify.com/"]);
    assert!(open_spotify(true, |_| bail!("Could not launch")).is_err());
}
pub fn launch(name: &str, dir: &Path) -> Result<()> {
    let target = match name {
        "languages" => "ms-settings:regionlanguage",
        "record" => {
            let down = KEYBD_EVENT_FLAGS(0);
            let r = VIRTUAL_KEY(0x52);
            return send_keys(&[
                key(VK_LWIN, 0, down),
                key(VK_SHIFT, 0, down),
                key(r, 0, down),
                key(r, 0, KEYEVENTF_KEYUP),
                key(VK_SHIFT, 0, KEYEVENTF_KEYUP),
                key(VK_LWIN, 0, KEYEVENTF_KEYUP),
            ]);
        }
        "capture" => "ms-screenclip:",
        "snip" => "ms-ScreenSketch:",
        "store" => "ms-windows-store://downloadsandupdates",
        "power" => "ms-settings:powersleep",
        "sound" => "ms-settings:sound",
        "mixer" => "ms-settings:apps-volume",
        "micPrivacy" => "ms-settings:privacy-microphone",
        "network" => "ms-settings:network-status",
        "storage" => "ms-settings:storagesense",
        "temp" => "ms-settings:storagesense",
        "apps" => "ms-settings:appsfeatures",
        "updates" => "ms-settings:windowsupdate",
        "display" => "ms-settings:display",
        "notifications" => "ms-settings:notifications",
        "bluetooth" => "ms-settings:bluetooth",
        "theme" => "ms-settings:personalization",
        "input" => "ms-settings:mousetouchpad",
        "upstream" => "https://github.com/vorssaint/vorssaint-utils",
        "data" => return shell::open(&dir.to_string_lossy()),
        "downloads" => return shell::open(&downloads_dir()?.to_string_lossy()),
        "licenses" => {
            let exe = std::env::current_exe()?;
            return shell::open(
                &exe.parent()
                    .context("Missing app folder.")?
                    .join("licenses")
                    .to_string_lossy(),
            );
        }
        "taskmgr" | "cleanup" => {
            let exe = if name == "taskmgr" {
                "Taskmgr.exe"
            } else {
                "cleanmgr.exe"
            };
            let folder =
                PathBuf::from(std::env::var_os("SystemRoot").context("Missing Windows root.")?)
                    .join("System32");
            return shell::open(&folder.join(exe).to_string_lossy());
        }
        "taskView" => return shortcut(VK_LWIN, VK_TAB),
        "desktop" => return shortcut(VK_LWIN, VIRTUAL_KEY(0x44)),
        _ => bail!("Unknown Windows action."),
    };
    shell::open(target)
}

struct ClipboardGuard;
impl ClipboardGuard {
    fn open(hwnd: HWND) -> Result<Self> {
        unsafe {
            OpenClipboard(Some(hwnd)).context("The clipboard is busy. Try again.")?;
            Ok(Self)
        }
    }
}
impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
fn copy_wide(h: HWND, format: u32, data: &[u16]) -> Result<()> {
    unsafe {
        let _guard = ClipboardGuard::open(h)?;
        let mem = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data))?;
        let p = GlobalLock(mem);
        if p.is_null() {
            let _ = GlobalFree(Some(mem));
            bail!("Could not allocate clipboard data.")
        }
        ptr::copy_nonoverlapping(data.as_ptr(), p.cast::<u16>(), data.len());
        let _ = GlobalUnlock(mem);
        let r = EmptyClipboard().and_then(|_| SetClipboardData(format, Some(HANDLE(mem.0))));
        if let Err(e) = r {
            let _ = GlobalFree(Some(mem));
            return Err(e.into());
        }
        Ok(())
    }
}
pub fn copy(h: HWND, s: &str) -> Result<()> {
    ensure!(
        !s.contains('\0') && s.len() <= 1_000_000,
        "Clipboard text is too large or invalid."
    );
    let data: Vec<u16> = s.encode_utf16().chain([0]).collect();
    copy_wide(h, CF_UNICODETEXT.0 as u32, &data)
}
fn file_drop(paths: &[&Path]) -> Result<Vec<u16>> {
    ensure!(
        !paths.is_empty() && paths.len() <= 60,
        "Choose 1 to 60 files."
    );
    let header = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        fWide: true.into(),
        ..Default::default()
    };
    let mut data = vec![0u16; size_of::<DROPFILES>() / 2];
    unsafe {
        data.as_mut_ptr()
            .cast::<DROPFILES>()
            .write_unaligned(header)
    }
    for path in paths {
        ensure!(
            path.is_absolute() && !path.as_os_str().encode_wide().any(|v| v == 0),
            "Invalid file reference."
        );
        data.extend(path.as_os_str().encode_wide());
        data.push(0);
    }
    data.push(0);
    Ok(data)
}
pub fn copy_files(h: HWND, paths: &[&Path]) -> Result<()> {
    // CF_HDROP contains Unicode file references only. No cut/move flag.
    ensure!(
        paths.iter().all(|p| p.exists()),
        "A file is no longer there."
    );
    copy_wide(h, CF_HDROP.0 as u32, &file_drop(paths)?)
}
#[cfg(test)]
#[test]
fn shelf_payload_is_unicode_multistring() {
    let a = Path::new(r"C:\Fixture\résumé.pdf");
    let b = Path::new(r"C:\Fixture\報告.pdf");
    let v = file_drop(&[a, b]).unwrap();
    let names = String::from_utf16(&v[size_of::<DROPFILES>() / 2..]).unwrap();
    assert_eq!(names, format!("{}\0{}\0\0", a.display(), b.display()));
    assert!(file_drop(&[Path::new("not-absolute")]).is_err());
}
pub fn read_clip(h: HWND, history: bool) -> Result<String> {
    unsafe {
        let _guard = ClipboardGuard::open(h)?;
        if history {
            for name in [
                w!("ExcludeClipboardContentFromMonitorProcessing"),
                w!("CanIncludeInClipboardHistory"),
                w!("Clipboard Viewer Ignore"),
            ] {
                if IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok() {
                    bail!("Private copy.")
                }
            }
        }
        let mem = HGLOBAL(
            GetClipboardData(CF_UNICODETEXT.0 as u32)
                .context("Copy some text first.")?
                .0,
        );
        let len = GlobalSize(mem) / 2;
        ensure!(
            len > 0 && len <= if history { 64 * 1024 } else { 500_000 },
            "Clipboard text is too large."
        );
        let p = GlobalLock(mem).cast::<u16>();
        ensure!(!p.is_null(), "Could not read clipboard.");
        let all = std::slice::from_raw_parts(p, len);
        let s = String::from_utf16_lossy(&all[..all.iter().position(|&c| c == 0).unwrap_or(len)]);
        let _ = GlobalUnlock(mem);
        Ok(s)
    }
}
#[derive(Default)]
pub struct Clips {
    seq: u32,
    last: Option<Instant>,
    entries: Vec<(String, bool)>,
    listening: bool,
    clearing: bool,
}
impl Clips {
    pub fn sync(&mut self, p: &Preferences) {
        let listen = p.active("clipboardHistory");
        let clear = p.active("autoClear");
        if listen != self.listening || clear != self.clearing {
            self.seq = unsafe { GetClipboardSequenceNumber() };
            self.last = None;
            self.listening = listen;
            self.clearing = clear;
        }
        if !listen {
            self.entries.clear()
        }
        self.entries.truncate(p.clipboard_limit as usize);
    }
    pub fn value(&self) -> Value {
        Value::Array(
            self.entries
                .iter()
                .map(|(text, pin)| json!({"text":text,"pin":pin}))
                .collect(),
        )
    }
    pub fn change(&mut self, action: &str, i: usize) {
        match action {
            "clear" => self.entries.clear(),
            "delete" if i < self.entries.len() => {
                self.entries.remove(i);
            }
            "pin" if i < self.entries.len() => {
                self.entries[i].1 = !self.entries[i].1;
                self.entries.sort_by_key(|e| !e.1);
            }
            _ => (),
        }
    }
    pub fn tick(&mut self, h: HWND, p: &Preferences) -> bool {
        unsafe {
            if !self.listening && !self.clearing {
                return false;
            }
            let seq = GetClipboardSequenceNumber();
            if seq == 0 {
                return false;
            }
            if seq != self.seq {
                self.seq = seq;
                self.last = Some(Instant::now());
                if self.listening {
                    if let Ok(s) = read_clip(h, true) {
                        if s.trim().is_empty() {
                            return false;
                        }
                        if self.entries.iter().any(|e| e.1 && e.0 == s) {
                            return false;
                        }
                        self.entries.retain(|e| e.0 != s);
                        let i = self.entries.partition_point(|e| e.1);
                        self.entries.insert(i, (s, false));
                        self.entries.truncate(p.clipboard_limit as usize);
                        return true;
                    }
                }
            }
            if self.clearing
                && self
                    .last
                    .is_some_and(|t| t.elapsed().as_secs() >= p.clear_minutes as u64 * 60)
            {
                if let Ok(_guard) = ClipboardGuard::open(h) {
                    if GetClipboardSequenceNumber() == self.seq {
                        let _ = EmptyClipboard();
                        self.seq = GetClipboardSequenceNumber();
                        self.last = None;
                    }
                }
            }
            false
        }
    }
}
fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}
fn send_keys(keys: &[INPUT]) -> Result<()> {
    ensure!(
        unsafe { SendInput(keys, size_of::<INPUT>() as i32) } as usize == keys.len(),
        "Windows refused this shortcut."
    );
    Ok(())
}
fn shortcut(modifier: VIRTUAL_KEY, k: VIRTUAL_KEY) -> Result<()> {
    send_keys(&[
        key(modifier, 0, KEYBD_EVENT_FLAGS(0)),
        key(k, 0, KEYBD_EVENT_FLAGS(0)),
        key(k, 0, KEYEVENTF_KEYUP),
        key(modifier, 0, KEYEVENTF_KEYUP),
    ])
}
pub fn paste_plain(hwnd: HWND, text: &str) -> Result<()> {
    unsafe {
        ensure!(
            desktop::allowed(hwnd),
            "Select a text field in the target window first."
        );
        ensure!(
            text.encode_utf16().count() <= 16000,
            "Plain paste is limited to 16,000 characters."
        );
        ensure!(
            SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd,
            "The destination could not receive focus."
        );
        let mut keys = Vec::new();
        for ch in text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .encode_utf16()
        {
            let code = if ch == 10 { 13 } else { ch };
            keys.push(key(VIRTUAL_KEY(0), code, KEYEVENTF_UNICODE));
            keys.push(key(
                VIRTUAL_KEY(0),
                code,
                KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
            ));
        }
        for batch in keys.chunks(256) {
            ensure!(
                GetForegroundWindow() == hwnd,
                "Paste stopped because the active window changed."
            );
            send_keys(batch)?;
        }
        Ok(())
    }
}

pub fn pixel() -> Option<[u8; 3]> {
    unsafe {
        let p = desktop::cursor();
        let dc = GetDC(None);
        if dc.is_invalid() {
            return None;
        }
        let c = GetPixel(dc, p.x, p.y).0;
        ReleaseDC(None, dc);
        (c != u32::MAX).then_some([c as u8, (c >> 8) as u8, (c >> 16) as u8])
    }
}
pub fn pressed(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) < 0 }
}

pub fn mouse() -> Value {
    unsafe {
        let mut props = [0i32; 3];
        let mut lines = 0u32;
        let _ = SystemParametersInfoW(
            SPI_GETMOUSE,
            0,
            Some(props.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let _ = SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            Some((&mut lines as *mut u32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        json!({"acceleration":props[2]!=0,"lines":lines})
    }
}
#[derive(Default)]
pub struct Pointer {
    old: Option<[i32; 3]>,
    lines: Option<u32>,
    last_state: Option<bool>,
    last_lines: Option<u32>,
}
impl Pointer {
    pub fn acceleration(&mut self, on: bool) -> Result<()> {
        unsafe {
            let mut a = [0i32; 3];
            SystemParametersInfoW(
                SPI_GETMOUSE,
                0,
                Some(a.as_mut_ptr().cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )?;
            self.old.get_or_insert(a);
            a[2] = i32::from(on);
            SystemParametersInfoW(
                SPI_SETMOUSE,
                0,
                Some(a.as_mut_ptr().cast()),
                SPIF_SENDCHANGE,
            )?;
            self.last_state = Some(on);
            Ok(())
        }
    }
    pub fn scroll(&mut self, lines: u32) -> Result<()> {
        unsafe {
            ensure!((1..=30).contains(&lines), "Choose between 1 and 30 lines.");
            self.lines
                .get_or_insert(mouse()["lines"].as_u64().unwrap_or(3) as u32);
            SystemParametersInfoW(SPI_SETWHEELSCROLLLINES, lines, None, SPIF_SENDCHANGE)?;
            self.last_lines = Some(lines);
            Ok(())
        }
    }
    pub fn sync(&mut self, p: Option<&Preferences>) {
        unsafe {
            if !p.is_some_and(|s| s.active("mouseAcceleration")) {
                if let Some(mut prev) = self.old.take() {
                    if mouse()["acceleration"].as_bool() == self.last_state {
                        let _ = SystemParametersInfoW(
                            SPI_SETMOUSE,
                            0,
                            Some(prev.as_mut_ptr().cast()),
                            SPIF_SENDCHANGE,
                        );
                    }
                }
            }
            if !p.is_some_and(|s| s.active("scrollSpeed")) {
                if let Some(prev) = self.lines.take() {
                    if mouse()["lines"].as_u64() == self.last_lines.map(u64::from) {
                        let _ = SystemParametersInfoW(
                            SPI_SETWHEELSCROLLLINES,
                            prev,
                            None,
                            SPIF_SENDCHANGE,
                        );
                    }
                }
            }
        }
    }
}
impl Drop for Pointer {
    fn drop(&mut self) {
        self.sync(None)
    }
}

pub fn brightness(change: Option<(usize, u32)>) -> Result<Value> {
    unsafe {
        let mut results = vec![];
        let mut applied = false;
        for (i, screen) in desktop::screens().iter().enumerate() {
            let mut n = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(screen.display, &mut n).is_err()
                || n == 0
                || n > 16
            {
                continue;
            }
            let mut monitors = vec![PHYSICAL_MONITOR::default(); n as usize];
            if GetPhysicalMonitorsFromHMONITOR(screen.display, &mut monitors).is_err() {
                continue;
            }
            for m in &monitors {
                let (mut low, mut current, mut high) = (0, 0, 0);
                let name = m.szPhysicalMonitorDescription;
                let name = String::from_utf16_lossy(
                    &name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())],
                );
                let handle = m.hPhysicalMonitor;
                let supported = GetMonitorBrightness(handle, &mut low, &mut current, &mut high)
                    != 0
                    && high > low;
                if let Some((target, value)) = change {
                    if supported && results.len() == target {
                        let v = low + (((high - low) as u64 * value.min(100) as u64) / 100) as u32;
                        applied = SetMonitorBrightness(handle, v) != 0;
                        if applied {
                            current = v
                        }
                    }
                }
                results.push(json!({"display":i+1,"name":name,"value":supported.then(||(current.saturating_sub(low)as f64*100./(high-low)as f64).round())}));
            }
            let _ = DestroyPhysicalMonitors(&monitors);
        }
        if change.is_some() && !applied {
            bail!("That monitor rejected the brightness change.")
        }
        Ok(Value::Array(results))
    }
}

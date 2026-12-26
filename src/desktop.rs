// SPDX-License-Identifier: GPL-3.0-or-later
//! All coordinates crossing Win32 are physical pixels. WebView dimensions are
//! logical pixels. Every placement uses the chosen monitor's work area and DPI.
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    mem::size_of,
    time::{Duration, Instant},
};
use windows::{
    core::BOOL,
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::{Dwm::*, Gdi::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

#[derive(Debug, Copy, Clone)]
pub struct Screen {
    pub area: RECT,
    pub dpi: u32,
    pub display: HMONITOR,
    pub primary: bool,
}
impl Screen {
    pub fn read(m: HMONITOR) -> Self {
        unsafe {
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let ok = GetMonitorInfoW(m, &mut info).as_bool();
            let mut x = 96;
            let mut y = 96;
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            Self {
                area: if ok {
                    info.rcWork
                } else {
                    RECT {
                        left: 0,
                        top: 0,
                        right: 1280,
                        bottom: 720,
                    }
                },
                dpi: x.clamp(72, 768),
                display: m,
                primary: info.dwFlags & 1 != 0,
            }
        }
    }
    pub fn point(pt: POINT) -> Self {
        unsafe { Self::read(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST)) }
    }
    pub fn window(h: HWND) -> Self {
        unsafe { Self::read(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)) }
    }
    pub fn px(self, n: i32) -> i32 {
        (n * (self.dpi as i32) + 48) / 96
    }
    pub fn width(self) -> i32 {
        self.area.right - self.area.left
    }
    pub fn height(self) -> i32 {
        self.area.bottom - self.area.top
    }
    pub fn fit(self, x: i32, y: i32, w: i32, h: i32, gap: i32) -> RECT {
        let gap = gap.clamp(0, (self.height().min(self.width()) / 8).max(0));
        let width = w.clamp(1, (self.width() - gap * 2).max(1));
        let height = h.clamp(1, (self.height() - gap * 2).max(1));
        let x = x.clamp(self.area.left + gap, self.area.right - width - gap);
        let y = y.clamp(self.area.top + gap, self.area.bottom - height - gap);
        RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        }
    }
    pub fn center(self, w: i32, h: i32) -> RECT {
        self.fit(
            self.area.left + (self.width() - w) / 2,
            self.area.top + (self.height() - h) / 2,
            w,
            h,
            self.px(8),
        )
    }
    pub fn panel(
        self,
        width: i32,
        height: i32,
        anchor: Option<POINT>,
        position: Option<[i32; 2]>,
        edge: &str,
    ) -> RECT {
        if position.is_some() || edge == "tray" {
            return self.anchored(width, height, anchor, position);
        }
        let pad = self.px(10);
        let left = self.area.left + pad;
        let right = self.area.right - width - pad;
        let top = self.area.top + pad;
        let bottom = self.area.bottom - height - pad;
        let (x, y) = match edge {
            "topLeft" => (left, top),
            "topRight" => (right, top),
            "bottomLeft" => (left, bottom),
            "bottomRight" => (right, bottom),
            "cursor" => {
                let pt = anchor.unwrap_or_else(cursor);
                (
                    if pt.x + width + pad > self.area.right {
                        pt.x - width - pad
                    } else {
                        pt.x + pad
                    },
                    if pt.y + height + pad > self.area.bottom {
                        pt.y - height - pad
                    } else {
                        pt.y + pad
                    },
                )
            }
            _ => return self.center(width, height),
        };
        self.fit(x, y, width, height, pad)
    }
    /// Fractional travel within a monitor's usable space keeps a free-dragged
    /// island on the same edge when it expands or when display DPI changes.
    pub fn island(self, width: i32, height: i32, dock: &str, point: [u16; 2], margin: i32) -> RECT {
        let margin = if dock == "free" {
            0
        } else {
            margin
                .max(0)
                .min(((self.width() - width) / 2).max(0))
                .min(((self.height() - height) / 2).max(0))
        };
        let width = width.max(1).min(self.width().max(1));
        let height = height.max(1).min(self.height().max(1));
        let [rx, ry] = match dock {
            "topLeft" => [0, 0],
            "topRight" => [10000, 0],
            "left" => [0, 5000],
            "center" => [5000, 5000],
            "right" => [10000, 5000],
            "bottomLeft" => [0, 10000],
            "bottom" => [5000, 10000],
            "bottomRight" => [10000, 10000],
            "free" => point,
            _ => [5000, 0],
        };
        let axis = |range: i32, k: u16| {
            ((range.max(0) as i64 * k.min(10000) as i64 + 5000) / 10000) as i32
        };
        self.fit(
            self.area.left + margin + axis(self.width() - width - margin * 2, rx),
            self.area.top + margin + axis(self.height() - height - margin * 2, ry),
            width,
            height,
            0,
        )
    }
    pub fn island_point(self, bounds: RECT) -> [u16; 2] {
        let axis = |d: i32, available: i32| {
            if available <= 0 {
                5000
            } else {
                ((d.clamp(0, available) as i64 * 10000 + available as i64 / 2) / available as i64)
                    as u16
            }
        };
        [
            axis(
                bounds.left - self.area.left,
                self.width() - (bounds.right - bounds.left),
            ),
            axis(
                bounds.top - self.area.top,
                self.height() - (bounds.bottom - bounds.top),
            ),
        ]
    }
    pub fn anchored(
        self,
        w: i32,
        h: i32,
        anchor: Option<POINT>,
        position: Option<[i32; 2]>,
    ) -> RECT {
        let pad = self.px(10);
        let mut x = self.area.right - w - pad;
        let mut y = self.area.bottom - h - pad;
        if let Some([left, top]) = position {
            x = left;
            y = top;
        } else if let Some(pt) = anchor {
            x = pt.x - w / 2;
            if pt.y <= self.area.top + pad {
                y = self.area.top + pad;
            } else if pt.y >= self.area.bottom - pad {
                y = self.area.bottom - h - pad;
            } else if pt.x <= self.area.left + pad {
                x = self.area.left + pad;
                y = pt.y - h / 2
            } else if pt.x >= self.area.right - pad {
                x = self.area.right - w - pad;
                y = pt.y - h / 2
            } else {
                y = if pt.y > self.area.top + self.height() / 2 {
                    pt.y - h - pad
                } else {
                    pt.y + pad
                };
            }
        }
        self.fit(x, y, w, h, pad)
    }
}
pub fn screens() -> Vec<Screen> {
    unsafe extern "system" fn visit(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let v = &mut *(data.0 as *mut Vec<Screen>);
        v.push(Screen::read(m));
        BOOL(1)
    }
    let mut list = Vec::<Screen>::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(visit),
            LPARAM((&mut list as *mut Vec<Screen>) as isize),
        );
    }
    if list.is_empty() {
        list.push(Screen::point(POINT::default()));
    }
    list.sort_by_key(|s| (!s.primary, s.area.left, s.area.top));
    list
}
pub fn screen_list() -> Value {
    Value::Array(screens().iter().enumerate().map(|(i,s)|json!({"name":format!("Display {} · {} × {}{}",i+1,s.width(),s.height(),if s.primary{" · Primary"}else{""}),"dpi":s.dpi})).collect())
}
pub fn cursor() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}
pub fn rect(h: HWND) -> Result<RECT> {
    let mut r = RECT::default();
    unsafe {
        GetWindowRect(h, &mut r)?;
    }
    Ok(r)
}
pub fn place(h: HWND, r: RECT) -> Result<()> {
    unsafe {
        SetWindowPos(
            h,
            None,
            r.left,
            r.top,
            (r.right - r.left).max(1),
            (r.bottom - r.top).max(1),
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        )?;
        Ok(())
    }
}
pub fn class_name(h: HWND) -> String {
    let mut s = [0; 256];
    let n = unsafe { GetClassNameW(h, &mut s) };
    String::from_utf16_lossy(&s[..n as usize])
}
pub fn title(h: HWND) -> String {
    let mut s = [0; 512];
    let n = unsafe { GetWindowTextW(h, &mut s) };
    String::from_utf16_lossy(&s[..n as usize])
}
pub fn pid(h: HWND) -> u32 {
    let mut id = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut id));
    }
    id
}
pub fn allowed(h: HWND) -> bool {
    unsafe {
        if h.0.is_null()
            || !IsWindowVisible(h).as_bool()
            || pid(h) == std::process::id()
            || h == GetShellWindow()
        {
            return false;
        }
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return false;
        }
        if GetWindow(h, GW_OWNER).is_ok() && style & WS_EX_APPWINDOW.0 == 0 {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
        if cloaked != 0
            || matches!(
                class_name(h).as_str(),
                "Shell_TrayWnd"
                    | "Progman"
                    | "WorkerW"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
            )
        {
            return false;
        }
        !title(h).trim().is_empty()
    }
}
pub fn foreground() -> Option<HWND> {
    unsafe {
        let h = GetForegroundWindow();
        allowed(h).then_some(h)
    }
}
fn region(area: RECT, key: &str) -> Option<RECT> {
    let w = area.right - area.left;
    let h = area.bottom - area.top;
    let (left, top, right, bottom) = match key {
        "left" => (0, 0, 3, 6),
        "right" => (3, 0, 6, 6),
        "top" => (0, 0, 6, 3),
        "bottom" => (0, 3, 6, 6),
        "tl" => (0, 0, 3, 3),
        "tr" => (3, 0, 6, 3),
        "bl" => (0, 3, 3, 6),
        "br" => (3, 3, 6, 6),
        "first" => (0, 0, 2, 6),
        "second" => (2, 0, 4, 6),
        "third" => (4, 0, 6, 6),
        "twoLeft" => (0, 0, 4, 6),
        "twoRight" => (2, 0, 6, 6),
        "fill" => (0, 0, 6, 6),
        "six1" => (0, 0, 2, 3),
        "six2" => (2, 0, 4, 3),
        "six3" => (4, 0, 6, 3),
        "six4" => (0, 3, 2, 6),
        "six5" => (2, 3, 4, 6),
        "six6" => (4, 3, 6, 6),
        _ => return None,
    };
    Some(RECT {
        left: area.left + w * left / 6,
        top: area.top + h * top / 6,
        right: area.left + w * right / 6,
        bottom: area.top + h * bottom / 6,
    })
}
fn snapshot(h: HWND) -> Result<WINDOWPLACEMENT> {
    let mut wp = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { GetWindowPlacement(h, &mut wp)? }
    Ok(wp)
}
#[derive(Default)]
pub struct WindowTools {
    preview: Option<crate::preview::Preview>,
    icons: crate::app_icon::Icons,
    handles: HashMap<String, (HWND, u32)>,
    original: HashMap<String, WINDOWPLACEMENT>,
    pub previous: Option<HWND>,
    hover: Option<(HWND, Instant)>,
}
impl WindowTools {
    pub fn stop_preview(&mut self) {
        self.preview = None;
    }
    pub fn preview_bounds(&mut self) -> Option<RECT> {
        let bounds = self.preview.as_ref()?.bounds();
        if bounds.is_none() {
            self.stop_preview();
        }
        bounds
    }
    pub fn show_preview(&mut self, owner: HWND, id: &str) -> Result<()> {
        self.stop_preview();
        let (h, process) = self
            .handles
            .get(id)
            .copied()
            .context("Choose an open window.")?;
        self.preview = Some(crate::preview::Preview::show(owner, h, process)?);
        Ok(())
    }
    pub fn clear(&mut self) {
        self.stop_preview();
        self.handles.clear();
        self.original.clear();
        self.icons = crate::app_icon::Icons::default();
        self.hover = None
    }
    pub fn list(&mut self) -> Value {
        unsafe {
            unsafe extern "system" fn each(h: HWND, p: LPARAM) -> BOOL {
                if allowed(h) {
                    (*(p.0 as *mut Vec<HWND>)).push(h);
                }
                BOOL(1)
            }
            let mut all = Vec::<HWND>::new();
            let _ = EnumWindows(Some(each), LPARAM((&mut all as *mut Vec<HWND>) as isize));
            self.handles.clear();
            let monitors = screens();
            let mut rows = vec![];
            all.sort_by_key(|h| Some(*h) != self.previous);
            for h in all.into_iter().take(200) {
                let id = format!("{:x}-{}", h.0 as usize, pid(h));
                self.handles.insert(id.clone(), (h, pid(h)));
                let which = monitors
                    .iter()
                    .position(|s| s.display == Screen::window(h).display)
                    .unwrap_or(0)
                    + 1;
                let path = crate::app_icon::path(pid(h));
                let app = path.as_deref().map(crate::app_icon::label);
                let icon = path.as_deref().and_then(|s| self.icons.image(s));
                rows.push(json!({"id":id,"app":app,"icon":icon,"title":title(h),"display":which,"minimized":IsIconic(h).as_bool(),"maximized":IsZoomed(h).as_bool(),"canUndo":self.original.contains_key(&id)}));
            }
            self.original.retain(|k, _| self.handles.contains_key(k));
            Value::Array(rows)
        }
    }
    pub fn act(&mut self, id: &str, cmd: &str) -> Result<()> {
        self.stop_preview();
        unsafe {
            let (h, proc) = self
                .handles
                .get(id)
                .copied()
                .context("Choose an open window.")?;
            if !allowed(h) || proc != pid(h) {
                bail!("That window has closed. Refresh the list.")
            }
            match cmd {
                "close" => PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0))?,
                "minimize" => {
                    let _ = ShowWindowAsync(h, SW_MINIMIZE);
                }
                "maximize" => {
                    let _ = ShowWindowAsync(h, SW_MAXIMIZE);
                }
                "restore" => {
                    let _ = ShowWindowAsync(h, SW_RESTORE);
                }
                "activate" => {
                    if IsIconic(h).as_bool() {
                        let _ = ShowWindowAsync(h, SW_RESTORE);
                    }
                    if !SetForegroundWindow(h).as_bool() {
                        bail!("Windows did not allow this app to take focus.")
                    }
                }
                "undo" => {
                    let original = self
                        .original
                        .get(id)
                        .context("No saved layout for this window.")?;
                    SetWindowPlacement(h, original)?;
                    self.original.remove(id);
                }
                _ => {
                    let s = Screen::window(h);
                    let original = snapshot(h)?;
                    let valid_target = region(s.area, cmd);
                    if valid_target.is_none() && !matches!(cmd, "center" | "next" | "prev") {
                        bail!("Unknown window layout.")
                    }
                    if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
                        let _ = ShowWindow(h, SW_RESTORE);
                    }
                    let r = rect(h)?;
                    let mut visual = RECT::default();
                    if DwmGetWindowAttribute(
                        h,
                        DWMWA_EXTENDED_FRAME_BOUNDS,
                        (&mut visual as *mut RECT).cast(),
                        size_of::<RECT>() as u32,
                    )
                    .is_err()
                    {
                        visual = r
                    }
                    let width = visual.right - visual.left;
                    let height = visual.bottom - visual.top;
                    let target = match cmd {
                        "center" => s.center(width, height),
                        "next" | "prev" => {
                            let list = screens();
                            let i = list
                                .iter()
                                .position(|x| x.display == s.display)
                                .unwrap_or(0);
                            let dest = list
                                [(i + if cmd == "prev" { list.len() - 1 } else { 1 }) % list.len()];
                            let scale = dest.dpi as f64 / s.dpi as f64;
                            dest.center(
                                (width as f64 * scale) as i32,
                                (height as f64 * scale) as i32,
                            )
                        }
                        _ => valid_target.unwrap(),
                    };
                    let outer = RECT {
                        left: target.left + (r.left - visual.left),
                        right: target.right + (r.right - visual.right),
                        top: target.top + (r.top - visual.top),
                        bottom: target.bottom + (r.bottom - visual.bottom),
                    };
                    if let Err(e) = place(h, outer) {
                        let _ = SetWindowPlacement(h, &original);
                        return Err(e);
                    }
                    self.original.entry(id.to_string()).or_insert(original);
                }
            }
            Ok(())
        }
    }
    pub fn follow_mouse(&mut self, enabled: bool, delay: u32) {
        unsafe {
            if !enabled {
                self.hover = None;
                return;
            }
            let h = GetAncestor(WindowFromPoint(cursor()), GA_ROOT);
            if h == GetForegroundWindow() || h.0.is_null() {
                self.hover = None;
                return;
            }
            match self.hover {
                Some((p, t)) if p == h => {
                    if t.elapsed() > Duration::from_millis(delay as u64)
                        && allowed(h)
                        && !IsIconic(h).as_bool()
                    {
                        let _ = SetForegroundWindow(h);
                        self.hover = None;
                    }
                }
                _ => self.hover = Some((h, Instant::now())),
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn screen(dpi: u32) -> Screen {
        Screen {
            area: RECT {
                left: -1920,
                right: 0,
                top: -120,
                bottom: 680,
            },
            dpi,
            display: HMONITOR::default(),
            primary: false,
        }
    }
    #[test]
    fn island_preserves_drag_and_edge_on_mixed_dpi() {
        for dpi in [96, 120, 144, 192, 288] {
            let s = screen(dpi);
            for dock in [
                "topLeft",
                "top",
                "topRight",
                "left",
                "center",
                "right",
                "bottomLeft",
                "bottom",
                "bottomRight",
                "free",
            ] {
                let small = s.island(s.px(202), s.px(38), dock, [1749, 7643], s.px(8));
                let restored = s.island(s.px(202), s.px(38), "free", s.island_point(small), 0);
                assert!(
                    (restored.left - small.left).abs() <= 1
                        && (restored.top - small.top).abs() <= 1
                );
                let big = s.island(s.px(640), s.px(390), dock, [1749, 7643], s.px(8));
                assert!(
                    big.left >= s.area.left
                        && big.right <= s.area.right
                        && big.top >= s.area.top
                        && big.bottom <= s.area.bottom
                );
                assert_eq!(big.right - big.left, s.px(640));
                if dock == "top" {
                    assert_eq!(big.left + big.right, s.area.left + s.area.right);
                }
            }
            let corner = s.island(190, 35, "free", [10000, 10000], 24);
            assert_eq!(s.island_point(corner), [10000, 10000]);
        }
    }
    #[test]
    fn tall_panel_respects_taskbar_dpi_and_unplugged_screen() {
        for dpi in [96, 120, 144, 192, 288] {
            let s = screen(dpi);
            let r = s.anchored(s.px(332), s.px(940), None, Some([4400, -8000]));
            assert!(
                r.top >= s.area.top
                    && r.bottom <= s.area.bottom
                    && r.left >= s.area.left
                    && r.right <= s.area.right
            );
            assert_eq!(r.right - r.left, s.px(332));
        }
    }
    #[test]
    fn snaps_tile_odd_resolution_without_gaps() {
        let mut r = screen(144).area;
        r.right -= 1;
        assert_eq!(
            region(r, "first").unwrap().right,
            region(r, "second").unwrap().left
        );
        assert_eq!(
            region(r, "tr").unwrap().left,
            region(r, "tl").unwrap().right
        );
        assert_eq!(region(r, "br").unwrap().bottom, r.bottom);
        assert!(region(r, "unknown").is_none());
    }
}

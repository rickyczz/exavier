// SPDX-License-Identifier: GPL-3.0-or-later
//! A transient, non-activating DWM thumbnail. The compositor presents the
//! source directly. No window contents enter Rust or the WebView.
use crate::desktop::{allowed, pid, rect, Screen};
use anyhow::{ensure, Context, Result};
use std::mem::size_of;
use windows::{
    core::{w, BOOL},
    Win32::{
        Foundation::{HWND, RECT, SIZE},
        Graphics::Dwm::*,
        UI::WindowsAndMessaging::*,
    },
};

fn position(screen: Screen, owner: RECT, native: SIZE) -> Option<RECT> {
    if native.cx < 1 || native.cy < 1 {
        return None;
    }
    let pad = screen.px(10);
    let area = screen.area;
    let (l, t, r, b) = (
        area.left + pad,
        area.top + pad,
        area.right - pad,
        area.bottom - pad,
    );
    // Prefer the sides, then the free space above or below a short panel.
    // Never lay a preview over its owner, even on a small portrait screen.
    [
        (l, t, owner.left - pad, b, 0),
        (owner.right + pad, t, r, b, 1),
        (l, t, r, owner.top - pad, 2),
        (l, owner.bottom + pad, r, b, 3),
    ]
    .into_iter()
    .filter_map(|(x1, y1, x2, y2, edge)| {
        let w = (x2 - x1).min(screen.px(330));
        let h = (y2 - y1).min(screen.px(225));
        if w < screen.px(110) || h < screen.px(82) {
            return None;
        }
        let scale = (w as f64 / native.cx as f64)
            .min(h as f64 / native.cy as f64)
            .min(1.);
        let width = (native.cx as f64 * scale).round() as i32;
        let height = (native.cy as f64 * scale).round() as i32;
        if width < 12 || height < 12 {
            return None;
        }
        let x = match edge {
            0 => x2 - width,
            1 => x1,
            _ => ((owner.left + owner.right - width) / 2).clamp(x1, x2 - width),
        };
        let y = match edge {
            2 => y2 - height,
            3 => y1,
            _ => ((owner.top + owner.bottom - height) / 2).clamp(y1, y2 - height),
        };
        let dest = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let inside = dest.left >= l && dest.top >= t && dest.right <= r && dest.bottom <= b;
        inside.then_some(((width * height, edge < 2), dest))
    })
    .max_by_key(|(score, _)| *score)
    .map(|(_, dst)| dst)
}

pub(crate) struct Preview {
    handle: HWND,
    owner: HWND,
    anchor: RECT,
    source: HWND,
    process: u32,
    token: Option<isize>,
}
impl Preview {
    pub(crate) fn show(owner: HWND, source: HWND, process: u32) -> Result<Self> {
        unsafe {
            ensure!(
                IsWindowVisible(owner).as_bool() && pid(owner) == std::process::id(),
                "The switcher is no longer visible."
            );
            ensure!(
                allowed(source) && pid(source) == process && !IsIconic(source).as_bool(),
                "Restore this window before previewing it."
            );
            let mut affinity = 0;
            if GetWindowDisplayAffinity(source, &mut affinity).is_ok() {
                ensure!(affinity == 0, "Preview is disabled by this app.");
            }
            let anchor = rect(owner)?;
            let handle = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                w!("STATIC"),
                w!("Exavier live window preview"),
                WS_POPUP | WINDOW_STYLE(4), // SS_BLACKRECT, never a child HWND
                anchor.left,
                anchor.top,
                1,
                1,
                Some(owner),
                None,
                None,
                None,
            )?;
            let mut preview = Self {
                handle,
                owner,
                anchor,
                source,
                process,
                token: None,
            };
            let token = DwmRegisterThumbnail(handle, source)
                .context("Preview unavailable for this app.")?;
            preview.token = Some(token);
            let size = DwmQueryThumbnailSourceSize(token)?;
            let dest = position(Screen::window(owner), anchor, size)
                .context("Move the panel to make room for a window preview.")?;
            let (w, h) = (dest.right - dest.left, dest.bottom - dest.top);
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                handle,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
            SetWindowPos(
                handle,
                Some(HWND_TOPMOST),
                dest.left,
                dest.top,
                w,
                h,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )?;
            let properties = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                rcDestination: RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                },
                opacity: 255,
                fVisible: BOOL(1),
                ..Default::default()
            };
            DwmUpdateThumbnailProperties(token, &properties)?;
            let _ = ShowWindow(handle, SW_SHOWNOACTIVATE);
            Ok(preview)
        }
    }
    pub(crate) fn bounds(&self) -> Option<RECT> {
        unsafe {
            if !IsWindowVisible(self.handle).as_bool()
                || !IsWindowVisible(self.owner).as_bool()
                || IsIconic(self.owner).as_bool()
                || rect(self.owner).ok() != Some(self.anchor)
                || !IsWindowVisible(self.source).as_bool()
                || IsIconic(self.source).as_bool()
                || pid(self.source) != self.process
            {
                return None;
            }
            rect(self.handle).ok()
        }
    }
}
impl Drop for Preview {
    fn drop(&mut self) {
        unsafe {
            if let Some(token) = self.token.take() {
                let _ = DwmUnregisterThumbnail(token);
            }
            if IsWindow(Some(self.handle)).as_bool() && pid(self.handle) == std::process::id() {
                let _ = DestroyWindow(self.handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::HMONITOR;
    #[test]
    fn previews_fit_work_area_around_scaled_and_negative_origin_panels() {
        for dpi in [96, 120, 144, 192, 288] {
            let area = RECT {
                left: -1920,
                top: -220,
                right: 0,
                bottom: 820,
            };
            let s = Screen {
                area,
                dpi,
                display: HMONITOR::default(),
                primary: false,
            };
            for side in ["topLeft", "bottomRight", "topRight", "center", "bottomLeft"] {
                let bar = s.panel(s.px(332), s.px(520), None, None, side);
                for (cx, cy) in [(1280, 720), (560, 880), (760, 760)] {
                    let preview = position(s, bar, SIZE { cx, cy }).unwrap();
                    assert!(
                        preview.left >= area.left
                            && preview.top >= area.top
                            && preview.right <= area.right
                            && preview.bottom <= area.bottom
                    );
                    assert!(
                        preview.right < bar.left
                            || preview.left > bar.right
                            || preview.bottom < bar.top
                            || preview.top > bar.bottom
                    );
                    let (w, h) = (preview.right - preview.left, preview.bottom - preview.top);
                    assert!((w * cy - h * cx).abs() <= cx.max(cy));
                }
            }
            assert_eq!(position(s, area, SIZE { cx: 32, cy: 64 }), None);
        }
    }
}

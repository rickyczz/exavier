// SPDX-License-Identifier: GPL-3.0-or-later
//! A Windows notification icon with a live percentage. Draw into a private
//! DIB, then release GDI objects immediately. The shell copies the icon.
use std::{mem::size_of, ptr};
use windows::{
    core::{w, BOOL},
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};

pub struct Badge(pub HICON);
impl Drop for Badge {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

pub fn render(percent: u8, accent: &str) -> Option<Badge> {
    unsafe {
        let edge = GetSystemMetrics(SM_CXSMICON).clamp(16, 96);
        let mem = CreateCompatibleDC(None);
        if mem.is_invalid() {
            return None;
        }
        let spec = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: edge,
                biHeight: -edge,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(mem), &spec, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(mem);
            return None;
        };
        let old = SelectObject(mem, bitmap.into());
        let glyph = percent.min(100).to_string();
        let size = if glyph.len() > 2 {
            edge * 52 / 100
        } else {
            edge * 73 / 100
        };
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            DEFAULT_PITCH.0 as u32,
            w!("Segoe UI"),
        );
        let prev_font = SelectObject(mem, font.into());
        let mask = CreateBitmap(edge, edge, 1, 1, None);
        let result = (|| {
            if mask.is_invalid() || bits.is_null() || font.is_invalid() {
                return None;
            }
            let color = u32::from_str_radix(accent.strip_prefix('#')?, 16).ok()? & 0x00ffffff;
            let [_, r, g, b] = color.to_be_bytes();
            let pale = r as u32 * 299 + g as u32 * 587 + b as u32 * 114 > 148_000;
            let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (edge * edge) as usize);
            pixels.fill(color);
            SetBkMode(mem, TRANSPARENT);
            SetTextColor(mem, COLORREF(if pale { 0x101010 } else { 0xffffff }));
            let mut bounds = RECT {
                left: 0,
                top: 0,
                right: edge,
                bottom: edge,
            };
            let mut text = glyph.encode_utf16().collect::<Vec<_>>();
            DrawTextW(
                mem,
                &mut text,
                &mut bounds,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            let _ = GdiFlush();
            let radius = edge as f32 * 0.225;
            for (i, p) in pixels.iter_mut().enumerate() {
                let x = i as i32 % edge;
                let y = i as i32 / edge;
                let dx = (radius - x.min(edge - 1 - x) as f32 - 0.5).max(0.);
                let dy = (radius - y.min(edge - 1 - y) as f32 - 0.5).max(0.);
                let opacity = (radius + 0.5 - dx.hypot(dy)).clamp(0., 1.);
                let [_, r, g, b] = p.to_be_bytes();
                *p = u32::from_be_bytes([255, r, g, b].map(|c| (opacity * c as f32).round() as u8));
            }
            Some(())
        })();
        SelectObject(mem, prev_font);
        SelectObject(mem, old);
        let icon = result.and_then(|_| {
            CreateIconIndirect(&ICONINFO {
                fIcon: BOOL(1),
                hbmMask: mask,
                hbmColor: bitmap,
                ..Default::default()
            })
            .ok()
        });
        let _ = DeleteObject(mask.into());
        let _ = DeleteObject(font.into());
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(mem);
        icon.map(Badge)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn render_both_contrasts() {
        for value in [0, 9, 10, 64, 99, 100] {
            for accent in ["#0a84ff", "#ebebef", "#171728"] {
                assert!(!super::render(value, accent).unwrap().0.is_invalid());
            }
        }
        assert!(super::render(10, "bad").is_none());
    }
}

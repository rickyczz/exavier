// SPDX-License-Identifier: GPL-3.0-or-later
//! Render the shell's real small icon into a bounded in-memory PNG. Never
//! publish executable paths or process handles to the web presentation layer.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{collections::HashMap, mem::size_of, ptr};
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{
        Foundation::CloseHandle,
        Graphics::Gdi::*,
        Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES,
        System::Threading::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

pub fn path(pid: u32) -> Option<String> {
    unsafe {
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 2048];
        let mut len = buf.len() as u32;
        let res = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        res.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}
pub fn label(path: &str) -> String {
    let file = path.rsplit('\\').next().unwrap_or(path);
    let name = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file);
    match name.to_lowercase().as_str() {
        "msedge" => "Edge".into(),
        "chrome" => "Chrome".into(),
        "msedgewebview2" => "WebView".into(),
        "firefox" => "Firefox".into(),
        "spotify" => "Spotify".into(),
        "discord" => "Discord".into(),
        "vivaldi" => "Vivaldi".into(),
        "explorer" => "File Explorer".into(),
        "windowsterminal" => "Terminal".into(),
        "code" => "Visual Studio Code".into(),
        "ms-teams" => "Teams".into(),
        "notepad" => "Notepad".into(),
        _ => name.to_string(),
    }
}
#[derive(Default)]
pub struct Icons(HashMap<String, Option<String>>);
impl Icons {
    pub fn image(&mut self, path: &str) -> Option<String> {
        if path.is_empty() || path.starts_with('\\') || path.len() >= 260 {
            return None;
        }
        if self.0.len() >= 192 {
            self.0.clear();
        }
        self.0
            .entry(path.to_owned())
            .or_insert_with(|| encode(path))
            .clone()
    }
}
fn encode(path: &str) -> Option<String> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        let options = SHGFI_ICON | SHGFI_LARGEICON;
        if SHGetFileInfoW(
            &HSTRING::from(path),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            options,
        ) == 0
            || info.hIcon.is_invalid()
        {
            return None;
        }
        let result = draw(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        let pixels = result?;
        let mut data = vec![];
        {
            let mut encoder = png::Encoder::new(&mut data, EDGE as u32, EDGE as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(&pixels).ok()?;
        }
        Some(format!("data:image/png;base64,{}", STANDARD.encode(data)))
    }
}
const EDGE: i32 = 32;
const LEN: usize = (EDGE * EDGE * 4) as usize;
unsafe fn draw(icon: HICON) -> Option<Vec<u8>> {
    let mem = CreateCompatibleDC(None);
    if mem.is_invalid() {
        return None;
    }
    let spec = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: EDGE,
            biHeight: -EDGE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut ptr = ptr::null_mut();
    let Ok(bmp) = CreateDIBSection(Some(mem), &spec, DIB_RGB_COLORS, &mut ptr, None, 0) else {
        let _ = DeleteDC(mem);
        return None;
    };
    let old = SelectObject(mem, bmp.into());
    let on_color = |background: u8| -> Option<Vec<u8>> {
        if ptr.is_null() {
            return None;
        }
        ptr::write_bytes(ptr as *mut u8, background, LEN);
        DrawIconEx(mem, 0, 0, icon, EDGE, EDGE, 0, None, DI_NORMAL).ok()?;
        let _ = GdiFlush();
        Some(std::slice::from_raw_parts(ptr as *const u8, LEN).to_vec())
    };
    let black = on_color(0);
    let white = on_color(255);
    SelectObject(mem, old);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(mem);
    // Alpha from the difference between two backgrounds supports both legacy
    // masked icons and newer icons with premultiplied alpha.
    let mut rgba = black?;
    for (b, w) in rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(white?.as_chunks::<4>().0)
    {
        b[3] = 255 - w[1].saturating_sub(b[1]);
        b.swap(0, 2);
        if b[3] != 0 {
            let alpha = b[3] as u16;
            for channel in &mut b[..3] {
                *channel = ((*channel as u16 * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    Some(rgba)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_shell_icon() {
        let p = path(std::process::id()).unwrap();
        let data = Icons::default().image(&p).unwrap();
        let png = STANDARD.decode(data.split_once(',').unwrap().1).unwrap();
        assert!(png.starts_with(b"\x89PNG") && png.len() > 100);
    }
}

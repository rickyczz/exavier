// SPDX-License-Identifier: GPL-3.0-or-later
//! On-demand text recognition. Images are never serialized to a settings file.
//! Screen selection is handled by the Windows snipping overlay.
use crate::shell::{send, Event};
use anyhow::{bail, ensure, Context, Result};
use serde_json::json;
use std::{mem::size_of, thread};
use windows::{
    core::HSTRING,
    Globalization::Language,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::{
        Graphics::Gdi::*,
        System::{
            DataExchange::*,
            Ole::CF_BITMAP,
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
    },
};
const CAP: usize = 20_000_000;

pub struct Image {
    width: i32,
    height: i32,
    bgra: Vec<u8>,
}
fn checked(width: i32, height: i32) -> Result<usize> {
    ensure!(
        width > 0 && height > 0 && width <= 10000 && height <= 10000,
        "Select a smaller image."
    );
    let pixels = width as usize * height as usize;
    ensure!(pixels <= CAP, "Choose a region under 20 megapixels.");
    Ok(pixels * 4)
}
struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
pub fn has_image() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_BITMAP.0 as u32).is_ok() }
}
fn clipboard(expected: u32) -> Result<Image> {
    unsafe {
        OpenClipboard(None).context("The clipboard is busy. Try again.")?;
        let _guard = Clipboard;
        ensure!(
            expected == sequence(),
            "The clipboard changed. Choose Read clipboard image to retry."
        );
        let bitmap = HBITMAP(
            GetClipboardData(CF_BITMAP.0 as u32)
                .context("Copy an image first.")?
                .0,
        );
        let mut meta = BITMAP::default();
        ensure!(
            GetObjectW(
                bitmap.into(),
                size_of::<BITMAP>() as i32,
                Some((&mut meta as *mut BITMAP).cast())
            ) > 0,
            "Could not read the image."
        );
        let (width, height) = (meta.bmWidth, meta.bmHeight);
        let mut pixels = vec![0; checked(width, height)?];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = CreateCompatibleDC(None);
        ensure!(!dc.is_invalid(), "Could not prepare the image.");
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);
        ensure!(rows == height, "Windows could not read the whole image.");
        Ok(Image {
            width,
            height,
            bgra: pixels,
        })
    }
}
fn decode_png(data: Vec<u8>) -> Result<Image> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(data)).read_info()?;
    let (w, h) = reader.info().size();
    let size = checked(w as i32, h as i32)?;
    ensure!(
        reader.output_buffer_size().is_some_and(|n| n <= size),
        "Unsupported image format."
    );
    let mut buf = vec![0; size];
    let frame = reader.next_frame(&mut buf)?;
    ensure!(
        frame.bit_depth == png::BitDepth::Eight,
        "Use an 8-bit image."
    );
    match frame.color_type {
        png::ColorType::Rgba => {
            for px in buf.as_chunks_mut::<4>().0 {
                px.swap(0, 2)
            }
        }
        png::ColorType::Rgb => {
            for i in (0..size / 4).rev() {
                let rgb = [buf[i * 3 + 2], buf[i * 3 + 1], buf[i * 3], 255];
                buf[i * 4..i * 4 + 4].copy_from_slice(&rgb);
            }
        }
        _ => bail!("Use an RGB image."),
    }
    Ok(Image {
        width: w as i32,
        height: h as i32,
        bgra: buf,
    })
}
fn recognize(img: Image, lang: &str) -> Result<(String, String)> {
    let max = OcrEngine::MaxImageDimension().context("Windows text recognition is unavailable.")?;
    ensure!(
        img.width.max(img.height) as u32 <= max,
        "Select an area no larger than {max} px per side."
    );
    let engine = if lang.is_empty() {
        OcrEngine::TryCreateFromUserProfileLanguages()
    } else {
        OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(lang))?)
    }
    .context("Install an OCR language in Windows Language settings.")?;
    let writer = DataWriter::new()?;
    writer.WriteBytes(&img.bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        img.width,
        img.height,
        BitmapAlphaMode::Ignore,
    )?;
    let value = engine.RecognizeAsync(&bitmap)?.join()?;
    let lines = value.Lines()?;
    let mut text = vec![];
    for i in 0..lines.Size()? {
        text.push(lines.GetAt(i)?.Text()?.to_string());
    }
    Ok((
        text.join("\r\n"),
        engine.RecognizerLanguage()?.DisplayName()?.to_string(),
    ))
}
pub enum Source {
    Clipboard(u32),
    Png(Vec<u8>),
    Languages,
}
pub fn run(source: Source, lang: String, generation: u64) {
    thread::spawn(move || {
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let result = (|| -> Result<serde_json::Value> {
            let bitmap = match source {
                Source::Clipboard(seq) => clipboard(seq)?,
                Source::Png(bytes) => decode_png(bytes)?,
                Source::Languages => {
                    let languages = OcrEngine::AvailableRecognizerLanguages()?;
                    let mut rows = vec![];
                    for i in 0..languages.Size()?.min(100) {
                        let current = languages.GetAt(i)?;
                        rows.push(json!([
                            current.LanguageTag()?.to_string(),
                            current.DisplayName()?.to_string()
                        ]));
                    }
                    return Ok(json!({"languages":rows}));
                }
            };
            let (text, language) = recognize(bitmap, &lang)?;
            Ok(json!({"text":text,"language":language}))
        })();
        if initialized {
            unsafe { RoUninitialize() }
        }
        let mut data = result.unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
        data["generation"] = json!(generation);
        send(Event::Data("ocr", data));
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;
    #[test]
    fn rejects_oversized_buffers() {
        assert!(
            checked(9000, 3000).is_err() && checked(0, 320).is_err() && checked(4000, 4000).is_ok()
        );
        assert!(decode_png(vec![0; 24]).is_err());
    }
    #[test]
    #[ignore = "Needs a Windows OCR language. Uses generated text, no screen or clipboard access."]
    fn reads_generated_text() -> Result<()> {
        unsafe {
            use windows::core::w;
            RoInitialize(RO_INIT_MULTITHREADED)?;
            let width = 540;
            let height = 120;
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr = ptr::null_mut();
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut ptr, None, 0)?;
            let old = SelectObject(dc, bitmap.into());
            let font = CreateFontW(
                60,
                0,
                0,
                0,
                500,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let previous = SelectObject(dc, font.into());
            let len = checked(width, height)?;
            ptr::write_bytes(ptr as *mut u8, 255, len);
            let _ = TextOutW(
                dc,
                20,
                18,
                &"HELLO WORLD".encode_utf16().collect::<Vec<_>>(),
            );
            let _ = GdiFlush();
            let bgra = std::slice::from_raw_parts(ptr as *const u8, len).to_vec();
            SelectObject(dc, previous);
            SelectObject(dc, old);
            let _ = DeleteObject(font.into());
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            let result = recognize(
                Image {
                    width,
                    height,
                    bgra,
                },
                "",
            );
            RoUninitialize();
            let (text, language) = result?;
            println!("Windows OCR · {language} · {text}");
            assert!(text.to_uppercase().contains("HELLO WORLD"));
            Ok(())
        }
    }
}

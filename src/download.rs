// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional packages are HTTPS only, fixed-size and verified before installation.
//! Calendar links use a separate restricted request and a bounded response.
use anyhow::{bail, ensure, Result};
use sha2::{Digest, Sha256};
use std::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::Networking::WinHttp::*,
};

pub fn running(stop: &AtomicBool) -> Result<()> {
    ensure!(!stop.load(Ordering::Acquire), "Download cancelled.");
    Ok(())
}
struct Http(*mut c_void);
impl Http {
    fn new(h: *mut c_void) -> Result<Self> {
        if h.is_null() {
            bail!("Windows could not start the download.")
        }
        Ok(Self(h))
    }
}
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
pub fn download(
    host: &str,
    path: &str,
    size: usize,
    offset: usize,
    cancel: &AtomicBool,
    progress: fn(usize),
) -> Result<Vec<u8>> {
    let req = request(host, path, false)?;
    unsafe {
        let mut buf = vec![0u8; 64 * 1024];
        let mut data = Vec::with_capacity(size);
        let mut last = Instant::now();
        loop {
            running(cancel)?;
            let mut n = 0;
            WinHttpReadData(
                req.handle.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut n,
            )?;
            if n == 0 {
                break;
            }
            ensure!(data.len() + n as usize <= size, "Unexpected download size.");
            data.extend_from_slice(&buf[..n as usize]);
            if last.elapsed() >= Duration::from_millis(200) {
                last = Instant::now();
                progress(offset + data.len());
            }
        }
        ensure!(data.len() == size, "The download was interrupted.");
        Ok(data)
    }
}
// Drop the child handle before its connection and session.
struct Request {
    handle: Http,
    _server: Http,
    _session: Http,
}
fn request(host: &str, path: &str, calendar: bool) -> Result<Request> {
    unsafe {
        let session = Http::new(WinHttpOpen(
            &HSTRING::from(concat!("Exavier/", env!("CARGO_PKG_VERSION"))),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 9000, 15000, 15000, 30000)?;
        let server = Http::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let req = Http::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if calendar {
            let deny = WINHTTP_DISABLE_AUTHENTICATION
                | WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_REDIRECTS;
            WinHttpSetOption(
                Some(req.0),
                WINHTTP_OPTION_DISABLE_FEATURE,
                Some(&deny.to_ne_bytes()),
            )?;
            WinHttpSetTimeouts(req.0, 6000, 9000, 9000, 12000)?;
        }
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, ptr::null_mut())?;
        let (mut status, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut len,
            ptr::null_mut(),
        )?;
        ensure!(status == 200, "Download returned HTTP {status}.");
        Ok(Request {
            handle: req,
            _server: server,
            _session: session,
        })
    }
}

pub fn calendar(host: &str, path: &str, cancel: &AtomicBool) -> Result<Vec<u8>> {
    let start = Instant::now();
    let req = request(host, path, true)?;
    let mut block = vec![0u8; 32 * 1024];
    let mut body = Vec::new();
    loop {
        running(cancel)?;
        ensure!(
            start.elapsed() < Duration::from_secs(45),
            "Calendar request timed out."
        );
        let mut n = 0;
        unsafe {
            WinHttpReadData(
                req.handle.0,
                block.as_mut_ptr().cast(),
                block.len() as u32,
                &mut n,
            )?;
        }
        if n == 0 {
            break;
        }
        ensure!(
            body.len() + n as usize <= crate::ical::MAX_BYTES,
            "The calendar exceeds the size limit."
        );
        body.extend_from_slice(&block[..n as usize]);
    }
    Ok(body)
}

pub fn verify(data: &[u8], expected: &str) -> Result<()> {
    ensure!(
        format!("{:x}", Sha256::digest(data)) == expected,
        "The download failed verification. No files were installed."
    );
    Ok(())
}

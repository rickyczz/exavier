// SPDX-License-Identifier: GPL-3.0-or-later
//! End-to-end exercise of a disposable, unprivileged test window. The test only
//! changes the window created by the child process, never another application.
use anyhow::{bail, ensure, Context, Result};
use exavier::desktop::{self, Screen, WindowTools};
use std::{
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::Dwm::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};
unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}
fn title(pid: u32) -> String {
    format!("Exavier isolated window test {pid}")
}
#[test]
#[ignore = "Child entry point for exercise_snap_and_restore"]
fn fixture_window() -> Result<()> {
    unsafe {
        if std::env::var("EXAVIER_FIXTURE").as_deref() != Ok("yes") {
            return Ok(());
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = w!("Exavier.Fixture.TestWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        };
        ensure!(RegisterClassW(&wc) != 0);
        let h = CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            &HSTRING::from(title(std::process::id())),
            WS_OVERLAPPEDWINDOW,
            85,
            137,
            435,
            276,
            None,
            None,
            Some(instance),
            None,
        )?;
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(Some(h), 781, 15_000, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_TIMER {
                let _ = DestroyWindow(h);
                break;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            if !IsWindow(Some(h)).as_bool() {
                break;
            }
        }
        Ok(())
    }
}
struct Fixture(Child);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn visual(h: HWND) -> Result<RECT> {
    let mut rect = RECT::default();
    if unsafe {
        DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    }
    .is_err()
    {
        return desktop::rect(h);
    }
    Ok(rect)
}
#[test]
#[ignore = "Creates, snaps, restores and closes a disposable test window"]
fn exercise_snap_and_restore() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut child = Fixture(
            Command::new(std::env::current_exe()?)
                .args(["--exact", "fixture_window", "--ignored", "--nocapture"])
                .env("EXAVIER_FIXTURE", "yes")
                .spawn()?,
        );
        let pid = child.0.id();
        let name = title(pid);
        let wait = Instant::now();
        let h = loop {
            if let Ok(h) = FindWindowW(w!("Exavier.Fixture.TestWindow"), &HSTRING::from(&name)) {
                if desktop::pid(h) == pid && desktop::allowed(h) {
                    break h;
                }
            }
            if wait.elapsed() > Duration::from_secs(6) {
                bail!("Isolated test window did not appear.")
            }
            thread::sleep(Duration::from_millis(70));
        };
        let mut tools = WindowTools::default();
        let list = tools.list();
        let row = list
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["title"] == name)
            .context("Missing window in app switcher.")?;
        let id = row["id"].as_str().unwrap();
        ensure!(id == format!("{:x}-{pid}", h.0 as usize));
        let initial = desktop::rect(h)?;
        let screen = Screen::window(h);
        let area = screen.area;
        // Use an ordinary top-level destination for the real DWM
        // relationship. Neither test window is part of another application.
        let owner = screen.panel(screen.px(332), screen.px(470), None, None, "bottomRight");
        let panel = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("Preview owner"),
            WS_POPUP | WINDOW_STYLE(4),
            owner.left,
            owner.top,
            owner.right - owner.left,
            owner.bottom - owner.top,
            None,
            None,
            None,
            None,
        )?;
        let _ = ShowWindow(panel, SW_SHOWNOACTIVATE);
        let preview_result = (|| -> Result<()> {
            ensure!(tools.show_preview(panel, "invalid-window-id").is_err());
            let before = GetForegroundWindow();
            tools.show_preview(panel, id)?;
            DwmFlush()?;
            let preview = tools.preview_bounds().context("Thumbnail not visible")?;
            ensure!(
                before == GetForegroundWindow(),
                "Preview took keyboard focus"
            );
            ensure!(
                preview.left >= area.left
                    && preview.right <= area.right
                    && preview.top >= area.top
                    && preview.bottom <= area.bottom,
                "Preview left the work area"
            );
            ensure!(
                preview.right < owner.left
                    || preview.left > owner.right
                    || preview.bottom < owner.top
                    || preview.top > owner.bottom,
                "Switcher overlaps live preview"
            );
            SetWindowPos(
                panel,
                None,
                owner.left - 8,
                owner.top,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            )?;
            ensure!(
                tools.preview_bounds().is_none(),
                "Preview survived moving the switcher."
            );
            tools.show_preview(panel, id)?;
            tools.stop_preview();
            ensure!(
                tools.preview_bounds().is_none(),
                "Preview survived dismissal."
            );
            Ok(())
        })();
        tools.stop_preview();
        DestroyWindow(panel)?;
        preview_result?;
        println!("Native DWM preview appeared beside its owner, retained focus, and dismissed on movement and request.");
        let (l, t, r, b) = (area.left, area.top, area.right, area.bottom);
        let mid_x = l + screen.width() / 2;
        let mid_y = t + screen.height() / 2;
        let left_edge = l + screen.width() / 3;
        let right_edge = r - screen.width() / 3;
        let cases = [
            ("left", [l, t, mid_x, b]),
            ("right", [mid_x, t, r, b]),
            ("top", [l, t, r, mid_y]),
            ("bottom", [l, mid_y, r, b]),
            ("tl", [l, t, mid_x, mid_y]),
            ("tr", [mid_x, t, r, mid_y]),
            ("bl", [l, mid_y, mid_x, b]),
            ("br", [mid_x, mid_y, r, b]),
            ("first", [l, t, left_edge, b]),
            ("second", [left_edge, t, right_edge, b]),
            ("third", [right_edge, t, r, b]),
            ("twoLeft", [l, t, right_edge, b]),
            ("twoRight", [left_edge, t, r, b]),
            ("fill", [l, t, r, b]),
            ("six1", [l, t, left_edge, mid_y]),
            ("six2", [left_edge, t, right_edge, mid_y]),
            ("six3", [right_edge, t, r, mid_y]),
            ("six4", [l, mid_y, left_edge, b]),
            ("six5", [left_edge, mid_y, right_edge, b]),
            ("six6", [right_edge, mid_y, r, b]),
        ];
        for (command, expected) in cases {
            tools.act(id, command)?;
            thread::sleep(Duration::from_millis(70));
            let result = visual(h)?;
            let actual = [result.left, result.top, result.right, result.bottom];
            ensure!(
                actual
                    .into_iter()
                    .zip(expected)
                    .all(|(a, e)| a.abs_diff(e) <= 2),
                "Wrong bounds after {command} at {} DPI, got {actual:?} instead of {expected:?}",
                screen.dpi
            );
        }
        // Center must keep the dimensions the previous action gave the window.
        let prev = visual(h)?;
        tools.act(id, "center")?;
        thread::sleep(Duration::from_millis(70));
        let centered = visual(h)?;
        ensure!(
            ((centered.left + centered.right) - (l + r)).abs() <= 3
                && ((centered.top + centered.bottom) - (t + b)).abs() <= 3
                && (centered.right - centered.left).abs_diff(prev.right - prev.left) <= 2
                && (centered.bottom - centered.top).abs_diff(prev.bottom - prev.top) <= 2,
            "Center moved or resized the window incorrectly. {prev:?} to {centered:?} in {area:?}"
        );
        tools.act(id, "undo")?;
        let restored = desktop::rect(h)?;
        ensure!(
            initial == restored,
            "Undo failed, {initial:?} vs {restored:?}"
        );
        println!(
            "All 21 layouts and undo matched the real work area at {} DPI.",
            screen.dpi
        );
        tools.act(id, "close")?;
        let wait = Instant::now();
        while child.0.try_wait()?.is_none() {
            ensure!(
                wait.elapsed() < Duration::from_secs(3),
                "Close not received."
            );
            thread::sleep(Duration::from_millis(50));
        }
        ensure!(
            tools.act(id, "left").is_err(),
            "A stale handle must be rejected."
        );
        Ok(())
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Check the extracted zip on an interactive desktop. Launch only the test
//! binary in a clean profile with no hotkeys, startup entries or log readers.
use anyhow::{bail, ensure, Context, Result};
use exavier::{
    desktop::{self, Screen},
    shell::Kind,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};
struct TestApp {
    child: Child,
    exe: PathBuf,
    profile: PathBuf,
}
impl Drop for TestApp {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
fn command(exe: &Path, profile: &Path) -> Result<Command> {
    let system = PathBuf::from(std::env::var_os("SystemRoot").context("Windows is required")?);
    let mut cmd = Command::new(exe);
    cmd.current_dir(exe.parent().unwrap())
        .env("LOCALAPPDATA", profile)
        .env(
            "PATH",
            std::env::join_paths([system.join("System32"), system])?,
        );
    Ok(cmd)
}
fn window(k: Kind) -> Option<HWND> {
    unsafe { FindWindowW(w!("Exavier.Rust.Window.v4"), &HSTRING::from(k.title())).ok() }
}
impl TestApp {
    fn wait_for(&mut self, k: Kind, show: bool) -> Result<HWND> {
        let start = Instant::now();
        loop {
            ensure!(
                self.child.try_wait()?.is_none(),
                "Release exited during {}",
                k.name()
            );
            if let Some(h) = window(k) {
                ensure!(
                    desktop::pid(h) == self.child.id(),
                    "A different instance owns the window"
                );
                if unsafe { IsWindowVisible(h).as_bool() } == show {
                    return Ok(h);
                }
            }
            if start.elapsed().as_secs() > 18 {
                bail!("{} visibility did not become {show}", k.name())
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    fn launch(&mut self, arg: &str) -> Result<()> {
        ensure!(self.child.try_wait()?.is_none(), "No original process");
        let panel = window(Kind::Panel).context("No original panel")?;
        ensure!(desktop::pid(panel) == self.child.id());
        let mut helper = command(&self.exe, &self.profile)?.arg(arg).spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = helper.try_wait()? {
                ensure!(status.success(), "Second launch failed for {arg}");
                return Ok(());
            }
            if start.elapsed() > Duration::from_secs(8) {
                let _ = helper.kill();
                let _ = helper.wait();
                bail!("Second {arg} launch stalled")
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    fn close(&mut self, k: Kind) -> Result<()> {
        let h = self.wait_for(k, true)?;
        unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0))? }
        self.wait_for(k, false)?;
        Ok(())
    }
    fn check(&mut self, k: Kind) -> Result<(HWND, RECT)> {
        let h = self.wait_for(k, true)?;
        thread::sleep(Duration::from_millis(380));
        let r = desktop::rect(h)?;
        let area = Screen::window(h).area;
        ensure!(
            r.left >= area.left
                && r.top >= area.top
                && r.right <= area.right
                && r.bottom <= area.bottom,
            "{} outside work area, {r:?}",
            k.name()
        );
        ensure!(r.right > r.left && r.bottom > r.top);
        println!(
            "{} appears inside work area at {} x {}",
            k.name(),
            r.right - r.left,
            r.bottom - r.top
        );
        Ok((h, r))
    }
}
#[test]
#[ignore = "Launches a locally extracted Windows build in a separate profile"]
fn packaged_windows_and_relaunch() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    ensure!(
        window(Kind::Panel).is_none(),
        "An Exavier session is already running. It was left alone."
    );
    let exe =
        PathBuf::from(std::env::var_os("EXAVIER_TEST_EXE").context("Specify EXAVIER_TEST_EXE")?)
            .canonicalize()?;
    ensure!(exe.file_name().is_some_and(|f| f == "Exavier.exe"));
    let profile = std::env::current_dir()?
        .join("test-output")
        .join(format!("release-{}", std::process::id()));
    fs::create_dir_all(profile.join("Exavier/Compact"))?;
    let settings = serde_json::json!({
        "installed":["mixer","music","monitorCPU","monitorGPU","monitorMemory","notch","teleprompter","quickLauncher","commandBar"],
        "pinned":true,"showIntro":false,"trayShortcut":"","quickShortcut":"","searchShortcut":"",
        "radialShortcut":"","layoutShortcut":"","switcherShortcut":"","micShortcut":"",
        "startHidden":false,"disabled":["notchAgents","autoClear","focusMouse","alerts","clipboardHistory"],
        "providers":[],"trayIcon":"memory","width":360,"maxHeight":440,"textScale":120,"tabLabels":true,
        "rememberPosition":true,"position":[99999,-99999],"islandMode":"minimized","islandDock":"top","islandLocked":true
    });
    fs::write(
        profile.join("Exavier/Compact/settings.json"),
        serde_json::to_vec(&settings)?,
    )?;
    let child = command(&exe, &profile)?.arg("--panel").spawn()?;
    let mut app = TestApp {
        child,
        exe,
        profile,
    };
    let (h, r) = app.check(Kind::Panel)?;
    let screen = Screen::window(h);
    ensure!(r.bottom - r.top <= screen.px(440) + 1 && r.right - r.left <= screen.px(360) + 1);
    ensure!(
        !window(Kind::Island).is_some_and(|h| unsafe { IsWindowVisible(h).as_bool() }),
        "Island should be minimized into the open panel"
    );
    app.close(Kind::Panel)?;
    let (island, bounds) = app.check(Kind::Island)?;
    let display = Screen::window(island);
    ensure!(bounds.bottom - bounds.top == display.px(35));
    ensure!((bounds.left + bounds.right - display.area.left - display.area.right).abs() <= 1);
    app.launch("--settings")?;
    app.check(Kind::Settings)?;
    app.close(Kind::Settings)?;
    app.launch("--sound")?;
    let (h2, _) = app.check(Kind::Panel)?;
    ensure!(h == h2, "Second launch created a duplicate panel");
    app.wait_for(Kind::Island, false)?;
    app.close(Kind::Panel)?;
    app.check(Kind::Island)?;
    app.launch("--ai")?;
    app.check(Kind::Settings)?;
    app.close(Kind::Settings)?;
    for flag in ["--quick", "--command"] {
        app.launch(flag)?;
        app.check(Kind::Command)?;
        app.close(Kind::Command)?;
    }
    app.launch("--reader")?;
    app.check(Kind::Panel)?;
    app.launch("--quit")?;
    let start = Instant::now();
    while app.child.try_wait()?.is_none() {
        ensure!(start.elapsed().as_secs() < 8, "Shutdown stalled");
        thread::sleep(Duration::from_millis(50));
    }
    ensure!(app.child.wait()?.success());
    ensure!(window(Kind::Panel).is_none(), "Window did not close");
    println!("Release passed fresh launch, out-of-range saved coordinates, height limit, 6 secondary launches, singleton reuse and shutdown.");
    Ok(())
}

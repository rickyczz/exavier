// SPDX-License-Identifier: GPL-3.0-or-later
//! WebView2 renders the bundled interface; all OS state and actions live in Rust.
// No web server, network scripts, COM host objects or arbitrary navigation.
use crate::{
    desktop::{self, Screen},
    prefs::Preferences,
    shell::{self, Event, Kind},
};
use anyhow::{Context, Result};
use serde_json::Value;
use std::{
    cell::Cell,
    path::Path,
    sync::{mpsc, LazyLock},
    time::Instant,
};
use webview2_com::{
    CoTaskMemPWSTR, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, WebMessageReceivedEventHandler,
};
use windows::{
    core::{Interface, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{E_POINTER, HWND, POINT, RECT},
        UI::WindowsAndMessaging::*,
    },
};

fn allow_local_navigation(first: bool, uri: &str) -> bool {
    first && uri == "about:blank"
}

#[cfg(test)]
mod navigation_tests {
    #[test]
    fn allows_only_initial_local_document() {
        assert!(super::allow_local_navigation(true, "about:blank"));
        assert!(!super::allow_local_navigation(
            true,
            "https://example.invalid"
        ));
        assert!(!super::allow_local_navigation(false, "about:blank"));
        assert!(!super::allow_local_navigation(
            false,
            "https://example.invalid"
        ));
    }
}

fn background(kind: Kind, p: &Preferences) -> COREWEBVIEW2_COLOR {
    let [r, g, b] = match kind {
        Kind::Island => p.solid_rgb(true).unwrap_or([0; 3]),
        Kind::Reader => [0; 3],
        _ => p.solid_rgb(false).unwrap_or(if p.theme == "light" {
            [243, 243, 245]
        } else {
            [25; 3]
        }),
    };
    COREWEBVIEW2_COLOR {
        A: 255,
        R: r,
        G: g,
        B: b,
    }
}
static PAGE: LazyLock<String> = LazyLock::new(|| {
    let css = [
        include_str!("../ui/base.css"),
        include_str!("../ui/panel.css"),
        include_str!("../ui/settings.css"),
        include_str!("../ui/tools.css"),
        include_str!("../ui/island.css"),
    ]
    .join("\n");
    let js = [
        include_str!("../ui/common.js"),
        include_str!("../ui/providers.js"),
        include_str!("../ui/panel.js"),
        include_str!("../ui/sound.js"),
        include_str!("../ui/settings.js"),
        include_str!("../ui/preferences.js"),
        include_str!("../ui/tools.js"),
        include_str!("../ui/island.js"),
        include_str!("../ui/events.js"),
    ]
    .join("\n");
    include_str!("../ui/index.html")
        .replace("%%STYLE%%", &css)
        .replace(
            "%%MARK%%",
            &include_str!("../ui/mark.svg").replace(['\r', '\n'], ""),
        )
        .replace("%%ICONS%%", include_str!("../ui/icons.json"))
        .replace("%%CATALOG%%", crate::prefs::CATALOG)
        .replace("%%SCRIPTS%%", &js)
});

pub fn environment(dir: &Path) -> Result<ICoreWebView2Environment> {
    let (tx, rx) = mpsc::channel();
    let data = HSTRING::from(dir.as_os_str());
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &data, None, &handler)
                .map_err(Into::into)
        }),
        Box::new(move |res, env| {
            res?;
            let _ = tx.send(env.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            Ok(())
        }),
    )
    .context("Exavier requires the Microsoft Edge WebView2 Runtime.")?;
    Ok(rx.recv()??)
}

pub struct Surface {
    pub kind: Kind,
    pub hwnd: HWND,
    controller: ICoreWebView2Controller,
    web: ICoreWebView2,
    pub radial: bool,
    pub command_page: String,
    pub ready: bool,
    pub wanted: bool,
    pub expanded: bool,
    pub route: String,
    pub width: i32,
    pub height: i32,
    pub anchor: Option<POINT>,
    pub pos: Option<[i32; 2]>,
    pub last_show: Instant,
    pub last_loss: Option<Instant>,
}
impl Surface {
    pub fn new(kind: Kind, p: &Preferences, env: &ICoreWebView2Environment) -> Result<Self> {
        unsafe {
            let hwnd = shell::create(kind, p)?;
            let result = Self::attach(kind, hwnd, p, env);
            if result.is_err() {
                let _ = DestroyWindow(hwnd);
            }
            result
        }
    }
    unsafe fn attach(
        kind: Kind,
        hwnd: HWND,
        p: &Preferences,
        env: &ICoreWebView2Environment,
    ) -> Result<Self> {
        let env = env.clone();
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                env.CreateCoreWebView2Controller(hwnd, &handler)
                    .map_err(Into::into)
            }),
            Box::new(move |res, ctrl| {
                res?;
                let _ = tx.send(ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                Ok(())
            }),
        )?;
        let controller = rx.recv()??;
        if let Ok(c) = controller.cast::<ICoreWebView2Controller2>() {
            c.SetDefaultBackgroundColor(background(kind, p))?;
        }
        if let Ok(c) = controller.cast::<ICoreWebView2Controller4>() {
            c.SetAllowExternalDrop(kind == Kind::Panel)?;
        }
        controller.SetIsVisible(true)?;
        let web = controller.CoreWebView2()?;
        let settings = web.Settings()?;
        settings.SetIsScriptEnabled(true)?;
        settings.SetIsWebMessageEnabled(true)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        if let Ok(s) = settings.cast::<ICoreWebView2Settings3>() {
            s.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        if let Ok(s) = settings.cast::<ICoreWebView2Settings4>() {
            s.SetIsGeneralAutofillEnabled(false)?;
            s.SetIsPasswordAutosaveEnabled(false)?;
        }
        if let Ok(s) = settings.cast::<ICoreWebView2Settings5>() {
            s.SetIsPinchZoomEnabled(false)?;
        }
        if let Ok(s) = settings.cast::<ICoreWebView2Settings6>() {
            s.SetIsSwipeNavigationEnabled(false)?;
        }
        let mut token = 0;
        let first = Cell::new(true);
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    args.Uri(&mut uri)?;
                    let uri = CoTaskMemPWSTR::from(uri).to_string();
                    if !allow_local_navigation(first.replace(false), &uri) {
                        args.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut source = PWSTR::null();
                    args.Source(&mut source)?;
                    if CoTaskMemPWSTR::from(source).to_string() != "about:blank" {
                        return Ok(());
                    }
                    let mut raw = PWSTR::null();
                    args.WebMessageAsJson(&mut raw)?;
                    let raw = CoTaskMemPWSTR::from(raw).to_string();
                    if raw.len() <= 16 * 1024 * 1024 {
                        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                            if kind == Kind::Panel && v["type"] == "shelfFiles" {
                                // A renderer-provided path is never accepted. Paths come
                                // from WebView2 File objects attached by Windows.
                                let files =
                                    (|| -> windows::core::Result<Vec<std::path::PathBuf>> {
                                        let objects = args
                                            .cast::<ICoreWebView2WebMessageReceivedEventArgs2>()?
                                            .AdditionalObjects()?;
                                        let mut n = 0;
                                        objects.Count(&mut n)?;
                                        let mut files = Vec::new();
                                        for i in 0..n.min(60) {
                                            let Ok(file) = objects
                                                .GetValueAtIndex(i)?
                                                .cast::<ICoreWebView2File>()
                                            else {
                                                continue;
                                            };
                                            let mut path = PWSTR::null();
                                            file.Path(&mut path)?;
                                            let p = std::path::PathBuf::from(
                                                CoTaskMemPWSTR::from(path).to_string(),
                                            );
                                            if p.is_absolute() && p.file_name().is_some() {
                                                files.push(p);
                                            }
                                        }
                                        Ok(files)
                                    })();
                                shell::send(Event::DroppedFiles(files.unwrap_or_default()));
                            } else {
                                shell::send(Event::Action(kind, v));
                            }
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        let this = Self {
            kind,
            hwnd,
            controller,
            web,
            radial: false,
            command_page: String::new(),
            ready: false,
            wanted: false,
            route: String::new(),
            width: p.width as i32,
            height: 570,
            anchor: None,
            pos: p.position.filter(|_| p.remember_position),
            last_show: Instant::now(),
            last_loss: None,
            expanded: false,
        };
        this.fit_web();
        this.web.NavigateToString(&HSTRING::from(PAGE.as_str()))?;
        Ok(this)
    }
    pub fn fit_web(&self) {
        unsafe {
            let mut r = RECT::default();
            if GetClientRect(self.hwnd, &mut r).is_ok() && r.right > 0 && r.bottom > 0 {
                let _ = self.controller.SetBounds(r);
                shell::round(self.hwnd, self.kind, self.radial);
            }
        }
    }
    pub fn moved(&self) {
        unsafe {
            let _ = self.controller.NotifyParentWindowPositionChanged();
        }
    }
    pub fn theme(&self, p: &Preferences) {
        shell::style_frame(self.hwnd, self.kind, p);
        if let Ok(c) = self.controller.cast::<ICoreWebView2Controller2>() {
            unsafe {
                let _ = c.SetDefaultBackgroundColor(background(self.kind, p));
            }
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() }
    }
    pub fn position(&mut self, p: &Preferences) {
        let target = match self.kind {
            Kind::Panel => {
                let screen = if let Some([x, y]) = self.pos {
                    Screen::point(POINT { x, y })
                } else {
                    Screen::point(self.anchor.unwrap_or_default())
                };
                let h = if p.max_height > 0 {
                    self.height.min(p.max_height as i32)
                } else {
                    self.height
                };
                screen.panel(
                    screen.px(p.width as i32),
                    screen.px(h),
                    self.anchor,
                    self.pos,
                    &p.anchor,
                )
            }
            Kind::Island => {
                let list = desktop::screens();
                let screen = list.get(p.island_display).copied().unwrap_or(list[0]);
                let w = screen.px(self.width);
                let h = screen.px(self.height);
                let height = h.min((screen.height() - screen.px(8)).max(screen.px(35)));
                screen.island(
                    w,
                    height,
                    &p.island_dock,
                    p.island_point,
                    screen.px(p.island_offset as i32),
                )
            }
            Kind::Command => {
                let pt = self.anchor.unwrap_or_else(desktop::cursor);
                let screen = Screen::point(pt);
                let width = screen.px(self.width);
                if self.radial {
                    let side = width.min(screen.width().min(screen.height()) - screen.px(16));
                    screen.fit(pt.x - side / 2, pt.y - side / 2, side, side, screen.px(8))
                } else {
                    screen.fit(
                        screen.area.left + (screen.width() - width) / 2,
                        screen.area.top + screen.height() / 5,
                        width,
                        screen.px(self.height),
                        screen.px(12),
                    )
                }
            }
            Kind::Settings | Kind::Reader => {
                // A display may have been unplugged since this window was
                // last shown. Keep its title bar and resize edges reachable.
                if unsafe { IsIconic(self.hwnd).as_bool() || IsZoomed(self.hwnd).as_bool() } {
                    return;
                }
                let Ok(r) = desktop::rect(self.hwnd) else {
                    return;
                };
                Screen::window(self.hwnd).fit(r.left, r.top, r.right - r.left, r.bottom - r.top, 0)
            }
        };
        if desktop::rect(self.hwnd).ok() != Some(target) {
            let _ = desktop::place(self.hwnd, target);
            self.fit_web();
        }
    }
    pub fn show(&mut self, focus: bool) {
        self.wanted = true;
        if !self.ready {
            return;
        }
        self.last_show = Instant::now();
        self.last_loss = None;
        unsafe {
            let _ = self.controller.SetIsVisible(true);
            let cmd = if IsIconic(self.hwnd).as_bool() {
                SW_RESTORE
            } else if focus {
                SW_SHOW
            } else {
                SW_SHOWNOACTIVATE
            };
            let _ = ShowWindow(self.hwnd, cmd);
            // STARTUPINFO can override the first ShowWindow for an overlapped
            // window. An explicit Settings request must still bring it up.
            if self.kind == Kind::Settings && !IsWindowVisible(self.hwnd).as_bool() {
                #[cfg(debug_assertions)]
                eprintln!("Settings stayed hidden after ShowWindow, retrying explicit request");
                let _ = ShowWindow(self.hwnd, cmd);
            }
            if focus {
                let _ = SetForegroundWindow(self.hwnd);
                let _ = self
                    .controller
                    .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
        self.fit_web();
    }
    pub fn hide(&mut self) {
        unsafe {
            self.wanted = false;
            self.last_loss = None;
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = self.controller.SetIsVisible(false);
        }
    }
    pub fn post(&self, v: &Value) {
        if !self.ready {
            return;
        }
        unsafe {
            let _ = self.web.PostWebMessageAsJson(&HSTRING::from(v.to_string()));
        }
    }
    #[cfg(debug_assertions)]
    pub fn capture(&self, path: &Path) -> Result<()> {
        unsafe {
            use windows::Win32::{
                System::Com::{STGM_CREATE, STGM_SHARE_EXCLUSIVE, STGM_WRITE},
                UI::Shell::SHCreateStreamOnFileW,
            };
            let st = SHCreateStreamOnFileW(
                &HSTRING::from(path.as_os_str()),
                (STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE).0,
            )?;
            let web = self.web.clone();
            webview2_com::CapturePreviewCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| {
                    web.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &st, &handler)
                        .map_err(Into::into)
                }),
                Box::new(|res| {
                    res?;
                    Ok(())
                }),
            )?;
            Ok(())
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = self.controller.Close();
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

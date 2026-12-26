// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{
    desktop::{self, WindowTools},
    platform::{self, Clips, Pointer},
    prefs::{self, Library, Preferences},
    services::{Services, Timers},
    shell::{self, Event, Kind, Launch, Tray},
    speech,
    web::{self, Surface},
};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment;
use windows::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub struct App {
    pub(crate) dir: PathBuf,
    pub(crate) p: Preferences,
    pub(crate) lib: Library,
    tray: Option<Tray>,
    pub(crate) views: HashMap<Kind, Surface>,
    env: ICoreWebView2Environment,
    pub(crate) data: Value,
    pub(crate) services: Services,
    pub(crate) timers: Timers,
    pub(crate) tools: WindowTools,
    pub(crate) clips: Clips,
    pub(crate) pointer: Pointer,
    pub(crate) downloads: Vec<PathBuf>,
    pub(crate) shelf: Vec<(String, Option<PathBuf>)>,
    pub(crate) encoder: Option<crate::video::Job>,
    pub(crate) export: Option<crate::video::Job>,
    pub(crate) snip: Option<(u32, String, Instant)>,
    pub(crate) ocr_job: u64,
    pub(crate) picking: Option<Instant>,
    pub(crate) fetch: Option<Arc<AtomicBool>>,
    pub(crate) recording: Option<Arc<AtomicBool>>,
    pub(crate) generation: u64,
    pub(crate) quitting: bool,
    pub(crate) manual_island: bool,
    width_preview: Option<(i32, Instant)>,
    pub(crate) calendar: crate::calendar::Calendar,
    pub(crate) smoke: bool,
    pub(crate) saving: Option<Instant>,
    meter_active: bool,
    last_visible: Option<(bool, bool)>,
    last_hidden: Instant,
    #[cfg(debug_assertions)]
    trace: Smoke,
}
impl App {
    pub fn new(dir: PathBuf, smoke: bool) -> Result<Self> {
        let mut p: Preferences = prefs::load(&dir.join("settings.json"))?;
        p.normalize();
        let lib: Library = prefs::load(&dir.join("library.json"))?;
        lib.validate()?;
        if smoke {
            p.pinned = true;
            p.installed.extend(
                [
                    "commandBar",
                    "quickLauncher",
                    "teleprompter",
                    "radialMenu",
                    "scratchpad",
                    "notchTimer",
                ]
                .map(String::from),
            );
            p.island_mode = "always".into();
            p.show_intro = false;
            p.disabled.insert("notchAgents".into());
        }
        let env = web::environment(&dir.join("WebView2"))?;
        let panel = Surface::new(Kind::Panel, &p, &env)?;
        let h = panel.hwnd;
        let tray = if smoke { None } else { Some(Tray::new(h)?) };
        let views = HashMap::from([(Kind::Panel, panel)]);
        let data = json!({"stats":{},"media":{},"audio":{},"usage":[],"displays":desktop::screen_list(),
            "version":env!("CARGO_PKG_VERSION"),"encoder":crate::video::info(&dir),"video":{},"speech":speech::info(&dir),"startup":platform::startup(),
            "device":{},"windows":[],"clipboard":[],"shelf":[],"downloads":[],"brightness":[],"shortcuts":{}});
        let mut app = Self {
            dir,
            p,
            lib,
            env,
            tray,
            views,
            data,
            services: Services::start()?,
            timers: Timers::default(),
            tools: WindowTools::default(),
            clips: Clips::default(),
            pointer: Pointer::default(),
            picking: None,
            downloads: vec![],
            shelf: vec![],
            encoder: None,
            export: None,
            snip: None,
            ocr_job: 0,
            fetch: None,
            recording: None,
            generation: 0,
            quitting: false,
            manual_island: false,
            width_preview: None,
            calendar: crate::calendar::Calendar::default(),
            smoke,
            saving: None,
            meter_active: false,
            last_visible: None,
            last_hidden: Instant::now(),
            #[cfg(debug_assertions)]
            trace: Smoke::new(),
        };
        app.calendar
            .configure(&app.dir, app.p.active("notchCalendar") && !smoke);
        app.data["calendar"] = app.calendar.status();
        app.clips.sync(&app.p);
        app.data["timers"] = app.timers.value(&app.p);
        if !smoke {
            app.data["shortcuts"] = shell::hotkeys(h, &app.p)
        }
        Ok(app)
    }
    fn launch(&mut self, launch: Launch) -> Result<()> {
        let (surface, page) = match launch {
            Launch::Settings => (Kind::Settings, "features"),
            Launch::Quick if self.p.active("quickLauncher") => (Kind::Command, "quickLauncher"),
            Launch::Command if self.p.active("commandBar") => (Kind::Command, "commandBar"),
            Launch::Sound
                if ["mixer", "music", "micMute", "soundOutputSwitcher"]
                    .iter()
                    .any(|id| self.p.active(id)) =>
            {
                (Kind::Panel, "mixer")
            }
            Launch::Agents if self.p.active("notchAgents") => (Kind::Panel, "notchAgents"),
            Launch::Reader if self.p.active("teleprompter") => (Kind::Panel, "teleprompter"),
            Launch::Sound => (Kind::Settings, "sound"),
            Launch::Agents => (Kind::Settings, "agents"),
            Launch::Reader => (Kind::Settings, "reader"),
            Launch::Quick | Launch::Command => (Kind::Settings, "features"),
            Launch::Default | Launch::Panel => (Kind::Panel, ""),
            Launch::Quit => {
                self.quitting = true;
                return Ok(());
            }
        };
        self.show(surface, page)
    }
    pub fn start(&mut self, launch: Launch) -> Result<()> {
        if self.smoke || !self.p.start_hidden || launch != Launch::Default {
            self.launch(launch)?;
        }
        self.island()?;
        self.configure(true);
        Ok(())
    }
    pub(crate) fn hwnd(&self, k: Kind) -> HWND {
        self.views[&k].hwnd
    }
    pub(crate) fn post(&self, k: Kind, v: &Value) {
        if let Some(s) = self.views.get(&k) {
            s.post(v)
        }
    }
    pub(crate) fn broadcast(&self, v: &Value) {
        for s in self.views.values() {
            s.post(v)
        }
    }
    pub(crate) fn save_data(&mut self, key: &str, v: Value) {
        self.data[key] = v;
        let m = json!({"type":"data","key":key,"value":self.data[key]});
        for v in self.views.values() {
            let deliver = match key {
                "clipboard" | "windows" | "shelf" => matches!(v.kind, Kind::Panel | Kind::Command),
                "audio" | "stats" => matches!(v.kind, Kind::Panel | Kind::Island),
                "device" => matches!(v.kind, Kind::Settings | Kind::Panel),
                "picker" | "programs" | "peripherals" | "brightness" | "video" => {
                    v.kind == Kind::Panel
                }
                "downloads" | "accessories" => matches!(v.kind, Kind::Panel | Kind::Island),
                "shortcuts" | "startup" | "priorities" => v.kind == Kind::Settings,
                _ => v.kind != Kind::Reader,
            };
            if deliver {
                v.post(&m)
            }
        }
    }
    pub(crate) fn tell(&self, msg: &str, error: bool) {
        let v = json!({"type":"notice","message":msg,"error":error});
        for s in self
            .views
            .values()
            .filter(|s| s.visible() && (s.kind != Kind::Island || s.expanded))
        {
            s.post(&v)
        }
    }
    pub(crate) fn notify(&self, title: &str, msg: &str) {
        if let Some(t) = &self.tray {
            t.notify(title, msg)
        }
        self.tell(msg, false);
    }
    pub(crate) fn show(&mut self, k: Kind, route: &str) -> Result<()> {
        if matches!(k, Kind::Panel | Kind::Command | Kind::Settings) {
            self.tools.stop_preview();
        }
        if k == Kind::Reader {
            ensure!(
                self.p.active("teleprompter"),
                "Install and enable Teleprompter first."
            )
        }
        if k == Kind::Island {
            ensure!(
                self.p.active("notch"),
                "Enable Dynamic Island in Settings first."
            )
        }
        if k == Kind::Panel || k == Kind::Command {
            if let Some(prev) = desktop::foreground() {
                self.tools.previous = Some(prev)
            }
        }
        if !self.views.contains_key(&k) {
            let v = Surface::new(k, &self.p, &self.env)?;
            self.views.insert(k, v);
        }
        let v = self.views.get_mut(&k).unwrap();
        if k == Kind::Panel && !v.visible() {
            v.anchor = if self.p.anchor == "tray" {
                self.tray.as_ref().and_then(|t| t.anchor())
            } else {
                Some(desktop::cursor())
            };
            v.pos = self.p.position.filter(|_| self.p.remember_position);
        }
        if k == Kind::Command {
            v.anchor = Some(desktop::cursor());
            v.radial = route == "radialMenu";
            v.command_page = route.to_owned();
            v.width = if v.radial { 356 } else { 548 };
            if v.radial {
                v.height = 356;
            }
        }
        if k == Kind::Island && !v.ready {
            v.width = 188;
            v.height = 35;
        }
        v.wanted = true;
        if !route.is_empty() {
            v.route = route.to_string()
        }
        v.position(&self.p);
        if v.ready {
            v.show(k != Kind::Island);
            v.post(&json!({"type":"show","page":route}));
            v.route.clear();
        }
        if k == Kind::Command && route == "commandBar" && self.p.active("switcher") {
            let rows = self.tools.list();
            self.save_data("windows", rows);
        }
        if k == Kind::Panel {
            self.manual_island = false;
            self.island()?;
        }
        self.configure(false);
        Ok(())
    }
    fn ready(&mut self, k: Kind) {
        let view = self.views.get_mut(&k).unwrap();
        view.ready = true;
        let page = std::mem::take(&mut view.route);
        let mut data = self.data.clone();
        if k != Kind::Panel {
            data["programs"] = Value::Null;
        }
        if k != Kind::Panel && k != Kind::Command {
            data["clipboard"] = json!([]);
            data["windows"] = json!([]);
            data["shelf"] = json!([]);
        }
        data["timers"] = self.timers.value(&self.p);
        if let Some(received) = data["media"]["received"].as_f64() {
            if data["media"]["playing"] == true {
                let elapsed = chrono::Utc::now().timestamp_millis() as f64 / 1000. - received;
                data["media"]["pos"] = json!(
                    data["media"]["pos"].as_f64().unwrap_or(0.)
                        + elapsed.max(0.)
                            * data["media"]["rate"].as_f64().unwrap_or(1.).clamp(0., 8.)
                );
            }
        }
        view.post(&json!({"type":"init","kind":k.name(),"prefs":self.p,"lib":self.lib,"page":page,"data":data}));
        if k == Kind::Island {
            if let Some((width, _)) = self.width_preview {
                view.post(&json!({"type":"islandPreview","width":width}));
            }
        }
    }
    /// Resize the real no-activate overlay during a drag without saving a
    /// settings file or changing keyboard focus on every intermediate value.
    pub(crate) fn preview_island(&mut self, width: i64, commit: bool) -> Result<()> {
        if !self.p.active("notch") {
            return Ok(());
        }
        let width = width.clamp(332, 640) as i32;
        self.width_preview = Some((
            width,
            Instant::now() + Duration::from_millis(if commit { 2400 } else { 15000 }),
        ));
        self.island()?;
        if let Some(s) = self.views.get_mut(&Kind::Island) {
            s.width = width;
            s.position(&self.p);
            s.post(&json!({"type":"islandPreview","width":width}));
        }
        Ok(())
    }
    fn size(&mut self, k: Kind, value: &Value) {
        let s = self.views.get_mut(&k).unwrap();
        if k == Kind::Settings || k == Kind::Reader {
            return;
        }
        s.height = (value["h"].as_i64().unwrap_or(420))
            .clamp(if k == Kind::Island { 35 } else { 100 }, 2000) as i32;
        s.width = (value["w"].as_i64().unwrap_or(332)).clamp(124, 800) as i32;
        let expanded_before = s.expanded;
        s.expanded = value["expanded"] == true;
        if k == Kind::Island {
            if let Some((width, _)) = self.width_preview {
                s.width = width
            }
        }
        s.position(&self.p);
        if s.wanted && !s.visible() {
            s.show(k != Kind::Island)
        }
        if k == Kind::Island && expanded_before != s.expanded {
            self.configure(false)
        }
    }
    pub(crate) fn hide(&mut self, k: Kind) {
        if k == Kind::Panel {
            self.tools.stop_preview();
        }
        if k == Kind::Reader {
            self.stop_voice()
        }
        if let Some(v) = self.views.get_mut(&k) {
            v.post(&json!({"type":"hidden"}));
            v.hide();
            if k == Kind::Panel {
                self.last_hidden = Instant::now();
            }
        }
        if k == Kind::Panel && !self.quitting {
            if let Err(e) = self.island() {
                self.tell(&e.to_string(), true);
            }
        }
        self.configure(false)
    }
    pub(crate) fn toggle(&mut self, k: Kind, page: &str) -> Result<()> {
        if self
            .views
            .get(&k)
            .is_some_and(|v| v.visible() && (k != Kind::Command || v.command_page == page))
        {
            self.hide(k);
            Ok(())
        } else {
            self.show(k, page)
        }
    }
    pub(crate) fn configure(&mut self, force: bool) {
        let open = self.views.get(&Kind::Island).filter(|v| v.wanted);
        let visible =
            self.views.iter().any(|(k, v)| {
                matches!(k, Kind::Panel | Kind::Settings | Kind::Command) && v.wanted
            }) || open.is_some_and(|v| {
                v.expanded
                    || matches!(
                        self.p.island_glance.as_str(),
                        "system" | "network" | "volume"
                    )
            });
        let island = self.p.active("notch") && (open.is_some() || self.p.island_mode == "active");
        if force || self.last_visible != Some((visible, island)) {
            self.last_visible = Some((visible, island));
            self.services.configure(&self.p, visible, island);
        }
    }
    pub(crate) fn island(&mut self) -> Result<()> {
        let showing = self.views.get(&Kind::Island).is_some_and(|v| v.wanted);
        let activity = self.timers.timing()
            || self.data["media"]["playing"] == true
            || self.data["usage"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|v| v["running"] == true));
        let needed = self.p.active("notch")
            && (self.manual_island
                || self.width_preview.is_some()
                || (self.p.island_mode == "minimized"
                    && !self.views.get(&Kind::Panel).is_some_and(|v| v.wanted))
                || self.p.island_mode == "always"
                || (self.p.island_mode == "active" && activity));
        let meter = needed
            && self.p.active("music")
            && self.p.active("notchLiveEqualizer")
            && self.p.island_sections.iter().any(|s| s == "music")
            && self.data["media"]["playing"] == true;
        if self.meter_active != meter {
            self.meter_active = meter;
            self.services.output_meter(meter);
        }
        if needed && !showing {
            self.show(Kind::Island, "")?
        }
        if !needed && showing {
            self.hide(Kind::Island)
        }
        Ok(())
    }
    pub(crate) fn apply(&mut self, mut p: Preferences) -> Result<()> {
        p.normalize();
        if self.p == p {
            return Ok(());
        }
        prefs::save(&self.dir.join("settings.json"), &p)?;
        let before = std::mem::replace(&mut self.p, p);
        if let Some(tray) = self.tray.as_mut() {
            tray.metric(&self.p, &self.data["stats"]);
            if self.p.readout == "none" {
                tray.tooltip("Exavier".to_string())
            }
        }
        self.timers.sync(&self.p, &before)?;
        if before.active("notchCalendar") != self.p.active("notchCalendar") {
            self.calendar
                .configure(&self.dir, self.p.active("notchCalendar") && !self.smoke);
            self.save_data("calendar", self.calendar.status());
        }
        self.pointer.sync(Some(&self.p));
        self.clips.sync(&self.p);
        if !self.p.live_previews || !self.p.active("switcher") {
            self.tools.stop_preview();
        }
        if before.installed != self.p.installed
            || before.disabled != self.p.disabled
            || before.clipboard_limit != self.p.clipboard_limit
        {
            self.save_data("clipboard", self.clips.value());
            if !self.p.active("notchAgents") {
                self.save_data("usage", json!([]))
            }
            if !self.p.active("music") {
                self.save_data("media", json!({}));
            }
            if !self.p.active("shelf") {
                self.shelf.clear();
                self.save_data("shelf", json!([]));
            }
            if !self.p.active("audioPriority") {
                self.save_data("priorities", Value::Null)
            }
            if !self.p.active("notchAccessories") {
                self.save_data("accessories", Value::Null)
            }
            if !self.p.active("uninstaller") {
                self.save_data("programs", Value::Null)
            }
            if !self.p.active("connectedDevices") {
                self.save_data("peripherals", Value::Null)
            }
            if !self.p.active("notchDownloads") {
                self.downloads.clear();
                self.save_data("downloads", json!([]));
            }
            if !self.p.active("notch") {
                self.width_preview = None;
                self.manual_island = false
            }
            if !self.p.active("teleprompter") {
                self.hide(Kind::Reader);
                if let Some(stop) = &self.fetch {
                    stop.store(true, Ordering::Release);
                }
            }
            if !self.p.active("quickLauncher")
                && !self.p.active("commandBar")
                && !self.p.active("radialMenu")
            {
                self.hide(Kind::Command)
            }
            if !self.p.active("switcher")
                && !self.p.active("windowLayout")
                && !self.p.active("quitApps")
            {
                self.tools.clear();
                self.save_data("windows", json!([]));
            }
            if !self.p.active("videoTools") {
                if let Some(job) = &self.export {
                    job.cancel()
                }
                if before.active("videoTools") {
                    if let Some(job) = &self.encoder {
                        job.cancel()
                    }
                }
            }
            if !self.p.active("screenOCR") {
                self.snip = None;
                self.ocr_job += 1;
            }
            if !self.p.active("colorPicker") {
                self.picking = None;
            }
        }
        if !self.smoke
            && (before.installed != self.p.installed
                || before.disabled != self.p.disabled
                || before.tray_shortcut != self.p.tray_shortcut
                || before.search_shortcut != self.p.search_shortcut
                || before.quick_shortcut != self.p.quick_shortcut
                || before.mic_shortcut != self.p.mic_shortcut
                || before.radial_shortcut != self.p.radial_shortcut
                || before.switcher_shortcut != self.p.switcher_shortcut
                || before.layout_shortcut != self.p.layout_shortcut)
        {
            self.save_data("shortcuts", shell::hotkeys(self.hwnd(Kind::Panel), &self.p));
        }
        if before.providers != self.p.providers
            || before.provider_files != self.p.provider_files
            || before.show_projects != self.p.show_projects
        {
            self.save_data("usage", json!([]))
        }
        if before.island_mode != self.p.island_mode {
            self.manual_island = false
        }
        if before.anchor != self.p.anchor
            || before.position != self.p.position
            || !self.p.remember_position && before.remember_position
        {
            if let Some(panel) = self.views.get_mut(&Kind::Panel) {
                panel.pos = self.p.position.filter(|_| self.p.remember_position);
                panel.anchor = if self.p.anchor == "tray" {
                    self.tray.as_ref().and_then(Tray::anchor)
                } else {
                    Some(desktop::cursor())
                };
            }
        }
        if let Some(r) = self.views.get(&Kind::Reader) {
            shell::update_top(r.hwnd, self.p.always_on_top);
        }
        for v in self.views.values_mut() {
            if self.p.theme != before.theme
                || self.p.panel_color != before.panel_color
                || self.p.island_color != before.island_color
            {
                v.theme(&self.p)
            }
            if v.visible() {
                v.position(&self.p)
            }
            v.post(&json!({"type":"prefs","prefs":self.p}));
        }
        self.save_data("timers", self.timers.value(&self.p));
        self.island()?;
        self.configure(true);
        Ok(())
    }
    pub(crate) fn save_library(&mut self) -> Result<()> {
        if self.saving.is_some() {
            prefs::save(&self.dir.join("library.json"), &self.lib)?;
            self.saving = None;
        }
        Ok(())
    }
    pub(crate) fn stop_voice(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(cancel) = self.recording.take() {
            cancel.store(true, Ordering::Release);
        }
    }
    fn receive(&mut self, key: &'static str, mut data: Value) -> Result<()> {
        match key {
            "level" => {
                if self.meter_active {
                    self.post(Kind::Island, &json!({"type":"level","value":data}));
                }
                return Ok(());
            }
            "accessories" if !self.p.active("notchAccessories") => return Ok(()),
            "programs" if !self.p.active("uninstaller") => return Ok(()),
            "peripherals" if !self.p.active("connectedDevices") => return Ok(()),
            "media" => {
                if !self.p.active("music") {
                    return Ok(());
                }
                let missing = data.get("art").is_none() && data["available"] == true;
                data["received"] = json!(chrono::Utc::now().timestamp_millis() as f64 / 1000.);
                self.broadcast(&json!({"type":"data","key":"media","value":data}));
                if missing {
                    data["art"] = self.data["media"]["art"].take();
                }
                self.data["media"] = data;
                self.island()?;
                return Ok(());
            }
            "priorities" if !self.p.active("audioPriority") => return Ok(()),
            "audio"
                if !self.p.active("mixer")
                    && !self.p.active("micMute")
                    && !self.p.active("soundOutputSwitcher") =>
            {
                return Ok(())
            }
            "usage" => {
                if !self.p.active("notchAgents") {
                    return Ok(());
                }
                if let Some(rows) = data.as_array_mut() {
                    if !self.p.show_projects {
                        for row in rows.iter_mut() {
                            row["project"] = json!("");
                            if let Some(active) = row["sessions"].as_array_mut() {
                                for s in active {
                                    s["project"] = json!("")
                                }
                            }
                        }
                    }
                    rows.retain(|row| {
                        self.p
                            .providers
                            .contains(row["provider"].as_str().unwrap_or(""))
                    });
                    if self.p.agent_notices {
                        for row in rows {
                            let prev = self.data["usage"]
                                .as_array()
                                .and_then(|r| r.iter().find(|v| v["provider"] == row["provider"]));
                            if prev.is_some_and(|o| {
                                o["running"] == true
                                    && o["completed"] != row["completed"]
                                    && row["completed"].as_i64().unwrap_or(0)
                                        > o["completed"].as_i64().unwrap_or(0)
                            }) {
                                self.notify(
                                    "AI task finished",
                                    &format!(
                                        "{} finished a task.",
                                        row["provider"].as_str().unwrap_or("An agent")
                                    ),
                                );
                            }
                        }
                    }
                }
            }
            "encoder" => {
                if data["downloading"] != true {
                    self.encoder = None;
                    if let Some(err) = data["error"].as_str() {
                        self.tell(err, true)
                    } else if data["installed"] == true {
                        let mut p = self.p.clone();
                        p.installed.insert("videoTools".into());
                        p.disabled.remove("videoTools");
                        self.apply(p)?;
                        self.notify("Exavier", "Video converter installed.");
                    }
                }
            }
            "video" => {
                if data["busy"] != true {
                    self.export = None;
                    if let Some(err) = data["error"].as_str() {
                        self.tell(err, true)
                    } else if data["done"] == true {
                        self.notify("Exavier", "Video export finished.")
                    }
                }
            }
            "ocr" => {
                if !self.p.active("screenOCR") || data["generation"].as_u64() != Some(self.ocr_job)
                {
                    return Ok(());
                }
                self.post(Kind::Panel, &json!({"type":"ocr","value":data}));
                return Ok(());
            }
            "voice" => {
                if data["generation"].as_u64() != Some(self.generation) {
                    return Ok(());
                }
                self.post(Kind::Reader, &json!({"type":"voice","value":data}));
                return Ok(());
            }
            "speech" => {
                if data["downloading"] != true {
                    self.fetch = None;
                    if let Some(error) = data["error"].as_str() {
                        self.tell(error, true)
                    } else if data["installed"] == true {
                        self.notify("Exavier", "Offline word tracking is ready.")
                    }
                }
            }
            "stats" => {
                if let Some(tray) = self.tray.as_mut() {
                    tray.metric(&self.p, &data);
                    let mut fields = vec!["Exavier".to_string()];
                    for (key, label) in [("cpu", "CPU"), ("memory", "RAM")] {
                        if self.p.readout == "summary" || self.p.readout == key {
                            if let Some(n) = data[key].as_u64() {
                                fields.push(format!("{label} {n}%"));
                            }
                        }
                    }
                    if self.p.readout == "network" || self.p.readout == "summary" {
                        if let Some(n) = data["network"]["down"].as_f64() {
                            fields.push(format!("↓ {:.0} KB/s", n / 1024.))
                        }
                    }
                    if self.timers.awake {
                        fields.push("Awake".into())
                    }
                    tray.tooltip(fields.join("  ·  "));
                }
            }
            _ => (),
        }
        self.save_data(key, data);
        if key == "usage" {
            self.island()?;
        }
        Ok(())
    }
    fn tray_click(&mut self, menu: bool) -> Result<()> {
        if !menu {
            if self.last_hidden.elapsed() < Duration::from_millis(220) {
                return Ok(());
            }
            return self.toggle(Kind::Panel, "");
        }
        let cmd = if let Some(t) = &self.tray {
            t.menu(&self.p)?
        } else {
            0
        };
        match cmd {
            1 => self.show(Kind::Panel, "")?,
            2 => self.show(Kind::Settings, "features")?,
            3 => {
                self.manual_island = true;
                self.show(Kind::Island, "open")?
            }
            4 => self.launch(Launch::Quick)?,
            5 => self.launch(Launch::Command)?,
            6 => self.launch(Launch::Agents)?,
            7 => self.launch(Launch::Reader)?,
            8 => self.quitting = true,
            9 if self.p.active("radialMenu") => self.show(Kind::Command, "radialMenu")?,
            _ => (),
        }
        Ok(())
    }
    fn tick(&mut self) -> Result<()> {
        if self.calendar.tick() {
            self.save_data("calendar", self.calendar.status());
        }
        let _ = self.tools.preview_bounds();
        if self
            .width_preview
            .is_some_and(|(_, until)| Instant::now() >= until)
        {
            self.width_preview = None;
            self.post(Kind::Island, &json!({"type":"islandPreview","width":null}));
            self.island()?;
        }
        if self
            .saving
            .is_some_and(|t| t.elapsed() > Duration::from_millis(450))
        {
            self.save_library()?;
        }
        let fg = unsafe { GetForegroundWindow() };
        let busy = shell::belongs(fg);
        if let Some(prev) = desktop::foreground() {
            self.tools.previous = Some(prev)
        }
        for k in [Kind::Panel, Kind::Command] {
            if let Some(s) = self.views.get(&k) {
                if (k != Kind::Panel || !self.p.pinned)
                    && s.visible()
                    && s.hwnd != fg
                    && s.last_loss
                        .is_some_and(|t| t.elapsed() > Duration::from_millis(110))
                    && s.last_show.elapsed() > Duration::from_millis(260)
                {
                    self.hide(k)
                }
            }
        }
        if self.clips.tick(self.hwnd(Kind::Panel), &self.p) {
            self.save_data("clipboard", self.clips.value());
        }
        if let Some(msg) = self.timers.tick(&self.p) {
            self.save_data("timers", self.timers.value(&self.p));
            self.notify("Exavier", &msg);
            self.island()?;
        }
        self.tools.follow_mouse(
            self.p.active("focusMouse") && !busy && self.picking.is_none(),
            self.p.focus_delay,
        );
        if let Some((seq, lang, start)) = &self.snip {
            let next = crate::ocr::sequence();
            if start.elapsed() > Duration::from_secs(55) || platform::pressed(VK_ESCAPE) {
                self.snip = None;
                self.post(
                    Kind::Panel,
                    &json!({"type":"ocr","value":{"error":"Selection cancelled."}}),
                );
            } else if next != *seq && crate::ocr::has_image() {
                let lang = lang.clone();
                self.snip = None;
                self.show(Kind::Panel, "screenOCR")?;
                crate::ocr::run(crate::ocr::Source::Clipboard(next), lang, self.ocr_job);
            }
        }
        if let Some(start) = self.picking {
            if platform::pressed(VK_ESCAPE)
                || start.elapsed() > Duration::from_secs(40)
                || platform::pressed(VK_SPACE)
                || platform::pressed(VK_RETURN)
            {
                let picked =
                    !platform::pressed(VK_ESCAPE) && start.elapsed() < Duration::from_secs(40);
                self.picking = None;
                if picked {
                    if let Some(rgb) = platform::pixel() {
                        self.save_data("picker", json!(rgb));
                    }
                }
                self.show(Kind::Panel, "colorPicker")?;
            }
        }
        #[cfg(debug_assertions)]
        if self.smoke {
            self.smoke_step()?;
        }
        Ok(())
    }
    fn dispatch(&mut self, event: Event) -> Result<()> {
        match event {
            Event::DroppedFiles(paths) => {
                if self.p.active("shelf")
                    && self.views.get(&Kind::Panel).is_some_and(Surface::visible)
                {
                    ensure!(!paths.is_empty(), "Choose a local file using Add file.");
                    ensure!(self.shelf.len() < 60, "The shelf holds up to 60 items.");
                    let n = paths.len().min(60 - self.shelf.len());
                    for path in paths.into_iter().take(n).rev() {
                        let label = path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        self.shelf.insert(0, (label, Some(path)));
                    }
                    self.refresh_shelf();
                    self.tell(
                        if n == 1 {
                            "Added one item to Shelf."
                        } else {
                            "Files added to Shelf."
                        },
                        false,
                    );
                }
            }
            Event::Action(k, v) => {
                if !self.views.contains_key(&k) {
                    return Ok(());
                }
                match v["type"].as_str().unwrap_or_default() {
                    "ready" => self.ready(k),
                    "painted" => {
                        if let Some(s) = self.views.get_mut(&k) {
                            if s.wanted {
                                s.show(k != Kind::Island)
                            }
                        }
                    }
                    "size" => self.size(k, &v),
                    _ => self.action(k, v)?,
                }
            }
            #[cfg(debug_assertions)]
            Event::Data("media", _) if self.smoke && self.trace.step >= 18 => {
                // The final smoke steps inject synthetic media without controlling a real player.
            }
            Event::Data(key, v) => self.receive(key, v)?,
            Event::CalendarReady(seq, result) => {
                if self.calendar.finish(&self.dir, seq, result) {
                    self.save_data("calendar", self.calendar.status());
                }
            }
            Event::Feedback(msg, error) => self.tell(&msg, error),
            Event::Balloon(title, msg) => self.notify(&title, &msg),
            Event::Resize(k) => {
                if let Some(s) = self.views.get(&k) {
                    s.fit_web()
                }
            }
            Event::Moved(k) => {
                if let Some(s) = self.views.get(&k) {
                    s.moved()
                }
            }
            Event::FinishedDrag(k) => {
                if k == Kind::Island && self.p.active("notch") && !self.p.island_locked {
                    let hwnd = self.hwnd(k);
                    let screen = desktop::Screen::window(hwnd);
                    let mut p = self.p.clone();
                    p.island_display = desktop::screens()
                        .iter()
                        .position(|s| s.display == screen.display)
                        .unwrap_or(0);
                    p.island_point = screen.island_point(desktop::rect(hwnd)?);
                    p.island_dock = "free".into();
                    self.apply(p)?;
                } else if k == Kind::Panel {
                    if let Some(s) = self.views.get_mut(&k) {
                        let r = desktop::rect(s.hwnd)?;
                        s.pos = Some([r.left, r.top]);
                        s.position(&self.p);
                        if self.p.remember_position {
                            self.p.position = s.pos;
                            prefs::save(&self.dir.join("settings.json"), &self.p)?
                        }
                    }
                }
            }
            Event::Close(k) => self.hide(k),
            Event::Focus(k, active) => {
                if let Some(s) = self.views.get_mut(&k) {
                    s.last_loss = if active { None } else { Some(Instant::now()) };
                    if !active && k == Kind::Island {
                        s.post(&json!({"type":"blur"}))
                    }
                }
            }
            Event::Key(id) => match id {
                1 => self.toggle(Kind::Panel, "")?,
                2 if self.p.active("quickLauncher") => {
                    self.toggle(Kind::Command, "quickLauncher")?
                }
                3 if self.p.active("commandBar") => self.toggle(Kind::Command, "commandBar")?,
                5 if self.p.active("windowLayout") => self.show(Kind::Panel, "windowLayout")?,
                6 if self.p.active("switcher") => self.show(Kind::Panel, "switcher")?,
                7 if self.p.active("radialMenu") => self.toggle(Kind::Command, "radialMenu")?,
                4 if self.p.active("micMute") => self
                    .services
                    .action("audio", &json!({"target":"mic","action":"mute"})),
                _ => (),
            },
            Event::Display => {
                self.save_data("displays", desktop::screen_list());
                for v in self.views.values_mut() {
                    if v.kind == Kind::Panel && self.p.anchor == "tray" {
                        v.anchor = self.tray.as_ref().and_then(Tray::anchor);
                    }
                    v.position(&self.p);
                    v.fit_web();
                }
            }
            Event::TrayClick(menu) => self.tray_click(menu)?,
            Event::Taskbar => {
                if let Some(t) = &mut self.tray {
                    t.add()
                }
            }
            Event::Reopen(launch) => self.launch(launch)?,
            Event::Tick => self.tick()?,
            Event::Quit => self.quitting = true,
        }
        Ok(())
    }
    pub fn process(&mut self, event: Event) -> bool {
        if let Err(e) = self.dispatch(event) {
            let msg = format!("{e:#}");
            self.tell(&msg, true);
            #[cfg(debug_assertions)]
            {
                eprintln!("{msg}");
                if self.smoke {
                    self.trace.error = Some(msg);
                    self.quitting = true;
                }
            }
        }
        !self.quitting
    }
    pub fn finish(&mut self) -> Result<()> {
        self.calendar.stop();
        self.tools.stop_preview();
        self.stop_voice();
        if let Some(job) = self.export.take() {
            job.cancel();
            job.join();
        }
        if let Some(job) = self.encoder.take() {
            job.cancel();
        }
        if let Some(cancel) = &self.fetch {
            cancel.store(true, Ordering::Release)
        }
        self.save_library()?;
        self.tray = None;
        self.views.clear();
        #[cfg(debug_assertions)]
        if let Some(e) = &self.trace.error {
            anyhow::bail!("{e}")
        }
        Ok(())
    }
}

#[cfg(debug_assertions)]
include!("host_smoke.rs");

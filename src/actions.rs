// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{
    desktop,
    host::App,
    platform,
    prefs::{self, Preferences},
    shell::{self, Event, Kind},
    speech,
};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{sync::atomic::Ordering, time::Instant};

impl App {
    pub(crate) fn refresh_shelf(&mut self) {
        let data = Value::Array(
            self.shelf
                .iter()
                .map(|(s, p)| json!({"label":s,"file":p.is_some()}))
                .collect(),
        );
        self.save_data("shelf", data);
    }
    pub(crate) fn action(&mut self, k: Kind, v: Value) -> Result<()> {
        let key = v["type"].as_str().unwrap_or_default();
        let id = v["id"].as_str().unwrap_or_default();
        let cmd = v["action"].as_str().unwrap_or_default();
        let text = v["text"].as_str().unwrap_or_default();
        let index = v["index"].as_u64().unwrap_or(u64::MAX) as usize;
        let hwnd = self.hwnd(k);
        match key {
            "show" => {
                let dest = Kind::parse(v["kind"].as_str().unwrap_or_default())
                    .context("Unknown surface.")?;
                let route = v["page"].as_str().unwrap_or_default();
                if dest == Kind::Island {
                    self.manual_island = true;
                }
                if dest == Kind::Command {
                    ensure!(
                        matches!(route, "quickLauncher" | "commandBar" | "radialMenu")
                            && self.p.active(route),
                        "Enable this launcher in Features."
                    );
                }
                if dest != k && (k == Kind::Command || k == Kind::Panel && !self.p.pinned) {
                    self.hide(k);
                }
                if dest == Kind::Reader {
                    self.save_library()?;
                    self.stop_voice();
                    ensure!(
                        matches!(route, "manual" | "voice" | "words"),
                        "Invalid reading mode."
                    );
                    if route == "words" {
                        ensure!(
                            speech::info(&self.dir)["installed"] == true,
                            "Download offline word tracking first."
                        )
                    }
                }
                self.show(dest, route)?;
            }
            "hide" => self.hide(k),
            "quit" => self.quitting = true,
            "drag" if matches!(k, Kind::Panel | Kind::Reader | Kind::Command) => shell::drag(hwnd),
            "drag" if k == Kind::Island && self.p.active("notch") && !self.p.island_locked => {
                shell::drag(hwnd)
            }
            "islandPreview" if k == Kind::Settings => {
                self.preview_island(
                    v["width"].as_i64().unwrap_or(self.p.island_width as i64),
                    v["commit"] == true,
                )?;
            }
            "resetPosition" => {
                if let Some(panel) = self.views.get_mut(&Kind::Panel) {
                    panel.pos = None;
                    panel.position(&self.p);
                }
            }
            "prefs" => {
                let updated = self.p.patch(&v["patch"])?;
                if let Err(e) = self.apply(updated) {
                    self.broadcast(&json!({"type":"prefs","prefs":self.p}));
                    return Err(e);
                }
            }
            "layoutProfile" if k == Kind::Settings => {
                let next = self.p.layout(cmd, id)?;
                self.apply(next)?;
                self.tell(
                    match cmd {
                        "save" => "Layout saved.",
                        "delete" => "Layout removed.",
                        _ => "Layout applied.",
                    },
                    false,
                )
            }
            "defaults" if k == Kind::Settings => {
                self.apply(Preferences::default())?;
                self.tell("Settings restored.", false)
            }
            "importPrefs" if k == Kind::Settings => {
                if let Some(path) = platform::choose(hwnd, None, "json") {
                    let bytes = platform::small_file(&path, 128 * 1024)?;
                    self.apply(Preferences::import(&bytes)?)?;
                    self.tell("Settings imported. Sensitive features are off.", false)
                }
            }
            "exportPrefs" if k == Kind::Settings => {
                if let Some(path) = platform::choose(hwnd, Some("Exavier-settings.json"), "json") {
                    let mut p = self.p.clone();
                    p.position = None;
                    p.provider_files.clear();
                    p.live_previews = false;
                    p.output_priority.clear();
                    p.input_priority.clear();
                    prefs::write_atomic(&path, &serde_json::to_vec_pretty(&p)?)?;
                    self.tell("Settings exported.", false)
                }
            }
            "startup" if k == Kind::Settings && !self.smoke => {
                platform::set_startup(v["enable"] == true)?;
                self.save_data("startup", json!(platform::startup()));
            }
            "library" => {
                let mut updated = self.lib.clone();
                match id {
                    "notes" if self.p.active("scratchpad") => {
                        updated.notes = serde_json::from_value(v["value"].clone())?
                    }
                    "snippets" if self.p.active("textSnippets") => {
                        updated.snippets = serde_json::from_value(v["value"].clone())?
                    }
                    "script" if self.p.active("teleprompter") => {
                        updated.script = v["value"].as_str().unwrap_or_default().to_string()
                    }
                    _ => bail!("This tool is turned off."),
                }
                updated.validate()?;
                self.lib = updated;
                self.saving = Some(Instant::now());
                for view in self.views.values().filter(|s| s.kind != k) {
                    view.post(&json!({"type":"library","id":id,"value":v["value"]}));
                }
            }
            "loadText" if self.p.active("teleprompter") || self.p.active("scratchpad") => {
                if let Some(path) = platform::choose(hwnd, None, "text") {
                    let bytes = platform::small_file(&path, 1_000_000)?;
                    let s = String::from_utf8(bytes).context("Choose a UTF-8 text file.")?;
                    let s = s.trim_start_matches('\u{feff}');
                    self.post(k, &json!({"type":"text","id":id,"text":s}));
                }
            }
            "saveText" => {
                if let Some(path) = platform::choose(hwnd, Some("Exavier.txt"), "text") {
                    ensure!(text.len() <= 1_000_000, "File exceeds 1 MB.");
                    prefs::write_atomic(&path, text.as_bytes())?;
                    self.tell("Saved.", false);
                }
            }
            "calendar" if k == Kind::Settings && self.p.active("notchCalendar") && !self.smoke => {
                use crate::calendar::Source;
                match cmd {
                    "connect" => self
                        .calendar
                        .refresh(Some(Source::Link(text.trim().into())))?,
                    "choose" => {
                        if let Some(file) = platform::choose(hwnd, None, "calendar") {
                            self.calendar.refresh(Some(Source::File(file)))?;
                        }
                    }
                    "disconnect" => self.calendar.disconnect(&self.dir)?,
                    "refresh" => self.calendar.refresh(None)?,
                    _ => bail!("Choose a calendar action."),
                }
                self.save_data("calendar", self.calendar.status());
            }
            "calendarMonth"
                if matches!(k, Kind::Panel | Kind::Island | Kind::Settings)
                    && self.p.active("notchCalendar") =>
            {
                let year = i32::try_from(v["year"].as_i64().unwrap_or(0))?;
                let month = u32::try_from(v["month"].as_u64().unwrap_or(0))?;
                let data = self.calendar.month(year, month)?;
                self.post(k, &json!({"type":"calendarMonth","value":data}));
            }
            "convertFile" if self.p.active("fileConverter") && !self.smoke && k == Kind::Panel => {
                ensure!(
                    self.data["conversion"]["busy"] != true,
                    "Wait for the current file to finish."
                );
                if crate::converter::choose(hwnd, id, cmd)? {
                    self.save_data("conversion", json!({"busy":true}));
                }
            }
            "saveImage" if self.p.active("mediaTools") => {
                ensure!(
                    matches!(id, "jpeg" | "png" | "webp"),
                    "Choose an image format."
                );
                let bytes = STANDARD.decode(text)?;
                ensure!(
                    match id {
                        "png" => bytes.starts_with(b"\x89PNG"),
                        "jpeg" => bytes.starts_with(b"\xff\xd8"),
                        _ => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
                    },
                    "Invalid image."
                );
                let ext = if id == "jpeg" { "jpg" } else { id };
                if let Some(path) = platform::choose(hwnd, Some(&format!("Exavier.{ext}")), id) {
                    ensure!(
                        path.extension().is_some_and(
                            |e| e.eq_ignore_ascii_case(ext) || e.eq_ignore_ascii_case(id)
                        ),
                        "Use the selected image extension."
                    );
                    prefs::write_atomic(&path, &bytes)?;
                    self.tell("Image exported.", false);
                }
            }
            "windowPreview" if k == Kind::Panel => {
                if id.is_empty() {
                    self.tools.stop_preview();
                } else if self.p.active("switcher")
                    && self.p.live_previews
                    && !self.smoke
                    && self.views[&k].visible()
                {
                    self.tools.show_preview(hwnd, id)?;
                }
            }
            "windows"
                if ["windowLayout", "switcher", "quitApps"]
                    .iter()
                    .any(|key| self.p.active(key)) =>
            {
                let rows = self.tools.list();
                self.save_data("windows", rows);
            }
            "window" => {
                let need = match cmd {
                    "close" => "quitApps",
                    "activate" | "minimize" | "restore" | "maximize" => "switcher",
                    _ => "windowLayout",
                };
                ensure!(self.p.active(need), "Enable the window feature first.");
                self.tools.act(id, cmd)?;
                if cmd == "activate" {
                    self.hide(k);
                }
                let rows = self.tools.list();
                self.save_data("windows", rows);
            }
            "timer" => {
                self.timers.command(&self.p, cmd)?;
                self.save_data("timers", self.timers.value(&self.p));
                self.island()?;
            }
            "awake" => {
                self.timers.awake(&self.p, !self.timers.awake)?;
                self.save_data("timers", self.timers.value(&self.p));
            }
            "priority" if k == Kind::Settings && !self.smoke => {
                ensure!(
                    self.p.active("audioPriority"),
                    "Enable audio priority first."
                );
                self.services.action(key, &v)
            }
            "netReset" | "refreshMedia" | "media" | "usage" | "audio" => {
                self.services.action(key, &v)
            }
            "launch" if !self.smoke => {
                if matches!(id, "spotify" | "spotifyWeb") {
                    ensure!(self.p.active("music"), "Enable Now playing first.");
                    let desktop = id == "spotify"
                        && (self.data["media"]["spotify"] == true
                            || platform::spotify_desktop_available());
                    let selected = platform::open_spotify(desktop, shell::open)?;
                    if cmd == "connect" && self.p.media_source != selected {
                        let mut p = self.p.clone();
                        p.media_source = selected.to_owned();
                        self.apply(p)?;
                    }
                    if id == "spotify" && selected == "current" {
                        self.tell(
                            "Spotify desktop was unavailable. Start playback in the web player.",
                            false,
                        );
                    }
                    self.services.action("refreshMedia", &json!({}));
                } else if id == "plain" {
                    ensure!(self.p.active("pastePlain"), "Enable plain text paste.");
                    let target = self
                        .tools
                        .previous
                        .context("Select another window first.")?;
                    let s = platform::read_clip(hwnd, false)?;
                    self.hide(k);
                    platform::paste_plain(target, &s)?;
                } else {
                    if matches!(id, "capture" | "record" | "taskView" | "desktop") {
                        self.hide(k);
                    }
                    platform::launch(id, &self.dir)?;
                }
            }
            "copy" if !self.smoke => {
                platform::copy(hwnd, text)?;
                self.tell("Copied.", false);
            }
            "readClip"
                if self.p.active("urlCleaner")
                    || self.p.active("textSnippets")
                    || self.p.active("shelf") =>
            {
                let s = platform::read_clip(hwnd, false)?;
                self.post(k, &json!({"type":"clipboardText","id":id,"text":s}));
            }
            "clip" if self.p.active("clipboardHistory") => {
                self.clips.change(cmd, index);
                self.save_data("clipboard", self.clips.value());
            }
            "shelf" if self.p.active("shelf") => {
                match cmd {
                    "add" if self.shelf.len() < 60 => {
                        ensure!(
                            !text.trim().is_empty() && text.len() <= 65536,
                            "Add a short text or link."
                        );
                        self.shelf.insert(0, (text.to_string(), None));
                    }
                    "pick" if self.shelf.len() < 60 => {
                        if let Some(p) = platform::choose(hwnd, None, "any") {
                            self.shelf.insert(
                                0,
                                (
                                    p.file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_string(),
                                    Some(p),
                                ),
                            );
                        }
                    }
                    "remove" if index < self.shelf.len() => {
                        self.shelf.remove(index);
                    }
                    "clear" => self.shelf.clear(),
                    "reveal" if index < self.shelf.len() => {
                        if let Some(path) = &self.shelf[index].1 {
                            platform::reveal(path)?
                        }
                    }
                    "files" if !self.smoke => {
                        let paths: Vec<_> = self
                            .shelf
                            .iter()
                            .filter_map(|row| row.1.as_deref())
                            .collect();
                        platform::copy_files(hwnd, &paths)?;
                        self.tell("Files copied. Paste them in Explorer.", false)
                    }
                    "file" if index < self.shelf.len() && !self.smoke => {
                        let path = self.shelf[index].1.as_deref().context("Choose a file.")?;
                        platform::copy_files(hwnd, &[path])?;
                        self.tell("File copied. Paste it in Explorer.", false)
                    }
                    "copy" if index < self.shelf.len() => {
                        let (s, p) = &self.shelf[index];
                        let t = p
                            .as_ref()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_else(|| s.clone());
                        platform::copy(hwnd, &t)?;
                        self.tell("Copied.", false)
                    }
                    _ => bail!("The shelf holds up to 60 items."),
                }
                self.refresh_shelf();
            }
            "sourceFile" if k == Kind::Settings && !self.smoke => {
                ensure!(
                    matches!(id, "Codex" | "OpenCode" | "Claude" | "Cursor" | "Copilot"),
                    "Choose a supported tool."
                );
                let mut p = self.p.clone();
                if cmd == "clear" {
                    p.provider_files.remove(id);
                } else {
                    ensure!(
                        p.active("notchAgents") && p.providers.contains(id),
                        "Enable this source first."
                    );
                    let kind = if id == "OpenCode" {
                        "database"
                    } else {
                        "jsonl"
                    };
                    let Some(file) = platform::choose(hwnd, None, kind) else {
                        return Ok(());
                    };
                    ensure!(
                        crate::usage::valid_source(id, &file) && file.is_file(),
                        "Choose a supported local session file."
                    );
                    ensure!(
                        !p.provider_files.iter().any(|(other, path)| other != id
                            && path.as_os_str().eq_ignore_ascii_case(file.as_os_str())),
                        "This file is already assigned to another source."
                    );
                    p.provider_files.insert(id.into(), file);
                }
                self.apply(p)?;
            }
            "programs" if self.p.active("uninstaller") && k == Kind::Panel => {
                crate::programs::request()
            }
            "peripherals" if self.p.active("connectedDevices") => {
                crate::accessories::request(false)
            }
            "accessories" if self.p.active("notchAccessories") => crate::accessories::request(true),
            "dismissIsland" if k == Kind::Island => {
                self.manual_island = false;
                self.island()?;
                self.configure(true)
            }
            "downloads" if self.p.active("notchDownloads") => {
                let (paths, rows) = platform::downloads()?;
                self.downloads = paths;
                self.save_data("downloads", rows);
            }
            "reveal" if self.p.active("notchDownloads") => platform::reveal(
                self.downloads
                    .get(index)
                    .context("Refresh Downloads and try again.")?,
            )?,
            "volume" if self.p.active("monitorDisk") => {
                let mount = self.data["stats"]["disks"][index]["mount"]
                    .as_str()
                    .context("This drive isn't mounted.")?;
                shell::open(mount)?
            }
            "pick" if self.p.active("colorPicker") => {
                self.hide(k);
                self.picking = Some(Instant::now());
            }
            "mouse" => {
                match cmd {
                    "lines" if self.p.active("scrollSpeed") => self
                        .pointer
                        .scroll(v["value"].as_u64().unwrap_or(3) as u32)?,
                    "acceleration" if self.p.active("mouseAcceleration") => {
                        self.pointer.acceleration(v["value"] == true)?
                    }
                    _ => (),
                }
                self.save_data("device", platform::mouse());
            }
            "displays" | "brightness" => {
                self.save_data("displays", desktop::screen_list());
                if self.p.active("brightness") && (key == "brightness" || k == Kind::Panel) {
                    let change = if key == "brightness" {
                        Some((index, v["value"].as_u64().unwrap_or(50) as u32))
                    } else {
                        None
                    };
                    std::thread::spawn(move || match platform::brightness(change) {
                        Ok(data) => shell::send(Event::Data("brightness", data)),
                        Err(e) => shell::send(Event::Feedback(e.to_string(), true)),
                    });
                }
            }
            "encoder" if !self.smoke => match cmd {
                "download" if self.encoder.is_none() && self.export.is_none() => {
                    ensure!(
                        crate::video::info(&self.dir)["exists"] != true,
                        "Remove the existing video converter first."
                    );
                    self.encoder = Some(crate::video::fetch(self.dir.clone()));
                }
                "cancel" => {
                    if let Some(job) = &self.encoder {
                        job.cancel()
                    }
                }
                "remove" if self.encoder.is_none() && self.export.is_none() => {
                    crate::video::remove(&self.dir)?;
                    self.save_data("encoder", crate::video::info(&self.dir));
                    self.save_data("video", json!({}));
                    let mut p = self.p.clone();
                    p.installed.remove("videoTools");
                    self.apply(p)?;
                    self.tell("Video converter removed.", false)
                }
                _ => bail!("Wait for the current export or download to finish."),
            },
            "video" if self.p.active("videoTools") && !self.smoke => match cmd {
                "cancel" => {
                    if let Some(job) = &self.export {
                        job.cancel()
                    }
                }
                "convert" if self.export.is_none() && self.encoder.is_none() => {
                    let opts = crate::video::Options::parse(&v)?;
                    let Some(input) = platform::choose(hwnd, None, "video") else {
                        return Ok(());
                    };
                    let name = format!(
                        "{} - Exavier.{}",
                        input.file_stem().unwrap_or_default().to_string_lossy(),
                        opts.format
                    );
                    let Some(output) = platform::choose(hwnd, Some(&name), &opts.format) else {
                        return Ok(());
                    };
                    self.export = Some(crate::video::export(self.dir.clone(), input, output, opts));
                }
                _ => bail!("Wait for the current video task to finish."),
            },
            "ocr" if self.p.active("screenOCR") && k == Kind::Panel => {
                use crate::ocr::{self, Source};
                let lang = v["lang"].as_str().unwrap_or_default();
                ensure!(
                    lang.len() < 50 && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
                    "Choose an installed Windows OCR language."
                );
                self.ocr_job += 1;
                self.snip = None;
                let input = match cmd {
                    "languages" => Source::Languages,
                    "clipboard" if !self.smoke => Source::Clipboard(ocr::sequence()),
                    "image" => {
                        ensure!(text.len() < 15_000_000, "Use a smaller image.");
                        Source::Png(STANDARD.decode(text)?)
                    }
                    "snip" if !self.smoke => {
                        let seq = ocr::sequence();
                        self.hide(k);
                        if let Err(e) = platform::launch("capture", &self.dir) {
                            self.show(k, "screenOCR")?;
                            return Err(e);
                        }
                        self.snip = Some((seq, lang.into(), Instant::now()));
                        return Ok(());
                    }
                    "cancel" => return Ok(()),
                    _ => bail!("Choose a valid text recognition source."),
                };
                ocr::run(input, lang.into(), self.ocr_job);
            }
            "speechInfo" => {
                if self.fetch.is_none() {
                    self.save_data("speech", speech::info(&self.dir))
                }
            }
            "speech"
                if !self.smoke
                    && (self.p.active("teleprompter") || matches!(cmd, "remove" | "cancel")) =>
            {
                match cmd {
                    "download" if self.fetch.is_none() => {
                        self.fetch = Some(speech::fetch(self.dir.clone()));
                    }
                    "cancel" => {
                        if let Some(cancel) = &self.fetch {
                            cancel.store(true, Ordering::Release);
                        }
                    }
                    "remove" if self.fetch.is_none() && self.recording.is_none() => {
                        speech::remove(&self.dir)?;
                        self.save_data("speech", speech::info(&self.dir));
                        self.tell("Word tracking removed.", false)
                    }
                    _ => bail!("Stop the active reader or download first."),
                }
            }
            "voice" if k == Kind::Reader && !self.smoke => {
                self.stop_voice();
                if self.p.active("teleprompter")
                    && matches!(cmd, "voice" | "words")
                    && self.views[&k].visible()
                {
                    self.recording = Some(speech::listen(
                        self.dir.clone(),
                        cmd == "words",
                        self.generation,
                    ));
                }
            }
            "uiError" => {
                #[cfg(debug_assertions)]
                bail!("UI error in {}: {text}", k.name());
            }
            _ => (),
        }
        Ok(())
    }
}

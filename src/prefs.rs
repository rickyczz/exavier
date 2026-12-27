// SPDX-License-Identifier: GPL-3.0-or-later
// Panel section IDs and the installation/activation split are adapted from
// FeatureCatalog.swift and PanelLayout.swift. Copyright (C) 2026 Vorssaint.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        LazyLock,
    },
};

pub const CATALOG: &str = include_str!("../ui/catalog.json");
pub static FEATURES: LazyLock<Vec<[String; 7]>> =
    LazyLock::new(|| serde_json::from_str(CATALOG).expect("embedded feature catalog"));
pub const SECTIONS: [&str; 8] = [
    "keepAwake",
    "mixer",
    "system",
    "network",
    "disk",
    "power",
    "utilities",
    "controls",
];
pub const CONSENT: [&str; 6] = [
    "audioPriority",
    "notchAgents",
    "clipboardHistory",
    "focusMouse",
    "autoClear",
    "alerts",
];

fn strings(input: &[&str]) -> Vec<String> {
    input.iter().map(|s| s.to_string()).collect()
}
pub fn feature(id: &str) -> bool {
    FEATURES.iter().any(|it| it[0] == id)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    pub version: u8,
    pub installed: BTreeSet<String>,
    pub disabled: BTreeSet<String>,
    pub order: Vec<String>,
    pub hidden: BTreeSet<String>,
    pub layouts: BTreeMap<String, Value>,
    pub favorites: Vec<String>,
    pub tab: String,
    pub theme: String,
    pub accent: String,
    pub compact: bool,
    pub width: u32,
    pub text_scale: u32,
    pub max_height: u32,
    pub anchor: String,
    pub tab_labels: bool,
    pub bottom_tabs: bool,
    pub startup_tab: String,
    pub utility_order: Vec<String>,
    pub hide_tools: BTreeSet<String>,
    pub sound_order: Vec<String>,
    pub layout_shortcut: String,
    pub switcher_shortcut: String,
    pub radial_shortcut: String,
    pub pinned: bool,
    pub remember_position: bool,
    pub position: Option<[i32; 2]>,
    pub show_mark: bool,
    pub readout: String,
    pub tray_icon: String,
    pub reduced_motion: bool,
    pub tray_shortcut: String,
    pub quick_shortcut: String,
    pub search_shortcut: String,
    pub mic_shortcut: String,
    pub start_hidden: bool,
    pub island_display: usize,
    pub island_dock: String,
    pub island_point: [u16; 2],
    pub island_locked: bool,
    pub island_glance: String,
    pub island_activity: bool,
    pub island_color: String,
    pub panel_color: String,
    pub sound_folded: BTreeSet<String>,
    pub mixer_style: String,
    pub island_mode: String,
    pub island_width: u32,
    pub island_sections: Vec<String>,
    pub island_hover: bool,
    pub island_offset: u32,
    pub media_source: String,
    pub media_art: bool,
    pub providers: BTreeSet<String>,
    pub provider_files: BTreeMap<String, PathBuf>,
    pub show_projects: bool,
    pub usage_period: String,
    pub monitor_interval: u32,
    pub threshold: u32,
    pub alert_minutes: u32,
    pub live_previews: bool,
    pub focus_delay: u32,
    pub clipboard_limit: u32,
    pub clear_minutes: u32,
    pub keep_screen: bool,
    pub awake_minutes: u32,
    pub timer_minutes: u32,
    pub reader_wpm: u32,
    pub reader_size: u32,
    pub mirror: bool,
    pub always_on_top: bool,
    pub show_intro: bool,
    pub agent_notices: bool,
    pub mixer_pins: Vec<String>,
    pub output_priority: Vec<(String, String)>,
    pub input_priority: Vec<(String, String)>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            installed: strings(&[
                "keepAwake",
                "mixer",
                "micMute",
                "soundOutputSwitcher",
                "music",
                "monitorCPU",
                "monitorGPU",
                "monitorMemory",
                "monitorNetwork",
                "notch",
            ])
            .into_iter()
            .collect(),
            disabled: strings(&CONSENT).into_iter().collect(),
            order: strings(&SECTIONS),
            hidden: BTreeSet::new(),
            layouts: BTreeMap::new(),
            favorites: strings(&[
                "scratchpad",
                "windowLayout",
                "notchTimer",
                "music",
                "notchAgents",
                "screenshot",
            ]),
            tab: "system".into(),
            theme: "dark".into(),
            accent: "#0a84ff".into(),
            compact: true,
            width: 316,
            text_scale: 100,
            pinned: false,
            remember_position: false,
            max_height: 0,
            anchor: "tray".into(),
            tab_labels: false,
            bottom_tabs: false,
            startup_tab: String::new(),
            utility_order: vec![],
            hide_tools: BTreeSet::new(),
            sound_order: strings(&["player", "devices", "apps"]),
            layout_shortcut: String::new(),
            switcher_shortcut: String::new(),
            radial_shortcut: "Ctrl+Alt+R".into(),
            position: None,
            show_mark: true,
            readout: "summary".into(),
            tray_icon: "mark".into(),
            reduced_motion: false,
            tray_shortcut: "Ctrl+Alt+Space".into(),
            quick_shortcut: "Ctrl+Alt+V".into(),
            search_shortcut: "Ctrl+Alt+K".into(),
            mic_shortcut: String::new(),
            start_hidden: false,
            island_display: 0,
            island_mode: "minimized".into(),
            island_dock: "top".into(),
            island_point: [5000, 0],
            island_locked: false,
            island_glance: "clock".into(),
            island_activity: true,
            island_color: String::new(),
            panel_color: String::new(),
            sound_folded: BTreeSet::from(["devices".to_owned()]),
            mixer_style: "compact".into(),
            island_width: 390,
            island_sections: strings(&[
                "music",
                "keepAwake",
                "mixer",
                "monitorCPU",
                "monitorNetwork",
                "notchAgents",
                "notchTimer",
                "notchCalendar",
                "notchDownloads",
                "scratchpad",
                "notchAccessories",
            ]),
            island_hover: false,
            island_offset: 6,
            media_source: "auto".into(),
            media_art: true,
            provider_files: BTreeMap::new(),
            show_projects: false,
            usage_period: "week".into(),
            providers: strings(&["Codex", "Claude", "OpenCode", "Copilot", "Cursor"])
                .into_iter()
                .collect(),
            monitor_interval: 2,
            threshold: 90,
            alert_minutes: 2,
            live_previews: false,
            focus_delay: 600,
            clipboard_limit: 40,
            clear_minutes: 10,
            keep_screen: true,
            awake_minutes: 0,
            timer_minutes: 25,
            reader_wpm: 130,
            reader_size: 36,
            mirror: false,
            always_on_top: true,
            show_intro: false,
            agent_notices: false,
            mixer_pins: vec![],
            output_priority: vec![],
            input_priority: vec![],
        }
    }
}

fn clean_list(list: &mut Vec<String>, accept: impl Fn(&str) -> bool) {
    let mut seen = BTreeSet::new();
    list.retain(|s| accept(s) && seen.insert(s.clone()));
}
// A layout is a strictly visual patch. Loading one cannot grant file
// access, change installation state or register a shortcut.
const LAYOUT_FIELDS: &[&str] = &[
    "tab",
    "theme",
    "accent",
    "compact",
    "width",
    "textScale",
    "maxHeight",
    "anchor",
    "tabLabels",
    "bottomTabs",
    "startupTab",
    "order",
    "hidden",
    "utilityOrder",
    "hideTools",
    "soundOrder",
    "showMark",
    "readout",
    "trayIcon",
    "reducedMotion",
    "favorites",
    "islandWidth",
    "islandHover",
    "islandMode",
    "islandDock",
    "islandDisplay",
    "islandPoint",
    "islandLocked",
    "islandGlance",
    "islandActivity",
    "islandColor",
    "panelColor",
    "soundFolded",
    "mixerStyle",
    "islandOffset",
    "islandSections",
];
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 32 && !name.chars().any(char::is_control)
}
impl Preferences {
    pub fn layout(&self, action: &str, name: &str) -> Result<Self> {
        let name = name.trim();
        if !valid_name(name) {
            bail!("Give the layout a name of up to 32 characters.")
        }
        let mut p = self.clone();
        match action {
            "save" => {
                if p.layouts.len() >= 8 && !p.layouts.contains_key(name) {
                    bail!("You can save up to eight layouts.")
                }
                let mut snapshot = serde_json::to_value(self)?;
                snapshot
                    .as_object_mut()
                    .unwrap()
                    .retain(|key, _| LAYOUT_FIELDS.contains(&key.as_str()));
                p.layouts.insert(name.into(), snapshot);
            }
            "load" => {
                let snapshot = p
                    .layouts
                    .get(name)
                    .context("That layout is no longer here.")?;
                p = p.patch(snapshot)?;
                p.position = None;
                p.remember_position = false;
            }
            "delete" => {
                p.layouts.remove(name);
            }
            _ => bail!("Unknown layout operation."),
        }
        Ok(p)
    }
    pub fn solid_rgb(&self, island: bool) -> Option<[u8; 3]> {
        let hex = if island {
            &self.island_color
        } else {
            &self.panel_color
        };
        let hex = hex.strip_prefix('#')?;
        if hex.len() != 6 {
            return None;
        }
        let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
        Some([r, g, b])
    }
    pub fn active(&self, id: &str) -> bool {
        self.installed.contains(id) && !self.disabled.contains(id)
    }

    pub fn normalize(&mut self) {
        self.version = 1;
        let mut kept = 0;
        self.layouts.retain(|name, values| {
            if kept >= 8 || name != name.trim() || !valid_name(name) {
                return false;
            }
            let Some(fields) = values.as_object_mut() else {
                return false;
            };
            fields.retain(|key, _| LAYOUT_FIELDS.contains(&key.as_str()));
            if fields.is_empty() || serde_json::to_vec(values).map_or(true, |v| v.len() > 9000) {
                return false;
            }
            kept += 1;
            true
        });
        self.installed.retain(|id| feature(id));
        if !self.installed.contains("switcher") {
            self.live_previews = false;
        }
        self.disabled.retain(|id| feature(id));
        self.order.extend(strings(&SECTIONS));
        clean_list(&mut self.order, |s| SECTIONS.contains(&s));
        self.hidden.retain(|id| SECTIONS.contains(&id.as_str()));
        clean_list(&mut self.favorites, |id| {
            feature(id) && !matches!(id, "commandBar" | "quickLauncher" | "radialMenu")
        });
        clean_list(&mut self.utility_order, feature);
        self.hide_tools.retain(|id| feature(id));
        self.sound_order
            .extend(strings(&["player", "devices", "apps"]));
        clean_list(&mut self.sound_order, |s| {
            matches!(s, "player" | "devices" | "apps")
        });
        if !SECTIONS.contains(&self.startup_tab.as_str()) {
            self.startup_tab.clear();
        }
        if !matches!(
            self.anchor.as_str(),
            "tray" | "cursor" | "topLeft" | "topRight" | "bottomLeft" | "bottomRight" | "center"
        ) {
            self.anchor = "tray".into();
        }
        if self.max_height > 0 {
            self.max_height = self.max_height.clamp(380, 1400);
        }
        clean_list(&mut self.mixer_pins, |s| !s.is_empty() && s.len() < 180);
        self.mixer_pins.truncate(40);
        for ranks in [&mut self.output_priority, &mut self.input_priority] {
            let mut seen = BTreeSet::new();
            ranks.retain(|(id, name)| {
                !id.is_empty()
                    && id.len() <= 512
                    && !id.chars().any(char::is_control)
                    && !name.trim().is_empty()
                    && name.len() <= 512
                    && !name.chars().any(char::is_control)
                    && seen.insert(id.clone())
            });
            ranks.truncate(12);
        }
        clean_list(&mut self.island_sections, |id| {
            matches!(
                id,
                "music"
                    | "notchAgents"
                    | "notchTimer"
                    | "keepAwake"
                    | "mixer"
                    | "monitorCPU"
                    | "monitorNetwork"
                    | "notchCalendar"
                    | "notchDownloads"
                    | "scratchpad"
                    | "notchAccessories"
            )
        });
        self.provider_files
            .retain(|name, path| crate::usage::valid_source(name, path));
        if !matches!(self.usage_period.as_str(), "day" | "week" | "month") {
            self.usage_period = "week".into();
        }
        self.providers.retain(|id| {
            matches!(
                id.as_str(),
                "Codex" | "Claude" | "OpenCode" | "Copilot" | "Cursor"
            )
        });
        if !SECTIONS.contains(&self.tab.as_str()) {
            self.tab = "system".into();
        }
        if !matches!(self.theme.as_str(), "dark" | "light" | "system") {
            self.theme = "dark".into();
        }
        if !matches!(
            self.island_mode.as_str(),
            "minimized" | "always" | "active" | "manual"
        ) {
            self.island_mode = "minimized".into();
        }
        self.sound_folded
            .retain(|k| matches!(k.as_str(), "player" | "devices" | "apps"));
        if !matches!(self.mixer_style.as_str(), "compact" | "detailed" | "icons") {
            self.mixer_style = "compact".into();
        }
        if !matches!(
            self.island_dock.as_str(),
            "topLeft"
                | "top"
                | "topRight"
                | "left"
                | "center"
                | "right"
                | "bottomLeft"
                | "bottom"
                | "bottomRight"
                | "free"
        ) {
            self.island_dock = "top".into();
        }
        self.island_point = self.island_point.map(|v| v.min(10000));
        if !matches!(
            self.island_glance.as_str(),
            "clock" | "system" | "network" | "volume" | "awake" | "mark"
        ) {
            self.island_glance = "clock".into();
        }
        for color in [&mut self.island_color, &mut self.panel_color] {
            if color.len() != 7
                || !color.starts_with('#')
                || !color[1..].bytes().all(|b| b.is_ascii_hexdigit())
            {
                color.clear();
            }
        }
        if !crate::media::valid_source(&self.media_source) {
            self.media_source = "auto".into();
        }
        if !matches!(
            self.tray_icon.as_str(),
            "mark" | "cpu" | "memory" | "battery"
        ) {
            self.tray_icon = "mark".into()
        }
        if !matches!(
            self.readout.as_str(),
            "summary" | "cpu" | "memory" | "network" | "none"
        ) {
            self.readout = "summary".into();
        }
        if self.accent.len() != 7
            || !self.accent.starts_with('#')
            || !self.accent[1..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            self.accent = "#0a84ff".into();
        }
        if let Some(mut pos) = self.position {
            for coord in &mut pos {
                *coord = (*coord).clamp(-100000, 100000);
            }
            self.position = Some(pos);
        }
        self.width = self.width.clamp(316, 520);
        self.text_scale = self.text_scale.clamp(90, 130);
        self.island_width = self.island_width.clamp(332, 640);
        self.island_offset = self.island_offset.min(120);
        self.island_display = self.island_display.min(32);
        self.monitor_interval = self.monitor_interval.clamp(1, 15);
        self.threshold = self.threshold.clamp(25, 100);
        self.alert_minutes = self.alert_minutes.clamp(1, 60);
        self.focus_delay = self.focus_delay.clamp(200, 2000);
        self.clipboard_limit = self.clipboard_limit.clamp(5, 200);
        self.clear_minutes = self.clear_minutes.clamp(1, 1440);
        self.awake_minutes = self.awake_minutes.min(1440);
        self.timer_minutes = self.timer_minutes.clamp(1, 1440);
        self.reader_wpm = self.reader_wpm.clamp(30, 450);
        self.reader_size = self.reader_size.clamp(18, 96);
        for shortcut in [
            &mut self.tray_shortcut,
            &mut self.quick_shortcut,
            &mut self.search_shortcut,
            &mut self.mic_shortcut,
            &mut self.layout_shortcut,
            &mut self.switcher_shortcut,
            &mut self.radial_shortcut,
        ] {
            if shortcut.len() > 40 || !shortcut.is_ascii() {
                shortcut.clear();
            }
        }
    }
    pub fn patch(&self, patch: &Value) -> Result<Self> {
        let mut data = serde_json::to_value(self)?;
        for (key, value) in patch.as_object().context("Expected settings")? {
            if key == "layouts" {
                bail!("Use the layout manager to edit profiles.")
            }
            if key == "providerFiles" {
                bail!("Choose a log with the Windows file picker.")
            }
            if data.get(key).is_none() {
                bail!("Unknown preference {key}");
            }
            data[key] = value.clone();
        }
        let mut updated: Self = serde_json::from_value(data)?;
        updated.normalize();
        Ok(updated)
    }
    pub fn import(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 128 * 1024 {
            bail!("This settings file is too large.");
        }
        let value: Value = serde_json::from_slice(bytes)?;
        if value["version"] != 1 || !value["installed"].is_array() {
            bail!("Choose an Exavier settings backup.");
        }
        let mut pref: Self = serde_json::from_value(value)?;
        // Restoring a backup on another PC never activates sensitive watchers.
        pref.disabled.extend(strings(&CONSENT));
        if pref.installed.contains("notchCalendar") {
            pref.disabled.insert("notchCalendar".into());
        }
        pref.position = None;
        pref.provider_files.clear();
        pref.live_previews = false;
        pref.output_priority.clear();
        pref.input_priority.clear();
        pref.normalize();
        Ok(pref)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub title: String,
    pub text: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub notes: Vec<Entry>,
    pub snippets: Vec<Entry>,
    pub script: String,
}
impl Library {
    pub fn validate(&self) -> Result<()> {
        if self.notes.len() > 128
            || self.snippets.len() > 512
            || self.script.len() > 1_000_000
            || self
                .notes
                .iter()
                .chain(&self.snippets)
                .any(|e| e.title.len() > 512 || e.text.len() > 1_000_000)
            || serde_json::to_vec(self)?.len() > 8_000_000
        {
            bail!("This edit exceeds the local notebook capacity.");
        }
        Ok(())
    }
}
pub fn app_dir() -> Result<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing Local AppData")?)
        .join("Exavier")
        .join("Compact");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
pub fn load<T: serde::de::DeserializeOwned + Default>(file: &Path) -> Result<T> {
    if !file.exists() {
        return Ok(T::default());
    }
    let bytes = fs::read(file)?;
    if bytes.len() > 9_000_000 {
        bail!("{} is too large.", file.display());
    }
    serde_json::from_slice(&bytes).with_context(|| format!("Could not read {}", file.display()))
}
pub fn write_atomic(file: &Path, data: &[u8]) -> Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // Create only a new scratch file. Never truncate a pre-existing path.
    struct Scratch(Option<PathBuf>);
    impl Drop for Scratch {
        fn drop(&mut self) {
            if let Some(path) = self.0.take() {
                let _ = fs::remove_file(path);
            }
        }
    }
    for _ in 0..32 {
        let mut name = file.as_os_str().to_os_string();
        name.push(format!(
            ".{}.{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let path = PathBuf::from(name);
        let mut f = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        };
        let mut scratch = Scratch(Some(path));
        let written = f.write_all(data).and_then(|_| f.sync_all());
        drop(f);
        written?;
        fs::rename(scratch.0.as_ref().unwrap(), file)?;
        scratch.0 = None;
        return Ok(());
    }
    bail!("Cannot create a new temporary file.")
}
pub fn save<T: Serialize>(file: &Path, data: &T) -> Result<()> {
    write_atomic(file, &serde_json::to_vec(data)?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn atomic_write_does_not_truncate_existing_legacy_scratch() {
        let dir =
            std::env::temp_dir().join(format!("exavier-atomic-fixture-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("sample.json");
        let mut scratch = file.as_os_str().to_os_string();
        scratch.push(format!(".{}.tmp", std::process::id()));
        let scratch = std::path::PathBuf::from(scratch);
        std::fs::write(&scratch, b"existing sentinel").unwrap();
        super::write_atomic(&file, b"new data").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new data");
        assert_eq!(std::fs::read(&scratch).unwrap(), b"existing sentinel");
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_file(&scratch).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }
    #[test]
    fn saved_layouts_do_not_reactivate_tools_or_copy_private_paths() {
        let mut p = super::Preferences::default()
            .layout("save", "Work")
            .unwrap();
        p.accent = "#121212".into();
        p.width = 464;
        p.installed.remove("scratchpad");
        p.layouts.get_mut("Work").unwrap()["disabled"] = serde_json::json!([]);
        p.layouts.get_mut("Work").unwrap()["providerFiles"] =
            serde_json::json!({"Codex":"private-file.jsonl"});
        p.normalize();
        let restored = p.layout("load", "Work").unwrap();
        assert_eq!(restored.width, 316);
        assert_eq!(restored.accent, "#0a84ff");
        assert!(!restored.active("notchAgents") && !restored.active("scratchpad"));
        assert!(!restored.layouts["Work"]
            .to_string()
            .contains("private-file"));
        assert!(restored.layout("save", " ").is_err());
        let exported = serde_json::to_vec(&restored).unwrap();
        let imported = super::Preferences::import(&exported).unwrap();
        assert_eq!(imported.layouts, restored.layouts);
        assert!(restored
            .layout("delete", "Work")
            .unwrap()
            .layouts
            .is_empty());
    }
    use super::*;
    use serde_json::json;
    #[test]
    fn audio_ranks_stay_local_and_are_bounded() {
        let mut p = Preferences::default();
        p.installed.insert("audioPriority".into());
        p.disabled.remove("audioPriority");
        p.live_previews = true;
        p.output_priority = vec![
            ("id".into(), "Speaker".into()),
            ("id".into(), "Old".into()),
            ("bad\0".into(), "invalid".into()),
        ];
        p.input_priority = (0..14)
            .map(|i| (format!("device-{i}"), "Mic".into()))
            .collect();
        p.normalize();
        assert_eq!(p.output_priority.len(), 1);
        assert_eq!(p.input_priority.len(), 12);
        assert!(p.active("audioPriority"));
        let imported = Preferences::import(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(!imported.active("audioPriority"));
        assert!(!imported.live_previews);
        assert!(imported.output_priority.is_empty() && imported.input_priority.is_empty());
    }
    #[test]
    fn compact_presets_restore_island_colors_and_groups_without_permissions() {
        let start = Preferences::default();
        assert_eq!(start.width, 316);
        assert!(start.compact && !start.pinned);
        assert_eq!(start.installed.len(), 10);
        assert!(start.active("music") && start.active("monitorGPU") && start.active("notch"));
        assert!(!start.active("fileConverter") && !start.active("notchCalendar"));
        let p=start.patch(&json!({"islandWidth":700,"panelColor":"#FFFFFF","islandColor":"#1546a0","islandPoint":[6400,11500],"islandDock":"free","islandLocked":true,"islandGlance":"network","islandMode":"always","mixerStyle":"icons","soundFolded":["apps","unknown"]})).unwrap().layout("save","Studio").unwrap();
        assert_eq!(p.solid_rgb(true), Some([21, 70, 160]));
        assert_eq!(p.solid_rgb(false), Some([255u8; 3]));
        let other=p.patch(&json!({"panelColor":"invalid","islandColor":"#wrong","islandWidth":12,"islandPoint":[0,0],"islandMode":"manual","islandDock":"right","soundFolded":[],"installed":["notchCalendar"]})).unwrap();
        assert_eq!(other.solid_rgb(true), None);
        assert_eq!(other.solid_rgb(false), None);
        assert_eq!(other.island_width, 332);
        let restored = other.layout("load", "Studio").unwrap();
        assert_eq!(restored.island_width, 640);
        assert_eq!(restored.island_point, [6400, 10000]);
        assert_eq!(restored.island_mode, "always");
        assert!(
            restored.island_locked
                && restored.sound_folded.contains("apps")
                && !restored.sound_folded.contains("unknown")
        );
        assert_eq!(restored.island_glance, "network");
        assert_eq!(restored.mixer_style, "icons");
        assert_eq!(restored.installed, other.installed);
        let backup = Preferences::import(&serde_json::to_vec(&restored).unwrap()).unwrap();
        assert!(!backup.active("notchCalendar"));
    }
    #[test]
    fn catalog_matches_defaults() {
        let p = Preferences::default();
        assert!(p.installed.iter().all(|s| feature(s)));
        assert!(CONSENT.iter().all(|id| !p.active(id)));
        assert_eq!(
            FEATURES.len(),
            FEATURES
                .iter()
                .map(|f| &f[0])
                .collect::<BTreeSet<_>>()
                .len()
        );
        assert!(FEATURES.iter().all(|it| SECTIONS.contains(&it[5].as_str())));
    }
    #[test]
    fn patches_preserve_order_and_bound_values() {
        let p = Preferences::default()
            .patch(&json!({"width":2000,"order":["system","bad","system"],"accent":"url(a)"}))
            .unwrap();
        assert_eq!(p.width, 520);
        assert_eq!(p.order.len(), 8);
        assert_eq!(p.order[0], "system");
        assert_eq!(p.accent, "#0a84ff");
    }
    #[test]
    fn uninstall_stops_and_preserves() {
        let p = Preferences::default()
            .patch(&json!({"timerMinutes":80,"installed":[]}))
            .unwrap();
        assert!(!p.active("notchTimer"));
        let p = p.patch(&json!({"installed":["notchTimer"]})).unwrap();
        assert!(p.active("notchTimer"));
        assert_eq!(p.timer_minutes, 80);
    }
    #[test]
    fn source_paths_stay_local() {
        let path = std::env::temp_dir().join("private.jsonl");
        let value = json!({"providerFiles":{"Codex":path}});
        assert!(Preferences::default().patch(&value).is_err());
        let file = json!({"version":1,"installed":["notchAgents"],"providerFiles":{"Codex":path}});
        assert!(Preferences::import(file.to_string().as_bytes())
            .unwrap()
            .provider_files
            .is_empty());
    }
    #[test]
    fn imported_watchers_stay_off() {
        let pref = Preferences::import(
            br#"{"version":1,"installed":["clipboardHistory","notchAgents"],"disabled":[]}"#,
        )
        .unwrap();
        assert!(!pref.active("clipboardHistory") && !pref.active("notchAgents"));
        assert!(Preferences::import(b"{}").is_err());
    }
}

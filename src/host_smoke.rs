// Development-only end-to-end check. Uses a separate data directory and no
// system hotkeys. Never changes other windows, audio or clipboard contents.
struct Smoke {
    step: usize,
    when: Instant,
    start: Instant,
    error: Option<String>,
}
impl Smoke {
    fn new() -> Self {
        Self {
            step: 0,
            when: Instant::now(),
            start: Instant::now(),
            error: None,
        }
    }
}
impl App {
    fn smoke_step(&mut self) -> Result<()> {
        if self.trace.start.elapsed() > Duration::from_secs(85) {
            anyhow::bail!("Timed out waiting for native UI step {}", self.trace.step);
        }
        if self.trace.when.elapsed() < Duration::from_millis(1100) {
            return Ok(());
        }
        let current = match self.trace.step {
            0 => (Kind::Panel, "system"),
            1 => (Kind::Panel, "mixer"),
            2 => (Kind::Panel, "utilities"),
            3 => (Kind::Settings, "features"),
            4 => (Kind::Settings, "general"),
            5 => (Kind::Island, "island"),
            6 => (Kind::Command, "command"),
            7 => (Kind::Command, "radial"),
            8 => (Kind::Reader, "reader"),
            9 => (Kind::Panel, "reopened"),
            10 => (Kind::Island, "minimized"),
            11 => (Kind::Island, "preview-332"),
            12 => (Kind::Island, "preview-640"),
            13 => (Kind::Island, "after-preview"),
            14 => (Kind::Island, "right-edge"),
            15 => (Kind::Island, "free-position"),
            16 => (Kind::Panel, "restored-panel"),
            17 => (Kind::Island, "after-focus-loss"),
            18 => (Kind::Island, "song-only"),
            19 => (Kind::Island, "song-and-timer"),
            20 => (Kind::Island, "song-expanded"),
            21 => (Kind::Island, "timer-expanded"),
            22 => (Kind::Island, "after-timer"),
            23 => (Kind::Island, "after-song"),
            24 => (Kind::Panel, "network"),
            _ => {
                self.quitting = true;
                return Ok(());
            }
        };
        let (kind, label) = current;
        let Some(v) = self.views.get(&kind) else {
            return Ok(());
        };
        if !v.ready || !v.visible() {
            if self.trace.when.elapsed() > Duration::from_secs(15) {
                anyhow::bail!(
                    "Waiting for {label} timed out (requested {}, ready {}, visible {})",
                    v.wanted,
                    v.ready,
                    v.visible()
                );
            }
            return Ok(());
        }
        if self.trace.step == 0 && !self.data["stats"]["memory"].is_number() {
            return Ok(());
        }
        let r = desktop::rect(v.hwnd)?;
        if kind == Kind::Island {
            let screen = desktop::Screen::window(v.hwnd);
            let w = r.right - r.left;
            match self.trace.step {
                10 | 13 => {
                    if self.trace.step == 13 && (self.width_preview.is_some() || v.expanded) {
                        return Ok(());
                    }
                    ensure!(
                        !v.expanded && r.bottom - r.top == screen.px(35),
                        "Expected a minimized island"
                    );
                    ensure!(
                        (r.left + r.right - screen.area.left - screen.area.right).abs() <= 1,
                        "Island was not centered"
                    );
                }
                11 | 12 => {
                    let px = if self.trace.step == 11 { 332 } else { 640 };
                    ensure!(
                        v.expanded && w == screen.px(px).min(screen.width()),
                        "Expected a visible expanded {px} px island, got {w}"
                    );
                    ensure!(
                        r.bottom - r.top > screen.px(65),
                        "The width changed but content did not expand."
                    );
                }
                14 => ensure!(
                    r.right == screen.area.right - screen.px(self.p.island_offset as i32),
                    "Island not at selected edge"
                ),
                15 => {
                    ensure!(self.p.island_dock == "free", "Drag was not persisted");
                    let saved: Preferences = prefs::load(&self.dir.join("settings.json"))?;
                    ensure!(
                        saved.island_point == self.p.island_point
                            && saved.island_point[0].abs_diff(2400) < 25
                            && saved.island_point[1].abs_diff(7200) < 25,
                        "Wrong saved drag point"
                    );
                }
                18 | 19 | 22 | 23 => {
                    let width = match self.trace.step {
                        19 => 344,
                        23 => 174,
                        _ => 278,
                    };
                    ensure!(
                        !v.expanded
                            && r.bottom - r.top == screen.px(35)
                            && w == screen.px(width).min(screen.width()),
                        "Expected compact width {width} during {label}, got {w} physical pixels"
                    );
                    ensure!(
                        (r.left + r.right - screen.area.left - screen.area.right).abs() <= 1,
                        "Island shifted off center when activities changed"
                    );
                }
                20 | 21 => ensure!(
                    v.expanded
                        && w == screen.px(390).min(screen.width())
                        && r.bottom - r.top > screen.px(205),
                    "Expanded island did not fit simultaneous activities"
                ),
                _ => (),
            }
        }
        if self.trace.step == 16 {
            ensure!(
                !self.views[&Kind::Island].visible(),
                "Island did not minimize back into the panel."
            );
        }
        if label == "radial" {
            ensure!(
                r.right - r.left == r.bottom - r.top,
                "Radial menu is not square."
            );
        }
        if self.trace.step == 17 {
            ensure!(
                !self.views[&Kind::Panel].visible(),
                "Unpinned panel remained visible when focus changed"
            );
        }
        let path = self.dir.join(format!("{label}.png"));
        v.capture(&path)?;
        ensure!(path.metadata()?.len() > 800, "No content in {label}");
        eprintln!(
            "Native {label} · {} x {} · {} bytes",
            r.right - r.left,
            r.bottom - r.top,
            path.metadata()?.len()
        );
        self.trace.step += 1;
        match self.trace.step {
            1 => self.show(Kind::Panel, "mixer")?,
            2 => self.show(Kind::Panel, "utilities")?,
            3 => self.show(Kind::Settings, "features")?,
            4 => self.show(Kind::Settings, "general")?,
            5 => {
                self.hide(Kind::Settings);
                self.show(Kind::Island, "open")?;
            }
            6 => self.show(Kind::Command, "commandBar")?,
            7 => self.show(Kind::Command, "radialMenu")?,
            8 => {
                self.hide(Kind::Command);
                self.lib.script =
                    "This is a local rendering check. [Pause] Read at your own pace.".into();
                self.show(Kind::Reader, "manual")?;
            }
            9 => {
                self.hide(Kind::Reader);
                self.hide(Kind::Panel);
                self.show(Kind::Panel, "system")?;
            }
            10 => {
                self.apply(self.p.patch(&json!({"islandMode":"minimized","islandDock":"top","islandColor":"#ffffff","panelColor":"#1546a0"}))?)?;
                self.hide(Kind::Panel);
                self.show(Kind::Settings, "island")?;
            }
            11 => self.action(Kind::Settings, json!({"type":"islandPreview","width":332}))?,
            12 => {
                self.action(
                    Kind::Settings,
                    json!({"type":"islandPreview","width":640,"commit":true}),
                )?;
                self.action(
                    Kind::Settings,
                    json!({"type":"prefs","patch":{"islandWidth":640}}),
                )?;
            }
            13 => {}
            14 => self.apply(
                self.p
                    .patch(&json!({"islandDock":"right","islandColor":"#b32235"}))?,
            )?,
            15 => {
                let hwnd = self.hwnd(Kind::Island);
                let s = desktop::Screen::window(hwnd);
                desktop::place(
                    hwnd,
                    s.island(r.right - r.left, r.bottom - r.top, "free", [2400, 7200], 0),
                )?;
                self.dispatch(Event::FinishedDrag(Kind::Island))?;
            }
            16 => {
                self.hide(Kind::Settings);
                self.action(Kind::Island, json!({"type":"show","kind":"panel"}))?;
            }
            17 => {
                self.apply(
                    self.p
                        .patch(&json!({"pinned":false,"islandDock":"top","islandLocked":true}))?,
                )?;
                self.show(Kind::Settings, "sound")?;
            }
            18 => {
                self.hide(Kind::Settings);
                self.apply(self.p.patch(&json!({
                    "islandLocked":false, "islandActivity":true, "islandWidth":390,
                    "islandColor":"", "islandSections":["music","notchTimer"]
                }))?)?;
                self.show(Kind::Island, "")?;
                self.save_data("media", json!({
                    "available":true,"playing":true,"sourceId":"test-only",
                    "app":"Local player","title":"Evening in Oslo","artist":"Demo session",
                    "duration":260,"pos":53,"can":{"next":true,"toggle":true,"previous":true,"seek":true}
                }));
            }
            19 => self.action(Kind::Island, json!({"type":"timer","action":"start"}))?,
            20 => self.show(Kind::Island, "music")?,
            21 => self.show(Kind::Island, "notchTimer")?,
            22 => {
                self.action(Kind::Island, json!({"type":"timer","action":"reset"}))?;
                self.show(Kind::Island, "")?;
            }
            23 => self.save_data("media", json!({"available":false})),
            24 => {
                self.apply(self.p.patch(&json!({"pinned":true}))?)?;
                self.show(Kind::Panel, "network")?;
            }
            _ => {
                let stats = &self.data["stats"];
                ensure!(
                    stats["network"]
                        .as_object()
                        .is_some_and(|net| net.len() == 4
                            && ["up", "down", "sent", "received"]
                                .iter()
                                .all(|k| net[*k].is_number())),
                    "Expected only traffic totals and rates in the Network view"
                );
                eprintln!("CPU: {} · RAM: {} · GPU: {} · disks: {} · sessions: {} · media available: {} · Spotify: {}",
                    stats["cpu"],stats["memory"],stats["gpu"],stats["disks"].as_array().map_or(0,Vec::len),
                    self.data["audio"]["apps"].as_array().map_or(0,Vec::len),self.data["media"]["available"],self.data["media"]["spotify"]);
                ensure!(
                    stats["cpu"].is_number() && stats["memory"].is_number(),
                    "No hardware readings"
                );
                std::fs::write(
                    self.dir.join("verified.txt"),
                    "Native UI and monitor checks passed.\n",
                )?;
                self.quitting = true;
            }
        }
        self.trace.when = Instant::now();
        Ok(())
    }
}

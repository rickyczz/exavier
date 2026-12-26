// SPDX-License-Identifier: GPL-3.0-or-later
//! Time-consuming data providers have separate workers so a pending media
//! operation, network adapter query or initial log scan cannot stall the panel.
use crate::{
    audio::{Mixer, Priority},
    media::Player,
    monitor::Monitor,
    prefs::Preferences,
    shell::{send, Event},
    usage::Reader,
};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::System::{
    Power::*,
    WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

#[derive(Clone)]
struct Config {
    p: Arc<Preferences>,
    visible: bool,
    island: bool,
}
enum Work {
    Config(Config),
    Meter(bool),
    Refresh,
    Reset,
    ApplyPriority,
    Audio(String, String, f64),
    Route(String, String),
    Media(String, String, f64),
}
enum Signal {
    Action(Work),
    Poll,
    Done,
}
fn receive(rx: &Receiver<Work>, due: Option<Instant>) -> Signal {
    if let Some(t) = due {
        match rx.recv_timeout(t.saturating_duration_since(Instant::now())) {
            Ok(w) => Signal::Action(w),
            Err(RecvTimeoutError::Timeout) => Signal::Poll,
            Err(RecvTimeoutError::Disconnected) => Signal::Done,
        }
    } else {
        rx.recv().map(Signal::Action).unwrap_or(Signal::Done)
    }
}
fn post(key: &'static str, v: Value) {
    send(Event::Data(key, v))
}
fn fail(e: anyhow::Error) {
    send(Event::Feedback(format!("{e:#}"), true))
}
pub struct Services {
    monitor: Sender<Work>,
    media: Sender<Work>,
    audio: Sender<Work>,
    usage: Sender<Work>,
    level: Sender<Work>,
}
fn worker(name: &str, body: fn(Receiver<Work>)) -> Result<Sender<Work>> {
    let (tx, rx) = channel();
    thread::Builder::new().name(name.into()).spawn(move || {
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        body(rx);
        if init {
            unsafe { RoUninitialize() }
        }
    })?;
    Ok(tx)
}
impl Services {
    pub fn start() -> Result<Self> {
        Ok(Self {
            monitor: worker("monitor", monitor)?,
            media: worker("playback", media)?,
            audio: worker("audio", audio)?,
            usage: worker("local-usage", usage)?,
            level: worker("output-level", level)?,
        })
    }
    pub fn configure(&self, p: &Preferences, visible: bool, island: bool) {
        let state = Config {
            p: Arc::new(p.clone()),
            visible,
            island,
        };
        for tx in [&self.monitor, &self.audio, &self.media, &self.usage] {
            let _ = tx.send(Work::Config(state.clone()));
        }
    }
    pub fn output_meter(&self, enabled: bool) {
        let _ = self.level.send(Work::Meter(enabled));
    }
    pub fn action(&self, key: &str, v: &Value) {
        let action = v["action"].as_str().unwrap_or_default().to_string();
        let value = v["value"].as_f64().unwrap_or(0.);
        let _ = match key {
            "netReset" => self.monitor.send(Work::Reset),
            "priority" => self.audio.send(Work::ApplyPriority),
            "audio" if action == "route" => self.audio.send(Work::Route(
                v["target"].as_str().unwrap_or("").into(),
                v["value"].as_str().unwrap_or("").into(),
            )),
            "audio" => self.audio.send(Work::Audio(
                v["target"].as_str().unwrap_or("").into(),
                action,
                value,
            )),
            "media" => self.media.send(Work::Media(
                v["source"].as_str().unwrap_or_default().to_owned(),
                action,
                value,
            )),
            "refreshMedia" => self.media.send(Work::Refresh),
            "usage" => self.usage.send(Work::Refresh),
            _ => return,
        };
    }
}
fn level(rx: Receiver<Work>) {
    let mut due = None;
    let mut meter = None;
    let mut refresh = Instant::now();
    let mut previous = None;
    loop {
        match receive(&rx, due) {
            Signal::Done => break,
            Signal::Action(Work::Meter(false)) => {
                due = None;
                meter = None;
                previous = None;
                continue;
            }
            Signal::Action(Work::Meter(true)) | Signal::Poll => {}
            _ => continue,
        }
        if meter.is_none() || Instant::now() >= refresh {
            meter = crate::audio::output_meter().ok();
            refresh = Instant::now() + Duration::from_secs(5);
        }
        let peak = meter
            .as_ref()
            .and_then(|m| unsafe { m.GetPeakValue() }.ok())
            .map(|v| (v.clamp(0., 1.).sqrt() * 100.).round() as u8);
        if peak != previous || peak.is_some_and(|n| n > 0) {
            post("level", json!(peak));
            previous = peak;
        }
        due = Some(Instant::now() + Duration::from_millis(if peak.is_some() { 90 } else { 2000 }));
    }
}
fn monitor(rx: Receiver<Work>) {
    let mut c = None;
    let mut due = None;
    let mut meter = Monitor::default();
    loop {
        match receive(&rx, due) {
            Signal::Done => break,
            Signal::Action(Work::Config(cfg)) => c = Some(cfg),
            Signal::Action(Work::Reset) => meter.reset_network(),
            _ => (),
        }
        let Some(cfg) = c.as_ref() else { continue };
        let p = &cfg.p;
        if !cfg.visible && p.readout == "none" && p.tray_icon == "mark" && !p.active("alerts") {
            due = None;
            meter = Monitor::default();
            continue;
        }
        let (stats, alert) = meter.sample(p, cfg.visible);
        post("stats", stats);
        if let Some(alert) = alert {
            send(Event::Balloon("High resource usage".into(), alert))
        }
        due = Some(
            Instant::now()
                + Duration::from_secs(if cfg.visible {
                    p.monitor_interval as u64
                } else {
                    (p.monitor_interval as u64).max(6)
                }),
        )
    }
}
fn media(rx: Receiver<Work>) {
    let mut c = None;
    let mut due = None;
    let mut player = Player::default();
    let mut previous = Value::Null;
    loop {
        match receive(&rx, due) {
            Signal::Done => break,
            Signal::Action(Work::Config(cfg)) => c = Some(cfg),
            Signal::Action(Work::Media(source, cmd, v)) => {
                if c.as_ref().is_some_and(|cfg| cfg.p.active("music")) {
                    if let Err(e) = player.control(&source, &cmd, v) {
                        fail(e)
                    }
                    previous = Value::Null;
                }
            }
            Signal::Action(Work::Refresh) => {
                previous = Value::Null;
                player = Player::default()
            }
            _ => (),
        }
        let Some(cfg) = c.as_ref() else { continue };
        if !cfg.p.active("music") || (!cfg.visible && !cfg.island) {
            player = Player::default();
            due = None;
            previous = Value::Null;
            continue;
        }
        let data=player.read(&cfg.p.media_source,cfg.p.media_art).unwrap_or_else(|_|{
            player=Player::default();
            json!({"available":false,"error":"Windows media sessions are unavailable. Start a player, then refresh."})
        });
        let is_playing = data["playing"] == true;
        let idle = data["available"] != true;
        // The renderer advances playback locally between periodic corrections.
        if data != previous {
            previous = data.clone();
            if let Some(obj) = previous.as_object_mut() {
                obj.remove("art");
            }
            post("media", data);
        }
        due = Some(
            Instant::now()
                + Duration::from_millis(if idle {
                    3500
                } else if is_playing {
                    1250
                } else {
                    2200
                }),
        );
    }
}
fn audio(rx: Receiver<Work>) {
    let mut c = None;
    let mut due = None;
    let mut mixer = Mixer::default();
    let mut prev = Value::Null;
    let mut ranking = Priority::default();
    let mut previous_ranks = Value::Null;
    loop {
        let mut changed = false;
        let mut apply = false;
        match receive(&rx, due) {
            Signal::Done => break,
            Signal::Action(Work::Config(cfg)) => c = Some(cfg),
            Signal::Action(Work::ApplyPriority) => apply = true,
            Signal::Action(Work::Route(target, device)) => {
                if let Some(cfg) = c.as_ref() {
                    match mixer.route(&cfg.p,&target,&device){
                        Ok(())=>send(Event::Feedback("Output saved. Restart playback if the app stays on the previous device.".into(),false)),
                        Err(e)=>fail(e)
                    }
                    changed = true;
                }
            }
            Signal::Action(Work::Audio(target, cmd, v)) => {
                if let Some(cfg) = c.as_ref() {
                    if let Err(e) = mixer.act(&cfg.p, &target, &cmd, v) {
                        fail(e)
                    }
                    changed = true;
                }
            }
            _ => (),
        }
        let Some(cfg) = c.as_ref() else { continue };
        let p = &cfg.p;
        let watching = p.active("audioPriority")
            && (!p.input_priority.is_empty() || !p.output_priority.is_empty());
        if !p.active("audioPriority") {
            ranking = Priority::default();
            previous_ranks = Value::Null;
        } else if cfg.visible || watching || apply {
            let data = match ranking.update(p, apply) {
                Ok((data, count, available)) => {
                    changed |= count > 0;
                    if apply {
                        if let Some(error) = data["error"].as_str() {
                            send(Event::Feedback(error.into(), true));
                        } else {
                            let message = if !available {
                                "No ranked devices are connected."
                            } else if count == 0 {
                                "Preferred devices are already selected."
                            } else {
                                "Audio device priority applied."
                            };
                            send(Event::Feedback(message.into(), false));
                        }
                    }
                    data
                }
                Err(e) => {
                    if apply {
                        fail(e)
                    }
                    json!({"error":"Windows Audio is unavailable."})
                }
            };
            if data != previous_ranks || apply {
                previous_ranks = data.clone();
                post("priorities", data);
            }
        } else {
            ranking = Priority::default();
        }
        if !["micMute", "mixer", "soundOutputSwitcher"]
            .iter()
            .any(|k| p.active(k))
            || (!cfg.visible && !changed)
        {
            mixer = Mixer::default();
            prev = Value::Null;
            due = (watching || (p.active("audioPriority") && cfg.visible))
                .then(|| Instant::now() + Duration::from_secs(4));
            continue;
        }
        let data = mixer
            .read(p)
            .unwrap_or_else(|_| json!({"error":"Windows Audio is unavailable.","apps":[]}));
        if data != prev || changed {
            prev = data.clone();
            post("audio", data);
        }
        due = Some(Instant::now() + Duration::from_millis(1700));
    }
}
fn usage(rx: Receiver<Work>) {
    let mut c: Option<Config> = None;
    let mut due = None;
    let mut reader = Reader::default();
    let mut prev = Value::Null;
    loop {
        match receive(&rx, due) {
            Signal::Done => break,
            Signal::Action(Work::Config(cfg)) => {
                let unchanged = c.as_ref().is_some_and(|old| {
                    old.p.active("notchAgents") == cfg.p.active("notchAgents")
                        && old.p.providers == cfg.p.providers
                        && old.p.provider_files == cfg.p.provider_files
                        && old.p.show_projects == cfg.p.show_projects
                        && old.visible == cfg.visible
                        && old.island == cfg.island
                        && old.p.agent_notices == cfg.p.agent_notices
                });
                if c.as_ref().is_some_and(|old| {
                    old.p.provider_files != cfg.p.provider_files
                        || old.p.providers != cfg.p.providers
                }) {
                    reader = Reader::default();
                    prev = Value::Null;
                }
                c = Some(cfg);
                if unchanged {
                    continue;
                }
            }
            Signal::Action(Work::Refresh) => prev = Value::Null,
            _ => (),
        }
        let Some(cfg) = c.as_ref() else { continue };
        if !cfg.p.active("notchAgents") {
            reader = Reader::default();
            prev = Value::Null;
            due = None;
            continue;
        }
        if !cfg.visible && !cfg.island && !cfg.p.agent_notices {
            due = None;
            continue;
        }
        let data = reader.scan(&cfg.p.providers, &cfg.p.provider_files, cfg.p.show_projects);
        if data != prev {
            prev = data.clone();
            post("usage", data);
        }
        due = Some(Instant::now() + Duration::from_secs(if cfg.visible { 7 } else { 15 }));
    }
}

#[derive(Default)]
pub struct Timers {
    stopwatch: bool,
    start: Option<Instant>,
    elapsed: Duration,
    length: Duration,
    paused: bool,
    pub(crate) awake: bool,
    until: Option<Instant>,
    display: bool,
}
impl Timers {
    pub fn busy(&self) -> bool {
        self.awake || self.start.is_some() || self.paused
    }
    pub fn timing(&self) -> bool {
        self.start.is_some() || self.paused
    }
    fn elapsed(&self) -> Duration {
        self.elapsed + self.start.map_or(Duration::ZERO, |t| t.elapsed())
    }
    fn reset(&mut self) {
        self.start = None;
        self.elapsed = Duration::ZERO;
        self.paused = false;
        self.length = Duration::ZERO;
    }
    pub fn command(&mut self, p: &Preferences, cmd: &str) -> Result<()> {
        ensure!(p.active("notchTimer"), "Timers are turned off.");
        match cmd {
            "start" if self.start.is_none() => {
                if !self.paused {
                    self.length = Duration::from_secs(p.timer_minutes as u64 * 60);
                }
                self.start = Some(Instant::now());
                self.paused = false;
            }
            "pause" if self.start.is_some() => {
                self.elapsed = self.elapsed();
                self.paused = true;
                self.start = None;
            }
            "up" | "down" => {
                self.reset();
                self.stopwatch = cmd == "up";
            }
            "reset" => self.reset(),
            _ => (),
        }
        Ok(())
    }
    pub fn value(&self, p: &Preferences) -> Value {
        json!({"stopwatch":self.stopwatch,"running":self.start.is_some(),"paused":self.paused,
            "duration":if self.length.is_zero(){p.timer_minutes as u64*60}else{self.length.as_secs()},
            "elapsed":self.elapsed().as_secs_f64(),"awake":self.awake,
            "awakeLeft":self.until.map(|t|t.saturating_duration_since(Instant::now()).as_secs_f64())})
    }
    pub fn awake(&mut self, p: &Preferences, on: bool) -> Result<()> {
        let on = on && p.active("keepAwake");
        let mut flags = ES_CONTINUOUS;
        if on {
            flags |= ES_SYSTEM_REQUIRED;
            if p.keep_screen {
                flags |= ES_DISPLAY_REQUIRED;
            }
        }
        ensure!(
            unsafe { SetThreadExecutionState(flags) }.0 != 0,
            "Windows refused to change sleep prevention."
        );
        self.awake = on;
        self.display = p.keep_screen;
        self.until = (on && p.awake_minutes > 0)
            .then(|| Instant::now() + Duration::from_secs(p.awake_minutes as u64 * 60));
        Ok(())
    }
    pub fn sync(&mut self, p: &Preferences, prev: &Preferences) -> Result<()> {
        if !p.active("notchTimer") {
            self.reset()
        }
        if self.awake {
            if !p.active("keepAwake") || p.awake_minutes != prev.awake_minutes {
                self.awake(p, true)?;
            } else if self.display != p.keep_screen {
                let t = self.until;
                self.awake(p, true)?;
                self.until = t;
            }
        }
        Ok(())
    }
    pub fn tick(&mut self, p: &Preferences) -> Option<String> {
        if self.awake && self.until.is_some_and(|t| t <= Instant::now()) {
            let _ = self.awake(p, false);
            return Some("Keep awake ended. Normal idle sleep is restored.".into());
        }
        if !self.stopwatch && self.start.is_some() && self.elapsed() >= self.length {
            let minutes = self.length.as_secs() / 60;
            self.reset();
            return Some(format!("Your {minutes}-minute timer is finished."));
        }
        None
    }
}
impl Drop for Timers {
    fn drop(&mut self) {
        if self.awake {
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_resume_finish_and_teardown() {
        let mut t = Timers::default();
        let mut p = Preferences::default();
        p.installed.insert("notchTimer".into());
        t.command(&p, "start").unwrap();
        assert!(t.timing());
        t.start = Some(Instant::now() - Duration::from_secs(4));
        t.command(&p, "pause").unwrap();
        assert_eq!(t.elapsed().as_secs(), 4);
        t.command(&p, "start").unwrap();
        t.start = Some(Instant::now() - Duration::from_secs(25 * 60));
        assert!(t.tick(&p).is_some());
        assert!(t.tick(&p).is_none());
        t.command(&p, "up").unwrap();
        t.command(&p, "start").unwrap();
        let old = p.clone();
        p.installed.remove("notchTimer");
        t.sync(&p, &old).unwrap();
        assert!(!t.busy());
    }
}

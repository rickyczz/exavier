// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows implementation of the island's Now Playing adapter. The desktop
//! app owns playback. No Spotify credentials or Web API token are required.
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::{
    Media::{
        Control::{
            GlobalSystemMediaTransportControlsSession as Session,
            GlobalSystemMediaTransportControlsSessionManager as Manager,
            GlobalSystemMediaTransportControlsSessionMediaProperties as Props,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
        },
        MediaPlaybackAutoRepeatMode as Repeat,
    },
    Storage::Streams::DataReader,
};

fn spotify(id: &str) -> bool {
    let app = id.to_ascii_lowercase();
    app == "spotify"
        || app == "spotify.exe"
        || app.starts_with("spotifyab.spotifymusic")
        || app.ends_with("\\spotify.exe")
        || app.ends_with("!spotify")
}
// Keep executable paths out of settings and away from the web surface.
fn app_key(id: &str) -> String {
    format!("app-{:x}", Sha256::digest(id.as_bytes()))[..20].to_string()
}
pub fn valid_source(source: &str) -> bool {
    matches!(source, "auto" | "spotify" | "current")
        || source
            .strip_prefix("app-")
            .is_some_and(|id| id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn app_name(id: &str) -> String {
    let id = id.rsplit(['\\', '!']).next().unwrap_or(id);
    if spotify(id) {
        return "Spotify".into();
    }
    let name = id.trim_end_matches(".exe").trim_end_matches(".EXE");
    match name.to_lowercase().as_str() {
        "chrome" => "Chrome".into(),
        "msedge" => "Edge".into(),
        "firefox" => "Firefox".into(),
        "vivaldi" => "Vivaldi".into(),
        "microsoft.zunemusic" => "Media Player".into(),
        _ => name.chars().take(40).collect(),
    }
}
/// Prefer a playing Spotify session. A paused one does not steal the controls
/// from another playing app unless the user explicitly selected Spotify.
fn pick(source: &str, rows: &[(String, bool)], current: Option<&str>) -> Option<usize> {
    let active = current.and_then(|id| rows.iter().position(|r| r.0 == id));
    let sp = rows.iter().position(|r| spotify(&r.0) && r.1);
    let any_sp = rows.iter().position(|r| spotify(&r.0));
    match source {
        "spotify" => sp.or(any_sp),
        name if name.starts_with("app-") => rows
            .iter()
            .position(|r| r.1 && app_key(&r.0) == name)
            .or_else(|| rows.iter().position(|r| app_key(&r.0) == name)),
        "current" => active.or_else(|| (!rows.is_empty()).then_some(0)),
        _ => sp
            .or_else(|| active.filter(|i| rows[*i].1))
            .or_else(|| rows.iter().position(|r| r.1))
            .or(any_sp)
            .or(active)
            .or_else(|| (!rows.is_empty()).then_some(0)),
    }
}
fn art(props: &Props) -> Option<String> {
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 2 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    let n = reader.LoadAsync(size as u32).ok()?.join().ok()?;
    let mut buf = vec![0u8; n as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let format = if buf.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if buf.starts_with(b"\xff\xd8\xff") {
        "jpeg"
    } else if buf.starts_with(b"RIFF") && buf.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return None;
    };
    Some(format!(
        "data:image/{format};base64,{}",
        STANDARD.encode(buf)
    ))
}
fn position(ticks: i64, start: i64, duration: f64, updated: i64, playing: bool, rate: f64) -> f64 {
    let pos = ticks.saturating_sub(start).max(0) as f64 / 10_000_000.;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        + 11_644_473_600.;
    let elapsed = now - updated as f64 / 10_000_000.;
    let delta = if playing && (0.0..=3600.0).contains(&elapsed) {
        elapsed * rate.clamp(0., 8.)
    } else {
        0.
    };
    (pos + delta).min(if duration > 0. { duration } else { f64::MAX })
}

#[derive(Default)]
pub struct Player {
    manager: Option<Manager>,
    selection: Option<Session>,
    id: String,
    has_art: bool,
    last_key: String,
    start: i64,
    duration: f64,
    art_retry: u8,
}
impl Player {
    fn manager(&mut self) -> Result<&Manager> {
        if self.manager.is_none() {
            self.manager = Some(Manager::RequestAsync()?.join()?)
        }
        Ok(self.manager.as_ref().unwrap())
    }
    pub fn read(&mut self, source: &str, show_art: bool) -> Result<Value> {
        let m = self.manager()?;
        let sessions = m.GetSessions()?;
        let current = m
            .GetCurrentSession()
            .and_then(|s| s.SourceAppUserModelId())
            .ok()
            .map(|s| s.to_string());
        let mut rows = Vec::new();
        let mut list = Vec::new();
        for i in 0..sessions.Size()?.min(64) {
            let Ok(s) = sessions.GetAt(i) else { continue };
            let Ok(id) = s.SourceAppUserModelId() else {
                continue;
            };
            let Ok(info) = s.GetPlaybackInfo() else {
                continue;
            };
            let status = info.PlaybackStatus().unwrap_or(Status::Closed);
            if status == Status::Closed {
                continue;
            }
            let playing = status == Status::Playing;
            // Some Windows shell surfaces register a dormant session with
            // neither playback nor any transport capabilities.
            if !playing && !spotify(&id.to_string()) {
                let Ok(c) = info.Controls() else { continue };
                if ![
                    c.IsPlayEnabled(),
                    c.IsPlayPauseToggleEnabled(),
                    c.IsNextEnabled(),
                    c.IsPreviousEnabled(),
                    c.IsPlaybackPositionEnabled(),
                ]
                .into_iter()
                .any(|x| x.unwrap_or(false))
                {
                    continue;
                }
            }
            rows.push((id.to_string(), playing));
            list.push(s);
        }
        let connected = rows.iter().any(|r| spotify(&r.0));
        let mut sources: Vec<Value> = Vec::new();
        for (app, _) in &rows {
            if spotify(app) {
                continue;
            }
            let key = app_key(app);
            if !sources.iter().any(|row| row["id"] == key) {
                sources.push(json!({"id":key,"name":app_name(app)}));
            }
        }
        let Some(i) = pick(source, &rows, current.as_deref()) else {
            self.selection = None;
            self.last_key.clear();
            self.has_art = false;
            self.id.clear();
            return Ok(json!({"available":false,"spotify":connected,"sources":sources}));
        };
        let (id, playing) = &rows[i];
        let s = &list[i];
        let meta = s.TryGetMediaPropertiesAsync()?.join()?;
        let title = meta.Title().unwrap_or_default().to_string();
        let artist = meta.Artist().unwrap_or_default().to_string();
        let album = meta.AlbumTitle().unwrap_or_default().to_string();
        let key = format!("{id}\n{title}\n{artist}\n{album}");
        let changed = key != self.last_key;
        // An unchanged cover is retained by the host. Only send the data URI
        // when the track, image or artwork preference actually changes.
        let mut artwork = None;
        if !show_art {
            if self.has_art || changed {
                artwork = Some(Value::Null)
            }
            self.has_art = false;
            self.art_retry = 0;
        } else if changed || (!self.has_art && self.art_retry < 3) {
            if changed {
                self.art_retry = 0
            }
            let value = art(&meta);
            self.has_art = value.is_some();
            self.art_retry += 1;
            if changed || self.has_art {
                artwork = Some(json!(value));
            }
        }
        self.last_key = key;
        self.selection = Some(s.clone());
        self.id = id.clone();
        let info = s.GetPlaybackInfo()?;
        let controls = info.Controls()?;
        let rate = info.PlaybackRate().and_then(|v| v.Value()).unwrap_or(1.);
        let mut pos = 0.;
        self.duration = 0.;
        self.start = 0;
        if let Ok(t) = s.GetTimelineProperties() {
            self.start = t.StartTime().unwrap_or_default().Duration;
            self.duration = t
                .EndTime()
                .unwrap_or_default()
                .Duration
                .saturating_sub(self.start)
                .max(0) as f64
                / 10_000_000.;
            pos = position(
                t.Position().unwrap_or_default().Duration,
                self.start,
                self.duration,
                t.LastUpdatedTime().unwrap_or_default().UniversalTime,
                *playing,
                rate,
            );
        }
        let repeat = info
            .AutoRepeatMode()
            .and_then(|v| v.Value())
            .unwrap_or(Repeat::None);
        let mut value = json!({"available":true,"sources":sources,"sourceId":app_key(id),"spotify":connected,"isSpotify":spotify(id),"app":app_name(id),"playing":playing,
            "title":title,"artist":artist,"album":album,"pos":pos,"duration":self.duration,"rate":rate,
            "shuffle":info.IsShuffleActive().and_then(|v|v.Value()).unwrap_or(false),
            "repeat":if repeat==Repeat::Track{"one"}else if repeat==Repeat::List{"all"}else{"none"},
            "can":{"seek":controls.IsPlaybackPositionEnabled().unwrap_or(false) && self.duration>0.,
                "previous":controls.IsPreviousEnabled().unwrap_or(false),"next":controls.IsNextEnabled().unwrap_or(false),
                "toggle":controls.IsPlayPauseToggleEnabled().unwrap_or(false)||controls.IsPlayEnabled().unwrap_or(false)||controls.IsPauseEnabled().unwrap_or(false),
                "repeat":controls.IsRepeatEnabled().unwrap_or(false),"shuffle":controls.IsShuffleEnabled().unwrap_or(false)}
        });
        if let Some(uri) = artwork {
            value["art"] = uri
        }
        Ok(value)
    }
    pub fn control(&self, source: &str, action: &str, value: f64) -> Result<()> {
        ensure!(
            !self.id.is_empty() && source == app_key(&self.id),
            "The selected player changed. Check Now Playing and try again."
        );
        let s = self
            .selection
            .as_ref()
            .context("Start playback in Spotify or another media app first.")?;
        let ok = match action {
            "toggle" => {
                let info = s.GetPlaybackInfo()?;
                if info.Controls()?.IsPlayPauseToggleEnabled()? {
                    s.TryTogglePlayPauseAsync()?.join()?
                } else if info.PlaybackStatus()? == Status::Playing {
                    s.TryPauseAsync()?.join()?
                } else {
                    s.TryPlayAsync()?.join()?
                }
            }
            "next" => s.TrySkipNextAsync()?.join()?,
            "previous" => s.TrySkipPreviousAsync()?.join()?,
            "seek" if value.is_finite() && self.duration > 0. => {
                let ticks = self
                    .start
                    .saturating_add((value.clamp(0., self.duration) * 10_000_000.) as i64);
                s.TryChangePlaybackPositionAsync(ticks)?.join()?
            }
            "shuffle" => s.TryChangeShuffleActiveAsync(value > 0.)?.join()?,
            "repeat" => s
                .TryChangeAutoRepeatModeAsync(match value as i32 {
                    1 => Repeat::List,
                    2 => Repeat::Track,
                    _ => Repeat::None,
                })?
                .join()?,
            _ => bail!("That control is unavailable."),
        };
        if !ok {
            bail!("{} declined that control.", app_name(&self.id))
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spotify_selection_respects_preference() {
        let mut list = vec![
            ("chrome.exe".into(), true),
            ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into(), true),
        ];
        assert_eq!(pick("auto", &list, Some("chrome.exe")), Some(1));
        assert_eq!(pick("current", &list, Some("chrome.exe")), Some(0));
        list[1].1 = false;
        assert_eq!(pick("auto", &list, None), Some(0));
        assert_eq!(pick("spotify", &list, None), Some(1));
        assert_eq!(pick("spotify", &list[..1], None), None);
        assert_eq!(pick("auto", &[], None), None);
        assert!(spotify("Spotify.exe") && !spotify("other-spotify-app.exe"));
    }
    #[test]
    fn fixed_source_never_falls_back_to_another_app() {
        let list = vec![("chrome.exe".into(), false), ("Spotify.exe".into(), true)];
        let key = app_key("chrome.exe");
        assert!(valid_source(&key));
        assert_eq!(pick(&key, &list, None), Some(0));
        assert_eq!(pick(&key, &list[1..], None), None);
        assert!(!valid_source("app-chrome.exe"));
        assert!(Player::default().control(&key, "toggle", 0.).is_err());
    }
    #[test]
    fn timeline_is_bounded() {
        assert_eq!(position(20_000_000, 10_000_000, 5., 0, false, 1.), 1.);
        assert_eq!(position(i64::MAX, 0, 420., 0, true, 1.), 420.);
    }
}

#[cfg(test)]
mod native {
    use super::*;
    use std::{sync::mpsc, thread, time::Duration};
    use windows::{
        core::HSTRING,
        Foundation::{TimeSpan, TypedEventHandler},
        Media::{
            AutoRepeatModeChangeRequestedEventArgs as RepeatArgs, MediaPlaybackStatus,
            MediaPlaybackType, Playback::MediaPlayer,
            PlaybackPositionChangeRequestedEventArgs as PositionArgs,
            ShuffleEnabledChangeRequestedEventArgs as ShuffleArgs,
            SystemMediaTransportControlsButton as Button,
            SystemMediaTransportControlsButtonPressedEventArgs as Args,
            SystemMediaTransportControlsTimelineProperties as Timeline,
        },
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    };
    /// The test player does not have a media source. No sound is played, no
    /// volume is changed, and only a matching test session receives a command.
    #[test]
    #[ignore = "uses the interactive Windows media session manager"]
    fn native_session_round_trip() -> Result<()> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        let result = round_trip();
        unsafe { RoUninitialize() };
        result
    }
    fn round_trip() -> Result<()> {
        let tag = format!("Exavier local fixture {}", std::process::id());
        let test_device = MediaPlayer::new()?;
        test_device.CommandManager()?.SetIsEnabled(false)?;
        let controls = test_device.SystemMediaTransportControls()?;
        controls.SetIsEnabled(true)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.SetIsPreviousEnabled(true)?;
        let (seeks, positions) = mpsc::channel();
        let seek_token =
            controls.PlaybackPositionChangeRequested(
                &TypedEventHandler::<_, PositionArgs>::new(move |_, v| {
                    let _ = seeks.send(v.ok()?.RequestedPlaybackPosition()?.Duration);
                    Ok(())
                }),
            )?;
        let (shuffles, values) = mpsc::channel();
        let shuffle_token =
            controls.ShuffleEnabledChangeRequested(&TypedEventHandler::<_, ShuffleArgs>::new(
                move |_, v| {
                    let _ = shuffles.send(v.ok()?.RequestedShuffleEnabled()?);
                    Ok(())
                },
            ))?;
        let (repeats, modes) = mpsc::channel();
        let repeat_token =
            controls.AutoRepeatModeChangeRequested(&TypedEventHandler::<_, RepeatArgs>::new(
                move |_, v| {
                    let _ = repeats.send(v.ok()?.RequestedAutoRepeatMode()?);
                    Ok(())
                },
            ))?;
        let (tx, rx) = mpsc::channel();
        let token = controls.ButtonPressed(&TypedEventHandler::<_, Args>::new(move |_, v| {
            let _ = tx.send(v.ok()?.Button()?);
            Ok(())
        }))?;
        let display = controls.DisplayUpdater()?;
        display.SetType(MediaPlaybackType::Music)?;
        display.MusicProperties()?.SetTitle(&HSTRING::from(&tag))?;
        display
            .MusicProperties()?
            .SetArtist(&HSTRING::from("Local transport test"))?;
        display.Update()?;
        let timeline = Timeline::new()?;
        let end = TimeSpan {
            Duration: 1_200_000_000,
        };
        timeline.SetEndTime(end)?;
        timeline.SetMaxSeekTime(end)?;
        timeline.SetPosition(TimeSpan {
            Duration: 120_000_000,
        })?;
        controls.UpdateTimelineProperties(&timeline)?;
        controls.SetPlaybackStatus(MediaPlaybackStatus::Paused)?;
        let check = (|| -> Result<()> {
            let mut player = Player::default();
            let manager = Manager::RequestAsync()?.join()?;
            let mut own = None;
            for _ in 0..40 {
                let sessions = manager.GetSessions()?;
                for i in 0..sessions.Size()? {
                    let session = sessions.GetAt(i)?;
                    let Ok(meta) = session.TryGetMediaPropertiesAsync().and_then(|r| r.join())
                    else {
                        continue;
                    };
                    if meta.Title()? == tag.as_str() {
                        own = Some(app_key(&session.SourceAppUserModelId()?.to_string()));
                        break;
                    }
                }
                if own.is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(125));
            }
            let key = own.context("Windows did not publish the local fixture")?;
            let model = player.read(&key, false)?;
            ensure!(
                model["title"] == tag && model["artist"] == "Local transport test",
                "Windows selected a different session"
            );
            ensure!(
                model["can"]["next"] == true && model["can"]["toggle"] == true,
                "Missing transport buttons"
            );
            ensure!(model["playing"] == false, "Unexpected playback state");
            let paused_position = model["pos"].as_f64().unwrap_or_default();
            ensure!(
                model["duration"] == 120.0 && (paused_position - 12.).abs() < 0.01,
                "Timeline decoding failed"
            );
            eprintln!(
                "Synthetic session duration {} s, position {paused_position} s.",
                model["duration"]
            );
            ensure!(
                player.control("app-0000000000000000", "next", 0.).is_err(),
                "A stale command was not rejected"
            );
            player.control(&key, "next", 0.)?;
            ensure!(
                rx.recv_timeout(Duration::from_secs(3))? == Button::Next,
                "Wrong command"
            );
            player.control(&key, "previous", 0.)?;
            ensure!(
                rx.recv_timeout(Duration::from_secs(3))? == Button::Previous,
                "Wrong command"
            );
            player.control(&key, "seek", 42.)?;
            ensure!(
                positions.recv_timeout(Duration::from_secs(3))? == 420_000_000,
                "Incorrect seek time"
            );
            player.control(&key, "shuffle", 1.)?;
            ensure!(
                values.recv_timeout(Duration::from_secs(3))?,
                "Incorrect shuffle state"
            );
            player.control(&key, "repeat", 2.)?;
            ensure!(
                modes.recv_timeout(Duration::from_secs(3))? == Repeat::Track,
                "Incorrect repeat mode"
            );
            player.control(&key, "toggle", 0.)?;
            ensure!(
                rx.recv_timeout(Duration::from_secs(3))? == Button::Play,
                "Wrong command"
            );
            Ok(())
        })();
        controls.RemoveButtonPressed(token)?;
        controls.RemovePlaybackPositionChangeRequested(seek_token)?;
        controls.RemoveShuffleEnabledChangeRequested(shuffle_token)?;
        controls.RemoveAutoRepeatModeChangeRequested(repeat_token)?;
        controls.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
        controls.SetIsEnabled(false)?;
        test_device.Close()?;
        check
    }
}

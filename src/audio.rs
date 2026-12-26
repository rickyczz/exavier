// SPDX-License-Identifier: GPL-3.0-or-later
//! Core Audio lives on one MTA thread. No COM pointers enter a UI message.
use crate::{
    app_icon::{self, Icons},
    prefs::Preferences,
    routing::Routes,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{collections::HashMap, ptr};
use windows::{
    core::{IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::{
            StructuredStorage::{PropVariantClear, PropVariantToStringAlloc},
            *,
        },
    },
};

fn take_text(raw: PWSTR) -> String {
    unsafe {
        if raw.is_null() {
            return String::new();
        }
        let s = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0.cast()));
        s
    }
}

fn label(device: &IMMDevice) -> Result<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ)?;
        let mut val = store.GetValue(&PKEY_Device_FriendlyName)?;
        let text = PropVariantToStringAlloc(&val);
        let _ = PropVariantClear(&mut val);
        Ok(take_text(text?))
    }
}
fn enumerate() -> Result<IMMDeviceEnumerator> {
    unsafe { Ok(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?) }
}
fn endpoint(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<IAudioEndpointVolume> {
    unsafe {
        Ok(e.GetDefaultAudioEndpoint(flow, eMultimedia)?
            .Activate(CLSCTX_ALL, None)?)
    }
}

// The endpoint meter provides a scalar only. No sample capture or loopback
// stream is created.
pub fn output_meter() -> Result<Endpoints::IAudioMeterInformation> {
    unsafe {
        Ok(enumerate()?
            .GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)?)
    }
}

// The desktop policy interface is version-specific. Only its Win10/11 IID is
// requested. Missing interfaces return an actionable error, never a guessed ABI.
#[repr(C)]
pub struct PolicyVtbl {
    base: IUnknown_Vtbl,
    reserved: [usize; 10],
    set_default: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}
windows_core::imp::define_interface!(IPolicy, PolicyVtbl, 0xf8679f50_850a_41cf_9c72_430f290290c8);
windows_core::imp::interface_hierarchy!(IPolicy, IUnknown);

fn set_default(id: &str) -> Result<()> {
    unsafe {
        let e = enumerate()?;
        let name = HSTRING::from(id);
        let device = e.GetDevice(&name)?;
        if device.GetState()? != DEVICE_STATE_ACTIVE {
            bail!("That device is no longer connected.")
        }
        let policy: IPolicy = CoCreateInstance(
            &GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9),
            None,
            CLSCTX_ALL,
        )
        .context("Use Sound settings to switch devices on this version of Windows.")?;
        // Preserve Windows' separate communications-device preference.
        for role in [eConsole, eMultimedia] {
            (policy.vtable().set_default)(policy.as_raw(), PCWSTR(name.as_ptr()), role).ok()?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, serde::Serialize)]
struct Device {
    id: String,
    name: String,
}

fn active_devices(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Vec<Device>> {
    unsafe {
        let items = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut devices = Vec::new();
        for i in 0..items.GetCount()?.min(64) {
            // Abandon an incomplete scan so a transient COM error is never
            // mistaken for a disconnection by the priority worker.
            let dev = items.Item(i)?;
            let id = take_text(dev.GetId()?);
            if !id.is_empty() {
                let name = label(&dev).unwrap_or_else(|_| "Audio device".to_owned());
                devices.push(Device { id, name });
            }
        }
        Ok(devices)
    }
}

fn device_info(e: &IMMDeviceEnumerator, flow: EDataFlow, list: bool) -> Result<Value> {
    unsafe {
        let d = e.GetDefaultAudioEndpoint(flow, eMultimedia)?;
        let id = take_text(d.GetId()?);
        let vol: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
        let devices = if list {
            active_devices(e, flow).unwrap_or_default()
        } else {
            vec![]
        };
        Ok(
            json!({"name":label(&d).unwrap_or_default(),"id":id,"devices":devices,
        "volume":vol.GetMasterVolumeLevelScalar().ok().map(|n|(n*100.).round()),
        "mute":vol.GetMute().ok().map(|b|b.as_bool())}),
        )
    }
}

#[derive(Default)]
pub struct Mixer {
    volumes: HashMap<String, Vec<ISimpleAudioVolume>>,
    pids: HashMap<String, Vec<(u32, String)>>,
    outputs: Vec<String>,
    icons: Icons,
    devices: Vec<String>,
}
impl Mixer {
    pub fn read(&mut self, p: &Preferences) -> Result<Value> {
        unsafe {
            self.volumes.clear();
            self.devices.clear();
            self.pids.clear();
            self.outputs.clear();
            let e = enumerate()?;
            let devices = p.active("soundOutputSwitcher");
            let mut v = json!({"apps":[]});
            for (flow, key, enabled) in [
                (eRender, "out", p.active("mixer")),
                (eCapture, "mic", p.active("micMute")),
            ] {
                if devices || enabled {
                    if let Ok(dev) = device_info(&e, flow, devices) {
                        if let Some(list) = dev["devices"].as_array() {
                            for d in list {
                                if let Some(id) = d["id"].as_str() {
                                    self.devices.push(id.into());
                                    if key == "out" {
                                        self.outputs.push(id.into())
                                    }
                                }
                            }
                        }
                        v[key] = dev;
                    }
                }
            }
            if p.active("mixer") {
                let policy = devices.then(Routes::connect).flatten();
                let mut apps = Vec::<Value>::new();
                let mut groups = HashMap::<String, usize>::new();
                let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
                for i in 0..all.GetCount()?.min(64) {
                    let Ok(d) = all.Item(i) else { continue };
                    let Ok(manager) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                        continue;
                    };
                    let Ok(sessions) = manager.GetSessionEnumerator() else {
                        continue;
                    };
                    let device = label(&d).unwrap_or_default();
                    let device_id = take_text(d.GetId()?);
                    let default_device = v["out"]["id"].as_str() == Some(device_id.as_str());
                    for j in 0..sessions.GetCount().unwrap_or(0).min(256) {
                        let Ok(c) = sessions.GetSession(j) else {
                            continue;
                        };
                        let Ok(state) = c.GetState() else { continue };
                        if state == AudioSessionStateExpired {
                            continue;
                        }
                        let Ok(session) = c.cast::<IAudioSessionControl2>() else {
                            continue;
                        };
                        let Ok(vol) = c.cast::<ISimpleAudioVolume>() else {
                            continue;
                        };
                        let system = session.IsSystemSoundsSession().0 == 0;
                        if system && !default_device && state != AudioSessionStateActive {
                            continue;
                        }
                        let pid = session.GetProcessId().unwrap_or(0);
                        let path = app_icon::path(pid);
                        let key = if system {
                            "System sounds"
                        } else if let Some(path) = &path {
                            path
                        } else {
                            ""
                        };
                        let id = if key.is_empty() {
                            let Ok(instance) = session.GetSessionInstanceIdentifier() else {
                                continue;
                            };
                            short_id(&take_text(instance))
                        } else {
                            short_id(&format!("{device_id}::{key}"))
                        };
                        let name = if system {
                            "System sounds".into()
                        } else {
                            path.as_deref()
                                .map(app_icon::label)
                                .unwrap_or_else(|| format!("Application {pid}"))
                        };
                        let Ok(level) = vol.GetMasterVolume() else {
                            continue;
                        };
                        let muted = vol.GetMute().is_ok_and(|m| m.as_bool());
                        let active = state == AudioSessionStateActive;
                        self.volumes.entry(id.clone()).or_default().push(vol);
                        if !system && pid != 0 {
                            if let Some(exe) = &path {
                                let pids = self.pids.entry(id.clone()).or_default();
                                if !pids.iter().any(|(p, _)| *p == pid) {
                                    pids.push((pid, exe.clone()));
                                }
                            }
                        }
                        let percent = (level * 100.).round();
                        if let Some(&idx) = groups.get(&id) {
                            let group = &mut apps[idx];
                            let tracked = group["active"] == true;
                            if active && !tracked
                                || active == tracked
                                    && percent as f64 > group["volume"].as_f64().unwrap_or(0.)
                            {
                                group["volume"] = json!(percent);
                            }
                            group["active"] = json!(tracked || active);
                            group["mute"] = json!(group["mute"] == true && muted);
                            group["sessions"] = json!(group["sessions"].as_u64().unwrap_or(1) + 1);
                            continue;
                        }
                        let icon = if system {
                            None
                        } else {
                            path.as_deref().and_then(|p| self.icons.image(p))
                        };
                        let can_route = policy.is_some() && !system && self.pids.contains_key(&id);
                        let selected = if can_route {
                            policy
                                .as_ref()
                                .and_then(|api| api.get(pid))
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        groups.insert(id.clone(), apps.len());
                        apps.push(
                            json!({"id":id,"name":name,"device":device,"isDefault":default_device,
                        "canRoute":can_route,"route":selected,"icon":icon,"system":system,
                        "volume":percent,"mute":muted,"active":active,"sessions":1}),
                        );
                    }
                }
                apps.sort_by_key(|a| {
                    let name = a["name"].as_str().unwrap_or_default();
                    (
                        p.mixer_pins.iter().position(|n| n == name).unwrap_or(1000),
                        !a["active"].as_bool().unwrap_or(false),
                        name.to_lowercase(),
                    )
                });
                v["apps"] = Value::Array(apps);
            }
            Ok(v)
        }
    }
    pub fn route(&self, p: &Preferences, target: &str, output: &str) -> Result<()> {
        if !p.active("mixer") || !p.active("soundOutputSwitcher") {
            bail!("Turn on the mixer and output switcher.")
        }
        if !output.is_empty() && !self.outputs.iter().any(|id| output == id) {
            bail!("Choose a connected output.")
        }
        let pairs = self
            .pids
            .get(target)
            .context("This audio session has ended.")?;
        let api = Routes::connect().context("Open Windows Volume mixer to route this app.")?;
        let mut changed = false;
        for (pid, path) in pairs {
            if app_icon::path(*pid).as_ref() != Some(path) {
                continue;
            }
            api.set(*pid, output)?;
            changed = true;
        }
        if !changed {
            bail!("This audio session has ended.")
        }
        Ok(())
    }
    pub fn act(&self, p: &Preferences, target: &str, action: &str, value: f64) -> Result<()> {
        unsafe {
            if action == "device" {
                if !p.active("soundOutputSwitcher") || !self.devices.iter().any(|id| id == target) {
                    bail!("Choose a connected device.")
                }
                return set_default(target);
            }
            let level = (value.clamp(0., 100.) / 100.) as f32;
            if target == "out" || target == "mic" {
                if !p.active(if target == "mic" { "micMute" } else { "mixer" }) {
                    bail!("This feature is turned off.")
                }
                let volume = endpoint(
                    &enumerate()?,
                    if target == "out" { eRender } else { eCapture },
                )?;
                match action {
                    "level" => volume.SetMasterVolumeLevelScalar(level, ptr::null())?,
                    "mute" => volume.SetMute(!volume.GetMute()?.as_bool(), ptr::null())?,
                    _ => bail!("Unknown audio control"),
                }
            } else if p.active("mixer") {
                let volumes = self
                    .volumes
                    .get(target)
                    .context("This audio session has ended.")?;
                let mute = !volumes
                    .iter()
                    .all(|v| v.GetMute().is_ok_and(|x| x.as_bool()));
                for volume in volumes {
                    match action {
                        "level" => volume.SetMasterVolume(level, ptr::null())?,
                        "mute" => volume.SetMute(mute, ptr::null())?,
                        _ => bail!("Unknown audio control"),
                    }
                }
            }
            Ok(())
        }
    }
}
fn short_id(s: &str) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

// Track the highest connected *ranked* endpoint separately for each direction.
// A user's manual selection is sticky until the preferred endpoint changes.
// A fresh baseline is taken on startup, on re-enable and after editing a list.
#[derive(Default)]
struct Ranking {
    initialized: bool,
    previous: Option<String>,
    order: Vec<String>,
}

impl Ranking {
    fn next(
        &mut self,
        list: &[(String, String)],
        connected: &[Device],
        current: &str,
        apply: bool,
    ) -> Option<String> {
        let chosen = list
            .iter()
            .find(|(id, _)| connected.iter().any(|d| &d.id == id))
            .map(|(id, _)| id.clone());
        let same_order = self.order.iter().eq(list.iter().map(|(id, _)| id));
        let updated = self.initialized && same_order && chosen != self.previous;
        if !same_order {
            self.order = list.iter().map(|(id, _)| id.clone()).collect();
        }
        self.initialized = true;
        self.previous.clone_from(&chosen);
        chosen.filter(|id| (updated || apply) && id != current)
    }
}

#[derive(Default)]
pub(crate) struct Priority {
    outputs: Ranking,
    inputs: Ranking,
}
impl Priority {
    pub(crate) fn update(&mut self, p: &Preferences, apply: bool) -> Result<(Value, usize, bool)> {
        let e = enumerate().context("Windows Audio is unavailable.")?;
        let mut data = json!({});
        let mut changed = 0;
        let mut available = false;
        let mut errors = vec![];
        for (key, label, flow, ranks, tracker) in [
            (
                "outputPriority",
                "output",
                eRender,
                &p.output_priority,
                &mut self.outputs,
            ),
            (
                "inputPriority",
                "input",
                eCapture,
                &p.input_priority,
                &mut self.inputs,
            ),
        ] {
            let Ok(devices) = active_devices(&e, flow) else {
                errors.push(format!("Could not list {label} devices."));
                continue;
            };
            let mut current = unsafe {
                e.GetDefaultAudioEndpoint(flow, eMultimedia)
                    .and_then(|d| d.GetId())
                    .map(take_text)
                    .unwrap_or_default()
            };
            if let Some(id) = tracker.next(ranks, &devices, &current, apply) {
                match set_default(&id) {
                    Ok(()) => {
                        current = id;
                        changed += 1;
                    }
                    Err(_) => errors.push(format!(
                        "Windows could not switch the {label}. Try Sound settings."
                    )),
                }
            }
            available |= tracker.previous.is_some();
            data[key] = json!({"devices":devices, "current":current, "preferred":tracker.previous});
        }
        if !errors.is_empty() {
            data["error"] = json!(errors.join(" "));
        }
        Ok((data, changed, available))
    }
}

#[cfg(test)]
mod priority_tests {
    use super::*;
    fn devices(ids: &[&str]) -> Vec<Device> {
        ids.iter()
            .map(|s| Device {
                id: s.to_string(),
                name: s.to_string(),
            })
            .collect()
    }
    #[test]
    fn startup_manual_selection_and_rank_edits_are_respected() {
        let mut rank = Ranking::default();
        let mut order = vec![
            ("usb".into(), "Desktop".into()),
            ("bt".into(), "Buds".into()),
        ];
        let both = devices(&["bt", "usb", "hdmi"]);
        assert_eq!(rank.next(&order, &both, "hdmi", false), None);
        assert_eq!(rank.next(&order, &both, "bt", false), None);
        assert_eq!(rank.next(&order, &both, "bt", true), Some("usb".into()));
        assert_eq!(rank.next(&order, &both, "usb", true), None);
        order.swap(0, 1);
        assert_eq!(rank.next(&order, &both, "usb", false), None);
        assert_eq!(
            rank.next(&order, &devices(&["bt", "usb"]), "usb", false),
            None
        );
    }
    #[test]
    fn reconnect_and_fallback_only_use_connected_ranked_devices() {
        let mut rank = Ranking::default();
        let list = vec![
            ("bt".into(), "Buds".into()),
            ("wired".into(), "Speaker".into()),
        ];
        let only = devices(&["wired", "other"]);
        assert_eq!(rank.next(&list, &[], "", false), None);
        assert_eq!(
            rank.next(&list, &only, "other", false),
            Some("wired".into())
        );
        assert_eq!(
            rank.next(&list, &devices(&["wired", "bt"]), "wired", false),
            Some("bt".into())
        );
        assert_eq!(
            rank.next(&list, &only, "other", false),
            Some("wired".into())
        );
        assert_eq!(rank.next(&list, &devices(&["other"]), "other", true), None);
        assert_eq!(rank.next(&[], &only, "other", true), None);
    }
}

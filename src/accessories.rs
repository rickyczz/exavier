// SPDX-License-Identifier: GPL-3.0-or-later
//! Device names and battery levels are queried only when the user opens the
//! corresponding view. Never connect to, pair with or write to a peripheral.
use crate::shell::{send, Event};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    mem::size_of,
    thread,
};
use windows::{
    core::{GUID, PCWSTR},
    Devices::{
        Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice},
        Enumeration::DeviceInformation,
    },
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        Foundation::DEVPROPKEY,
        System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    },
};

struct Set(HDEVINFO);
impl Drop for Set {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}
fn prop(set: &Set, dev: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<(DEVPROPTYPE, Vec<u8>)> {
    unsafe {
        let mut kind = DEVPROPTYPE::default();
        let mut value = vec![0; 2048];
        let mut n = 0;
        SetupDiGetDevicePropertyW(
            set.0,
            dev,
            key,
            &mut kind,
            Some(&mut value),
            Some(&mut n),
            0,
        )
        .ok()?;
        value.truncate(n as usize);
        Some((kind, value))
    }
}
fn string_prop(set: &Set, dev: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<String> {
    let (kind, data) = prop(set, dev, key)?;
    if kind != DEVPROP_TYPE_STRING {
        return None;
    }
    let chars = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| u16::from_le_bytes([v[0], v[1]]))
        .take_while(|&c| c != 0)
        .collect::<Vec<_>>();
    let name = String::from_utf16_lossy(&chars).trim().to_string();
    (!name.is_empty()).then_some(name)
}
fn present(class: &GUID, mut callback: impl FnMut(&Set, &SP_DEVINFO_DATA, String)) {
    unsafe {
        let Ok(handle) = SetupDiGetClassDevsW(Some(class), PCWSTR::null(), None, DIGCF_PRESENT)
        else {
            return;
        };
        let set = Set(handle);
        let mut dev = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        for index in 0..256 {
            if SetupDiEnumDeviceInfo(handle, index, &mut dev).is_err() {
                break;
            }
            if let Some(name) = string_prop(&set, &dev, &DEVPKEY_Device_FriendlyName)
                .or_else(|| string_prop(&set, &dev, &DEVPKEY_Device_DeviceDesc))
            {
                callback(&set, &dev, name);
            }
        }
    }
}
fn peripherals() -> Value {
    let mut rows = Vec::new();
    for (label, icon, class) in [
        ("Display", "monitor", GUID_DEVCLASS_MONITOR),
        ("Graphics", "cpu", GUID_DEVCLASS_DISPLAY),
        ("Keyboard", "keyboard", GUID_DEVCLASS_KEYBOARD),
        ("Pointer", "mouse", GUID_DEVCLASS_MOUSE),
        ("Camera", "camera", GUID_DEVCLASS_CAMERA),
        ("Sound", "speaker", GUID_DEVCLASS_MEDIA),
        ("Storage", "hard-drive", GUID_DEVCLASS_DISKDRIVE),
        ("Printer", "files", GUID_DEVCLASS_PRINTER),
    ] {
        let mut names = BTreeMap::new();
        present(&class, |_, _, name| *names.entry(name).or_insert(0u32) += 1);
        for (name, count) in names {
            rows.push(json!({"kind":label,"icon":icon,"name":name,"count":count}));
        }
    }
    Value::Array(rows)
}
fn bluetooth() -> Value {
    const LEVEL: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
        pid: 2,
    };
    let mut names = BTreeSet::new();
    let mut found = false;
    for selector in [
        BluetoothDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        ),
        BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        ),
    ]
    .into_iter()
    .flatten()
    {
        let Ok(devices) =
            DeviceInformation::FindAllAsyncAqsFilter(&selector).and_then(|op| op.join())
        else {
            continue;
        };
        found = true;
        for i in 0..devices.Size().unwrap_or(0).min(128) {
            let Ok(name) = devices.GetAt(i).and_then(|d| d.Name()) else {
                continue;
            };
            let name = name.to_string();
            if !name.trim().is_empty() {
                names.insert(name);
            }
        }
    }
    let mut levels = BTreeMap::new();
    if !names.is_empty() {
        present(&GUID_DEVCLASS_BLUETOOTH, |set, dev, name| {
            let Some((DEVPROP_TYPE_BYTE, bytes)) = prop(set, dev, &LEVEL) else {
                return;
            };
            if let Some(&n) = bytes.first().filter(|&&n| n <= 100) {
                levels.insert(name.to_lowercase(), n);
            }
        });
    }
    let items: Vec<Value> = names
        .into_iter()
        .map(|name| {
            let battery = levels.get(&name.to_lowercase());
            json!({"name":name,"battery":battery})
        })
        .collect();
    json!({"available":found,"items":items})
}
pub fn request(wireless: bool) {
    thread::spawn(move || {
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        if wireless {
            send(Event::Data("accessories", bluetooth()))
        } else {
            send(Event::Data("peripherals", peripherals()))
        }
        if initialized {
            unsafe { RoUninitialize() }
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[ignore = "Read-only device enumeration. Prints totals without names or identifiers."]
    #[test]
    fn local_lists_are_bounded() {
        unsafe {
            let initialized = RoInitialize(RO_INIT_MULTITHREADED).is_ok();
            let devices = peripherals();
            let wireless = bluetooth();
            if initialized {
                RoUninitialize()
            }
            let physical = devices.as_array().unwrap().len();
            let active = wireless["items"].as_array().unwrap().len();
            println!("{physical} device groups, {active} connected Bluetooth accessories.");
            assert!(physical <= 8 * 256 && active <= 256);
        }
    }
}

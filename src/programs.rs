// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the display metadata of registered desktop applications on demand.
//! Never read, resolve, or launch the command lines stored in uninstall keys.
use crate::shell::{send, Event};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{Foundation::*, System::Registry::*},
};

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
impl Key {
    fn open(root: HKEY, path: &HSTRING, flags: REG_SAM_FLAGS) -> Option<Self> {
        unsafe {
            let mut handle = HKEY::default();
            RegOpenKeyExW(root, path, None, KEY_READ | flags, &mut handle)
                .ok()
                .ok()?;
            Some(Self(handle))
        }
    }
    fn text(&self, name: PCWSTR) -> String {
        unsafe {
            let mut raw = [0u16; 1024];
            let mut bytes = (raw.len() * 2) as u32;
            if RegGetValueW(
                self.0,
                PCWSTR::null(),
                name,
                RRF_RT_REG_SZ,
                None,
                Some(raw.as_mut_ptr().cast()),
                Some(&mut bytes),
            ) != ERROR_SUCCESS
            {
                return String::new();
            }
            let end = raw.iter().position(|&u| u == 0).unwrap_or(raw.len());
            String::from_utf16_lossy(&raw[..end])
                .trim()
                .chars()
                .filter(|c| !c.is_control())
                .take(240)
                .collect()
        }
    }
    fn number(&self, name: PCWSTR) -> u32 {
        unsafe {
            let mut out = 0u32;
            let mut len = 4;
            let result = RegGetValueW(
                self.0,
                PCWSTR::null(),
                name,
                RRF_RT_REG_DWORD,
                None,
                Some((&mut out as *mut u32).cast()),
                Some(&mut len),
            );
            if result == ERROR_SUCCESS {
                out
            } else {
                0
            }
        }
    }
}
const LIST: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
fn list() -> Vec<Value> {
    let mut found = BTreeMap::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            let Some(dir) = Key::open(root, &LIST.into(), view) else {
                continue;
            };
            for index in 0..4096 {
                let mut name = [0u16; 260];
                let mut size = name.len() as u32;
                let result = unsafe {
                    RegEnumKeyExW(
                        dir.0,
                        index,
                        Some(PWSTR(name.as_mut_ptr())),
                        &mut size,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                if result == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if result != ERROR_SUCCESS {
                    continue;
                }
                let subkey = HSTRING::from_wide(&name[..size as usize]);
                let Some(item) = Key::open(dir.0, &subkey, view) else {
                    continue;
                };
                let title = item.text(w!("DisplayName"));
                if title.is_empty()
                    || item.number(w!("SystemComponent")) != 0
                    || !item.text(w!("ParentKeyName")).is_empty()
                {
                    continue;
                }
                let version = item.text(w!("DisplayVersion"));
                let publisher = item.text(w!("Publisher"));
                let id = (
                    title.to_lowercase(),
                    version.to_lowercase(),
                    publisher.to_lowercase(),
                );
                let size = item.number(w!("EstimatedSize")) as u64 * 1024;
                found.entry(id).or_insert_with(
                    || json!({"name":title,"version":version,"publisher":publisher,"size":size}),
                );
                if found.len() >= 2048 {
                    return found.into_values().collect();
                }
            }
        }
    }
    found.into_values().collect()
}
pub fn request() {
    std::thread::spawn(|| send(Event::Data("programs", Value::Array(list()))));
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "enumerates Windows application display metadata"]
    fn display_fields_only() {
        let entries = super::list();
        eprintln!("{} unique desktop apps.", entries.len());
        assert!(!entries.is_empty() && entries.len() <= 2048);
        for item in entries {
            assert!(item
                .as_object()
                .unwrap()
                .keys()
                .all(|key| matches!(key.as_str(), "name" | "version" | "publisher" | "size")));
            assert!(!item["name"].as_str().unwrap().is_empty());
        }
    }
}

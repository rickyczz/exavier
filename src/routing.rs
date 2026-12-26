// SPDX-License-Identifier: GPL-3.0-or-later
//! App-specific Windows output policy. This WinRT interface is versioned and
//! undocumented. An unknown Windows version falls back to the system mixer.
//! ABI and device name conventions cross-checked with EarTrumpet's
//! MMDeviceAPI interop, https://github.com/File-New-Project/EarTrumpet .
use anyhow::{bail, ensure, Result};
use std::{ffi::c_void, mem::transmute_copy};
use windows::{
    core::{IInspectable_Vtbl, Interface, HRESULT, HSTRING},
    Win32::{
        Media::Audio::{eConsole, eMultimedia, eRender, EDataFlow, ERole},
        System::WinRT::RoGetActivationFactory,
    },
};
const PREFIX: &str = r"\\?\SWD#MMDEVAPI#";
const SUFFIX: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
#[repr(C)]
pub struct AppPolicyVtbl {
    inspectable: IInspectable_Vtbl,
    unused: [usize; 19],
    assign: unsafe extern "system" fn(*mut c_void, u32, EDataFlow, ERole, *mut c_void) -> HRESULT,
    read: unsafe extern "system" fn(*mut c_void, u32, EDataFlow, ERole, *mut HSTRING) -> HRESULT,
}
windows_core::imp::define_interface!(
    ModernAppPolicy,
    AppPolicyVtbl,
    0xab3d4648_e242_459f_b02f_541c70306324
);
windows_core::imp::define_interface!(
    LegacyAppPolicy,
    AppPolicyVtbl,
    0x2a59116d_6c4f_45e0_a74f_707e3fef9258
);
pub enum Routes {
    Modern(ModernAppPolicy),
    Legacy(LegacyAppPolicy),
}
fn unpack(s: &str) -> Option<String> {
    if s.is_empty() {
        return Some(String::new());
    }
    let short = s.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    Some(short.to_string())
}
impl Routes {
    pub fn connect() -> Option<Self> {
        unsafe {
            let class = HSTRING::from("Windows.Media.Internal.AudioPolicyConfig");
            if let Ok(p) = RoGetActivationFactory(&class) {
                return Some(Self::Modern(p));
            }
            RoGetActivationFactory(&class).ok().map(Self::Legacy)
        }
    }
    fn parts(&self) -> (*mut c_void, &AppPolicyVtbl) {
        match self {
            Self::Modern(p) => (p.as_raw(), p.vtable()),
            Self::Legacy(p) => (p.as_raw(), p.vtable()),
        }
    }
    pub fn get(&self, pid: u32) -> Option<String> {
        unsafe {
            if pid == 0 {
                return None;
            }
            let (obj, api) = self.parts();
            let mut id = HSTRING::new();
            let result = (api.read)(obj, pid, eRender, eMultimedia, &mut id);
            // No persistent preference is the normal case for desktop apps.
            if result.is_err() {
                return None;
            }
            unpack(&id.to_string())
        }
    }
    pub fn set(&self, pid: u32, device: &str) -> Result<()> {
        unsafe {
            ensure!(pid > 0, "System sound routing is managed by Windows.");
            let (obj, api) = self.parts();
            let name = if device.is_empty() {
                HSTRING::new()
            } else {
                HSTRING::from(format!("{PREFIX}{device}{SUFFIX}"))
            };
            // A WinRT HSTRING argument is a borrowed string handle, not PCWSTR.
            let handle: *mut c_void = transmute_copy(&name);
            for role in [eMultimedia, eConsole] {
                if (api.assign)(obj, pid, eRender, role, handle).is_err() {
                    bail!("Windows could not change this app's output. Try Windows Volume mixer.");
                }
            }
            Ok(())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_conversion_preserves_id() {
        let id = "{0.0.0.00000000}.{a15fd235-c16c-4d5c-a4bc-27efdca00001}";
        assert_eq!(
            unpack(&format!("{PREFIX}{id}{SUFFIX}")).as_deref(),
            Some(id)
        );
        assert!(unpack("not a render endpoint").is_none());
        assert_eq!(unpack("").as_deref(), Some(""));
    }
    #[test]
    fn policy_query_is_read_only() {
        unsafe {
            use windows::Win32::System::WinRT::{
                RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
            };
            let ok = RoInitialize(RO_INIT_MULTITHREADED).is_ok();
            if let Some(api) = Routes::connect() {
                let _ = api.get(std::process::id());
            }
            if ok {
                RoUninitialize()
            }
        }
    }
}

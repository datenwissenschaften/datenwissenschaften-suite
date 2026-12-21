//! Core Audio for Kanade: list devices, read and set the default for all roles (the undocumented
//! `IPolicyConfig`, vtable slot 13, which every sound switcher uses) and the microphone's mute.

use crate::win::audio::{enumerator, id, name};
use std::ffi::c_void;
use tomo_core::kanade::clean;
use windows::core::{IUnknown, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, EDataFlow, IMMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

const CLSID_POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_POLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// `IPolicyConfig::SetDefaultEndpoint` sits after IUnknown's 3 and 10 other methods.
const SET_DEFAULT_ENDPOINT: usize = 13;
/// eConsole, eMultimedia, eCommunications: calls follow the switch too.
const ROLES: [i32; 3] = [0, 1, 2];

pub struct Endpoints {
    enumerator: IMMDeviceEnumerator,
    policy: IUnknown,
}

impl Endpoints {
    pub fn new() -> Result<Endpoints> {
        // SAFETY: creating the policy object and asking it for its IPolicyConfig interface; `from_raw`
        // takes over the reference `query` added.
        let policy = unsafe {
            let object: IUnknown = CoCreateInstance(&CLSID_POLICY, None, CLSCTX_ALL)?;
            let mut raw = std::ptr::null_mut();
            object.query(&IID_POLICY, &mut raw).ok()?;
            IUnknown::from_raw(raw)
        };
        Ok(Endpoints {
            enumerator: enumerator()?,
            policy,
        })
    }

    /// The active devices of `flow` as (cleaned name, endpoint id).
    pub fn devices(&self, flow: EDataFlow) -> Result<Vec<(String, String)>> {
        // SAFETY: plain COM calls; indices stay below the reported count.
        unsafe {
            let all = self.enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            (0..all.GetCount()?)
                .map(|i| all.Item(i).and_then(|d| Ok((clean(&name(&d)?), id(&d)?))))
                .collect()
        }
    }

    /// The default device's id, `None` when there is no device of this kind at all.
    pub fn default(&self, flow: EDataFlow) -> Option<String> {
        // SAFETY: a plain COM call.
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(flow, eConsole) }.ok()?;
        id(&device).ok()
    }

    pub fn set_default(&self, device_id: &str) -> Result<()> {
        let wide = HSTRING::from(device_id);
        type SetDefault = unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT;
        for role in ROLES {
            // SAFETY: `policy` is an IPolicyConfig; slot 13 is SetDefaultEndpoint(LPCWSTR, ERole), as in
            // every switcher (and the Python Kanade). `wide` outlives the call.
            unsafe {
                let this = self.policy.as_raw();
                let vtable = *(this as *const *const usize);
                let set: SetDefault = std::mem::transmute(*vtable.add(SET_DEFAULT_ENDPOINT));
                set(this, PCWSTR(wide.as_ptr()), role).ok()?;
            }
        }
        Ok(())
    }

    /// The mute state of `device_id`; with `value`, sets it first.
    pub fn muted(&self, device_id: &str, value: Option<bool>) -> Result<bool> {
        // SAFETY: plain COM calls on a device found by its id.
        unsafe {
            let device = self.enumerator.GetDevice(&HSTRING::from(device_id))?;
            let volume = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?;
            if let Some(mute) = value {
                volume.SetMute(mute, std::ptr::null())?;
            }
            Ok(volume.GetMute()?.as_bool())
        }
    }
}

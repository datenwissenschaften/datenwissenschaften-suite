//! Core Audio basics shared by Shizuka and Kanade: the device enumerator and a device's id, name and form factor.

use windows::core::{Result, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor};
use windows::Win32::System::Com::StructuredStorage::{PropVariantToStringAlloc, PropVariantToUInt32};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

pub fn enumerator() -> Result<IMMDeviceEnumerator> {
    // SAFETY: creates the system's device enumerator; COM is initialised on this thread.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

/// Takes ownership of a COM-allocated string.
fn take(p: PWSTR) -> String {
    // SAFETY: `p` came from a successful COM call and is freed exactly once here.
    unsafe {
        let text = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        text
    }
}

pub fn id(device: &IMMDevice) -> Result<String> {
    // SAFETY: GetId returns a COM-allocated string that `take` frees.
    unsafe { device.GetId().map(take) }
}

fn property<T>(device: &IMMDevice, key: &PROPERTYKEY, read: impl Fn(&windows::Win32::System::Com::StructuredStorage::PROPVARIANT) -> Result<T>) -> Result<T> {
    // SAFETY: the property store and value live for the duration of the read.
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ)?;
        let value = store.GetValue(key)?;
        read(&value)
    }
}

/// The name Windows shows, e.g. "Speakers (Sound Blaster G3)".
pub fn name(device: &IMMDevice) -> Result<String> {
    // SAFETY: the PROPVARIANT pointer is valid during the call; the result is freed by `take`.
    property(device, &PKEY_Device_FriendlyName, |v| unsafe { PropVariantToStringAlloc(v).map(take) })
}

/// `PKEY_AudioEndpoint_FormFactor` (3 headphones, 5 headset, 1 speakers ...).
pub fn form_factor(device: &IMMDevice) -> Option<u32> {
    // SAFETY: the PROPVARIANT pointer is valid during the call.
    property(device, &PKEY_AudioEndpoint_FormFactor, |v| unsafe { PropVariantToUInt32(v) }).ok()
}

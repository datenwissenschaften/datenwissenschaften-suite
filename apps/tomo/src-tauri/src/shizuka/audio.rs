//! Is sound playing on the default output, which device is it, and is a microphone in use (a call)?

use crate::win::audio::{enumerator, form_factor, id, name};
use windows::core::{Interface, Result};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eCapture, eMultimedia, eRender, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::CLSCTX_ALL;

pub struct AudioWatcher {
    enumerator: IMMDeviceEnumerator,
    device_id: Option<String>,
    meter: Option<IAudioMeterInformation>,
    pub device: Option<String>,
    pub form_factor: Option<u32>,
    pub in_call: bool,
}

impl AudioWatcher {
    pub fn new() -> Result<AudioWatcher> {
        Ok(AudioWatcher {
            enumerator: enumerator()?,
            device_id: None,
            meter: None,
            device: None,
            form_factor: None,
            in_call: false,
        })
    }

    /// The current peak level; `refresh` also re-reads the default device and the microphones.
    pub fn poll(&mut self, refresh: bool) -> f64 {
        if refresh {
            let call = mic_in_use(&self.enumerator).unwrap_or(false);
            if call != self.in_call {
                crate::log::line(if call { "call started (microphone in use)" } else { "call ended" });
            }
            self.in_call = call;
        }
        if (refresh || self.meter.is_none()) && self.refresh_device().is_err() {
            self.reset();
        }
        // SAFETY: the meter belongs to the current default device.
        match self.meter.as_ref().map(|m| unsafe { m.GetPeakValue() }) {
            Some(Ok(peak)) => f64::from(peak),
            Some(Err(_)) => {
                self.reset(); // device unplugged, audio service restarted
                0.0
            }
            None => 0.0,
        }
    }

    fn reset(&mut self) {
        (self.device_id, self.meter, self.device, self.form_factor) = (None, None, None, None);
    }

    fn refresh_device(&mut self) -> Result<()> {
        // SAFETY: plain COM calls on live interfaces.
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)? };
        let device_id = id(&device)?;
        if self.device_id.as_deref() == Some(device_id.as_str()) {
            return Ok(());
        }
        // SAFETY: activating the meter of a live device.
        self.meter = Some(unsafe { device.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)? });
        (self.device, self.form_factor, self.device_id) = (Some(name(&device)?), form_factor(&device), Some(device_id));
        crate::log::line(&format!("audio output: {:?}", self.device));
        Ok(())
    }
}

/// True while another app records from a microphone, i.e. a call. Calls must not run in Quiet.
fn mic_in_use(enumerator: &IMMDeviceEnumerator) -> Result<bool> {
    let own = std::process::id();
    // SAFETY: plain COM calls on live interfaces, indices within the reported counts.
    unsafe {
        let devices = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for i in 0..devices.GetCount()? {
            let manager = devices.Item(i)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for j in 0..sessions.GetCount()? {
                let session = sessions.GetSession(j)?;
                if session.GetState()? != AudioSessionStateActive {
                    continue;
                }
                let pid = session.cast::<IAudioSessionControl2>()?.GetProcessId().unwrap_or(0);
                if pid != 0 && pid != own {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

//! What Kanade does on each tick and on a hotkey.

use super::endpoints::Endpoints;
use super::{Action, Snapshot};
use crate::{log, tray};
use suite_i18n::tr;
use tauri::AppHandle;
use tomo_core::kanade::{next_output, KanadeConfig};
use windows::Win32::Media::Audio::{eCapture, eRender};

/// Reads the state; while on, puts the configured microphone back as the default first.
pub fn refresh(audio: &Endpoints, config: &KanadeConfig, on: bool) -> windows::core::Result<Snapshot> {
    let outputs = audio.devices(eRender)?;
    let mic = audio.devices(eCapture)?.into_iter().find(|(n, _)| *n == config.microphone).map(|(_, id)| id);
    if let Some(mic) = mic.as_deref().filter(|m| on && audio.default(eCapture).as_deref() != Some(*m)) {
        audio.set_default(mic)?;
        log::line(&format!("Kanade: microphone was changed, set back to {}", config.microphone));
    }
    let current = audio.default(eRender);
    Ok(Snapshot {
        outputs: config.outputs.clone(),
        current: outputs.iter().find(|(_, id)| Some(id) == current.as_ref()).map(|(n, _)| n.clone()),
        connected: outputs.into_iter().map(|(n, _)| n).collect(),
        microphone: config.microphone.clone(),
        muted: mic.map(|m| audio.muted(&m, None)).transpose()?,
    })
}

pub fn act(handle: &AppHandle, audio: &Endpoints, config: &KanadeConfig, snap: &Snapshot, action: Action) -> windows::core::Result<()> {
    match action {
        Action::Next | Action::Pick(_) => {
            let wanted = match action {
                Action::Pick(name) => Some(name),
                _ => next_output(&config.outputs, &snap.connected, snap.current.as_deref()),
            };
            let Some(name) = wanted else {
                tray::notify(
                    handle,
                    "Kanade",
                    &tr!("None of the outputs is connected: {outputs}", outputs = config.outputs.join(", ")),
                );
                return Ok(());
            };
            let Some((_, id)) = audio.devices(eRender)?.into_iter().find(|(n, _)| *n == name) else {
                return Ok(());
            };
            audio.set_default(&id)?;
            log::line(&format!("Kanade: output -> {name}"));
            tray::notify(handle, "Kanade", &name);
        }
        Action::ToggleMute => {
            let Some((_, mic)) = audio.devices(eCapture)?.into_iter().find(|(n, _)| *n == config.microphone) else {
                tray::notify(handle, "Kanade", &tr!("{device} is not connected", device = config.microphone));
                return Ok(());
            };
            let muted = audio.muted(&mic, Some(!audio.muted(&mic, None)?))?;
            tray::notify(handle, "Kanade", &if muted { tr!("Microphone muted") } else { tr!("Microphone on") });
        }
    }
    Ok(())
}

//! The running Shizuka: reads the sensors every tick, lets the controller decide and carries out its effects.

use super::{ask, audio::AudioWatcher, bridge, gpu, power, sensors, sensors::CpuMeter, store};
use crate::{log, tray, win};
use suite_i18n::tr;
use tauri::AppHandle;
use tomo_core::shizuka::context::Hour;
use tomo_core::shizuka::control::{Command, Controller, Effects, Reading};
use tomo_core::shizuka::disk::DiskWatch;
use windows::core::w;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

/// Every 30 ticks (a minute): is C: filling up? Every 300 (10 min): keep the NVIDIA GPU asleep.
const DISK_EVERY: u64 = 30;
const GPU_EVERY: u64 = 300;
/// The default output and the microphones are re-read every third tick.
const DEVICE_EVERY: u64 = 3;

pub struct Engine {
    pub ctl: Controller,
    cpu: CpuMeter,
    audio: Option<AudioWatcher>,
    disk: DiskWatch,
    tick: u64,
    last: f64,
}

fn free_on_c() -> Option<u64> {
    let mut free = 0u64;
    // SAFETY: a valid out-parameter; the other two are not wanted.
    unsafe { GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut free), None, None) }.ok().map(|_| free)
}

impl Engine {
    /// Starts from the learned state on disk, so whatever the Python Shizuka learned carries on.
    pub fn start() -> Engine {
        let now = win::now();
        let audio = AudioWatcher::new().inspect_err(|e| log::line(&format!("audio unavailable: {e}"))).ok();
        log::line("Shizuka on");
        Engine {
            ctl: Controller::new(store::load_settings(), store::load_model(), now),
            cpu: CpuMeter::new(),
            audio,
            disk: DiskWatch::default(),
            tick: 0,
            last: now,
        }
    }

    pub fn command(&mut self, handle: &AppHandle, cmd: Command) {
        let fx = self.ctl.command(cmd, win::now());
        self.carry_out(handle, fx);
    }

    pub fn tick(&mut self, handle: &AppHandle) {
        let now = win::now();
        let peak = self.audio.as_mut().map_or(0.0, |a| a.poll(self.tick.is_multiple_of(DEVICE_EVERY)));
        let (device, form_factor, in_call) = self
            .audio
            .as_ref()
            .map_or((None, None, false), |a| (a.device.clone(), a.form_factor, a.in_call));
        let reading = Reading {
            now,
            dt: now - self.last,
            load: self.cpu.read(),
            device,
            form_factor,
            peak,
            in_call,
            app: sensors::foreground_app(),
            hour: Hour::of(win::local_time().0),
            on_ac: sensors::on_ac(),
            fullscreen: sensors::fullscreen(),
            idle: sensors::idle_seconds(),
            overlay: power::overlay(),
            telemetry: bridge::telemetry(now),
        };
        self.last = now;
        let fx = self.ctl.tick(&reading);
        self.carry_out(handle, fx);
        if self.tick.is_multiple_of(DISK_EVERY) {
            if let Some(warning) = free_on_c().and_then(|free| self.disk.check(now, free)) {
                log::line(&format!("disk: {warning}"));
                tray::notify(handle, &tr!("Disk space"), &warning);
            }
        }
        if self.tick.is_multiple_of(GPU_EVERY) {
            match gpu::apply() {
                Ok(set) => set.iter().for_each(|p| log::line(&format!("GPU preference set to power saving: {p}"))),
                Err(e) => log::line(&format!("GPU preferences failed: {e}")),
            }
        }
        self.tick += 1;
    }

    fn carry_out(&mut self, handle: &AppHandle, fx: Effects) {
        if let Some(tier) = fx.apply {
            let overlay = power::set_overlay(tier);
            let fan = bridge::request(tier);
            log::line(&format!("applied {} (power mode set: {overlay}, fan request: {fan:?})", tier.name()));
        }
        let saved = [
            fx.save_model.then(|| store::save_model(&self.ctl.model)),
            fx.save_settings.then(|| store::save_settings(&self.ctl.settings)),
        ];
        let logged = fx.log.iter().map(|e| Some(store::append_feedback(e)));
        for err in saved.into_iter().chain(logged).flatten().filter_map(Result::err) {
            log::line(&format!("Shizuka could not write its state: {err}"));
        }
        if let Some(question) = fx.ask {
            ask::show(handle, question);
        }
    }
}

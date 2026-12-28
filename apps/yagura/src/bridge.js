// The renderer's only door to the system: Tauri commands implemented in src-tauri/src.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';

const win = getCurrentWindow();

export const api = {
  overview: () => invoke('overview'),
  setSettings: (settings) => invoke('settings_set', { settings }),
  pickFolder: () => invoke('pick_folder'),
  pickPdf: () => invoke('pick_pdf'),
  alertSeen: (group) => invoke('alert_seen', { rule: group.rule, agent: group.agent, until: group.newest }),
  advisoriesSeen: (keys) => invoke('advisories_seen', { keys }),
  openLink: (url) => invoke('open_link', { url }),
  updateNow: () => invoke('update_now'),
  /** Called after every read of the folder (each minute, and after a change here). */
  onRead: (fn) => listen('yagura-read', fn),

  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  isMaximized: () => win.isMaximized(),
  onResized: (fn) => win.onResized(fn),
  close: () => win.close(),
};

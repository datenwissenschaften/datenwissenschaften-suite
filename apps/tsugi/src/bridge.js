// The renderer's only door to the system: Tauri commands implemented in src-tauri/src.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';

const win = getCurrentWindow();

export const api = {
  board: () => invoke('board'),
  add: (todo) => invoke('add', { todo }),
  /** Refused with { kind: 'changed' | 'full' | 'reason' | 'error' }; nothing is written then. */
  save: (card, todo) => invoke('save', { id: card.id, rev: card.rev, todo }),
  pickFolder: () => invoke('pick_folder'),
  setClients: (clients) => invoke('set_clients', { clients }),
  updateNow: () => invoke('update_now'),
  /** Called when a file changed, whoever changed it. */
  onRead: (fn) => listen('tsugi-read', fn),

  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  isMaximized: () => win.isMaximized(),
  onResized: (fn) => win.onResized(fn),
  close: () => win.close(),
};

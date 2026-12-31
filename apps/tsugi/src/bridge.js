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
  /** Asks the log server once and saves only when that worked. An empty password keeps the stored one. */
  setServers: (url, user, password) => invoke('set_servers', { url, user, password }),
  setMail: (on) => invoke('set_mail', { on }),
  /** The files that notes name in backticks: [{ text, path }]. */
  links: (notes) => invoke('links', { notes }),
  openFile: (text) => invoke('open_file', { text }),
  /** Opens a new session about the quest in the Claude app. */
  openSession: (id) => invoke('open_session', { id }),
  updateNow: () => invoke('update_now'),
  /** Called when a file changed, whoever changed it. */
  onRead: (fn) => listen('tsugi-read', fn),

  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  isMaximized: () => win.isMaximized(),
  onResized: (fn) => win.onResized(fn),
  close: () => win.close(),
};

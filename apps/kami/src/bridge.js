// The page's only way to the native side (src-tauri): files, dialogs, windows, printing.
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { openUrl } from '@tauri-apps/plugin-opener';

const win = getCurrentWebviewWindow();

export const api = {
  initialFile: () => invoke('initial_file'),
  initialPage: () => invoke('initial_page'),
  setFile: (path) => invoke('set_file', { path }),
  openDialog: () => invoke('open_dialog'),
  openPath: (path) => invoke('open_path', { path }),
  readFile: async (path) => new Uint8Array(await invoke('read_file', { path })),
  saveFile: (path, data) => invoke('save_file', data, { headers: { path: encodeURIComponent(path) } }),
  saveDialog: (defaultPath) => invoke('save_dialog', { defaultPath }),
  recent: () => invoke('recent'),
  listImages: (path) => invoke('list_images', { path }),
  printers: () => invoke('printers'),
  print: (opts) => invoke('print', { opts }),
  setTheme: (dark) => invoke('set_theme', { dark }),
  devtools: () => invoke('devtools'),
  openExternal: (url) => openUrl(url),

  setTitle: (title) => win.setTitle(title),
  show: () => win.show(),
  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  isMaximized: () => win.isMaximized(),
  closeWindow: () => win.close(),
  destroyWindow: () => win.destroy(),
  toggleFullscreen: async () => {
    const on = !(await win.isFullscreen());
    await win.setFullscreen(on);
    return on;
  },

  onOpen: (cb) => win.listen('open', (e) => cb(e.payload)),
  onPage: (cb) => win.listen('page', (e) => cb(e.payload)),
  onResized: (cb) => win.onResized(cb),
  onCloseRequested: (cb) => win.onCloseRequested(cb),
  onDragDrop: (cb) => getCurrentWebview().onDragDropEvent((e) => cb(e.payload)),
};

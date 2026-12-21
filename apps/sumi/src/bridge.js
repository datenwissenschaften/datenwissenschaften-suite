// The renderer's only door to the system: Tauri commands implemented in src-tauri/src/lib.rs.

import { invoke, convertFileSrc } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { getCurrentWebview } from '@tauri-apps/api/webview';

const win = getCurrentWindow();
const on = (event) => (fn) => {
  const unlisten = listen(event, (e) => fn(e.payload));
  return () => unlisten.then((u) => u());
};

export const api = {
  getSettings: () => invoke('settings_get'),
  setSettings: (patch) => invoke('settings_set', { patch }),
  setBuildCommand: (dir, command) => invoke('project_set_build_command', { dir, command }),

  pickFolder: () => invoke('pick_folder'),
  pickProject: () => invoke('pick_project'),
  pickMarkdown: () => invoke('pick_markdown'),
  newProject: () => invoke('new_project'),
  classify: (path) => invoke('classify', { path }),
  openFolder: (root) => invoke('open_folder', { root }),
  openMarkdown: (path) => invoke('open_markdown', { path }),
  initialPaths: () => invoke('initial_paths'),
  readTree: () => invoke('folder_tree'),
  detectProject: () => invoke('folder_project'),
  saveSession: (files, active) => invoke('session_save', { files, active }),

  readFile: (path) => invoke('file_read', { path }),
  writeFile: (path, content) => invoke('file_write', { path, content }),
  createFile: (path, isDir) => invoke('file_create', { path, isDir }),
  renameFile: (from, to) => invoke('file_rename', { from, to }),
  trashFile: (path) => invoke('file_trash', { path }),
  reveal: (path) => invoke('file_reveal', { path }),
  openExternal: (path) => invoke('file_open_external', { path }),
  openUrl: (url) => invoke('open_url', { url }),
  fileSrc: (path) => convertFileSrc(path),

  build: (file) => invoke('build_run', { file }),
  cancelBuild: () => invoke('build_cancel'),
  sign: (pdf) => invoke('sign_pdf', { pdf }),

  claudeStart: (id, cols, rows) => invoke('claude_start', { id, cols, rows }),
  claudeWrite: (data) => invoke('claude_write', { data }),
  claudeResize: (cols, rows) => invoke('claude_resize', { cols, rows }),
  claudeStop: () => invoke('claude_stop'),
  onClaudeData: on('claude:data'),
  onClaudeExit: on('claude:exit'),

  onFsChanged: on('fs:changed'),
  onBuildLog: on('build:log'),
  onOpenPaths: on('open-paths'),
  onDragDrop: (fn) => getCurrentWebview().onDragDropEvent((e) => fn(e.payload)),
  onCloseRequest: (fn) => win.onCloseRequested(fn),
  destroyWindow: () => win.destroy(),
  closeWindow: () => win.close(),
  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  isMaximized: () => win.isMaximized(),
  onResized: (fn) => win.onResized(fn),
  toggleFullscreen: async () => win.setFullscreen(!(await win.isFullscreen())),
  setTitle: (title) => win.setTitle(title),
  show: () => win.show(),
};

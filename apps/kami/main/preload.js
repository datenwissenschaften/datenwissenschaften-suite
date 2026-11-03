const { contextBridge, ipcRenderer, webUtils } = require('electron');

contextBridge.exposeInMainWorld('reader', {
  openDialog: () => ipcRenderer.invoke('open-dialog'),
  openPath: (file) => ipcRenderer.invoke('open-path', file),
  readFile: (file) => ipcRenderer.invoke('read-file', file),
  saveFile: (file, data) => ipcRenderer.invoke('save-file', { file, data }),
  saveDialog: (defaultPath) => ipcRenderer.invoke('save-dialog', defaultPath),
  recent: () => ipcRenderer.invoke('recent'),
  print: (opts) => ipcRenderer.invoke('print', opts),
  printers: () => ipcRenderer.invoke('printers'),
  setDirty: (dirty) => ipcRenderer.send('set-dirty', dirty),
  setTitle: (title) => ipcRenderer.send('set-title', title),
  setOverlay: (colors) => ipcRenderer.send('set-overlay', colors),
  closeWindow: () => ipcRenderer.send('close-window'),
  toggleFullscreen: () => ipcRenderer.send('toggle-fullscreen'),
  devtools: () => ipcRenderer.send('devtools'),
  showInFolder: (file) => ipcRenderer.send('show-in-folder', file),
  pathForFile: (file) => webUtils.getPathForFile(file),
  onOpen: (cb) => ipcRenderer.on('open', (_e, file) => cb(file)),
  onSaveAndClose: (cb) => ipcRenderer.on('save-and-close', () => cb()),
});

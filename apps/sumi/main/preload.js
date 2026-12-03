const { contextBridge, ipcRenderer, webUtils } = require('electron');

const invoke = (channel) => (...args) => ipcRenderer.invoke(channel, ...args);
const on = (channel) => (fn) => {
  const listener = (_e, ...args) => fn(...args);
  ipcRenderer.on(channel, listener);
  return () => ipcRenderer.removeListener(channel, listener);
};

contextBridge.exposeInMainWorld('api', {
  getSettings: invoke('settings:get'),
  setSettings: invoke('settings:set'),
  setBuildCommand: invoke('project:setBuildCommand'),

  pickFolder: invoke('folder:pick'),
  openFolder: invoke('folder:open'),
  initialFolder: invoke('folder:initial'),
  readTree: invoke('folder:tree'),
  detectProject: invoke('folder:project'),

  readFile: invoke('file:read'),
  writeFile: invoke('file:write'),
  createFile: invoke('file:create'),
  renameFile: invoke('file:rename'),
  trashFile: invoke('file:trash'),
  reveal: invoke('file:reveal'),
  openExternal: invoke('file:openExternal'),
  treeMenu: invoke('menu:tree'),

  build: invoke('build:run'),
  cancelBuild: invoke('build:cancel'),
  setTitlebar: invoke('window:titlebar'),

  onFsChanged: on('fs:changed'),
  onBuildLog: on('build:log'),
  onCloseRequest: on('app:close-request'),
  confirmClose: () => ipcRenderer.send('app:close-confirmed'),
  pathForFile: (file) => webUtils.getPathForFile(file),
  platform: process.platform,
});

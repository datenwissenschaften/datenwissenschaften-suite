// DatenwissenschaftenReader main process: windows, files, dialogs. All PDF work happens in the renderer (pdf.js).
const { app, BrowserWindow, dialog, ipcMain, Menu, nativeTheme, net, protocol, shell, screen } = require('electron');
const fs = require('fs');
const path = require('path');
const { pathToFileURL } = require('url');
const { execFile } = require('child_process');

const DIST = path.join(__dirname, '..', 'dist');
const STATE_FILE = path.join(app.getPath('userData'), 'state.json');
const MAX_RECENT = 8;

// One process for all windows: a second launch (double-clicking another PDF) hands its
// file to this process, which opens it in a new window.
if (!app.requestSingleInstanceLock()) {
  app.quit();
  return;
}

protocol.registerSchemesAsPrivileged([
  { scheme: 'dwreader', privileges: { standard: true, secure: true, supportFetchAPI: true, stream: true } },
]);

// ---------------------------------------------------------------- state (window size, recent files)

function loadState() {
  try { return JSON.parse(fs.readFileSync(STATE_FILE, 'utf8')); } catch { return {}; }
}

function saveState(patch) {
  const state = { ...loadState(), ...patch };
  try { fs.writeFileSync(STATE_FILE, JSON.stringify(state, null, 2)); } catch {}
  return state;
}

function addRecent(file) {
  const recent = (loadState().recent || []).filter((f) => f.toLowerCase() !== file.toLowerCase());
  recent.unshift(file);
  saveState({ recent: recent.slice(0, MAX_RECENT) });
}

function recentFiles() {
  return (loadState().recent || []).filter((f) => fs.existsSync(f));
}

// ---------------------------------------------------------------- windows

const windows = new Map(); // webContents.id -> { win, file, dirty }

function pdfFromArgs(argv) {
  return argv.slice(1).find((a) => !a.startsWith('-') && /\.pdf$/i.test(a) && fs.existsSync(a)) || null;
}

function windowBounds() {
  const { bounds } = loadState();
  const fallback = { width: 1080, height: 1200 };
  if (!bounds) return fallback;
  // Only reuse the saved position if it is still on a connected screen.
  const visible = screen.getAllDisplays().some(({ workArea: w }) =>
    bounds.x < w.x + w.width - 100 && bounds.x + bounds.width > w.x + 100 &&
    bounds.y >= w.y - 10 && bounds.y < w.y + w.height - 100);
  return visible ? bounds : { width: bounds.width, height: bounds.height };
}

function overlayColors() {
  return nativeTheme.shouldUseDarkColors
    ? { color: '#18181a', symbolColor: '#d4d4d8' }
    : { color: '#fbfaf8', symbolColor: '#3f3f46' };
}

function createWindow(file = null) {
  const offset = BrowserWindow.getAllWindows().length * 28;
  const b = windowBounds();
  const win = new BrowserWindow({
    ...b,
    ...(b.x !== undefined ? { x: b.x + offset, y: b.y + offset } : {}),
    minWidth: 520,
    minHeight: 400,
    show: false,
    title: 'Reader',
    icon: path.join(__dirname, '..', 'dist', 'icon.png'),
    backgroundColor: overlayColors().color,
    titleBarStyle: 'hidden',
    titleBarOverlay: { ...overlayColors(), height: 44 },
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false,
    },
  });
  const entry = { win, file, dirty: false };
  windows.set(win.webContents.id, entry);

  // Pinch and Ctrl+wheel zoom the PDF, not the UI.
  win.webContents.on('did-finish-load', () => win.webContents.setVisualZoomLevelLimits(1, 1).catch(() => {}));
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (/^(https?|mailto):/i.test(url)) shell.openExternal(url);
    return { action: 'deny' };
  });
  win.webContents.on('will-navigate', (e) => e.preventDefault());
  win.once('ready-to-show', () => win.show());

  win.on('close', (e) => {
    saveState({ bounds: win.getNormalBounds() });
    if (!entry.dirty) return;
    e.preventDefault();
    const choice = dialog.showMessageBoxSync(win, {
      type: 'question',
      buttons: ['Save', "Don't save", 'Cancel'],
      defaultId: 0,
      cancelId: 2,
      noLink: true,
      title: 'Reader',
      message: `Save your changes to ${path.basename(entry.file || 'this document')}?`,
      detail: 'Filled-in form fields are lost if you close without saving.',
    });
    if (choice === 0) win.webContents.send('save-and-close');
    else if (choice === 1) { entry.dirty = false; win.close(); }
  });
  win.on('closed', () => windows.delete(entry.id));
  entry.id = win.webContents.id;

  win.loadURL(file ? `dwreader://app/index.html?file=${encodeURIComponent(file)}` : 'dwreader://app/index.html');
  return win;
}

function openFile(file, fromWin = null) {
  file = path.resolve(file);
  for (const entry of windows.values()) {
    if (entry.file && entry.file.toLowerCase() === file.toLowerCase()) {
      if (entry.win.isMinimized()) entry.win.restore();
      entry.win.focus();
      return;
    }
  }
  const target = fromWin && windows.get(fromWin.webContents.id);
  if (target && !target.file) {
    // An empty window (start screen) takes the file itself.
    target.file = file;
    target.win.webContents.send('open', file);
  } else {
    createWindow(file);
  }
}

// ---------------------------------------------------------------- ipc

function entryOf(e) {
  return windows.get(e.sender.id);
}

const pdfFilters = [{ name: 'PDF documents', extensions: ['pdf'] }, { name: 'All files', extensions: ['*'] }];

ipcMain.handle('open-dialog', async (e) => {
  const win = BrowserWindow.fromWebContents(e.sender);
  const r = await dialog.showOpenDialog(win, { properties: ['openFile', 'multiSelections'], filters: pdfFilters });
  if (r.canceled) return;
  for (const f of r.filePaths) openFile(f, win);
});

ipcMain.handle('open-path', (e, file) => {
  if (typeof file === 'string' && fs.existsSync(file)) openFile(file, BrowserWindow.fromWebContents(e.sender));
});

ipcMain.handle('read-file', async (e, file) => {
  const entry = entryOf(e);
  if (!entry) throw new Error('No window');
  entry.file = file;
  const data = await fs.promises.readFile(file);
  addRecent(file);
  app.addRecentDocument(file);
  return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
});

ipcMain.handle('save-file', async (e, { file, data }) => {
  const entry = entryOf(e);
  // Write next to the target, then swap, so a failed save never leaves a half-written PDF.
  const tmp = `${file}.dwreader-${process.pid}.tmp`;
  await fs.promises.writeFile(tmp, Buffer.from(data));
  await fs.promises.rename(tmp, file).catch(async (err) => {
    await fs.promises.unlink(tmp).catch(() => {});
    throw err;
  });
  if (entry) entry.file = file;
  addRecent(file);
  return file;
});

ipcMain.handle('save-dialog', async (e, defaultPath) => {
  const r = await dialog.showSaveDialog(BrowserWindow.fromWebContents(e.sender), { defaultPath, filters: pdfFilters });
  return r.canceled ? null : r.filePath;
});

ipcMain.handle('recent', () => recentFiles());
ipcMain.on('set-dirty', (e, dirty) => { const entry = entryOf(e); if (entry) entry.dirty = !!dirty; });
ipcMain.on('set-title', (e, title) => BrowserWindow.fromWebContents(e.sender)?.setTitle(title));
ipcMain.on('close-window', (e) => BrowserWindow.fromWebContents(e.sender)?.close());
ipcMain.on('toggle-fullscreen', (e) => { const w = BrowserWindow.fromWebContents(e.sender); w?.setFullScreen(!w.isFullScreen()); });
ipcMain.on('devtools', (e) => e.sender.toggleDevTools());
ipcMain.on('show-in-folder', (e, file) => { if (fs.existsSync(file)) shell.showItemInFolder(file); });
ipcMain.on('set-overlay', (e, colors) => {
  const w = BrowserWindow.fromWebContents(e.sender);
  if (!w) return;
  w.setTitleBarOverlay({ ...colors, height: 44 });
  w.setBackgroundColor(colors.color);
});
// Electron does not say which printer is the default, so read it where Windows keeps it.
function defaultPrinter() {
  return new Promise((resolve) => {
    execFile('reg', ['query', 'HKCU\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Windows', '/v', 'Device'],
      { windowsHide: true }, (err, stdout) => resolve(err ? null : stdout.match(/REG_SZ\s+([^,\r\n]+)/)?.[1] ?? null));
  });
}

ipcMain.handle('printers', async (e) => {
  const [printers, def] = await Promise.all([e.sender.getPrintersAsync(), defaultPrinter()]);
  return printers.map(({ name, displayName }) => ({ name, displayName, isDefault: name === def }));
});
// Silent with a printer from Reader's own dialog, or the Windows dialog when no options are given.
ipcMain.handle('print', (e, opts = {}) => new Promise((resolve) => {
  const options = { printBackground: true };
  if (opts.silent && opts.deviceName) Object.assign(options, { silent: true, deviceName: opts.deviceName, copies: opts.copies || 1 });
  e.sender.print(options, (ok, reason) => resolve({ ok, reason }));
}));

// ---------------------------------------------------------------- app

app.on('second-instance', (_e, argv) => {
  const file = pdfFromArgs(argv);
  if (file) openFile(file);
  else createWindow();
});

app.whenReady().then(() => {
  protocol.handle('dwreader', (req) => {
    const { pathname } = new URL(req.url);
    const file = path.normalize(path.join(DIST, decodeURIComponent(pathname)));
    if (!file.startsWith(DIST)) return new Response('Not found', { status: 404 });
    return net.fetch(pathToFileURL(file).toString());
  });
  Menu.setApplicationMenu(null);
  createWindow(pdfFromArgs(process.argv));
});

app.on('window-all-closed', () => app.quit());

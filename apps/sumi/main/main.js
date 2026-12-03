// Electron main process: window, file system access, project detection and builds.

const { app, BrowserWindow, ipcMain, dialog, shell, Menu, nativeTheme } = require('electron');
const path = require('path');
const fs = require('fs');
const fsp = fs.promises;
const { spawn, execFile } = require('child_process');

const IGNORED = new Set(['.git', 'node_modules', '.DS_Store', 'Thumbs.db', 'desktop.ini', '.vs', '.idea']);
const MAX_TREE_ENTRIES = 10000;

let win = null;
let root = null;
let watcher = null;
let buildProc = null;
let forceClose = false;

// ------------------------------------------------------------------ Settings

const defaults = {
  theme: 'system',
  fontSize: 16,
  editorWidth: 780,
  autosave: false,
  buildOnSave: false,
  spellcheck: true,
  sidebarWidth: 260,
  previewWidth: 520,
  recent: [],
  projects: {},
  lastFolder: null,
  bounds: null,
};
let settings = { ...defaults };
const settingsFile = () => path.join(app.getPath('userData'), 'settings.json');

function loadSettings() {
  try {
    settings = { ...defaults, ...JSON.parse(fs.readFileSync(settingsFile(), 'utf8')) };
  } catch {
    settings = { ...defaults };
  }
}

function saveSettings() {
  fs.mkdirSync(path.dirname(settingsFile()), { recursive: true });
  fs.writeFileSync(settingsFile(), JSON.stringify(settings, null, 2));
}

// ------------------------------------------------------------------- PATH

/**
 * Windows hands a process the PATH of whoever launched it, which is stale if
 * pandoc or TeX were installed after that (e.g. an old VS Code or Explorer).
 * Re-read the current user + machine PATH from the registry and add the usual
 * pandoc / MiKTeX / TeX Live locations, so builds find their tools.
 */
function refreshPath() {
  if (process.platform !== 'win32') return;
  const { execFileSync } = require('child_process');
  const read = (key) => {
    try {
      const out = execFileSync('reg', ['query', key, '/v', 'Path'], { encoding: 'utf8', windowsHide: true });
      const m = /Path\s+REG_(?:EXPAND_)?SZ\s+(.*)/i.exec(out);
      return m ? m[1].trim().replace(/%([^%]+)%/g, (all, name) => process.env[name] ?? all) : '';
    } catch {
      return '';
    }
  };
  const local = process.env.LOCALAPPDATA || '';
  const programs = [process.env.ProgramFiles, process.env['ProgramFiles(x86)']].filter(Boolean);
  const known = [
    path.join(local, 'Pandoc'),
    ...programs.map((p) => path.join(p, 'Pandoc')),
    path.join(local, 'Programs', 'MiKTeX', 'miktex', 'bin', 'x64'),
    ...programs.map((p) => path.join(p, 'MiKTeX', 'miktex', 'bin', 'x64')),
  ];
  try {
    for (const year of fs.readdirSync('C:\\texlive').filter((d) => /^\d{4}$/.test(d)).sort().reverse()) {
      known.push(`C:\\texlive\\${year}\\bin\\windows`, `C:\\texlive\\${year}\\bin\\win64`, `C:\\texlive\\${year}\\bin\\win32`);
    }
  } catch {}

  const key = Object.keys(process.env).find((k) => k.toLowerCase() === 'path') || 'Path';
  const entries = [
    ...read('HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment').split(';'),
    ...read('HKCU\\Environment').split(';'),
    ...(process.env[key] || '').split(';'),
    ...known.filter((d) => fs.existsSync(d)),
  ];
  const seen = new Set();
  process.env[key] = entries
    .map((e) => e.trim())
    .filter((e) => e && !seen.has(e.toLowerCase().replace(/\\$/, '')) && seen.add(e.toLowerCase().replace(/\\$/, '')))
    .join(';');
}
refreshPath();

// ---------------------------------------------------------------- Helpers

function isInside(parent, child) {
  const rel = path.relative(parent, child);
  return rel === '' || (!rel.startsWith('..') && !path.isAbsolute(rel));
}

function assertInRoot(p) {
  if (!root || !isInside(root, path.resolve(p))) throw new Error(`Path outside the open folder: ${p}`);
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

async function readTree(dir, counter = { n: 0 }) {
  let entries;
  try {
    entries = await fsp.readdir(dir, { withFileTypes: true });
  } catch {
    return [];
  }
  entries = entries.filter((e) => !IGNORED.has(e.name));
  entries.sort((a, b) => (a.isDirectory() !== b.isDirectory() ? (a.isDirectory() ? -1 : 1) : collator.compare(a.name, b.name)));
  const out = [];
  for (const e of entries) {
    if (++counter.n > MAX_TREE_ENTRIES) break;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      out.push({ name: e.name, path: p, type: 'dir', children: await readTree(p, counter) });
    } else {
      let mtime = 0;
      try { mtime = (await fsp.stat(p)).mtimeMs; } catch {}
      out.push({ name: e.name, path: p, type: 'file', mtime });
    }
  }
  return out;
}

function which(cmd) {
  return new Promise((resolve) => {
    execFile(process.platform === 'win32' ? 'where' : 'which', [cmd], (err, stdout) => {
      resolve(err ? null : stdout.split(/\r?\n/)[0].trim() || null);
    });
  });
}

function pandocVersion() {
  return new Promise((resolve) => {
    execFile('pandoc', ['--version'], (err, stdout) => resolve(err ? null : stdout.split(/\r?\n/)[0]));
  });
}

// --------------------------------------------------------- Project detection

/** Works out how this folder is built, in order of preference. */
async function detectProject(dir) {
  const has = (f) => fs.existsSync(path.join(dir, f));
  const custom = settings.projects[dir]?.buildCommand;
  const info = { root: dir, build: null, defaults: [], filters: [], templates: [] };

  if (custom) info.build = { kind: 'custom', label: 'Custom command', command: custom };
  else if (has('build.ps1')) info.build = { kind: 'script', label: 'build.ps1', file: 'build.ps1' };
  else if (has('build.cmd')) info.build = { kind: 'script', label: 'build.cmd', file: 'build.cmd' };
  else if (has('build.sh')) info.build = { kind: 'script', label: 'build.sh', file: 'build.sh' };
  else if (has('Makefile') && (await which('make'))) info.build = { kind: 'make', label: 'make' };

  // Pandoc ingredients, for the info panel and the single-file fallback.
  const walk = async (d, depth) => {
    if (depth > 3) return;
    let entries = [];
    try { entries = await fsp.readdir(d, { withFileTypes: true }); } catch { return; }
    for (const e of entries) {
      if (IGNORED.has(e.name)) continue;
      const p = path.join(d, e.name);
      if (e.isDirectory()) await walk(p, depth + 1);
      else if (/\.lua$/i.test(e.name)) info.filters.push(p);
      else if (/^defaults.*\.ya?ml$/i.test(e.name) || /\.defaults\.ya?ml$/i.test(e.name)) info.defaults.push(p);
      else if (/\.(latex|tex|html5?|typst|context)$/i.test(e.name) && /templates?/i.test(path.relative(dir, p))) info.templates.push(p);
    }
  };
  await walk(dir, 0);

  if (!info.build && info.defaults.length) {
    info.build = { kind: 'defaults', label: `pandoc -d ${path.basename(info.defaults[0])}`, file: info.defaults[0] };
  }
  info.pandoc = await pandocVersion();
  return info;
}

function buildCommand(info, file) {
  const dir = info.root;
  const b = info.build;
  const ps = ['powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File']];
  if (b?.kind === 'custom') {
    const name = file ? path.basename(file, path.extname(file)) : '';
    const cmd = b.command
      .replaceAll('{file}', file ? `"${file}"` : '')
      .replaceAll('{name}', name)
      .replaceAll('{root}', `"${dir}"`);
    return { cmd, args: [], shell: true };
  }
  if (b?.kind === 'script') {
    const p = path.join(dir, b.file);
    if (b.file.endsWith('.ps1')) return { cmd: ps[0], args: [...ps[1], p] };
    if (b.file.endsWith('.cmd')) return { cmd: 'cmd.exe', args: ['/c', p] };
    return { cmd: 'bash', args: [p] };
  }
  if (b?.kind === 'make') return { cmd: 'make', args: [] };
  if (b?.kind === 'defaults') {
    return { cmd: 'pandoc', args: ['-d', b.file, ...(file ? [file] : [])] };
  }
  // Fallback: render the current file next to the project in output/.
  if (!file) return null;
  const out = path.join(dir, 'output', path.basename(file, path.extname(file)) + '.pdf');
  fs.mkdirSync(path.dirname(out), { recursive: true });
  return { cmd: 'pandoc', args: [file, '--resource-path', `${path.dirname(file)}${path.delimiter}${dir}`, '-o', out] };
}

// ------------------------------------------------------------------ Watching

function watchRoot(dir) {
  watcher?.close();
  watcher = null;
  let pending = new Set();
  let timer = null;
  try {
    watcher = fs.watch(dir, { recursive: true }, (_event, name) => {
      if (!name) return;
      const first = name.split(/[\\/]/)[0];
      if (IGNORED.has(first)) return;
      pending.add(path.join(dir, name));
      clearTimeout(timer);
      timer = setTimeout(() => {
        const paths = [...pending];
        pending = new Set();
        win?.webContents.send('fs:changed', paths);
      }, 250);
    });
  } catch (e) {
    console.error('watch failed', e);
  }
}

async function openFolder(dir) {
  dir = path.resolve(dir);
  root = dir;
  settings.lastFolder = dir;
  settings.recent = [dir, ...settings.recent.filter((r) => r !== dir)].slice(0, 10);
  saveSettings();
  watchRoot(dir);
  win?.setTitle(`${path.basename(dir)} — Pandown`);
  return { root: dir, name: path.basename(dir), tree: await readTree(dir), project: await detectProject(dir) };
}

// ----------------------------------------------------------------------- IPC

function handle(channel, fn) {
  ipcMain.handle(channel, async (_e, ...args) => fn(...args));
}

handle('settings:get', () => settings);
handle('settings:set', (patch) => {
  settings = { ...settings, ...patch };
  saveSettings();
  if ('theme' in patch) nativeTheme.themeSource = settings.theme;
  if ('spellcheck' in patch) win?.webContents.session.setSpellCheckerEnabled(!!settings.spellcheck);
  return settings;
});
handle('project:setBuildCommand', async (dir, command) => {
  settings.projects[dir] = { ...(settings.projects[dir] || {}), buildCommand: command || undefined };
  saveSettings();
  return detectProject(dir);
});

handle('folder:pick', async () => {
  const r = await dialog.showOpenDialog(win, { properties: ['openDirectory'] });
  return r.canceled ? null : openFolder(r.filePaths[0]);
});
handle('folder:open', (dir) => (fs.existsSync(dir) ? openFolder(dir) : null));
handle('folder:tree', () => (root ? readTree(root) : []));
handle('folder:project', () => (root ? detectProject(root) : null));
handle('folder:initial', () => {
  const arg = process.argv.slice(app.isPackaged ? 1 : 2).find((a) => !a.startsWith('-') && a !== '.');
  const dir = arg && fs.existsSync(arg) ? arg : settings.lastFolder;
  return dir && fs.existsSync(dir) && fs.statSync(dir).isDirectory() ? openFolder(dir) : null;
});

handle('file:read', async (p) => {
  assertInRoot(p);
  return fsp.readFile(p, 'utf8');
});
handle('file:write', async (p, content) => {
  assertInRoot(p);
  await fsp.writeFile(p, content, 'utf8');
  return (await fsp.stat(p)).mtimeMs;
});
handle('file:create', async (p, isDir) => {
  assertInRoot(p);
  if (fs.existsSync(p)) throw new Error(`${path.basename(p)} already exists`);
  if (isDir) await fsp.mkdir(p, { recursive: true });
  else {
    await fsp.mkdir(path.dirname(p), { recursive: true });
    await fsp.writeFile(p, '', 'utf8');
  }
  return p;
});
handle('file:rename', async (from, to) => {
  assertInRoot(from);
  assertInRoot(to);
  if (fs.existsSync(to)) throw new Error(`${path.basename(to)} already exists`);
  await fsp.rename(from, to);
  return to;
});
handle('file:trash', async (p) => {
  assertInRoot(p);
  await shell.trashItem(p);
});
handle('file:reveal', (p) => shell.showItemInFolder(p));
handle('file:openExternal', (p) => shell.openPath(p));

handle('menu:tree', (isDir) =>
  new Promise((resolve) => {
    const item = (label, id) => ({ label, click: () => resolve(id) });
    const template = [
      item('New File…', 'newFile'),
      item('New Folder…', 'newFolder'),
      { type: 'separator' },
      item('Rename…', 'rename'),
      item('Move to Recycle Bin', 'trash'),
      { type: 'separator' },
      item('Reveal in Explorer', 'reveal'),
    ];
    if (!isDir) template.push(item('Open with Default App', 'external'));
    Menu.buildFromTemplate(template).popup({ window: win, callback: () => setTimeout(() => resolve(null), 50) });
  })
);

handle('build:run', async (file) => {
  if (!root) throw new Error('No folder open');
  if (buildProc) throw new Error('A build is already running');
  const info = await detectProject(root);
  const c = buildCommand(info, file);
  if (!c) throw new Error('Nothing to build: open a Markdown file or configure a build command.');
  const shown = c.shell ? c.cmd : [c.cmd, ...c.args].map((a) => (/\s/.test(a) ? `"${a}"` : a)).join(' ');
  win.webContents.send('build:log', `$ ${shown}\n`);
  const started = Date.now();
  return new Promise((resolve) => {
    buildProc = spawn(c.cmd, c.args, { cwd: root, shell: !!c.shell, windowsHide: true });
    const send = (d) => win?.webContents.send('build:log', d.toString());
    buildProc.stdout.on('data', send);
    buildProc.stderr.on('data', send);
    buildProc.on('error', (e) => send(`\n${e.message}\n`));
    buildProc.on('close', (code) => {
      buildProc = null;
      resolve({ code, ms: Date.now() - started });
    });
  });
});
handle('build:cancel', () => {
  if (!buildProc) return;
  if (process.platform === 'win32') spawn('taskkill', ['/pid', String(buildProc.pid), '/T', '/F']);
  else buildProc.kill('SIGTERM');
});

handle('window:titlebar', (colors) => {
  try { win?.setTitleBarOverlay(colors); } catch {}
});

ipcMain.on('app:close-confirmed', () => {
  forceClose = true;
  win?.close();
});

// ------------------------------------------------------------------- Window

function createWindow() {
  loadSettings();
  nativeTheme.themeSource = settings.theme;
  const dark = nativeTheme.shouldUseDarkColors;
  let b = settings.bounds || { width: 1360, height: 860 };
  if (process.env.PANDOWN_SCREENSHOT) b = { x: -6000, y: -6000, width: 1360, height: 860 };
  const iconPath = path.join(__dirname, '..', 'dist', 'icon.png');

  win = new BrowserWindow({
    ...b,
    minWidth: 720,
    minHeight: 480,
    show: false,
    backgroundColor: dark ? '#1e1f22' : '#ffffff',
    titleBarStyle: 'hidden',
    titleBarOverlay: { color: '#00000000', symbolColor: dark ? '#c9ccd1' : '#3c3f44', height: 40 },
    ...(fs.existsSync(iconPath) ? { icon: iconPath } : {}),
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      plugins: true, // built-in PDF viewer for the preview pane
      spellcheck: true,
    },
  });
  win.webContents.session.setSpellCheckerLanguages(['en-US', 'de-DE']);
  win.webContents.session.setSpellCheckerEnabled(!!settings.spellcheck);
  win.loadFile(path.join(__dirname, '..', 'dist', 'index.html'));
  win.once('ready-to-show', () => (process.env.PANDOWN_SCREENSHOT ? win.showInactive() : win.show()));
  if (process.env.PANDOWN_SCREENSHOT) devScreenshot(win, process.env.PANDOWN_SCREENSHOT);

  // Links clicked in the editor or preview open in the default browser.
  win.webContents.setWindowOpenHandler(({ url }) => {
    shell.openExternal(url);
    return { action: 'deny' };
  });
  win.webContents.on('will-navigate', (e, url) => {
    if (!url.startsWith('file:')) {
      e.preventDefault();
      shell.openExternal(url);
    }
  });

  win.webContents.on('context-menu', (_e, params) => {
    const items = [];
    for (const s of params.dictionarySuggestions || []) {
      items.push({ label: s, click: () => win.webContents.replaceMisspelling(s) });
    }
    if (params.misspelledWord) {
      items.push({
        label: 'Add to Dictionary',
        click: () => win.webContents.session.addWordToSpellCheckerDictionary(params.misspelledWord),
      });
      items.push({ type: 'separator' });
    }
    if (params.isEditable) {
      items.push({ role: 'cut' }, { role: 'copy' }, { role: 'paste' }, { type: 'separator' }, { role: 'selectAll' });
    } else if (params.selectionText) {
      items.push({ role: 'copy' });
    }
    if (items.length) Menu.buildFromTemplate(items).popup({ window: win });
  });

  win.on('close', (e) => {
    if (!win.isMaximized() && !win.isMinimized() && !process.env.PANDOWN_SCREENSHOT) settings.bounds = win.getBounds();
    saveSettings();
    if (!forceClose) {
      e.preventDefault();
      win.webContents.send('app:close-request');
    }
  });
  win.on('closed', () => {
    win = null;
    watcher?.close();
  });

  // Hidden menu so the standard accelerators keep working.
  Menu.setApplicationMenu(
    Menu.buildFromTemplate([
      {
        label: 'App',
        submenu: [
          { role: 'reload' },
          { role: 'toggleDevTools', accelerator: 'Ctrl+Shift+I' },
          { role: 'resetZoom', accelerator: 'Ctrl+Alt+0' },
          { role: 'zoomIn', accelerator: 'Ctrl+=' },
          { role: 'zoomOut' },
          { role: 'togglefullscreen', accelerator: 'F11' },
        ],
      },
    ])
  );
}

// Dev aid: PANDOWN_SCREENSHOT=out.png [PANDOWN_SCRIPT=js] captures the window and quits.
function devScreenshot(w, out) {
  w.webContents.on('console-message', (e) => console.log(`[renderer:${e.level}] ${e.message}`));
  w.webContents.once('did-finish-load', async () => {
    await new Promise((r) => setTimeout(r, 2500));
    if (process.env.PANDOWN_SCRIPT) {
      try { console.log('script ->', await w.webContents.executeJavaScript(process.env.PANDOWN_SCRIPT)); }
      catch (e) { console.log('script error', e.message); }
      await new Promise((r) => setTimeout(r, 1500));
    }
    fs.writeFileSync(out, (await w.webContents.capturePage()).toPNG());
    forceClose = true;
    app.quit();
  });
}

app.whenReady().then(createWindow);
app.on('window-all-closed', () => app.quit());

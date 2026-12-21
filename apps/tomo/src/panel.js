// The Kumo panel: Claude Code in xterm.js (DOM renderer). The backend (src-tauri/src/kumo) owns the
// process; this side draws it and sends keys. Ported from the Electron Klaus's renderer and Sumi's claude.js.

import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import { WebLinksAddon } from '@xterm/addon-web-links';
import '@xterm/xterm/css/xterm.css';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import './styles.css';

const FONT_SIZE = 13;
const term = new Terminal({
  fontFamily: '"JetBrainsMono NFM", "JetBrainsMono Nerd Font", Consolas, monospace',
  fontSize: FONT_SIZE,
  lineHeight: 1.0,
  cursorBlink: true,
  allowProposedApi: true,
  scrollback: 10000,
  theme: {
    background: '#141417', foreground: '#e4e4e7', cursor: '#b9a6ff', selectionBackground: '#6d4aff66',
    black: '#1f1f25', brightBlack: '#5c5c66', red: '#ff6b6b', brightRed: '#ff8787',
    green: '#5ad1a0', brightGreen: '#7ee0b7', yellow: '#f5c26b', brightYellow: '#ffd88a',
    blue: '#6fa8ff', brightBlue: '#94bfff', magenta: '#b9a6ff', brightMagenta: '#d0c2ff',
    cyan: '#5cc8d6', brightCyan: '#82dbe5', white: '#d4d4d8', brightWhite: '#fafafa',
  },
});
const fit = new FitAddon();
term.loadAddon(fit);
term.loadAddon(new WebLinksAddon((_event, url) => invoke('open_link', { url })));

let id = 0;
let running = false;

function refit() {
  if (!term.element) return;
  fit.fit();
  if (running) invoke('panel_resize', { cols: term.cols, rows: term.rows }).catch(() => {});
}

/** Starts (or restarts) Claude Code. */
async function start() {
  fit.fit();
  term.reset();
  id += 1;
  running = true;
  try {
    await invoke('panel_start', { id, cols: term.cols, rows: term.rows });
    term.focus();
  } catch (e) {
    running = false;
    term.write(`\x1b[31m${String(e)}\x1b[0m\r\n`);
  }
}

listen('panel:data', (e) => e.payload.id === id && term.write(e.payload.data));
listen('panel:exit', (e) => {
  if (e.payload.id !== id) return;
  running = false;
  term.write('\r\n\x1b[90m[Claude has exited. Press Enter to start it again.]\x1b[0m\r\n');
  invoke('panel_stop').catch(() => {});
});
listen('panel:focus', () => { refit(); term.focus(); });
listen('panel:restart', start);

term.onData((d) => {
  if (running) invoke('panel_write', { data: d }).catch(() => {});
  else if (d === '\r') start(); // Enter after an exit restarts Claude
});

const copy = () => { navigator.clipboard.writeText(term.getSelection()); term.clearSelection(); };
const paste = () => navigator.clipboard.readText().then((t) => t && term.paste(t), () => {});

// Windows-style clipboard keys, Shift+Enter for a new line in Claude Code, Ctrl +/-/0 to zoom.
term.attachCustomKeyEventHandler((e) => {
  if (e.type !== 'keydown') return true;
  const key = e.key.toLowerCase();
  if (e.ctrlKey && key === 'c' && term.hasSelection()) { copy(); return false; }
  if (e.ctrlKey && e.shiftKey && key === 'c') { if (term.hasSelection()) copy(); return false; }
  if (e.ctrlKey && key === 'v') return false; // the browser pastes into the terminal
  if (e.shiftKey && !e.ctrlKey && !e.altKey && key === 'enter') { if (running) invoke('panel_write', { data: '\x1b\r' }); return false; }
  if (e.ctrlKey && ['=', '+', '-', '0'].includes(key)) {
    term.options.fontSize = key === '0' ? FONT_SIZE : Math.max(8, Math.min(28, term.options.fontSize + (key === '-' ? -1 : 1)));
    refit();
    return false;
  }
  return true;
});

// Right click: copy the selection, or paste (like Windows Terminal).
document.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  if (term.hasSelection()) copy();
  else paste();
});

// Open only once the Nerd Font is loaded: xterm measures the cell width on open.
document.fonts.load(`${FONT_SIZE}px "JetBrainsMono NFM"`).finally(() => {
  const host = document.getElementById('terminal');
  term.open(host);
  new ResizeObserver(refit).observe(host);
  start();
});

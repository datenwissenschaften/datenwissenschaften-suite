// The Claude panel: an xterm.js terminal running Claude Code in the open project folder.
// The backend (src-tauri/src/claude.rs) owns the process; this side draws it and sends keys.

import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import '@xterm/xterm/css/xterm.css';
import { api } from './bridge.js';
import { t } from './i18n.js';

// Sumi's colours (styles.css), so the terminal reads as part of the window.
const THEMES = {
  dark: {
    background: '#1b1c1f', foreground: '#d4d7dc', cursor: '#5b9cf8', cursorAccent: '#1b1c1f',
    selectionBackground: 'rgba(91, 156, 248, 0.3)',
    black: '#2b2d31', red: '#f26b6b', green: '#3fb950', yellow: '#e3a008', blue: '#5b9cf8', magenta: '#c678dd', cyan: '#4fd1c5', white: '#d4d7dc',
    brightBlack: '#5c616a', brightRed: '#ff8a8a', brightGreen: '#56d364', brightYellow: '#f0c050', brightBlue: '#79aefb', brightMagenta: '#d49ae6', brightCyan: '#76e3da', brightWhite: '#eceef1',
  },
  light: {
    background: '#fbfbfc', foreground: '#24292f', cursor: '#3b82f6', cursorAccent: '#fbfbfc',
    selectionBackground: 'rgba(59, 130, 246, 0.25)',
    black: '#24292f', red: '#dc2626', green: '#16a34a', yellow: '#b45309', blue: '#1d63d8', magenta: '#a626a4', cyan: '#0f766e', white: '#6b7280',
    brightBlack: '#a0a6b0', brightRed: '#ef4444', brightGreen: '#22c55e', brightYellow: '#d97706', brightBlue: '#3b82f6', brightMagenta: '#c026d3', brightCyan: '#14b8a6', brightWhite: '#111827',
  },
};

/** The panel's terminal in `host`; `setStatus(text)` shows its state in the panel head. */
export function claudePanel(host, setStatus) {
  let term = null;
  let fit = null;
  let id = 0;
  let running = false;

  const theme = () => THEMES[document.documentElement.dataset.theme] || THEMES.light;

  function resize() {
    if (!term || !host.offsetParent) return; // hidden
    fit.fit();
    if (running) api.claudeResize(term.cols, term.rows).catch(() => {});
  }

  function create() {
    term = new Terminal({
      fontFamily: "'JetBrains Mono Variable', 'Cascadia Code', Consolas, monospace",
      fontSize: 13,
      lineHeight: 1.2,
      cursorBlink: true,
      scrollback: 5000,
      theme: theme(),
    });
    fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host);
    term.onData((d) => {
      if (running) api.claudeWrite(d).catch(() => {});
      else if (d === '\r') start();
    });
    // Ctrl+C copies when text is selected; Ctrl+V lets the browser paste into the terminal.
    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== 'keydown' || !e.ctrlKey || e.shiftKey || e.altKey) return true;
      const k = e.key.toLowerCase();
      if (k === 'c' && term.hasSelection()) {
        navigator.clipboard.writeText(term.getSelection());
        term.clearSelection();
        return false;
      }
      return k !== 'v';
    });
    let pending;
    new ResizeObserver(() => {
      clearTimeout(pending);
      pending = setTimeout(resize, 60);
    }).observe(host);
  }

  api.onClaudeData((p) => {
    if (p.id === id) term.write(p.data);
  });
  api.onClaudeExit((p) => {
    if (p.id !== id) return;
    running = false;
    setStatus(t('Ended'));
    term.write(`\r\n\x1b[2m${t('Claude Code ended. Press Enter to start it again.')}\x1b[0m\r\n`);
    api.claudeStop().catch(() => {});
  });

  /** Starts (or restarts) Claude Code in the open folder. */
  async function start() {
    if (!term) create();
    fit.fit();
    term.reset();
    id += 1;
    running = true;
    setStatus('');
    try {
      await api.claudeStart(id, term.cols, term.rows);
      term.focus();
    } catch (e) {
      running = false;
      setStatus(t('Not running'));
      term.write(`\x1b[31m${String(e)}\x1b[0m\r\n`);
    }
  }

  return {
    start,
    isRunning: () => running,
    focus: () => term?.focus(),
    fit: resize,
    applyTheme: () => term && (term.options.theme = theme()),
  };
}

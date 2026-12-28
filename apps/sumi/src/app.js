import '@fontsource-variable/inter';
import '@fontsource-variable/jetbrains-mono';
import './styles.css';

import { EditorView } from '@codemirror/view';
import { EditorSelection } from '@codemirror/state';
import { openSearchPanel } from '@codemirror/search';
import { createState, isEditable, outline, setSpellcheck, MARKDOWN_EXT } from './editor/setup.js';
import { tableEdits } from './editor/tables.js';
import { claudePanel } from './claude.js';
import { icon, fileIcon } from './icons.js';
import { api } from './bridge.js';
import { t, translatePage, locale } from './i18n.js';

const $ = (sel) => document.querySelector(sel);
const el = (tag, props = {}, ...children) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === 'class') n.className = v;
    else if (k === 'html') n.innerHTML = v;
    else if (k.startsWith('on')) n.addEventListener(k.slice(2).toLowerCase(), v);
    else if (v !== undefined && v !== null && v !== false) n.setAttribute(k, v === true ? '' : v);
  }
  for (const c of children.flat(Infinity)) if (c != null) n.append(c);
  return n;
};
const basename = (p) => p.split(/[\\/]/).pop();
const dirname = (p) => p.replace(/[\\/][^\\/]*$/, '');
const sep = (p) => (p.includes('\\') ? '\\' : '/');
const relative = (p) => (S.root && p.startsWith(S.root) ? p.slice(S.root.length + 1) : p);
const debounce = (fn, ms) => {
  let t;
  return (...a) => {
    clearTimeout(t);
    t = setTimeout(() => fn(...a), ms);
  };
};
const seconds = (ms) => (ms / 1000).toLocaleString(locale('en-GB'), { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false });
const KEYS = { Ctrl: t('Ctrl'), Shift: t('Shift') };
const IMAGE_EXT = /\.(png|jpe?g|gif|svg|webp|bmp)$/i;

// ------------------------------------------------------------------- State

const S = {
  settings: {},
  root: null,
  name: '',
  tree: [],
  project: null,
  tabs: [],
  active: null,
  expanded: new Set(),
  sidebarPanel: 'files',
  preview: { open: false, path: null, follow: true },
  building: false,
  lastBuild: null,
};

let view = null;
const claude = claudePanel($('#cl-term'), (text) => ($('#cl-status').textContent = text));

// ------------------------------------------------------------------ Theming

const media = window.matchMedia('(prefers-color-scheme: dark)');
function resolvedTheme() {
  return S.settings.theme === 'system' ? (media.matches ? 'dark' : 'light') : S.settings.theme;
}
function applyTheme() {
  const theme = resolvedTheme();
  document.documentElement.dataset.theme = theme;
  document.documentElement.style.setProperty('--editor-font-size', `${S.settings.fontSize}px`);
  document.documentElement.style.setProperty('--editor-width', `${S.settings.editorWidth}px`);
  $('#btn-theme').innerHTML = icon(theme === 'dark' ? 'sun' : 'moon');
  if (setSpellcheck(S.settings.spellcheck !== false) && view) view.dispatch({});
  claude.applyTheme();
}
media.addEventListener('change', applyTheme);

async function updateSettings(patch) {
  S.settings = await api.setSettings(patch);
  applyTheme();
  applyLayout();
}

// ------------------------------------------------------------------- Layout

function applyLayout() {
  $('#sidebar').style.width = `${S.settings.sidebarWidth}px`;
  $('#preview').style.width = `${S.settings.previewWidth}px`;
  const sidebarHidden = !!S.settings.sidebarHidden || !S.root;
  $('#sidebar').hidden = sidebarHidden;
  $('.resizer[data-target="sidebar"]').hidden = sidebarHidden;
  $('#preview').hidden = !S.preview.open;
  $('.resizer[data-target="preview"]').hidden = !S.preview.open;
  $('#btn-preview').classList.toggle('is-on', S.preview.open);
  $('#btn-sidebar').classList.toggle('is-on', !sidebarHidden);
  const claudeOpen = !!S.settings.claudeOpen;
  $('#claude').style.height = `${S.settings.claudeHeight || 300}px`;
  $('#claude').hidden = !claudeOpen;
  $('#claude-resizer').hidden = !claudeOpen;
  $('#btn-claude').classList.toggle('is-on', claudeOpen);
}

// The Claude panel's height: drag the line above it.
$('#claude-resizer').addEventListener('pointerdown', (e) => {
  const r = e.currentTarget;
  const startY = e.clientY;
  const start = S.settings.claudeHeight || 300;
  r.setPointerCapture(e.pointerId);
  document.body.classList.add('is-resizing-rows');
  const move = (ev) => {
    S.settings.claudeHeight = Math.round(Math.max(140, Math.min(window.innerHeight * 0.75, start - (ev.clientY - startY))));
    applyLayout();
  };
  const up = () => {
    r.removeEventListener('pointermove', move);
    r.removeEventListener('pointerup', up);
    document.body.classList.remove('is-resizing-rows');
    api.setSettings({ claudeHeight: S.settings.claudeHeight });
  };
  r.addEventListener('pointermove', move);
  r.addEventListener('pointerup', up);
});

/** Shows or hides the Claude panel. Hiding keeps Claude running. */
function toggleClaude() {
  S.settings.claudeOpen = !S.settings.claudeOpen;
  api.setSettings({ claudeOpen: S.settings.claudeOpen });
  applyLayout();
  if (!S.settings.claudeOpen) return view?.focus();
  requestAnimationFrame(() => {
    if (claude.isRunning()) {
      claude.fit();
      claude.focus();
    } else if (S.root) claude.start();
  });
}

for (const r of document.querySelectorAll('.resizer')) {
  r.addEventListener('pointerdown', (e) => {
    const target = r.dataset.target;
    const startX = e.clientX;
    const start = target === 'sidebar' ? S.settings.sidebarWidth : S.settings.previewWidth;
    r.setPointerCapture(e.pointerId);
    document.body.classList.add('is-resizing');
    const move = (ev) => {
      const dx = ev.clientX - startX;
      const w = Math.max(target === 'sidebar' ? 180 : 280, Math.min(window.innerWidth * 0.6, start + (target === 'sidebar' ? dx : -dx)));
      S.settings[target === 'sidebar' ? 'sidebarWidth' : 'previewWidth'] = Math.round(w);
      applyLayout();
    };
    const up = () => {
      r.removeEventListener('pointermove', move);
      r.removeEventListener('pointerup', up);
      document.body.classList.remove('is-resizing');
      api.setSettings({ sidebarWidth: S.settings.sidebarWidth, previewWidth: S.settings.previewWidth });
    };
    r.addEventListener('pointermove', move);
    r.addEventListener('pointerup', up);
  });
}

// ---------------------------------------------------------------- Modals

function modal({ title, body, actions, onClose, wide }) {
  const root = $('#modal-root');
  return new Promise((resolve) => {
    const close = (value) => {
      overlay.remove();
      document.removeEventListener('keydown', onKey, true);
      onClose?.();
      resolve(value);
    };
    const onKey = (e) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        close(null);
      }
    };
    const footer = el(
      'div',
      { class: 'modal-actions' },
      (actions || []).map((a) =>
        el('button', { class: `btn ${a.primary ? 'btn-primary' : ''} ${a.danger ? 'btn-danger' : ''}`, onclick: () => close(a.value?.() ?? a.id) }, a.label)
      )
    );
    const box = el('div', { class: `modal ${wide ? 'modal-wide' : ''}` }, title ? el('h2', {}, title) : null, body, actions?.length ? footer : null);
    const overlay = el('div', { class: 'modal-overlay', onmousedown: (e) => e.target === overlay && close(null) }, box);
    root.append(overlay);
    document.addEventListener('keydown', onKey, true);
    box._close = close;
    requestAnimationFrame(() => box.querySelector('input, select, .btn-primary')?.focus());
  });
}

function prompt(title, value = '', { selectBase = true } = {}) {
  const input = el('input', { class: 'input', value, spellcheck: 'false' });
  const p = modal({
    title,
    body: input,
    actions: [
      { label: t('Cancel'), id: null },
      { label: 'OK', primary: true, value: () => input.value.trim() || null },
    ],
  });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') input.closest('.modal')._close(input.value.trim() || null);
  });
  requestAnimationFrame(() => {
    input.focus();
    const dot = value.lastIndexOf('.');
    if (selectBase && dot > 0) input.setSelectionRange(0, dot);
    else input.select();
  });
  return p;
}

function toast(message, kind = 'info', ms = 3200) {
  const t = el('div', { class: `toast toast-${kind}`, html: icon(kind === 'error' ? 'alert' : 'check') }, el('span', {}, message));
  $('#toasts').append(t);
  setTimeout(() => {
    t.classList.add('is-leaving');
    setTimeout(() => t.remove(), 250);
  }, ms);
}

async function confirmDiscard(tabs) {
  const names = tabs.map((t) => t.name).join(', ');
  return modal({
    title: t('Save changes?'),
    body: el('p', { class: 'muted' }, t('Unsaved changes in {names}.', { names })),
    actions: [
      { label: t('Cancel'), id: 'cancel' },
      { label: t("Don't Save"), id: 'discard', danger: true },
      { label: t('Save'), id: 'save', primary: true },
    ],
  });
}

// ------------------------------------------------------------------ Folder

/** Asks about unsaved tabs before they are closed. Returns false if the user cancels. */
async function settleDirtyTabs() {
  const dirty = S.tabs.filter((t) => t.dirty);
  if (!dirty.length) return true;
  const choice = await confirmDiscard(dirty);
  if (!choice || choice === 'cancel') return false;
  if (choice === 'save') await saveAll();
  return true;
}

/** Opens a project file, a folder or a Markdown file. */
async function openPath(p) {
  try {
    const target = await api.classify(p);
    if (target.kind === 'markdown') return openLooseFile(target.path);
    if (target.kind === 'unsupported') return toast(t('Sumi opens folders, .dwriter projects and Markdown files, not {name}.', { name: basename(p) }), 'error');
    if (S.root === target.root) return;
    if (!(await settleDirtyTabs())) return;
    loadFolder(await api.openFolder(target.root));
  } catch (e) {
    toast(cleanError(e), 'error');
  }
}

/** A Markdown file outside the open folder: it becomes a tab of its own. */
async function openLooseFile(p) {
  const path = S.root && p.toLowerCase().startsWith(S.root.toLowerCase() + sep(S.root)) ? p : await api.openMarkdown(p);
  await openFile(path);
  if (!S.root) api.setTitle(`${basename(path)} — Sumi`);
}

async function loadFolder(result) {
  if (!result) return;
  S.tabs = [];
  S.active = null;
  S.root = result.root;
  S.name = result.name;
  S.tree = result.tree;
  S.project = result.project;
  S.preview.path = null;
  try {
    S.expanded = new Set(JSON.parse(localStorage.getItem(`expanded:${S.root}`) || '[]'));
  } catch {
    S.expanded = new Set();
  }
  $('#project-name').textContent = S.name;
  $('#sb-folder').textContent = S.name;
  $('#welcome').hidden = true;
  applyLayout();
  renderTree();
  renderProjectInfo();
  renderTabs();
  showEditorOrEmpty();

  // Re-open what was open last time: from the project file, else from this machine.
  let last = result.session || [];
  if (!result.session) try { last = JSON.parse(localStorage.getItem(`tabs:${S.root}`) || '[]'); } catch {}
  for (const p of last.files || []) if (flatFiles().some((f) => f.path === p)) await openFile(p, { activate: false });
  // Claude works in the open folder, so a new folder gets a new session.
  if (S.settings.claudeOpen) requestAnimationFrame(() => claude.start());
  const toActivate = S.tabs.find((t) => t.path === last.active) || S.tabs[0];
  if (toActivate) activateTab(toActivate);
  else {
    const first = flatFiles().find((f) => MARKDOWN_EXT.test(f.name));
    if (first) openFile(first.path);
  }
}

function persistTabs() {
  if (!S.root) return;
  const session = { files: S.tabs.map((t) => t.path), active: S.active?.path || null };
  localStorage.setItem(`tabs:${S.root}`, JSON.stringify(session));
  saveSessionSoon(session);
}
const saveSessionSoon = debounce((s) => api.saveSession(s.files, s.active).catch(() => {}), 800);

async function refreshTree() {
  if (!S.root) return;
  S.tree = await api.readTree();
  renderTree();
  renderPreviewSelect();
}

async function refreshProject() {
  S.project = await api.detectProject();
  renderProjectInfo();
}

function flatFiles(nodes = S.tree, out = []) {
  for (const n of nodes) {
    if (n.type === 'dir') flatFiles(n.children, out);
    else out.push(n);
  }
  return out;
}

// -------------------------------------------------------------------- Tree

function renderTree() {
  const host = $('#tree');
  host.replaceChildren();
  const build = (nodes, depth) => {
    const frag = document.createDocumentFragment();
    for (const n of nodes) {
      const isDir = n.type === 'dir';
      const open = S.expanded.has(n.path);
      const active = S.active?.path === n.path || (S.preview.open && S.preview.path === n.path);
      const dim = !isDir && !isEditable(n.path) && !/\.pdf$/i.test(n.name) && !IMAGE_EXT.test(n.name);
      const tab = S.tabs.find((t) => t.path === n.path);
      const row = el(
        'div',
        {
          class: `tree-row ${isDir ? 'is-dir' : ''} ${open ? 'is-open' : ''} ${active ? 'is-active' : ''} ${dim ? 'is-dim' : ''}`,
          style: `--depth:${depth}`,
          title: relative(n.path),
          'data-path': n.path,
          onclick: () => (isDir ? toggleDir(n.path) : openFile(n.path)),
          oncontextmenu: (e) => {
            e.preventDefault();
            treeAction(n, e);
          },
        },
        el('span', { class: 'tree-chevron', html: isDir ? icon('chevron') : '' }),
        el('span', { class: 'tree-icon', html: isDir ? icon(open ? 'folderOpen' : 'folder', 'ic-folder') : fileIcon(n.name) }),
        el('span', { class: 'tree-name' }, n.name),
        tab?.dirty ? el('span', { class: 'tree-dirty' }) : null
      );
      frag.append(row);
      if (isDir && open) frag.append(build(n.children, depth + 1));
    }
    return frag;
  };
  host.append(build(S.tree, 0));
}

function toggleDir(p) {
  if (S.expanded.has(p)) S.expanded.delete(p);
  else S.expanded.add(p);
  localStorage.setItem(`expanded:${S.root}`, JSON.stringify([...S.expanded]));
  renderTree();
}

function revealInTree(p) {
  let d = dirname(p);
  while (S.root && d.length > S.root.length) {
    S.expanded.add(d);
    d = dirname(d);
  }
  renderTree();
  $(`#tree [data-path="${CSS.escape(p)}"]`)?.scrollIntoView({ block: 'nearest' });
}

async function newEntry(parentDir, isDir) {
  const name = await prompt(isDir ? t('New folder') : t('New file'), isDir ? '' : t('untitled.md'));
  if (!name) return;
  const p = parentDir + sep(parentDir) + name.replace(/[\\/]/g, sep(parentDir));
  try {
    await api.createFile(p, isDir);
    S.expanded.add(parentDir);
    await refreshTree();
    if (!isDir) openFile(p);
  } catch (e) {
    toast(cleanError(e), 'error');
  }
}

/** A small menu at the pointer. Resolves to the chosen item's id, or null. */
function contextMenu(x, y, items) {
  return new Promise((resolve) => {
    const close = (id) => {
      menu.remove();
      document.removeEventListener('mousedown', outside, true);
      document.removeEventListener('keydown', onKey, true);
      window.removeEventListener('blur', onBlur);
      resolve(id);
    };
    const outside = (e) => !menu.contains(e.target) && close(null);
    const onKey = (e) => {
      if (e.key === 'Escape') { e.stopPropagation(); close(null); }
    };
    const onBlur = () => close(null);
    const menu = el(
      'div',
      { class: 'ctx-menu', role: 'menu' },
      items.map((it) => (it === '-' ? el('div', { class: 'ctx-sep' }) : el('button', { class: 'ctx-item', role: 'menuitem', onclick: () => close(it.id) }, el('span', {}, it.label), it.keys ? el('kbd', {}, it.keys) : null)))
    );
    document.body.append(menu);
    const r = menu.getBoundingClientRect();
    menu.style.left = `${Math.min(x, window.innerWidth - r.width - 6)}px`;
    menu.style.top = `${Math.min(y, window.innerHeight - r.height - 6)}px`;
    document.addEventListener('mousedown', outside, true);
    document.addEventListener('keydown', onKey, true);
    window.addEventListener('blur', onBlur);
  });
}

async function treeAction(n, e) {
  const isDir = n.type === 'dir';
  const action = await contextMenu(e.clientX, e.clientY, [
    { id: 'newFile', label: t('New File…') },
    { id: 'newFolder', label: t('New Folder…') },
    '-',
    { id: 'rename', label: t('Rename…') },
    { id: 'trash', label: t('Move to Recycle Bin') },
    '-',
    { id: 'reveal', label: t('Reveal in Explorer') },
    ...(isDir ? [] : [{ id: 'external', label: t('Open with Default App') }]),
  ]);
  const parent = isDir ? n.path : dirname(n.path);
  try {
    if (action === 'newFile') return newEntry(parent, false);
    if (action === 'newFolder') return newEntry(parent, true);
    if (action === 'reveal') return api.reveal(n.path);
    if (action === 'external') return api.openExternal(n.path);
    if (action === 'rename') {
      const name = await prompt(t('Rename'), n.name);
      if (!name || name === n.name) return;
      const to = dirname(n.path) + sep(n.path) + name;
      await api.renameFile(n.path, to);
      for (const t of S.tabs) {
        if (t.path === n.path || t.path.startsWith(n.path + sep(n.path))) {
          t.path = to + t.path.slice(n.path.length);
          t.name = basename(t.path);
        }
      }
      renderTabs();
      persistTabs();
      await refreshTree();
    }
    if (action === 'trash') {
      const ok = await modal({
        title: t('Delete {name}?', { name: n.name }),
        body: el('p', { class: 'muted' }, t('It will be moved to the Recycle Bin.')),
        actions: [
          { label: t('Cancel'), id: null },
          { label: t('Move to Recycle Bin'), id: 'yes', danger: true },
        ],
      });
      if (ok !== 'yes') return;
      await api.trashFile(n.path);
      for (const t of [...S.tabs]) if (t.path === n.path || t.path.startsWith(n.path + sep(n.path))) closeTab(t, true);
      await refreshTree();
    }
  } catch (e) {
    toast(cleanError(e), 'error');
  }
}

function cleanError(e) {
  return String(e?.message || e);
}

// -------------------------------------------------------------------- Tabs

function normalize(text) {
  const bom = text.charCodeAt(0) === 0xfeff;
  if (bom) text = text.slice(1);
  const eol = /\r\n/.test(text) ? '\r\n' : '\n';
  return { text: text.replace(/\r\n?/g, '\n'), eol, bom };
}

async function openFile(p, { activate = true, line } = {}) {
  if (/\.pdf$/i.test(p) || IMAGE_EXT.test(p)) {
    if (/\.svg$/i.test(p) && !activate) return;
    showPreview(p, { manual: true });
    return;
  }
  if (!isEditable(p)) {
    api.openExternal(p);
    return;
  }
  let tab = S.tabs.find((t) => t.path === p);
  if (!tab) {
    let raw;
    try {
      raw = await api.readFile(p);
    } catch (e) {
      toast(cleanError(e), 'error');
      return;
    }
    const { text, eol, bom } = normalize(raw);
    tab = { path: p, name: basename(p), saved: text, eol, bom, dirty: false, scroll: 0 };
    tab.state = makeState(tab, text);
    const idx = S.tabs.indexOf(S.active);
    S.tabs.splice(idx >= 0 ? idx + 1 : S.tabs.length, 0, tab);
  }
  if (activate) activateTab(tab);
  if (line != null && view) {
    const pos = view.state.doc.line(Math.min(line, view.state.doc.lines)).from;
    view.dispatch({ selection: { anchor: pos }, scrollIntoView: true });
  }
  renderTabs();
  persistTabs();
}

function makeState(tab, text) {
  return createState(tab.path, text, { onChange: (u) => onEditorUpdate(tab, u) });
}

function updateWindowTitle() {
  if (S.root) api.setTitle(`${S.name} — Sumi`);
  else api.setTitle(S.active ? `${S.active.name} — Sumi` : 'Sumi');
}

function activateTab(tab) {
  if (S.active && view && S.active !== tab) {
    S.active.state = view.state;
    S.active.scroll = view.scrollDOM.scrollTop;
  }
  S.active = tab;
  if (!view) {
    view = new EditorView({ state: tab.state, parent: $('#editor') });
  } else if (view.state !== tab.state) {
    view.setState(tab.state);
  }
  showEditorOrEmpty();
  requestAnimationFrame(() => {
    view.scrollDOM.scrollTop = tab.scroll || 0;
    view.focus();
  });
  $('#editor').classList.toggle('is-prose', MARKDOWN_EXT.test(tab.path));
  renderTabs();
  renderTree();
  renderOutline();
  renderStatus();
  persistTabs();
  // Opening a Markdown file always shows its PDF beside it, when there is one.
  const match = MARKDOWN_EXT.test(tab.path) ? matchingOutput(tab.path) : null;
  if (match && (!S.preview.open || match !== S.preview.path)) {
    S.preview.follow = true;
    showPreview(match);
  }
}

async function closeTab(tab, force = false) {
  if (tab.dirty && !force) {
    const choice = await confirmDiscard([tab]);
    if (!choice || choice === 'cancel') return;
    if (choice === 'save' && !(await saveTab(tab))) return;
  }
  const i = S.tabs.indexOf(tab);
  S.tabs.splice(i, 1);
  if (S.active === tab) {
    S.active = null;
    const next = S.tabs[i] || S.tabs[i - 1];
    if (next) activateTab(next);
    else showEditorOrEmpty();
  }
  renderTabs();
  renderTree();
  renderOutline();
  renderStatus();
  persistTabs();
}

function renderTabs() {
  const host = $('#tabs');
  host.replaceChildren(
    ...S.tabs.map((tab) =>
      el(
        'div',
        {
          class: `tab ${tab === S.active ? 'is-active' : ''} ${tab.dirty ? 'is-dirty' : ''}`,
          title: relative(tab.path),
          onmousedown: (e) => {
            if (e.button === 1) {
              e.preventDefault();
              closeTab(tab);
            }
          },
          onclick: () => activateTab(tab),
        },
        el('span', { class: 'tab-icon', html: fileIcon(tab.name) }),
        el('span', { class: 'tab-name' }, tab.name),
        el('button', {
          class: 'tab-close',
          title: t('Close (Ctrl+W)'),
          html: icon('x'),
          onclick: (e) => {
            e.stopPropagation();
            closeTab(tab);
          },
        })
      )
    )
  );
  host.querySelector('.is-active')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

function showEditorOrEmpty() {
  const hasTab = !!S.active;
  $('#editor').hidden = !hasTab;
  $('#empty').hidden = hasTab || !S.root;
  $('#welcome').hidden = !!S.root || hasTab;
  if (!S.root) updateWindowTitle();
}

const refreshSideViews = debounce(() => {
  renderOutline();
  renderStatus();
}, 200);
function onEditorUpdate(tab, u) {
  if (u.docChanged) {
    const dirty = u.state.doc.length !== tab.saved.length || u.state.doc.toString() !== tab.saved;
    if (dirty !== tab.dirty) {
      tab.dirty = dirty;
      renderTabs();
      renderTree();
    }
    refreshSideViews();
  } else if (u.selectionSet) {
    renderStatus();
    highlightOutline();
  }
}

async function saveTab(tab, { auto = false } = {}) {
  const live = tab === S.active && view;
  // Pipe tables are aligned on every save.
  const changes = MARKDOWN_EXT.test(tab.path) ? tableEdits((live ? view.state : tab.state).doc.toString()) : [];
  if (changes.length) {
    if (live) view.dispatch({ changes });
    else tab.state = tab.state.update({ changes }).state;
  }
  const state = live ? view.state : tab.state;
  const text = state.doc.toString();
  let out = tab.eol === '\r\n' ? text.replace(/\n/g, '\r\n') : text;
  if (tab.bom) out = '﻿' + out;
  try {
    await api.writeFile(tab.path, out);
  } catch (e) {
    toast(cleanError(e), 'error');
    return false;
  }
  tab.saved = text;
  tab.dirty = false;
  renderTabs();
  renderTree();
  if (!auto && S.settings.buildOnSave && MARKDOWN_EXT.test(tab.path)) runBuild();
  return true;
}

async function saveAll() {
  for (const t of S.tabs) if (t.dirty) await saveTab(t, { auto: true });
}

// ------------------------------------------------------------ External edits

api.onFsChanged(async (paths) => {
  // Windows paths compare case-insensitively: a file may have been opened with another spelling.
  const changed = new Set(paths.map((p) => p.toLowerCase()));
  refreshTreeSoon();
  for (const tab of S.tabs) {
    if (!changed.has(tab.path.toLowerCase())) continue;
    let raw;
    try {
      raw = await api.readFile(tab.path);
    } catch {
      continue; // deleted or mid-write; the tree refresh shows it
    }
    const { text } = normalize(raw);
    if (text === tab.saved) continue;
    const current = tab === S.active ? view.state : tab.state;
    if (tab.dirty && current.doc.toString() !== text) {
      toast(t('{name} changed on disk. Save to overwrite, or close it without saving to reload.', { name: tab.name }), 'error', 6000);
      continue;
    }
    tab.saved = text;
    tab.dirty = false;
    if (tab === S.active) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
    } else {
      tab.state = makeState(tab, text);
    }
    renderTabs();
  }
  if (S.preview.open && S.preview.path && changed.has(S.preview.path.toLowerCase())) reloadPreviewSoon();
  if ([...changed].some((p) => /build\.(ps1|sh|cmd)$|Makefile$|defaults.*\.ya?ml$|\.lua$/i.test(p))) refreshProject();
});
const refreshTreeSoon = debounce(refreshTree, 150);

// ------------------------------------------------------------------ Outline

function renderOutline() {
  const host = $('#outline');
  if (!S.active || !MARKDOWN_EXT.test(S.active.path)) {
    host.replaceChildren(el('div', { class: 'sb-empty' }, t('No headings')));
    return;
  }
  const items = outline(view.state);
  if (!items.length) {
    host.replaceChildren(el('div', { class: 'sb-empty' }, t('No headings yet. Start a line with # to add one.')));
    return;
  }
  host.replaceChildren(
    ...items.map((h) =>
      el(
        'div',
        {
          class: `ol-item ol-h${h.level}`,
          style: `--level:${h.level}`,
          'data-pos': h.pos,
          onclick: () => {
            view.dispatch({ selection: EditorSelection.cursor(h.pos), effects: EditorView.scrollIntoView(h.pos, { y: 'start', yMargin: 40 }) });
            view.focus();
          },
        },
        h.text
      )
    )
  );
  highlightOutline();
}

function highlightOutline() {
  if (S.sidebarPanel !== 'outline' || !view) return;
  const pos = view.state.selection.main.head;
  let current = null;
  for (const item of document.querySelectorAll('#outline .ol-item')) {
    item.classList.remove('is-current');
    if (Number(item.dataset.pos) <= pos) current = item;
  }
  current?.classList.add('is-current');
}

function setSidebarPanel(panel) {
  S.sidebarPanel = panel;
  for (const b of document.querySelectorAll('.sb-switch button')) b.classList.toggle('is-active', b.dataset.panel === panel);
  $('#tree').hidden = panel !== 'files';
  $('#outline').hidden = panel !== 'outline';
  $('.sb-head').hidden = panel !== 'files';
  if (panel === 'outline') renderOutline();
}

// ------------------------------------------------------------------ Status

function renderStatus() {
  const tab = S.active;
  $('#st-file').textContent = tab ? relative(tab.path) : S.root || '';
  if (!tab || !view) {
    $('#st-words').textContent = '';
    $('#st-pos').textContent = '';
    $('#st-lang').textContent = '';
  } else {
    const st = view.state;
    const head = st.selection.main.head;
    const line = st.doc.lineAt(head);
    $('#st-pos').textContent = t('Ln {line}, Col {column}', { line: line.number, column: head - line.from + 1 });
    if (MARKDOWN_EXT.test(tab.path)) {
      const text = st.doc.toString().replace(/^---\n[\s\S]*?\n(---|\.\.\.)\n/, '');
      const words = (text.match(/[\p{L}\p{N}][\p{L}\p{N}'’-]*/gu) || []).length;
      $('#st-words').textContent = t('{count} words · {minutes} min read', { count: words.toLocaleString(), minutes: Math.max(1, Math.round(words / 230)) });
      $('#st-lang').textContent = 'Pandoc Markdown';
    } else {
      $('#st-words').textContent = t('{count} lines', { count: st.doc.lines });
      $('#st-lang').textContent = tab.name.split('.').pop().toUpperCase();
    }
  }
  renderBuildStatus();
}

function renderBuildStatus() {
  const b = $('#st-build');
  if (S.building) b.innerHTML = `<span class="spinner"></span> ${t('Building…')}`;
  else if (S.lastBuild) {
    const ok = S.lastBuild.code === 0;
    b.innerHTML = `${icon(ok ? 'check' : 'alert')} ${ok ? t('Built in {seconds}s', { seconds: seconds(S.lastBuild.ms) }) : t('Build failed')}`;
    b.className = `st-item st-button ${ok ? 'is-ok' : 'is-error'}`;
  } else {
    b.innerHTML = `${icon('terminal')} ${t('Build log')}`;
    b.className = 'st-item st-button';
  }
  b.hidden = !S.root && !S.active;
  $('#btn-build').innerHTML = S.building ? `${icon('stop')}<span>${t('Stop')}</span>` : `${icon('play')}<span>${t('Build')}</span>`;
  $('#btn-build').classList.toggle('is-running', S.building);
  $('#btn-build').hidden = !S.root && !S.active;
}

// ------------------------------------------------------------ Project info

function renderProjectInfo() {
  const p = S.project;
  const host = $('#project-info');
  if (!p) return host.replaceChildren();
  const row = (label, value, cls = '') => el('div', { class: `pi-row ${cls}` }, el('span', { class: 'pi-label' }, label), el('span', { class: 'pi-value' }, value));
  const names = (list) => list.map((f) => basename(f)).join(', ');
  host.replaceChildren(...[
    p.projectFile ? row(t('project'), basename(p.projectFile)) : null,
    row('pandoc', p.pandoc ? p.pandoc.replace(/^pandoc\s*/, '') : t('not found'), p.pandoc ? '' : 'is-warn'),
    row(t('build'), p.build ? p.build.label : 'pandoc → output/*.pdf'),
    p.filters.length ? row(t('filters'), names(p.filters)) : null,
    p.templates.length ? row(t('templates'), names(p.templates)) : null
  ].filter(Boolean));
  host.onclick = () => openSettings();
  host.title = t('Click to configure the build');
}

// ------------------------------------------------------------------- Build

/** Runs the build; resolves to whether it succeeded. */
async function runBuild() {
  if (S.building) {
    api.cancelBuild();
    return false;
  }
  if (!S.root && !S.active) return false;
  await saveAll();
  S.building = true;
  $('#bp-log').textContent = '';
  $('#bp-status').textContent = t('running');
  $('#bp-status').className = 'bp-status is-running';
  renderBuildStatus();
  let result;
  try {
    result = await api.build(S.active?.path || null);
  } catch (e) {
    result = { code: -1, ms: 0 };
    appendLog(`${cleanError(e)}\n`);
  }
  S.building = false;
  S.lastBuild = result;
  const ok = result.code === 0;
  $('#bp-status').textContent = ok ? t('done in {seconds}s', { seconds: seconds(result.ms) }) : t('failed (exit {code})', { code: result.code });
  $('#bp-status').className = `bp-status ${ok ? 'is-ok' : 'is-error'}`;
  renderBuildStatus();
  if (!ok) toggleBuildPanel(true);
  else toast(t('Build finished in {seconds}s', { seconds: seconds(result.ms) }), 'success', 2200);
  await refreshTree();
  if (ok) {
    const match = S.active ? matchingOutput(S.active.path) : null;
    if (S.preview.open) {
      if (S.preview.follow && match) showPreview(match);
      else reloadPreview();
    } else if (match && !S.settings.previewDismissed) showPreview(match);
  }
  return ok;
}

/** Builds, then signs the current file's PDF with the signing service (Settings → Signing);
 *  the signed copy lands in a "signed" folder beside the output, e.g. _build/signed/policy.pdf. */
async function runSign() {
  if (S.building || S.signing || !S.active) return;
  if (!(await runBuild())) return;
  const pdf = matchingOutput(S.active.path, (f) => /[\\/]signed[\\/][^\\/]+$/i.test(f.path));
  if (!pdf) return toast(t('No PDF found for {name}.', { name: basename(S.active.path) }), 'error');
  S.signing = true;
  $('#btn-sign').disabled = true;
  try {
    const signed = await api.sign(pdf);
    toast(t('Signed: {path}', { path: relative(signed) }), 'success', 4000);
    await refreshTree();
    showPreview(signed);
  } catch (e) {
    toast(cleanError(e), 'error', 8000);
  } finally {
    S.signing = false;
    $('#btn-sign').disabled = false;
  }
}

function appendLog(text) {
  const log = $('#bp-log');
  const atBottom = log.scrollHeight - log.scrollTop - log.clientHeight < 30;
  log.textContent += text;
  if (atBottom) log.scrollTop = log.scrollHeight;
}
api.onBuildLog(appendLog);

function toggleBuildPanel(force) {
  const panel = $('#build-panel');
  panel.hidden = force === undefined ? !panel.hidden : !force;
}

// ----------------------------------------------------------------- Preview

/** Picks the output that belongs to a source file, e.g. 01-daily.md → output/daily.pdf. */
function matchingOutput(src, skip = () => false) {
  const outputs = flatFiles().filter((f) => /\.pdf$/i.test(f.name) && !skip(f));
  if (!outputs.length) return null;
  const base = basename(src).replace(/\.[^.]+$/, '').toLowerCase();
  const stripped = base.replace(/^\d+[-_. ]*/, '');
  const stem = (f) => f.name.replace(/\.pdf$/i, '').toLowerCase();
  return (
    outputs.find((f) => stem(f) === base) ||
    outputs.find((f) => stem(f) === stripped) ||
    outputs.find((f) => stem(f).includes(stripped) || stripped.includes(stem(f)))
  )?.path || null;
}

function renderPreviewSelect() {
  const select = $('#pv-select');
  const outputs = flatFiles().filter((f) => /\.pdf$/i.test(f.name) || IMAGE_EXT.test(f.name));
  outputs.sort((a, b) => (/\.pdf$/i.test(b.name) - /\.pdf$/i.test(a.name)) || a.path.localeCompare(b.path));
  select.replaceChildren(
    ...(outputs.length ? [] : [el('option', { value: '' }, t('No PDFs yet. Build first'))]),
    ...outputs.map((f) => el('option', { value: f.path, selected: f.path === S.preview.path }, relative(f.path)))
  );
}

function showPreview(p, { manual = false } = {}) {
  S.preview.open = true;
  if (manual) S.preview.follow = S.active ? matchingOutput(S.active.path) === p : true;
  if (p) S.preview.path = p;
  else if (!S.preview.path && S.active) S.preview.path = matchingOutput(S.active.path);
  applyLayout();
  renderPreviewSelect();
  reloadPreview();
  renderTree();
}

function reloadPreview() {
  const body = $('#pv-body');
  const p = S.preview.path;
  if (!p) {
    body.replaceChildren(
      el(
        'div',
        { class: 'pv-empty' },
        el('div', { class: 'pv-empty-icon', html: icon('filePdf') }),
        el('p', {}, t('No output for this file yet.')),
        el('button', { class: 'btn btn-primary', onclick: runBuild }, t('Build now'))
      )
    );
    return;
  }
  const url = `${api.fileSrc(p)}?v=${Date.now()}`;
  if (IMAGE_EXT.test(p)) {
    body.replaceChildren(el('div', { class: 'pv-image' }, el('img', { src: url, alt: basename(p) })));
  } else {
    body.replaceChildren(el('iframe', { src: `${url}#navpanes=0&view=FitH`, title: basename(p) }));
  }
}
const reloadPreviewSoon = debounce(reloadPreview, 600);

function togglePreview() {
  if (S.preview.open) {
    S.preview.open = false;
    updateSettings({ previewDismissed: true });
    applyLayout();
    renderTree();
  } else {
    S.preview.follow = true;
    if (S.settings.previewDismissed) updateSettings({ previewDismissed: false });
    if (S.active) S.preview.path = matchingOutput(S.active.path) || S.preview.path;
    showPreview(S.preview.path);
  }
}

// ---------------------------------------------------------------- Quick open

function quickOpen() {
  if (!S.root) return;
  const files = flatFiles().filter((f) => isEditable(f.path) || /\.pdf$/i.test(f.name));
  const input = el('input', { class: 'input qo-input', placeholder: t('Go to file…'), spellcheck: 'false' });
  const list = el('div', { class: 'qo-list' });
  let selected = 0;
  let matches = [];
  const score = (q, s) => {
    let i = 0, sc = 0, last = -1;
    s = s.toLowerCase();
    for (const ch of q) {
      const j = s.indexOf(ch, i);
      if (j < 0) return -1;
      sc += j === last + 1 ? 3 : 1;
      last = j;
      i = j + 1;
    }
    return sc - s.length / 100;
  };
  const render = () => {
    const q = input.value.toLowerCase().replace(/\s+/g, '');
    matches = files
      .map((f) => ({ f, s: q ? score(q, relative(f.path)) : 0 }))
      .filter((m) => m.s >= 0)
      .sort((a, b) => b.s - a.s)
      .slice(0, 50);
    selected = Math.min(selected, Math.max(0, matches.length - 1));
    list.replaceChildren(
      ...matches.map((m, i) =>
        el(
          'div',
          { class: `qo-item ${i === selected ? 'is-selected' : ''}`, onmousedown: (e) => { e.preventDefault(); pick(i); } },
          el('span', { class: 'qo-icon', html: fileIcon(m.f.name) }),
          el('span', { class: 'qo-name' }, m.f.name),
          el('span', { class: 'qo-path' }, relative(dirname(m.f.path)) === relative(S.root) ? '' : relative(dirname(m.f.path)))
        )
      )
    );
    list.querySelector('.is-selected')?.scrollIntoView({ block: 'nearest' });
  };
  const pick = (i) => {
    const m = matches[i];
    input.closest('.modal')._close(null);
    if (m) openFile(m.f.path);
  };
  input.addEventListener('input', () => { selected = 0; render(); });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown') { selected = Math.min(matches.length - 1, selected + 1); render(); e.preventDefault(); }
    if (e.key === 'ArrowUp') { selected = Math.max(0, selected - 1); render(); e.preventDefault(); }
    if (e.key === 'Enter') pick(selected);
  });
  modal({ body: el('div', { class: 'qo' }, input, list), wide: true });
  render();
  requestAnimationFrame(() => input.focus());
}

// ---------------------------------------------------------------- Settings

function openSettings() {
  const s = S.settings;
  const seg = (name, options, value, onChange) =>
    el(
      'div',
      { class: 'segmented' },
      options.map(([v, label]) =>
        el('button', {
          class: v === value ? 'is-active' : '',
          onclick: (e) => {
            for (const b of e.currentTarget.parentNode.children) b.classList.remove('is-active');
            e.currentTarget.classList.add('is-active');
            onChange(v);
          },
        }, label)
      )
    );
  const toggle = (key, label, hint) =>
    el(
      'label',
      { class: 'switch-row' },
      el('span', {}, el('span', { class: 'sr-label' }, label), hint ? el('span', { class: 'sr-hint' }, hint) : null),
      el('input', { type: 'checkbox', class: 'switch', checked: !!s[key], onchange: (e) => updateSettings({ [key]: e.target.checked }) })
    );
  const range = (key, label, min, max, step, unit) => {
    const out = el('span', { class: 'range-value' }, `${s[key]}${unit}`);
    return el(
      'div',
      { class: 'field' },
      el('label', {}, label, out),
      el('input', {
        type: 'range', min, max, step, value: s[key], class: 'range',
        oninput: (e) => {
          out.textContent = `${e.target.value}${unit}`;
          S.settings[key] = Number(e.target.value);
          applyTheme();
        },
        onchange: (e) => updateSettings({ [key]: Number(e.target.value) }),
      })
    );
  };

  const custom = S.project?.build?.kind === 'custom' ? S.project.build.command : '';
  const detected = S.project?.build && S.project.build.kind !== 'custom' ? S.project.build.label : 'pandoc {file} -o output/{name}.pdf';
  const cmdInput = el('input', { class: 'input mono', value: custom, placeholder: t('Detected: {build}', { build: detected }), spellcheck: 'false' });
  const signUrl = el('input', { class: 'input mono', value: s.signUrl || '', placeholder: 'https://sign.example.com', spellcheck: 'false' });
  const signToken = el('input', { class: 'input mono', type: 'password', value: s.signToken || '', autocomplete: 'off' });

  const body = el(
    'div',
    { class: 'settings' },
    el('h3', {}, t('Appearance')),
    el('div', { class: 'field' }, el('label', {}, t('Theme')), seg('theme', [['system', t('System')], ['light', t('Light')], ['dark', t('Dark')]], s.theme, (v) => updateSettings({ theme: v }))),
    range('fontSize', t('Font size'), 13, 24, 1, 'px'),
    range('editorWidth', t('Text width'), 560, 1200, 20, 'px'),
    el('h3', {}, t('Editing')),
    toggle('spellcheck', t('Spell check'), t('English and German')),
    el('h3', {}, 'Pandoc'),
    toggle('buildOnSave', t('Build on save'), t('Run the build every time you press Ctrl+S')),
    S.root
      ? el(
          'div',
          { class: 'field' },
          el('label', {}, t('Build command for {name}', { name: S.name })),
          cmdInput,
          el('p', { class: 'hint' }, t('Leave empty to use the detected build. Placeholders: {file} current file, {name} its name without extension, {root} project folder.')),
          el('p', { class: 'hint' }, S.project?.projectFile ? t('Saved in {name}.', { name: basename(S.project.projectFile) }) : t('Saved in Sumi\'s settings on this machine. Create a project (New Project…) to keep it with the folder.'))
        )
      : null,
    el('h3', {}, t('Signing')),
    el('div', { class: 'field' }, el('label', {}, t('Signing service')), signUrl),
    el(
      'div',
      { class: 'field' },
      el('label', {}, t('Signing token')),
      signToken,
      el('p', { class: 'hint' }, t('The Sign button builds the file and signs its PDF here; the signed copy goes into a "signed" folder beside the output. Saved in Sumi\'s settings on this machine only.'))
    )
  );
  modal({
    title: t('Settings'),
    body,
    actions: [{ label: t('Done'), primary: true, id: 'done' }],
    onClose: async () => {
      const sign = { signUrl: signUrl.value.trim(), signToken: signToken.value.trim() };
      if (sign.signUrl !== (s.signUrl || '') || sign.signToken !== (s.signToken || '')) await updateSettings(sign);
      if (S.root && cmdInput.value.trim() !== custom) {
        S.project = await api.setBuildCommand(S.root, cmdInput.value.trim());
        S.settings = await api.getSettings();
        renderProjectInfo();
      }
    },
  });
}

// ----------------------------------------------------------------- Welcome

function renderWelcome() {
  const recent = (S.settings.recent || []).slice(0, 8);
  $('#welcome').replaceChildren(
    el(
      'div',
      { class: 'welcome-inner' },
      el('img', { class: 'logo', src: 'icon.png', alt: '' }),
      el('h1', {}, 'Sumi'),
      el('p', { class: 'muted' }, t('Write Markdown. Build with pandoc.')),
      el('div', { class: 'welcome-actions' },
        el('button', { class: 'btn btn-primary btn-lg', onclick: pickProject, html: `${icon('folderOpen')}<span>${t('Open Project…')}</span>` }),
        el('button', { class: 'btn btn-lg', onclick: newProject, html: `${icon('folderPlus')}<span>${t('New Project…')}</span>` })
      ),
      el('div', { class: 'welcome-links' },
        el('button', { class: 'link-btn', onclick: pickFolder }, t('Open Folder…')),
        el('kbd', {}, `${KEYS.Ctrl} O`),
        el('span', { class: 'dot' }, '·'),
        el('button', { class: 'link-btn', onclick: pickMarkdown }, t('Open Markdown File…'))
      ),
      recent.length
        ? el(
            'div',
            { class: 'recent' },
            el('h3', {}, t('Recent')),
            recent.map((r) =>
              el(
                'button',
                { class: 'recent-item', onclick: () => openPath(r) },
                el('span', { class: 'recent-icon', html: icon('folder') }),
                el('span', { class: 'recent-name' }, basename(r)),
                el('span', { class: 'recent-path' }, dirname(r))
              )
            )
          )
        : null
    )
  );
  $('#empty').replaceChildren(
    el(
      'div',
      { class: 'empty-inner' },
      el('img', { class: 'logo sm', src: 'icon.png', alt: '' }),
      el('p', {}, t('Pick a file from the sidebar.')),
      el(
        'dl',
        { class: 'shortcuts' },
        [
          ['Ctrl P', t('Go to file')],
          ['Ctrl N', t('New file')],
          ['Ctrl Shift B', t('Build')],
          ['Ctrl Shift V', t('PDF preview')],
          ['Ctrl Shift L', 'Claude'],
          ['Ctrl F', t('Find & replace')],
          ['Ctrl B / I / E / K', t('Bold, italic, code, link')],
          ['Ctrl 1…6', t('Heading level')],
          ['Ctrl L', t('Toggle task checkbox')],
        ].map(([k, v]) => [el('dt', {}, ...k.split(' ').flatMap((x, i) => (i ? [' ', el('kbd', {}, KEYS[x] ?? x)] : [el('kbd', {}, KEYS[x] ?? x)]))), el('dd', {}, v)])
      )
    )
  );
}

async function pickFolder() {
  const dir = await api.pickFolder();
  if (dir) openPath(dir);
}

async function pickProject() {
  const file = await api.pickProject();
  if (file) openPath(file);
}

async function newProject() {
  try {
    const file = await api.newProject();
    if (file) {
      await openPath(file);
      toast(t('Created {name}', { name: basename(file) }), 'success', 2200);
    }
  } catch (e) {
    toast(cleanError(e), 'error');
  }
}

async function pickMarkdown() {
  for (const p of await api.pickMarkdown()) await openLooseFile(p);
}

function projectMenu(e) {
  const r = e.currentTarget.getBoundingClientRect();
  contextMenu(r.left, r.bottom + 4, [
    { id: 'openProject', label: t('Open Project…') },
    { id: 'newProject', label: t('New Project…') },
    '-',
    { id: 'openFolder', label: t('Open Folder…'), keys: `${KEYS.Ctrl} O` },
    { id: 'openFile', label: t('Open Markdown File…') },
  ]).then((id) => {
    if (id === 'openProject') pickProject();
    if (id === 'newProject') newProject();
    if (id === 'openFolder') pickFolder();
    if (id === 'openFile') pickMarkdown();
  });
}

// ----------------------------------------------------------------- Wiring

function wire() {
  $('#btn-sidebar').innerHTML = icon('sidebar');
  $('#btn-menu').innerHTML = icon('folderOpen');
  $('#btn-menu').onclick = projectMenu;
  $('#win-min').onclick = () => api.minimize();
  $('#win-max').onclick = () => api.toggleMaximize();
  $('#win-close').onclick = () => api.closeWindow();
  const syncMaximized = async () => document.body.classList.toggle('is-maximized', await api.isMaximized());
  api.onResized(syncMaximized);
  syncMaximized();
  $('#btn-preview').innerHTML = icon('preview');
  $('#btn-claude').innerHTML = icon('sparkles');
  $('#btn-sign').innerHTML = icon('signature');
  $('.cl-title').innerHTML = `${icon('sparkles')}<span>Claude</span>`;
  $('#cl-restart').innerHTML = icon('refresh');
  $('#cl-close').innerHTML = icon('x');
  $('#btn-settings').innerHTML = icon('settings');
  $('#btn-new-file').innerHTML = icon('plus');
  $('#btn-new-folder').innerHTML = icon('folderPlus');
  $('#btn-refresh').innerHTML = icon('refresh');
  $('#pv-refresh').innerHTML = icon('refresh');
  $('#pv-external').innerHTML = icon('external');
  $('#pv-close').innerHTML = icon('x');
  $('#bp-close').innerHTML = icon('x');
  $('.bp-title').innerHTML = `${icon('terminal')}<span>${t('Build output')}</span>`;
  $('[data-panel="files"]').innerHTML = `${icon('files')}<span>${t('Files')}</span>`;
  $('[data-panel="outline"]').innerHTML = `${icon('list')}<span>${t('Outline')}</span>`;

  $('#btn-sidebar').onclick = () => updateSettings({ sidebarHidden: !S.settings.sidebarHidden });
  $('#btn-preview').onclick = togglePreview;
  $('#btn-claude').onclick = toggleClaude;
  $('#btn-sign').onclick = runSign;
  $('#cl-close').onclick = toggleClaude;
  $('#cl-restart').onclick = () => S.root && claude.start();
  $('#btn-theme').onclick = () => updateSettings({ theme: resolvedTheme() === 'dark' ? 'light' : 'dark' });
  $('#btn-settings').onclick = openSettings;
  $('#btn-build').onclick = runBuild;
  $('#btn-new-file').onclick = () => S.root && newEntry(S.active ? dirname(S.active.path) : S.root, false);
  $('#btn-new-folder').onclick = () => S.root && newEntry(S.root, true);
  $('#btn-refresh').onclick = () => { refreshTree(); refreshProject(); };
  $('#st-build').onclick = () => toggleBuildPanel();
  $('#bp-close').onclick = () => toggleBuildPanel(false);
  $('#pv-close').onclick = togglePreview;
  $('#pv-refresh').onclick = reloadPreview;
  $('#pv-external').onclick = () => S.preview.path && api.openExternal(S.preview.path);
  $('#pv-select').onchange = (e) => e.target.value && showPreview(e.target.value, { manual: true });
  for (const b of document.querySelectorAll('.sb-switch button')) b.onclick = () => setSidebarPanel(b.dataset.panel);

  window.addEventListener(
    'keydown',
    (e) => {
      const mod = e.ctrlKey || e.metaKey;
      if (e.key === 'F11') {
        e.preventDefault();
        api.toggleFullscreen();
        return;
      }
      if (!mod && e.key !== 'F5') return;
      if (document.querySelector('.modal-overlay') && !(mod && e.key.toLowerCase() === 's')) return;
      const k = e.key.toLowerCase();
      const run = (fn) => {
        e.preventDefault();
        e.stopPropagation();
        fn();
      };
      if (k === 'l' && e.shiftKey) return run(toggleClaude);
      // Keys typed into Claude belong to Claude (Ctrl+C, Ctrl+O, …).
      if (e.target.closest?.('#claude')) return;
      if (k === 's' && !e.shiftKey) return run(() => S.active && saveTab(S.active));
      if (k === 's' && e.shiftKey) return run(saveAll);
      if (k === 'o' && !e.shiftKey) return run(pickFolder);
      if (k === 'p' && !e.shiftKey) return run(quickOpen);
      if (k === 'n' && !e.shiftKey) return run(() => S.root && newEntry(S.active ? dirname(S.active.path) : S.root, false));
      if (k === 'w') return run(() => S.active && closeTab(S.active));
      if (k === 'tab') {
        return run(() => {
          if (S.tabs.length < 2) return;
          const i = S.tabs.indexOf(S.active);
          activateTab(S.tabs[(i + (e.shiftKey ? -1 : 1) + S.tabs.length) % S.tabs.length]);
        });
      }
      if ((k === 'b' && e.shiftKey) || e.key === 'F5') return run(runBuild);
      if (k === 'v' && e.shiftKey) return run(togglePreview);
      if (k === 'j') return run(() => toggleBuildPanel());
      if (k === '\\') return run(() => updateSettings({ sidebarHidden: !S.settings.sidebarHidden }));
      if (k === ',') return run(openSettings);
      if (k === 'o' && e.shiftKey) {
        return run(() => {
          if (S.settings.sidebarHidden) updateSettings({ sidebarHidden: false });
          setSidebarPanel(S.sidebarPanel === 'outline' ? 'files' : 'outline');
        });
      }
      if (k === 'h' && view && S.active) return run(() => openSearchPanel(view));
    },
    true
  );

  window.addEventListener('writer:open-link', (e) => {
    const href = e.detail;
    if (/^(https?|mailto):/i.test(href)) return api.openUrl(href).catch((err) => toast(cleanError(err), 'error'));
    if (!S.active) return;
    const [file] = href.split('#');
    if (!file) return;
    const target = dirname(S.active.path) + sep(S.active.path) + decodeURI(file).replace(/\//g, sep(S.active.path));
    openFile(target);
  });

  // Drop a folder, a project file or Markdown files onto the window to open them.
  api.onDragDrop(async (p) => {
    document.body.classList.toggle('is-dropping', p.type === 'enter' || p.type === 'over');
    if (p.type !== 'drop') return;
    for (const path of p.paths || []) await openPath(path);
  });
  api.onOpenPaths(async (paths) => {
    for (const p of paths) await openPath(p);
  });

  // Only text gets the browser's menu (spelling suggestions, cut, copy, paste).
  document.addEventListener('contextmenu', (e) => {
    if (!e.target.closest?.('input, textarea, [contenteditable="true"]') && !String(window.getSelection())) e.preventDefault();
  });

  api.onCloseRequest(async (e) => {
    e.preventDefault();
    if (S.root) {
      localStorage.setItem(`tabs:${S.root}`, JSON.stringify({ files: S.tabs.map((t) => t.path), active: S.active?.path || null }));
      await api.saveSession(S.tabs.map((t) => t.path), S.active?.path || null).catch(() => {});
    }
    if (!(await settleDirtyTabs())) return;
    await api.destroyWindow();
  });
}

async function init() {
  translatePage();
  S.settings = await api.getSettings();
  applyTheme();
  wire();
  renderWelcome();
  applyLayout();
  renderStatus();
  showEditorOrEmpty();
  document.body.classList.add('is-ready');
  requestAnimationFrame(() => api.show());
  for (const p of await api.initialPaths()) await openPath(p);
}

init();

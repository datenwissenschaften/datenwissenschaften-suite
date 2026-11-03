import pdfjsLib from './pdfjs-global.js';
import {
  EventBus, FindState, LinkTarget, PDFFindController, PDFLinkService, PDFScriptingManager, PDFViewer,
} from 'pdfjs-dist/web/pdf_viewer.mjs';

const api = window.reader;
const $ = (id) => document.getElementById(id);
const ASSETS = new URL('./pdfjs/', location.href).href;
const THEMES = {
  light: { color: '#fbfaf8', symbolColor: '#3f3f46' },
  dark: { color: '#18181a', symbolColor: '#d4d4d8' },
};

// ---------------------------------------------------------------- viewer

const container = $('viewerContainer');
const eventBus = new EventBus();
const linkService = new PDFLinkService({ eventBus, externalLinkTarget: LinkTarget.BLANK, externalLinkRel: 'noopener noreferrer' });
const findController = new PDFFindController({ eventBus, linkService });
// Runs the form's own JavaScript (calculated totals, date and number formats) in pdf.js's sandbox.
const scriptingManager = new PDFScriptingManager({
  eventBus,
  sandboxBundleSrc: `${ASSETS}pdf.sandbox.min.mjs`,
  wasmUrl: `${ASSETS}wasm/`,
});
const viewer = new PDFViewer({
  container,
  eventBus,
  linkService,
  findController,
  scriptingManager,
  removePageBorders: true,
  imageResourcesPath: './pdfjs/images/',
});
linkService.setViewer(viewer);
scriptingManager.setViewer(viewer);

const state = { file: null, doc: null, task: null, dirty: false };

const basename = (f) => f.split(/[\\/]/).pop();
const dirname = (f) => f.slice(0, Math.max(f.lastIndexOf('\\'), f.lastIndexOf('/')));

function updateTitle() {
  const name = state.file ? basename(state.file) : '';
  $('title-text').textContent = name;
  $('dirty-dot').hidden = !state.dirty;
  document.title = name ? `${name} — Reader` : 'Reader'; // also names the print job
  api.setTitle(name ? `${state.dirty ? '• ' : ''}${name} — Reader` : 'Reader');
  document.body.classList.toggle('has-doc', !!state.doc);
}

function setDirty(dirty) {
  if (state.dirty === dirty) return;
  state.dirty = dirty;
  api.setDirty(dirty);
  updateTitle();
}

let loadingTimer;
function showLoading(on) {
  clearTimeout(loadingTimer);
  if (on) loadingTimer = setTimeout(() => { $('loading').hidden = false; }, 150);
  else $('loading').hidden = true;
}

let toastTimer;
function toast(text, error = false) {
  const el = $('toast');
  el.textContent = text;
  el.classList.toggle('error', error);
  el.hidden = false;
  requestAnimationFrame(() => el.classList.add('show'));
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    el.classList.remove('show');
    setTimeout(() => { el.hidden = true; }, 200);
  }, error ? 5000 : 1800);
}

async function closeDocument() {
  if (!state.task) return;
  const task = state.task;
  state.task = null;
  state.doc = null;
  viewer.setDocument(null);
  linkService.setDocument(null);
  await scriptingManager.setDocument(null);
  await task.destroy();
}

function askPassword(incorrect) {
  const dlg = $('password-dialog');
  const input = $('password-input');
  $('password-reason').textContent = incorrect ? 'That password is not correct. Try again.' : 'This document is protected.';
  input.value = '';
  dlg.returnValue = '';
  showLoading(false);
  dlg.showModal();
  input.focus();
  return new Promise((resolve) => {
    dlg.addEventListener('close', () => resolve(dlg.returnValue === 'ok' ? input.value : null), { once: true });
  });
}

async function openFile(file) {
  if (state.dirty && state.file !== file) return api.openPath(file); // never drop unsaved changes
  showLoading(true);
  let cancelled = false;
  try {
    const data = await api.readFile(file);
    await closeDocument();
    const task = pdfjsLib.getDocument({
      data,
      cMapUrl: `${ASSETS}cmaps/`,
      cMapPacked: true,
      standardFontDataUrl: `${ASSETS}standard_fonts/`,
      wasmUrl: `${ASSETS}wasm/`,
      iccUrl: `${ASSETS}iccs/`,
      enableXfa: true,
      isEvalSupported: false,
    });
    state.task = task;
    task.onPassword = async (update, reason) => {
      const pw = await askPassword(reason === pdfjsLib.PasswordResponses.INCORRECT_PASSWORD);
      if (pw === null) { cancelled = true; task.destroy(); } else { showLoading(true); update(pw); }
    };
    const doc = await task.promise;
    state.doc = doc;
    state.file = file;
    state.dirty = false;
    api.setDirty(false);
    doc.annotationStorage.onSetModified = () => setDirty(true);
    doc.annotationStorage.onResetModified = () => setDirty(false);
    viewer.setDocument(doc);
    linkService.setDocument(doc, null);
    scriptingManager.setDocument(doc);
    $('page-count').textContent = `/ ${doc.numPages}`;
    $('page-input').value = '1';
    loadOutline(doc);
    updateTitle();
    container.focus();
  } catch (err) {
    if (!cancelled) toast(`Couldn't open ${basename(file)}: ${err.message}`, true);
    if (!state.doc) { state.file = null; updateTitle(); loadRecent(); }
  } finally {
    showLoading(false);
  }
}

eventBus.on('pagesinit', () => { viewer.currentScaleValue = localStorage.getItem('zoom') || 'auto'; });
// Fit-to-width/page zooms follow the window size (it can start minimized or get re-tiled).
let lastWidth = 0;
new ResizeObserver(() => {
  const w = container.clientWidth;
  if (!state.doc || !w || w === lastWidth) return;
  lastWidth = w;
  const preset = viewer.currentScaleValue;
  if (['auto', 'page-width', 'page-fit'].includes(preset)) viewer.currentScaleValue = preset;
}).observe(container);
eventBus.on('pagechanging', ({ pageNumber }) => {
  if (document.activeElement !== $('page-input')) $('page-input').value = pageNumber;
});
eventBus.on('scalechanging', ({ scale, presetValue }) => {
  $('btn-zoom').textContent = `${Math.round(scale * 100)}%`;
  $('btn-zoom').classList.toggle('preset', !!presetValue);
});

// ---------------------------------------------------------------- save / print

async function save(as = false) {
  const { doc } = state;
  if (!doc) return false;
  let target = state.file;
  if (as) {
    target = await api.saveDialog(state.file);
    if (!target) return false;
  } else if (!state.dirty) {
    toast('No changes to save');
    return true;
  }
  try {
    const data = await doc.saveDocument();
    await api.saveFile(target, data);
    state.file = target;
    doc.annotationStorage.resetModified();
    setDirty(false);
    updateTitle();
    toast(`Saved ${basename(target)}`);
    return true;
  } catch (err) {
    toast(`Couldn't save: ${err.message}`, true);
    return false;
  }
}

// Our own print dialog: a preview of the pages with the filled-in values, printer, copies and
// page selection, then a silent print to the chosen printer (Electron has no print preview).
const printUi = { pages: [], urls: [], token: 0, printing: false };

function parseRange(text, max) {
  const pages = new Set();
  for (const part of text.split(',').map((s) => s.trim()).filter(Boolean)) {
    const m = part.match(/^(\d+)\s*(?:-\s*(\d+))?$/);
    if (!m) return null;
    let a = Number(m[1]);
    let b = m[2] ? Number(m[2]) : a;
    if (a > b) [a, b] = [b, a];
    if (a < 1 || b > max) return null;
    for (let i = a; i <= b; i++) pages.add(i);
  }
  return pages.size ? pages : null;
}

function selectedPages() {
  const n = state.doc.numPages;
  const mode = $('print-pages').value;
  if (mode === 'current') return new Set([viewer.currentPageNumber]);
  if (mode === 'range') return parseRange($('print-range').value, n);
  return new Set(Array.from({ length: n }, (_, i) => i + 1));
}

function printCopies() {
  return Math.min(99, Math.max(1, parseInt($('print-copies').value, 10) || 1));
}

function updatePrintSelection() {
  const mode = $('print-pages').value;
  $('print-range').hidden = mode !== 'range';
  const sel = selectedPages();
  $('print-range').classList.toggle('invalid', mode === 'range' && !sel && $('print-range').value.trim() !== '');
  for (const p of printUi.pages) p.el.classList.toggle('excluded', !sel?.has(p.n));
  const count = sel ? sel.size : 0;
  const copies = printCopies();
  $('print-summary').textContent = count
    ? `${count} ${count === 1 ? 'page' : 'pages'}${copies > 1 ? ` × ${copies} copies` : ''}`
    : 'No pages selected';
  $('print-go').disabled = !count || !$('print-printer').value;
}

async function renderPrintPages(token) {
  const { doc } = state;
  const storage = doc.annotationStorage.print;
  for (const entry of printUi.pages) {
    if (token !== printUi.token) return;
    const page = await doc.getPage(entry.n);
    const viewport = page.getViewport({ scale: 200 / 72 });
    const canvas = document.createElement('canvas');
    canvas.width = Math.floor(viewport.width);
    canvas.height = Math.floor(viewport.height);
    await page.render({
      canvas,
      viewport,
      intent: 'print',
      annotationMode: pdfjsLib.AnnotationMode.ENABLE_STORAGE,
      printAnnotationStorage: storage,
    }).promise;
    const blob = await new Promise((r) => canvas.toBlob(r));
    page.cleanup();
    if (token !== printUi.token) return;
    entry.url = URL.createObjectURL(blob);
    printUi.urls.push(entry.url);
    entry.size = page.getViewport({ scale: 1 });
    entry.img.src = entry.url;
    entry.el.classList.remove('loading');
    entry.resolve();
  }
}

function releasePrint() {
  printUi.token++;
  printUi.urls.forEach((u) => URL.revokeObjectURL(u));
  printUi.urls = [];
  printUi.pages = [];
  $('print-preview').replaceChildren();
  $('print-root').replaceChildren();
}

async function openPrint() {
  const { doc } = state;
  const dlg = $('print-dialog');
  if (!doc || dlg.open || printUi.printing) return;
  if (doc.isPureXfa) {
    toast('Printing this kind of form (XFA) is not supported, use Adobe Reader.', true);
    return;
  }
  releasePrint();
  const token = printUi.token;
  const first = (await doc.getPage(1)).getViewport({ scale: 1 });
  const preview = $('print-preview');
  preview.style.setProperty('--ratio', `${first.width} / ${first.height}`);
  for (let n = 1; n <= doc.numPages; n++) {
    const el = document.createElement('figure');
    el.className = 'sheet loading';
    const img = new Image();
    img.alt = '';
    const cap = document.createElement('figcaption');
    cap.textContent = n;
    el.append(img, cap);
    preview.append(el);
    const entry = { n, el, img, url: null };
    entry.ready = new Promise((r) => { entry.resolve = r; });
    printUi.pages.push(entry);
  }

  const printers = await api.printers();
  const select = $('print-printer');
  select.replaceChildren(...printers.map((p) => new Option(p.displayName || p.name, p.name)));
  const last = localStorage.getItem('printer');
  select.value = (printers.find((p) => p.name === last) || printers.find((p) => p.isDefault) || printers[0])?.name || '';
  $('print-copies').value = '1';
  $('print-pages').value = 'all';
  $('print-range').value = '';
  $('print-go').textContent = 'Print';
  updatePrintSelection();
  dlg.showModal();
  $('print-go').focus();
  renderPrintPages(token).catch((err) => toast(`Couldn't prepare the pages: ${err.message}`, true));
}

async function doPrint(systemDialog = false) {
  const sel = selectedPages();
  if (!sel || printUi.printing) return;
  const chosen = printUi.pages.filter((p) => sel.has(p.n));
  printUi.printing = true;
  $('print-go').textContent = 'Preparing…';
  $('print-go').disabled = true;
  try {
    await Promise.all(chosen.map((p) => p.ready));
    const root = $('print-root');
    root.replaceChildren();
    const pageStyle = document.createElement('style');
    pageStyle.textContent = `@page { size: ${chosen[0].size.width}pt ${chosen[0].size.height}pt; margin: 0 }`;
    root.append(pageStyle);
    for (const p of chosen) {
      const img = new Image();
      img.src = p.url;
      await img.decode();
      const sheet = document.createElement('div');
      sheet.className = 'print-page';
      sheet.append(img);
      root.append(sheet);
    }
    const deviceName = $('print-printer').value;
    const printerLabel = $('print-printer').selectedOptions[0]?.textContent || deviceName;
    localStorage.setItem('printer', deviceName);
    $('print-dialog').close();
    const { ok, reason } = await api.print(systemDialog ? {} : { silent: true, deviceName, copies: printCopies() });
    if (ok && !systemDialog) toast(`Sent to ${printerLabel}`);
    else if (!ok && reason && !/cancel/i.test(reason)) toast(`Printing failed: ${reason}`, true);
  } catch (err) {
    toast(`Printing failed: ${err.message}`, true);
  } finally {
    printUi.printing = false;
    if (!$('print-dialog').open) releasePrint();
  }
}

$('print-dialog').addEventListener('close', () => { if (!printUi.printing) releasePrint(); });
$('print-cancel').addEventListener('click', () => $('print-dialog').close());
$('print-go').addEventListener('click', () => doPrint(false));
$('print-system').addEventListener('click', () => doPrint(true));
for (const id of ['print-pages', 'print-range', 'print-copies', 'print-printer']) {
  $(id).addEventListener('input', updatePrintSelection);
}
$('print-pages').addEventListener('change', () => {
  updatePrintSelection();
  if ($('print-pages').value === 'range') $('print-range').focus();
});
$('print-dialog').addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && !$('print-go').disabled && !['BUTTON', 'SELECT'].includes(e.target.tagName)) {
    e.preventDefault();
    doPrint(false);
  }
});

api.onSaveAndClose(async () => { if (await save()) api.closeWindow(); });

// ---------------------------------------------------------------- outline

async function loadOutline(doc) {
  const tree = $('outline-tree');
  tree.replaceChildren();
  const outline = await doc.getOutline().catch(() => null);
  if (doc !== state.doc) return;
  const has = !!outline?.length;
  $('btn-outline').hidden = !has;
  if (!has) { $('outline').hidden = true; return; }
  const build = (items) => {
    const ul = document.createElement('ul');
    for (const item of items) {
      const li = document.createElement('li');
      const btn = document.createElement('button');
      btn.textContent = item.title || '(untitled)';
      btn.title = item.title || '';
      if (item.bold) btn.style.fontWeight = '600';
      if (item.italic) btn.style.fontStyle = 'italic';
      btn.addEventListener('click', () => {
        if (item.dest) linkService.goToDestination(item.dest);
        else if (item.url) window.open(item.url, '_blank');
      });
      li.append(btn);
      if (item.items?.length) li.append(build(item.items));
      ul.append(li);
    }
    return ul;
  };
  tree.append(build(outline));
  $('outline').hidden = localStorage.getItem('outline') !== 'open';
}

function toggleOutline() {
  if ($('btn-outline').hidden) return;
  const open = $('outline').hidden;
  $('outline').hidden = !open;
  localStorage.setItem('outline', open ? 'open' : 'closed');
}

// ---------------------------------------------------------------- find

function find(type = '', findPrevious = false) {
  eventBus.dispatch('find', {
    source: null,
    type,
    query: $('find-input').value,
    caseSensitive: false,
    entireWord: false,
    highlightAll: true,
    findPrevious,
    matchDiacritics: false,
  });
}

function openFind() {
  if (!state.doc) return;
  $('findbar').hidden = false;
  $('find-input').select();
  $('find-input').focus();
  if ($('find-input').value) find();
}

function closeFind() {
  if ($('findbar').hidden) return;
  $('findbar').hidden = true;
  eventBus.dispatch('findbarclose', { source: null });
  container.focus();
}

eventBus.on('updatefindmatchescount', ({ matchesCount: { current, total } }) => {
  $('find-count').textContent = total ? `${current} of ${total}` : '';
});
eventBus.on('updatefindcontrolstate', ({ state: s, matchesCount }) => {
  const none = s === FindState.NOT_FOUND && $('find-input').value;
  $('findbar').classList.toggle('notfound', !!none);
  if (none) $('find-count').textContent = 'No results';
  else if (matchesCount?.total) $('find-count').textContent = `${matchesCount.current} of ${matchesCount.total}`;
});
$('find-input').addEventListener('input', () => find());
$('find-input').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') { e.preventDefault(); find('again', e.shiftKey); }
  if (e.key === 'Escape') { e.preventDefault(); closeFind(); }
});
$('find-prev').addEventListener('click', () => find('again', true));
$('find-next').addEventListener('click', () => find('again', false));
$('find-close').addEventListener('click', closeFind);

// ---------------------------------------------------------------- zoom and pages

function setZoom(value) {
  viewer.currentScaleValue = value;
  localStorage.setItem('zoom', value);
}

function zoomBy(steps) {
  if (!state.doc) return;
  if (steps > 0) viewer.increaseScale(); else viewer.decreaseScale();
  localStorage.setItem('zoom', String(viewer.currentScale));
}

container.addEventListener('wheel', (e) => {
  if (!e.ctrlKey || !state.doc) return;
  e.preventDefault();
  const factor = Math.min(1.25, Math.max(0.8, Math.exp(-e.deltaY * 0.002)));
  viewer.updateScale({ drawingDelay: 300, scaleFactor: factor, origin: [e.clientX, e.clientY] });
  localStorage.setItem('zoom', String(viewer.currentScale));
}, { passive: false });

$('btn-zoom-in').addEventListener('click', () => zoomBy(1));
$('btn-zoom-out').addEventListener('click', () => zoomBy(-1));
// The percentage button switches between "fit page" and "fit width".
$('btn-zoom').addEventListener('click', () => setZoom(viewer.currentScaleValue === 'page-width' ? 'auto' : 'page-width'));

const pageInput = $('page-input');
pageInput.addEventListener('focus', () => pageInput.select());
pageInput.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    const n = parseInt(pageInput.value, 10);
    if (state.doc && n >= 1 && n <= state.doc.numPages) viewer.currentPageNumber = n;
    container.focus();
  }
  if (e.key === 'Escape') container.focus();
});
pageInput.addEventListener('blur', () => { if (state.doc) pageInput.value = viewer.currentPageNumber; });

// ---------------------------------------------------------------- theme

function applyTheme() {
  const pref = localStorage.getItem('theme');
  const dark = pref ? pref === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
  const name = dark ? 'dark' : 'light';
  document.documentElement.dataset.theme = name;
  $('btn-theme').querySelector('use').setAttribute('href', dark ? '#i-sun' : '#i-moon');
  api.setOverlay(THEMES[name]);
}
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', applyTheme);
$('btn-theme').addEventListener('click', () => {
  localStorage.setItem('theme', document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark');
  applyTheme();
});

// ---------------------------------------------------------------- start screen, open, drop

async function loadRecent() {
  const list = $('recent');
  list.replaceChildren();
  for (const file of (await api.recent()).slice(0, 6)) {
    const li = document.createElement('li');
    const btn = document.createElement('button');
    btn.innerHTML = '<span class="name"></span><span class="dir"></span>';
    btn.querySelector('.name').textContent = basename(file);
    btn.querySelector('.dir').textContent = dirname(file);
    btn.title = file;
    btn.addEventListener('click', () => api.openPath(file));
    li.append(btn);
    list.append(li);
  }
}

$('btn-open').addEventListener('click', () => api.openDialog());
$('btn-open-big').addEventListener('click', () => api.openDialog());
$('btn-outline').addEventListener('click', toggleOutline);
$('btn-find').addEventListener('click', () => ($('findbar').hidden ? openFind() : closeFind()));
$('btn-print').addEventListener('click', openPrint);
$('btn-save').addEventListener('click', (e) => save(e.shiftKey));
api.onOpen((file) => openFile(file));

let dragDepth = 0;
const hasFiles = (e) => [...(e.dataTransfer?.types || [])].includes('Files');
window.addEventListener('dragenter', (e) => {
  if (!hasFiles(e)) return;
  e.preventDefault();
  if (dragDepth++ === 0) $('dropzone').hidden = false;
});
window.addEventListener('dragleave', (e) => {
  if (!hasFiles(e)) return;
  if (--dragDepth <= 0) { dragDepth = 0; $('dropzone').hidden = true; }
});
window.addEventListener('dragover', (e) => { if (hasFiles(e)) e.preventDefault(); });
window.addEventListener('drop', (e) => {
  if (!hasFiles(e)) return;
  e.preventDefault();
  dragDepth = 0;
  $('dropzone').hidden = true;
  for (const f of e.dataTransfer.files) {
    const p = api.pathForFile(f);
    if (p && /\.pdf$/i.test(p)) api.openPath(p);
  }
});

// ---------------------------------------------------------------- keys

window.addEventListener('keydown', (e) => {
  const ctrl = e.ctrlKey || e.metaKey;
  const k = e.key.toLowerCase();
  const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName) || document.activeElement?.isContentEditable;
  if (ctrl && k === 'o') { e.preventDefault(); api.openDialog(); }
  else if (ctrl && k === 's') { e.preventDefault(); save(e.shiftKey); }
  else if (ctrl && k === 'p') { e.preventDefault(); openPrint(); }
  else if (ctrl && k === 'f') { e.preventDefault(); openFind(); }
  else if (ctrl && k === 'w') { e.preventDefault(); api.closeWindow(); }
  else if (ctrl && (k === '=' || k === '+')) { e.preventDefault(); zoomBy(1); }
  else if (ctrl && k === '-') { e.preventDefault(); zoomBy(-1); }
  else if (ctrl && k === '0') { e.preventDefault(); if (state.doc) setZoom('page-width'); }
  else if (ctrl && e.shiftKey && k === 'i') { e.preventDefault(); api.devtools(); }
  else if (ctrl && k === 'b') { e.preventDefault(); toggleOutline(); }
  else if (k === 'f11') { e.preventDefault(); api.toggleFullscreen(); }
  else if (k === 'escape') closeFind();
  else if (!typing && state.doc && !ctrl) {
    if (k === 'arrowright' || k === 'n') { e.preventDefault(); viewer.nextPage(); }
    else if (k === 'arrowleft' || k === 'p') { e.preventDefault(); viewer.previousPage(); }
    else if (k === 'home') { e.preventDefault(); viewer.currentPageNumber = 1; }
    else if (k === 'end') { e.preventDefault(); viewer.currentPageNumber = state.doc.numPages; }
  }
});

// ---------------------------------------------------------------- start

applyTheme();
updateTitle();
const initial = new URLSearchParams(location.search).get('file');
if (initial) openFile(initial);
else loadRecent();

import pdfjsLib from './pdfjs-global.js';
import {
  EventBus, FindState, LinkTarget, PDFFindController, PDFLinkService, PDFScriptingManager, PDFViewer,
} from 'pdfjs-dist/web/pdf_viewer.mjs';
import { translations } from '../../../shared/i18n.js';
import de from '../de.json';
import { api } from './bridge.js';

const { t, translatePage } = translations(de);
translatePage();

const $ = (id) => document.getElementById(id);
const ASSETS = new URL('./pdfjs/', location.href).href;
// What the web view shows as an image. TIFF arrives already converted to PNG by the native side.
const IMAGE_TYPES = {
  png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', jfif: 'image/jpeg', pjpeg: 'image/jpeg', pjp: 'image/jpeg',
  gif: 'image/gif', webp: 'image/webp', avif: 'image/avif', bmp: 'image/bmp', dib: 'image/bmp', ico: 'image/x-icon',
  svg: 'image/svg+xml', tif: 'image/png', tiff: 'image/png',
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

// kind: null (start screen), 'pdf' or 'image'
const state = { file: null, kind: null, doc: null, task: null, dirty: false, pendingPage: null };

const basename = (f) => f.split(/[\\/]/).pop();
const dirname = (f) => f.slice(0, Math.max(f.lastIndexOf('\\'), f.lastIndexOf('/')));
const extOf = (f) => (/\.([^.\\/]+)$/.exec(f)?.[1] || '').toLowerCase();
const isImage = (f) => extOf(f) in IMAGE_TYPES;
const isSupported = (f) => isImage(f) || extOf(f) === 'pdf';
// Native errors arrive as plain strings, pdf.js errors as Error objects.
const errText = (err) => err?.message ?? String(err);

function updateTitle() {
  const name = state.file ? basename(state.file) : '';
  $('title-text').textContent = name;
  $('dirty-dot').hidden = !state.dirty;
  document.title = name ? `${name} — Kami` : 'Kami'; // also names the print job
  api.setTitle(name ? `${state.dirty ? '• ' : ''}${name} — Kami` : 'Kami');
  $('doc-title').title = state.kind === 'image' ? t('{width} × {height} pixels', { width: image.w, height: image.h }) : '';
  document.body.classList.toggle('has-doc', !!state.kind);
  document.body.classList.toggle('is-image', state.kind === 'image');
}

function setDirty(dirty) {
  if (state.dirty === dirty) return;
  state.dirty = dirty;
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
  $('password-reason').textContent = incorrect ? t('That password is not correct. Try again.') : t('This document is protected.');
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
  if (isImage(file)) return openImage(file);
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
    closeImage();
    state.doc = doc;
    state.kind = 'pdf';
    state.file = file;
    state.dirty = false;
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
    if (!cancelled) toast(t("Couldn't open {name}: {error}", { name: basename(file), error: errText(err) }), true);
    if (!state.doc) { state.file = null; state.kind = null; updateTitle(); loadRecent(); }
    api.setFile(state.file);
  } finally {
    showLoading(false);
  }
}

eventBus.on('pagesinit', () => {
  viewer.currentScaleValue = localStorage.getItem('zoom') || 'auto';
  if (state.pendingPage) goToPage(state.pendingPage);
});

/** Shows page `n` (from `--page=N`), now or once the pages exist. */
function goToPage(n) {
  state.pendingPage = viewer.pagesCount ? null : n;
  if (viewer.pagesCount) viewer.currentPageNumber = Math.min(Math.max(1, n), viewer.pagesCount);
}
// Fit-to-width/page zooms follow the window size (it can start minimized or get re-tiled).
let lastWidth = 0;
new ResizeObserver(() => {
  const w = container.clientWidth;
  if (!state.doc || !w || w === lastWidth) return;
  lastWidth = w;
  const preset = viewer.currentScaleValue;
  if (['auto', 'page-width', 'page-fit'].includes(preset)) viewer.currentScaleValue = preset;
}).observe(container);
// The page box follows the document unless someone is typing a page number into it.
let pagerEditing = false;
eventBus.on('pagechanging', ({ pageNumber }) => {
  if (!pagerEditing) $('page-input').value = pageNumber;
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
    toast(t('No changes to save'));
    return true;
  }
  try {
    const data = await doc.saveDocument();
    await api.saveFile(target, data);
    state.file = target;
    doc.annotationStorage.resetModified();
    setDirty(false);
    updateTitle();
    toast(t('Saved {name}', { name: basename(target) }));
    return true;
  } catch (err) {
    toast(t("Couldn't save: {error}", { error: errText(err) }), true);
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

const pageCount = () => (state.kind === 'image' ? 1 : state.doc.numPages);

function selectedPages() {
  const n = pageCount();
  const mode = $('print-pages').value;
  if (mode === 'current') return new Set([state.kind === 'image' ? 1 : viewer.currentPageNumber]);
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
  const pages = count === 1 ? t('1 page') : t('{count} pages', { count });
  $('print-summary').textContent = !count ? t('No pages selected') : copies > 1 ? t('{pages} × {copies} copies', { pages, copies }) : pages;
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
  if (!state.kind || dlg.open || printUi.printing) return;
  if (doc?.isPureXfa) {
    toast(t('Printing this kind of form (XFA) is not supported, use Adobe Reader.'), true);
    return;
  }
  releasePrint();
  const token = printUi.token;
  const isImg = state.kind === 'image';
  const first = isImg ? { width: image.w, height: image.h } : (await doc.getPage(1)).getViewport({ scale: 1 });
  const preview = $('print-preview');
  preview.style.setProperty('--ratio', `${first.width} / ${first.height}`);
  for (let n = 1; n <= pageCount(); n++) {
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
  if (isImg) {
    // The image itself is the one page; it stays owned by the viewer, so it is not in printUi.urls.
    const [entry] = printUi.pages;
    Object.assign(entry, { url: image.url, size: first });
    entry.img.src = image.url;
    entry.el.classList.remove('loading');
    entry.resolve();
  }
  $('print-pages-label').hidden = isImg;

  const printers = await api.printers();
  const select = $('print-printer');
  select.replaceChildren(...printers.map((p) => new Option(p.displayName || p.name, p.name)));
  const last = localStorage.getItem('printer');
  select.value = (printers.find((p) => p.name === last) || printers.find((p) => p.isDefault) || printers[0])?.name || '';
  $('print-copies').value = '1';
  $('print-pages').value = 'all';
  $('print-range').value = '';
  $('print-go').textContent = t('Print');
  updatePrintSelection();
  dlg.showModal();
  $('print-go').focus();
  if (!isImg) renderPrintPages(token).catch((err) => toast(t("Couldn't prepare the pages: {error}", { error: errText(err) }), true));
}

async function doPrint(systemDialog = false) {
  const sel = selectedPages();
  if (!sel || printUi.printing) return;
  const chosen = printUi.pages.filter((p) => sel.has(p.n));
  printUi.printing = true;
  $('print-go').textContent = t('Preparing…');
  $('print-go').disabled = true;
  try {
    await Promise.all(chosen.map((p) => p.ready));
    const root = $('print-root');
    root.replaceChildren();
    // Printed on the printer's own paper: the orientation follows the first page, PDF pages are
    // fitted edge to edge (they bring their own margins), images get a small margin.
    const isImg = state.kind === 'image';
    const landscape = chosen[0].size.width > chosen[0].size.height;
    const pageStyle = document.createElement('style');
    pageStyle.textContent = `@page { size: ${landscape ? 'landscape' : 'portrait'};${isImg ? '' : ' margin: 0;'} }`;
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
    const { ok, reason } = await api.print(systemDialog ? {} : {
      silent: true, deviceName, copies: printCopies(), landscape, margin: isImg ? 0.25 : 0,
    });
    // The Windows dialog returns at once and prints later: keep the pages until it is done.
    if (systemDialog) await new Promise((r) => window.addEventListener('afterprint', r, { once: true }));
    if (ok && !systemDialog) toast(t('Sent to {printer}', { printer: printerLabel }));
    else if (!ok && reason && !/cancel/i.test(reason)) toast(t('Printing failed: {error}', { error: reason }), true);
  } catch (err) {
    toast(t('Printing failed: {error}', { error: errText(err) }), true);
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

// Closing with unsaved form values asks first (the native side leaves the decision to the page).
function askSaveChanges() {
  const dlg = $('close-dialog');
  $('close-title').textContent = t('Save your changes to {name}?', { name: state.file ? basename(state.file) : t('this document') });
  dlg.returnValue = '';
  dlg.showModal();
  dlg.querySelector('button.primary').focus();
  return new Promise((resolve) => dlg.addEventListener('close', () => resolve(dlg.returnValue), { once: true }));
}

api.onCloseRequested(async (e) => {
  if (!state.dirty) return;
  e.preventDefault();
  if ($('close-dialog').open) return;
  const choice = await askSaveChanges();
  if (choice === 'save') { if (await save()) api.destroyWindow(); }
  else if (choice === 'discard') { setDirty(false); api.destroyWindow(); }
});

// ---------------------------------------------------------------- images

// One image per window, fitted until zoomed. ← → walk through the images in its folder.
const imageView = $('imageview');
const imageEl = $('image');
const image = { url: null, w: 0, h: 0, zoom: 'fit', list: [], index: -1, token: 0 };
const ZOOM_STEPS = [0.05, 0.1, 0.15, 0.25, 0.33, 0.5, 0.67, 0.75, 1, 1.25, 1.5, 2, 3, 4, 6, 8, 12, 16];

const fitScale = () => Math.min(1, (imageView.clientWidth - 48) / image.w, (imageView.clientHeight - 48) / image.h);
const imageScale = () => (image.zoom === 'fit' ? fitScale() : image.zoom);

// origin: the [x, y] point on screen that stays put while zooming.
function layoutImage(origin) {
  const before = origin && imageEl.getBoundingClientRect();
  const scale = imageScale();
  imageEl.style.width = `${image.w * scale}px`;
  imageEl.style.height = `${image.h * scale}px`;
  imageEl.classList.toggle('pixelated', scale >= 3);
  if (before?.width) {
    const after = imageEl.getBoundingClientRect();
    imageView.scrollLeft += after.left + ((origin[0] - before.left) / before.width) * after.width - origin[0];
    imageView.scrollTop += after.top + ((origin[1] - before.top) / before.height) * after.height - origin[1];
  }
  imageView.classList.toggle('pannable',
    imageView.scrollWidth > imageView.clientWidth || imageView.scrollHeight > imageView.clientHeight);
  $('btn-zoom').textContent = `${Math.round(scale * 100)}%`;
  $('btn-zoom').classList.toggle('preset', image.zoom === 'fit');
}

function zoomImage(zoom, origin) {
  image.zoom = zoom === 'fit' ? 'fit' : Math.min(16, Math.max(0.02, zoom));
  const r = imageView.getBoundingClientRect();
  layoutImage(origin || [r.left + r.width / 2, r.top + r.height / 2]);
}

function stepZoomImage(dir) {
  const s = imageScale();
  zoomImage(dir > 0
    ? ZOOM_STEPS.find((z) => z > s + 0.001) ?? 16
    : ZOOM_STEPS.findLast((z) => z < s - 0.001) ?? 0.05);
}

function updateImagePager() {
  $('page-count').textContent = `/ ${image.list.length}`;
  if (!pagerEditing) pageInput.value = image.index + 1;
}

// relist: read the folder again (not needed when stepping through the list we have).
async function openImage(file, { relist = true } = {}) {
  if (state.dirty) { api.openPath(file); return false; }
  const token = ++image.token;
  showLoading(true);
  let url;
  try {
    const data = await api.readFile(file);
    url = URL.createObjectURL(new Blob([data], { type: IMAGE_TYPES[extOf(file)] }));
    const probe = new Image();
    probe.src = url;
    await probe.decode().catch(() => { throw new Error(t('the image could not be decoded')); });
    if (token !== image.token) { URL.revokeObjectURL(url); return false; } // a newer image won
    await closeDocument();
    $('outline').hidden = true;
    $('btn-outline').hidden = true;
    closeFind();
    if (image.url) URL.revokeObjectURL(image.url);
    Object.assign(image, { url, w: probe.naturalWidth || 1024, h: probe.naturalHeight || 1024, zoom: 'fit' });
    imageEl.src = url;
    imageView.hidden = false;
    Object.assign(state, { kind: 'image', file, dirty: false });
    updateTitle();
    layoutImage();
    imageView.scrollTo(0, 0);
    imageView.focus();
    if (relist || !image.list.length) image.list = await api.listImages(file);
    image.index = image.list.findIndex((f) => f.toLowerCase() === file.toLowerCase());
    if (image.index < 0) { image.list = [file]; image.index = 0; }
    updateImagePager();
    if (!pagerEditing) imageView.focus(); // so ← → work right away
    return true;
  } catch (err) {
    if (url) URL.revokeObjectURL(url);
    if (token !== image.token) return false;
    toast(t("Couldn't open {name}: {error}", { name: basename(file), error: errText(err) }), true);
    if (!state.kind) { state.file = null; updateTitle(); loadRecent(); }
    api.setFile(state.file);
    return false;
  } finally {
    if (token === image.token) showLoading(false);
  }
}

async function goToImage(i) {
  if (i < 0 || i >= image.list.length || i === image.index) return;
  const file = image.list[i];
  if (await openImage(file, { relist: false })) return;
  // Gone or unreadable: drop it from the walk.
  const gone = image.list.indexOf(file);
  if (gone >= 0 && state.file !== file) {
    image.list.splice(gone, 1);
    image.index = image.list.findIndex((f) => f === state.file);
    updateImagePager();
  }
}

function closeImage() {
  image.token++;
  imageView.hidden = true;
  imageEl.removeAttribute('src');
  if (image.url) URL.revokeObjectURL(image.url);
  Object.assign(image, { url: null, list: [], index: -1 });
}

imageView.addEventListener('wheel', (e) => {
  if (!e.ctrlKey) return;
  e.preventDefault();
  zoomImage(imageScale() * Math.min(1.25, Math.max(0.8, Math.exp(-e.deltaY * 0.002))), [e.clientX, e.clientY]);
}, { passive: false });
imageView.addEventListener('dblclick', (e) => {
  zoomImage(image.zoom !== 'fit' ? 'fit' : fitScale() < 1 ? 1 : 2, [e.clientX, e.clientY]);
});
let pan = null;
imageView.addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || !imageView.classList.contains('pannable')) return;
  pan = { x: e.clientX, y: e.clientY, left: imageView.scrollLeft, top: imageView.scrollTop };
  imageView.setPointerCapture(e.pointerId);
  imageView.classList.add('panning');
});
imageView.addEventListener('pointermove', (e) => {
  if (!pan) return;
  imageView.scrollLeft = pan.left - (e.clientX - pan.x);
  imageView.scrollTop = pan.top - (e.clientY - pan.y);
});
for (const type of ['pointerup', 'pointercancel']) {
  imageView.addEventListener(type, () => { pan = null; imageView.classList.remove('panning'); });
}
new ResizeObserver(() => { if (state.kind === 'image') layoutImage(); }).observe(imageView);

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
      btn.textContent = item.title || t('(untitled)');
      btn.title = item.title || '';
      if (item.bold) btn.style.fontWeight = '600';
      if (item.italic) btn.style.fontStyle = 'italic';
      btn.addEventListener('click', () => {
        if (item.dest) linkService.goToDestination(item.dest);
        else if (item.url) api.openExternal(item.url);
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
  $('find-count').textContent = total ? t('{current} of {total}', { current, total }) : '';
});
eventBus.on('updatefindcontrolstate', ({ state: s, matchesCount }) => {
  const none = s === FindState.NOT_FOUND && $('find-input').value;
  $('findbar').classList.toggle('notfound', !!none);
  if (none) $('find-count').textContent = t('No results');
  else if (matchesCount?.total) $('find-count').textContent = t('{current} of {total}', matchesCount);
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

const zoomIn = () => (state.kind === 'image' ? stepZoomImage(1) : zoomBy(1));
const zoomOut = () => (state.kind === 'image' ? stepZoomImage(-1) : zoomBy(-1));
function zoomFit() {
  if (state.kind === 'image') zoomImage('fit');
  else if (state.doc) setZoom('page-width');
}
$('btn-zoom-in').addEventListener('click', zoomIn);
$('btn-zoom-out').addEventListener('click', zoomOut);
// The percentage button switches between "fit page" and "fit width" (images: fit and 100 %).
$('btn-zoom').addEventListener('click', () => {
  if (state.kind === 'image') zoomImage(image.zoom === 'fit' ? 1 : 'fit');
  else setZoom(viewer.currentScaleValue === 'page-width' ? 'auto' : 'page-width');
});

const pageInput = $('page-input');
pageInput.addEventListener('focus', () => pageInput.select());
pageInput.addEventListener('input', () => { pagerEditing = true; });
pageInput.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    const n = parseInt(pageInput.value, 10);
    if (state.kind === 'image') { goToImage(n - 1); imageView.focus(); return; }
    if (state.doc && n >= 1 && n <= state.doc.numPages) viewer.currentPageNumber = n;
    container.focus();
  }
  if (e.key === 'Escape') (state.kind === 'image' ? imageView : container).focus();
});
pageInput.addEventListener('blur', () => {
  pagerEditing = false;
  if (state.kind === 'image') pageInput.value = image.index + 1;
  else if (state.doc) pageInput.value = viewer.currentPageNumber;
});

// ---------------------------------------------------------------- theme

function applyTheme() {
  const pref = localStorage.getItem('theme');
  const dark = pref ? pref === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
  const name = dark ? 'dark' : 'light';
  document.documentElement.dataset.theme = name;
  $('btn-theme').querySelector('use').setAttribute('href', dark ? '#i-sun' : '#i-moon');
  api.setTheme(dark);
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
api.onPage(goToPage);

// The native side handles file drops and hands over the paths.
api.onDragDrop((drop) => {
  if (drop.type === 'enter') $('dropzone').hidden = !drop.paths?.some(isSupported);
  else if (drop.type === 'leave') $('dropzone').hidden = true;
  else if (drop.type === 'drop') {
    $('dropzone').hidden = true;
    for (const f of drop.paths) if (isSupported(f)) api.openPath(f);
  }
});

// Links in PDFs open in the browser; nothing navigates the app itself.
document.addEventListener('click', (e) => {
  const a = e.target.closest?.('a[href]');
  if (!a) return;
  const url = new URL(a.href, location.href);
  if (url.origin === location.origin) return;
  e.preventDefault();
  if (/^(https?|mailto):$/.test(url.protocol)) api.openExternal(url.href);
}, true);
// No browser menu (Back, Reload, Inspect…), except to copy selected text or edit a field.
document.addEventListener('contextmenu', (e) => {
  if (!e.target.closest('input, textarea, select') && !getSelection().toString()) e.preventDefault();
});

// ---------------------------------------------------------------- window buttons

async function syncWindowState() {
  const max = await api.isMaximized();
  $('win-max').querySelector('use').setAttribute('href', max ? '#c-restore' : '#c-max');
  $('win-max').title = max ? t('Restore') : t('Maximize');
}
$('win-min').addEventListener('click', () => api.minimize());
$('win-max').addEventListener('click', () => api.toggleMaximize());
$('win-close').addEventListener('click', () => api.closeWindow());
api.onResized(syncWindowState);
async function toggleFullscreen() {
  document.body.classList.toggle('fullscreen', await api.toggleFullscreen());
}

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
  else if (ctrl && (k === '=' || k === '+')) { e.preventDefault(); zoomIn(); }
  else if (ctrl && k === '-') { e.preventDefault(); zoomOut(); }
  else if (ctrl && k === '0') { e.preventDefault(); zoomFit(); }
  else if (ctrl && e.shiftKey && k === 'i') { e.preventDefault(); api.devtools(); }
  else if (ctrl && k === 'b') { e.preventDefault(); toggleOutline(); }
  else if (k === 'f11') { e.preventDefault(); toggleFullscreen(); }
  else if (k === 'escape') closeFind();
  else if (!typing && state.doc && !ctrl) {
    if (k === 'arrowright' || k === 'n') { e.preventDefault(); viewer.nextPage(); }
    else if (k === 'arrowleft' || k === 'p') { e.preventDefault(); viewer.previousPage(); }
    else if (k === 'home') { e.preventDefault(); viewer.currentPageNumber = 1; }
    else if (k === 'end') { e.preventDefault(); viewer.currentPageNumber = state.doc.numPages; }
  }
  else if (!typing && state.kind === 'image' && !ctrl) {
    if (['arrowright', 'pagedown', 'n'].includes(k)) { e.preventDefault(); goToImage(image.index + 1); }
    else if (['arrowleft', 'pageup', 'p'].includes(k)) { e.preventDefault(); goToImage(image.index - 1); }
    else if (k === 'home') { e.preventDefault(); goToImage(0); }
    else if (k === 'end') { e.preventDefault(); goToImage(image.list.length - 1); }
  }
});

// ---------------------------------------------------------------- start

applyTheme();
updateTitle();
syncWindowState();
requestAnimationFrame(() => api.show()); // the window starts hidden so it never flashes unstyled
const initial = await api.initialFile();
if (initial) {
  state.pendingPage = await api.initialPage();
  openFile(initial);
}
else loadRecent();

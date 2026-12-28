// Small DOM helpers shared by the screens. Text from the evidence only ever becomes text nodes.

import { api } from './bridge.js';

/** h('div', { class: 'x', onclick: fn, value: 1 }, child, [children], 'text') */
export function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value == null || value === false) continue;
    if (key.startsWith('on')) el.addEventListener(key.slice(2), value);
    else if (key === 'class') el.className = value;
    else if (key in el && typeof value !== 'string') el[key] = value;
    else el.setAttribute(key, value === true ? '' : value);
  }
  el.append(...children.flat(Infinity).filter((c) => c != null && c !== false));
  return el;
}

export function toast(message, kind = 'info') {
  const el = h('div', { class: `toast toast-${kind}`, role: kind === 'error' ? 'alert' : 'status' }, String(message));
  document.getElementById('toasts').append(el);
  setTimeout(() => el.remove(), kind === 'error' ? 6000 : 3000);
}

/** Runs an action that may fail; failures become an error toast. Returns undefined on failure. */
export async function attempt(action) {
  try {
    return await action();
  } catch (e) {
    toast(e, 'error');
    return undefined;
  }
}

const words = (at) => {
  const ms = Date.now() - new Date(at);
  const minutes = Math.round(Math.abs(ms) / 60000);
  const span = minutes < 60 ? `${minutes} min` : minutes < 48 * 60 ? `${Math.round(minutes / 60)} h` : `${Math.round(minutes / 1440)} days`;
  return minutes < 1 ? 'now' : ms < 0 ? `in ${span}` : `${span} ago`;
};

/** "12 min ago", amber when stale. Text that is no time shows as it is. */
export function age(at, stale = false) {
  if (!at) return h('span', { class: 'faint' }, '–');
  if (Number.isNaN(Date.parse(at))) return h('span', {}, at);
  const el = h('time', { class: stale ? 'warn-text' : 'muted', title: new Date(at).toLocaleString(), datetime: at }, words(at));
  return stale ? h('span', {}, el, h('span', { class: 'warn-text' }, ' (not current)')) : el;
}

export const refreshAges = () => {
  for (const el of document.querySelectorAll('time')) el.textContent = words(el.dateTime);
};

/** columns: [title, cell(row), class]; without rows it says so. */
export function table(columns, rows, none = 'No readable evidence, or it lists nothing.') {
  if (!rows.length) return h('p', { class: 'hint pad' }, none);
  return h('table', { class: 'grid' },
    h('thead', {}, h('tr', {}, columns.map(([title, , cls]) => h('th', { class: cls }, title)))),
    h('tbody', {}, rows.map((row) => h('tr', {}, columns.map(([, cell, cls]) => h('td', { class: cls }, cell(row)))))));
}

export const collected = ['Collected', (r) => age(r.at, r.stale)];

export const card = (title, ...content) => h('section', { class: 'card' }, h('div', { class: 'card-head' }, h('h3', {}, title)), content);

const opened = new Set();
/** A <details> that stays open when the screen is drawn again. */
export function details(key, summary, ...content) {
  const el = h('details', { open: opened.has(key) }, h('summary', {}, summary), content);
  el.addEventListener('toggle', () => (el.open ? opened.add(key) : opened.delete(key)));
  return el;
}

/** Only https opens (Rust checks again); anything else stays text. */
export const link = (url, text = url) =>
  /^https:\/\//i.test(url) ? h('button', { class: 'link', title: url, onclick: () => attempt(() => api.openLink(url)) }, text) : h('span', {}, text);

/** A state word: good ones green, the rest red, unknown ones amber. */
export function badge(text, good, bad = []) {
  const kind = good.includes(text) ? 'ok' : bad.includes(text) ? 'bad' : 'warn';
  return h('span', { class: `badge is-${kind}` }, String(text).replaceAll('_', ' '));
}

export const number = (n) => (n == null ? '–' : n.toLocaleString('en-IE'));
export const percent = (n) => (n == null ? '–' : `${n.toFixed(1)} %`);

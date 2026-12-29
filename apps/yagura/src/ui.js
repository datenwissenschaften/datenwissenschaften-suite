// Small DOM helpers shared by the screens. Text from the evidence only ever becomes text nodes.

import { api } from './bridge.js';
import { locale, t } from './i18n.js';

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
  if (minutes < 1) return t('now');
  if (minutes >= 48 * 60) {
    const count = Math.round(minutes / 1440);
    return ms < 0 ? t('in {count} days', { count }) : t('{count} days ago', { count });
  }
  const span = minutes < 60 ? `${minutes} min` : `${Math.round(minutes / 60)} h`;
  return ms < 0 ? t('in {span}', { span }) : t('{span} ago', { span });
};

/** "12 min ago", amber when stale. Text that is no time shows as it is. */
export function age(at, stale = false) {
  if (!at) return h('span', { class: 'faint' }, '–');
  if (Number.isNaN(Date.parse(at))) return h('span', {}, at);
  const el = h('time', { class: stale ? 'warn-text' : 'muted', title: new Date(at).toLocaleString(locale()), datetime: at }, words(at));
  return stale ? h('span', {}, el, h('span', { class: 'warn-text' }, ` ${t('(not current)')}`)) : el;
}

export const refreshAges = () => {
  for (const el of document.querySelectorAll('time')) el.textContent = words(el.dateTime);
};

/** columns: [title, cell(row), class]; without rows it says so. */
export function table(columns, rows, none = t('No readable evidence, or it lists nothing.')) {
  if (!rows.length) return h('p', { class: 'hint pad' }, none);
  return h('table', { class: 'grid' },
    h('thead', {}, h('tr', {}, columns.map(([title, , cls]) => h('th', { class: cls }, title)))),
    h('tbody', {}, rows.map((row) => h('tr', {}, columns.map(([, cell, cls]) => h('td', { class: cls }, cell(row)))))));
}

/** A line of plain text in a card. */
export const sentence = (text, warn = false) => h('p', { class: `sentence ${warn ? 'warn-text' : ''}` }, text);

/** A calendar day without a time, such as 2027-03-19. */
export const day = (date) => new Date(`${date}T00:00:00Z`).toLocaleDateString(locale('en-IE'), { dateStyle: 'medium', timeZone: 'UTC' });

/** The ISMS's own deadlines have English names in the evidence. */
const terms = { 'Internal audit': t('Internal audit'), 'Management review': t('Management review'), 'Access and supplier reviews': t('Access and supplier reviews') };
export const term = (name) => (Object.hasOwn(terms, name) ? terms[name] : name);
const kinds = { registration: t('Domain registration'), isms: t('ISMS') };
export const kind = (name) => (Object.hasOwn(kinds, name) ? kinds[name] : name);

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

/** Shows the evidence in its folder, or the place the settings name. */
export const proof = (key, text) => h('button', { class: 'link', onclick: () => attempt(() => api.openProof(key)) }, text);

/** The state words Yagura or the collectors' tools use; any other word is shown as the evidence has it. */
const states = {
  current: t('current'), late: t('late'), old: t('old'), 'dated ahead': t('dated ahead'), missing: t('missing'), unreadable: t('unreadable'),
  up: t('up'), down: t('down'), paused: t('paused'), pending: t('pending'), maintenance: t('maintenance'), needed: t('needed'),
  active: t('active'), inactive: t('inactive'), failed: t('failed'), disconnected: t('disconnected'), 'never connected': t('never connected'),
  'in order': t('in order'), 'to do': t('to do'), 'not proven': t('not proven'),
};

/** A state word: good ones green, the rest red, unknown ones amber. */
export function badge(text, good, bad = []) {
  const kind = good.includes(text) ? 'ok' : bad.includes(text) ? 'bad' : 'warn';
  const word = String(text).replaceAll('_', ' ');
  return h('span', { class: `badge is-${kind}` }, Object.hasOwn(states, word) ? states[word] : word);
}

export const number = (n) => (n == null ? '–' : n.toLocaleString(locale('en-IE')));
export const percent = (n, digits = 1) => (n == null ? '–' : `${Number(n.toFixed(digits)).toLocaleString(locale('en-IE'), { minimumFractionDigits: digits })} %`);

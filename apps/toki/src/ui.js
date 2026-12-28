// Small DOM and formatting helpers shared by the screens.

import { locale } from './i18n.js';

/** h('div', { class: 'x', onclick: fn, value: 1 }, child, [children], 'text') */
export function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value == null || value === false) continue;
    if (key.startsWith('on')) el.addEventListener(key.slice(2), value);
    else if (key === 'class') el.className = value;
    else if (key === 'html') el.innerHTML = value;
    else if (key in el && typeof value !== 'string') el[key] = value;
    else el.setAttribute(key, value === true ? '' : value);
  }
  el.append(...children.flat(Infinity).filter((c) => c != null && c !== false));
  return el;
}

/** Two decimals as people here write them; the Rust side reads "1.50" and "1,50". */
const decimals = new Intl.NumberFormat(locale('en-GB'), { minimumFractionDigits: 2, maximumFractionDigits: 2, useGrouping: false });
export const hours = (quarters) => decimals.format(quarters / 4);
/** A number the Rust side wrote ("95.50"); empty stays empty. */
export const decimal = (text) => text && decimals.format(Number(text));

const money = new Intl.NumberFormat(locale('en-IE'), { style: 'currency', currency: 'EUR' });
export const euros = (cents) => money.format(cents / 100);

/** Local dates as YYYY-MM-DD, the format the Rust side reads. */
export const isoDate = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
export const today = () => isoDate(new Date());
export const parseDate = (text) => {
  const [y, m, d] = text.split('-').map(Number);
  return new Date(y, m - 1, d);
};
export const addDays = (text, days) => {
  const d = parseDate(text);
  d.setDate(d.getDate() + days);
  return isoDate(d);
};
export const addMonths = (month, n) => {
  const [y, m] = month.split('-').map(Number);
  const d = new Date(y, m - 1 + n, 1);
  return isoDate(d).slice(0, 7);
};
export const thisMonth = () => today().slice(0, 7);

export function toast(message, kind = 'info') {
  const el = h('div', { class: `toast toast-${kind}`, role: kind === 'error' ? 'alert' : 'status' }, String(message));
  document.getElementById('toasts').append(el);
  setTimeout(() => el.classList.add('is-leaving'), kind === 'error' ? 6000 : 3000);
  setTimeout(() => el.remove(), kind === 'error' ? 6400 : 3400);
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

/** A <select> of projects grouped by customer. Archived ones only when `include` asks for them. */
export function projectSelect(overview, { selected = null, include = () => false, placeholder = null, ...props } = {}) {
  const groups = overview.customers.map((c) => {
    const projects = overview.projects.filter((p) => p.customerId === c.id && (!p.archived || include(p)));
    if (!projects.length) return null;
    return h('optgroup', { label: c.name }, projects.map((p) => h('option', { value: String(p.id), selected: p.id === selected }, p.name)));
  });
  return h('select', props, placeholder ? h('option', { value: '', selected: selected == null }, placeholder) : null, groups);
}

/** Fills a datalist with the project's earlier tasks that match what is typed. */
export function autocomplete(api, input, list, projectId) {
  const fill = async () => {
    const id = projectId();
    if (!id) return;
    const tasks = await api.suggestTasks(id, input.value).catch(() => []);
    list.replaceChildren(...tasks.map((t) => h('option', { value: t })));
  };
  input.addEventListener('input', fill);
  input.addEventListener('focus', fill);
}

let listId = 0;
export const newListId = () => `tasks-${++listId}`;

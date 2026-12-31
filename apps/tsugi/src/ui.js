// Small DOM helpers and the board's words. Text from the files only ever becomes text nodes.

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

export const columns = { inbox: t('Proposals'), ready: t('Available'), today: t('Today'), doing: t('In progress'), waiting: t('Waiting'), done: t('Completed') };
export const whos = { me: t('You'), claude: 'Claude', together: t('Together') };
export const areas = { company: t('Company'), private: t('Private'), server: t('Server') };
export const sizes = { small: t('Small'), medium: t('Medium'), large: t('Large') };
const titles = [[25, t('Legend')], [15, t('Grandmaster')], [10, t('Master')], [7, t('Expert')], [4, t('Journeyman')], [2, t('Apprentice')], [1, t('Newcomer')]];
export const title = (level) => titles.find(([from]) => level >= from)[1];
const sources = { draft: t('quick note'), mail: t('from mail'), server: t('from a server') };
export const source = (name) => (Object.hasOwn(sources, name) ? sources[name] : null);

export const options = (names, chosen) => Object.entries(names).map(([value, text]) => h('option', { value, selected: value === chosen }, text));

/** A moment such as 30 Dec, 13:20. */
export const moment = (at) => new Date(at).toLocaleString(locale('en-IE'), { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });

/** A calendar day such as 2027-03-19, short, with the year only when it is another one. */
export const day = (date) => {
  const at = new Date(`${date}T00:00:00Z`);
  const year = at.getUTCFullYear() === new Date().getFullYear() ? undefined : 'numeric';
  return at.toLocaleDateString(locale('en-IE'), { day: 'numeric', month: 'short', year, timeZone: 'UTC' });
};

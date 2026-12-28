// Advisories: newest first, new until marked seen.

import { api } from '../bridge.js';
import { h, age, attempt, card, link } from '../ui.js';

function render({ data }) {
  const rows = data.view.advisories;
  const fresh = rows.some((r) => r.new);
  return [
    fresh ? h('div', { class: 'view-head' }, h('button', { class: 'btn', onclick: () => attempt(() => api.advisoriesSeen(rows.map((r) => r.key))) }, 'Mark all seen')) : null,
    card('Advisories', rows.length
      ? rows.map((r) => h('article', { class: 'advisory' },
          h('div', {}, r.new ? h('span', { class: 'badge is-warn' }, 'new') : null, link(r.url, r.title)),
          h('div', { class: 'muted' }, 'Published ', age(r.published), ', collected ', age(r.at, r.stale)),
          h('p', {}, r.summary)))
      : h('p', { class: 'hint pad' }, 'No advisories.')),
  ];
}

export const advisories = { title: 'Advisories', render };

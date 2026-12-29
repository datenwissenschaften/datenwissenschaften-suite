// Advisories: newest first, new until marked seen.

import { api } from '../bridge.js';
import { t } from '../i18n.js';
import { h, age, attempt, card, link, sentence } from '../ui.js';

function render({ data }) {
  const rows = data.view.advisories;
  const fresh = rows.some((r) => r.new);
  return [
    fresh ? h('div', { class: 'view-head' }, h('button', { class: 'btn', onclick: () => attempt(() => api.advisoriesSeen(rows.map((r) => r.key))) }, t('Mark all seen'))) : null,
    card(t('Advisories'), rows.length
      ? rows.map((r) => h('article', { class: 'advisory' },
          h('div', {}, r.new ? h('span', { class: 'badge is-warn' }, t('new')) : null, link(r.url, r.title)),
          h('div', { class: 'muted' }, `${t('Published')} `, age(r.published), `, ${t('collected')} `, age(r.at, r.stale)),
          h('p', {}, r.summary),
          r.translated ? h('div', { class: 'faint' }, t('Automatically translated and summarised. The original is authoritative.')) : null))
      : sentence(t('No advisories.'))),
  ];
}

export const advisories = { title: t('Advisories'), render };

// ISO: only what is in the certification scope, its deadlines first.

import { t } from '../i18n.js';
import { h, card, collected, number, table } from '../ui.js';
import { groupRow } from './alerts.js';
import { categories, targets } from './findings.js';
import { tables } from './servers.js';

const daysLeft = (date) => Math.round((Date.parse(date) - Date.parse(new Date().toISOString().slice(0, 10))) / 86400000);

export const deadlines = (rows, title) => card(title, table([
  ['Name', (r) => r.name], [t('Kind'), (r) => r.kind], [t('Date'), (r) => r.date ?? '–'],
  [t('Left'), (r) => {
    if (r.error) return h('span', { class: 'warn-text' }, r.error);
    if (!r.date) return h('span', { class: 'faint' }, t('no date'));
    const days = daysLeft(r.date); // '1 days' is only a key of its own because German has a singular here
    return h('span', { class: days < 0 ? 'bad-text' : days <= 30 ? 'warn-text' : '' }, days < 0 ? t('overdue') : days === 1 ? t('1 days') : t('{count} days', { count: days }));
  }],
  collected,
], rows));

function render({ data, show }) {
  const { iso: s, scope } = data.view;
  if (!scope.length) {
    return h('div', { class: 'empty' }, h('p', {}, t('No names are in scope yet.')), h('button', { class: 'btn primary', onclick: () => show('settings') }, t('Open Settings')));
  }
  const missing = scope.filter((n) => !n.found).map((n) => n.name);
  return [
    missing.length ? h('p', { class: 'warn-text' }, t('No evidence mentions: {names}', { names: missing.join(', ') })) : null,
    deadlines(s.deadlines, t('Deadlines in scope')),
    s.alerts.length ? card(t('Alerts'), s.alerts.map((g) => groupRow(g, false))) : null,
    s.agent_counts.length ? card(t('Alerts per agent, last 24 hours'), table([['Agent', (r) => r.agent], [t('Alerts'), (r) => number(r.count), 'num'], collected], s.agent_counts)) : null,
    Object.entries(tables).map(([name, draw]) => (s[name].length ? draw(s) : null)),
    s.affected.length ? targets(s, t('Findings')) : null,
    s.findings.length ? categories(s) : null,
  ];
}

export const iso = { title: 'ISO', render };

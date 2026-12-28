// ISO: only what is in the certification scope, and every deadline in it.

import { h, card, collected, number, table } from '../ui.js';
import { groupRow } from './alerts.js';
import { categories, targets } from './findings.js';
import { tables } from './servers.js';

const daysLeft = (date) => Math.round((Date.parse(date) - Date.parse(new Date().toISOString().slice(0, 10))) / 86400000);

const deadlines = (rows, title) => card(title, table([
  ['Name', (r) => r.name], ['Kind', (r) => r.kind], ['Date', (r) => r.date ?? '–'],
  ['Left', (r) => {
    if (r.error) return h('span', { class: 'warn-text' }, r.error);
    if (!r.date) return h('span', { class: 'faint' }, 'no date');
    const days = daysLeft(r.date);
    return h('span', { class: days < 0 ? 'bad-text' : days <= 30 ? 'warn-text' : '' }, days < 0 ? 'overdue' : `${days} days`);
  }],
  collected,
], rows));

function render({ data, show }) {
  const { iso: s, all, scope } = data.view;
  if (!scope.length) {
    return h('div', { class: 'empty' }, h('p', {}, 'No names are in scope yet.'), h('button', { class: 'btn primary', onclick: () => show('settings') }, 'Open Settings'));
  }
  const missing = scope.filter((n) => !n.found).map((n) => n.name);
  const outside = all.deadlines.filter((d) => !s.deadlines.some((x) => x.name === d.name && x.kind === d.kind));
  return [
    missing.length ? h('p', { class: 'warn-text' }, `No evidence mentions: ${missing.join(', ')}`) : null,
    deadlines(s.deadlines, 'Deadlines in scope'),
    outside.length ? deadlines(outside, 'Deadlines outside the scope') : null,
    s.alerts.length ? card('Alerts', s.alerts.map((g) => groupRow(g, false))) : null,
    s.agent_counts.length ? card('Alerts per agent, last 24 hours', table([['Agent', (r) => r.agent], ['Alerts', (r) => number(r.count), 'num'], collected], s.agent_counts)) : null,
    Object.entries(tables).map(([name, draw]) => (s[name].length ? draw(s) : null)),
    s.affected.length ? targets(s, 'Findings') : null,
    s.findings.length ? categories(s) : null,
  ];
}

export const iso = { title: 'ISO', render };

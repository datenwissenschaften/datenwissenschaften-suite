// Findings: the latest scans by severity, the most affected targets, and each category's history.

import { h, card, collected, details, number, table } from '../ui.js';

const severities = ['critical', 'high', 'medium', 'low'];
const TOP = 20;

const count = (severity) => (r) => {
  const n = r.counts[severity];
  if (n == null) return '–';
  const fixable = r.counts[`${severity}_fixable`];
  // Without a count it is unknown whether there is a fix; that is never shown as none.
  const fix = !n || !['critical', 'high'].includes(severity) ? '' : fixable == null ? 'fix unknown' : fixable ? `${number(fixable)} with a fix` : 'no fix yet';
  return [h('span', { class: n && severity === 'critical' ? 'bad-text' : '' }, number(n)), fix ? h('div', { class: 'faint' }, fix) : null];
};
const columns = severities.map((s) => [s[0].toUpperCase() + s.slice(1), count(s), 'num']);
const others = (counts) => Object.entries(counts).filter(([k]) => !severities.includes(k.replace(/_fixable$/, ''))).map(([k, n]) => `${k.replaceAll('_', ' ')} ${number(n)}`).join(', ');

export const targets = (s, title, rows = s.affected) => card(title, table([['Target', (r) => r.name], ['From', (r) => r.category], ...columns, collected], rows));

export const categories = (s) => card('Latest evidence', table([
  ['Category', (r) => r.category], ['Date', (r) => r.date], ...columns, ['Other counts', (r) => others(r.counts)], collected,
], s.findings));

function render({ data }) {
  const { all } = data.view;
  const affected = all.affected.filter((r) => r.counts.critical || r.counts.high);
  const total = (severity) => all.findings.reduce((sum, r) => sum + (r.counts[severity] ?? 0), 0);
  return [
    h('div', { class: 'stats' }, severities.map((s) => h('div', { class: `stat ${s === 'critical' && total(s) ? 'is-bad' : ''}` }, h('span', {}, s), h('strong', {}, number(total(s)))))),
    targets(all, affected.length > TOP ? `Most affected (${TOP} of ${affected.length})` : 'Most affected', affected.slice(0, TOP)),
    categories(all),
    card('History and reports', all.findings.map((r) => details(`finding ${r.category}`, `${r.category} (${r.history.length})`,
      r.summary ? h('pre', { class: 'summary' }, r.summary) : null,
      table([['Date', (d) => d.date], ...columns, ['Other counts', (d) => others(d.counts)]], r.history)))),
  ];
}

export const findings = { title: 'Findings', render };

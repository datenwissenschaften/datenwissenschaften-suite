// Findings: the latest scans by severity, the most affected targets, and each category's history.

import { t } from '../i18n.js';
import { h, card, collected, details, number, table } from '../ui.js';

const titles = { critical: t('Critical'), high: t('High'), medium: t('Medium'), low: t('Low') };
const severities = Object.keys(titles);
const TOP = 20;

const count = (severity) => (r) => {
  const n = r.counts[severity];
  if (n == null) return '–';
  const fixable = r.counts[`${severity}_fixable`];
  // Without a count it is unknown whether there is a fix; that is never shown as none.
  const fix = !n || !['critical', 'high'].includes(severity) ? '' : fixable == null ? t('fix unknown') : fixable ? t('{count} with a fix', { count: number(fixable) }) : t('no fix yet');
  return [h('span', { class: n && severity === 'critical' ? 'bad-text' : '' }, number(n)), fix ? h('div', { class: 'faint' }, fix) : null];
};
const columns = severities.map((s) => [titles[s], count(s), 'num']);
const others = (counts) => Object.entries(counts).filter(([k]) => !severities.includes(k.replace(/_fixable$/, ''))).map(([k, n]) => `${k.replaceAll('_', ' ')} ${number(n)}`).join(', ');

export const targets = (s, title, rows = s.affected) => card(title, table([[t('Target'), (r) => r.name], [t('From'), (r) => r.category], ...columns, collected], rows));

export const categories = (s) => card(t('Latest evidence'), table([
  [t('Category'), (r) => r.category], [t('Date'), (r) => r.date], ...columns, [t('Other counts'), (r) => others(r.counts)], collected,
], s.findings));

function render({ data }) {
  const { all } = data.view;
  const affected = all.affected.filter((r) => r.counts.critical || r.counts.high);
  const total = (severity) => all.findings.reduce((sum, r) => sum + (r.counts[severity] ?? 0), 0);
  return [
    h('div', { class: 'stats' }, severities.map((s) => h('div', { class: `stat ${s === 'critical' && total(s) ? 'is-bad' : ''}` }, h('span', {}, titles[s]), h('strong', {}, number(total(s)))))),
    targets(all, affected.length > TOP ? t('Most affected ({top} of {total})', { top: TOP, total: affected.length }) : t('Most affected'), affected.slice(0, TOP)),
    categories(all),
    card(t('History and reports'), all.findings.map((r) => details(`finding ${r.category}`, `${r.category} (${r.history.length})`,
      r.summary ? h('pre', { class: 'summary' }, r.summary) : null,
      table([[t('Date'), (d) => d.date], ...columns, [t('Other counts'), (d) => others(d.counts)]], r.history)))),
  ];
}

export const findings = { title: t('Findings'), render };

// Findings: the company's scans in one sentence each, the systems to look at, and the history on request.

import { t } from '../i18n.js';
import { h, card, day, details, number, sentence, table } from '../ui.js';

const titles = { critical: t('Critical'), high: t('High'), medium: t('Medium'), low: t('Low') };
const severities = Object.keys(titles);

const count = (severity) => (r) => h('span', { class: r.counts[severity] && severity === 'critical' ? 'bad-text' : '' }, number(r.counts[severity] ?? 0));
const columns = severities.map((s) => [titles[s], count(s), 'num']);

function scan(r) {
  const n = (name) => r.counts[name] ?? 0;
  const parts = [t('Scan of {date}: {critical} critical, {high} high, {medium} medium, {low} low.', { date: day(r.date), ...Object.fromEntries(severities.map((s) => [s, number(n(s))])) })];
  if (r.category === 'nmap') parts.push(t('The hits come from version numbers only and are not confirmed.'));
  else if (n('critical') + n('high')) {
    const known = ['critical', 'high'].every((s) => !n(s) || r.counts[`${s}_fixable`] != null);
    parts.push(known ? t('Critical and high ones with a fix: {count}.', { count: number(n('critical_fixable') + n('high_fixable')) }) : t('Whether there is a fix is unknown.'));
  }
  if (r.stale) parts.push(t('The evidence is not current.'));
  return parts.join(' ');
}

function render({ data }) {
  const { all } = data.view;
  // Backups and updates are evidence too, but no findings.
  const scans = all.findings.filter((r) => severities.some((s) => s in r.counts));
  if (!scans.length) return card(t('Findings'), sentence(t('There are no scan results for the company.')));
  return scans.map((r) => {
    const targets = all.affected.filter((a) => a.category === r.category);
    return card(r.label, sentence(scan(r)),
      targets.length ? details(`targets ${r.category}`, t('Affected systems ({count})', { count: targets.length }), table([[t('System'), (a) => a.name], ...columns], targets)) : null,
      r.history.length > 1 ? details(`history ${r.category}`, t('History ({count})', { count: r.history.length }), table([[t('Date'), (d) => day(d.date)], ...columns], r.history)) : null);
  });
}

export const findings = { title: t('Findings'), render };

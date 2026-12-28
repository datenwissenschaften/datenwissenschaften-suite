// Alerts: one line per rule and agent. "Seen" hides it until a newer alert arrives, "All seen" hides every new one.

import { api } from '../bridge.js';
import { locale, t } from '../i18n.js';
import { h, age, attempt, card, collected, details, number, table } from '../ui.js';

export function groupRow(g, withSeen = true) {
  const span = g.alerts.length > 1 ? [` · ${t('first')} `, new Date(g.first).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' }), `, ${t('newest')} `, age(g.newest)] : [' · ', age(g.newest)];
  return h('div', { class: 'group' },
    details(`${g.rule}|${g.agent}`,
      [h('span', { class: `level ${g.level >= 12 ? 'is-bad' : ''}` }, g.level), h('strong', {}, g.description), h('span', { class: 'muted' }, ` ${g.agent} · ${t('rule {rule}', { rule: g.rule })} · ${g.alerts.length}×`, span, g.new && g.new < g.alerts.length ? ` · ${t('{count} new', { count: g.new })}` : '')],
      h('ul', { class: 'events' }, g.alerts.map((a) => h('li', {}, h('div', { class: 'muted' }, new Date(a.at).toLocaleString(locale()), ' · ', a.location), h('pre', {}, a.text))))),
    withSeen && g.new ? h('button', { class: 'btn', onclick: () => attempt(() => api.alertsSeen([g])) }, t('Seen')) : null);
}

function render({ data }) {
  const { all, wazuh, sources } = data.view;
  const [fresh, seen] = [all.alerts.filter((g) => g.new), all.alerts.filter((g) => !g.new)];
  // Without a readable, current file "no alerts" would be a guess.
  const known = sources.some((s) => s.key === 'status/wazuh-alerts' && s.state === 'fresh');
  return [
    h('section', { class: 'card' },
      h('div', { class: 'card-head' }, h('h3', {}, t('New alerts, level 10 and above, last 7 days')),
        fresh.length ? h('button', { class: 'btn', onclick: () => attempt(() => api.alertsSeen(fresh)) }, t('All seen')) : null),
      fresh.length ? fresh.map((g) => groupRow(g)) : h('p', { class: 'hint pad' }, known ? t('No new alerts.') : t('Unknown: the alerts are missing, late or unreadable.'))),
    seen.length ? card(`${t('Seen')} (${seen.length})`, seen.map((g) => groupRow(g))) : null,
    wazuh.map((w) => h('p', { class: 'hint' }, `${t('{total} alerts at level 7 and above in {events} events since {date}, collected', { total: number(w.total), events: number(w.events), date: new Date(w.since).toLocaleString(locale()) })} `, age(w.at, w.stale))),
    card(t('Top rules, last 24 hours'), table([
      [t('Level'), (r) => r.level, 'num'], [t('Rule'), (r) => r.description], [t('Agents'), (r) => Object.entries(r.agents).map(([a, n]) => `${a} ${n}×`).join(', ')], [t('Count'), (r) => number(r.count), 'num'],
    ], all.rules)),
    card(t('Alerts per agent, last 24 hours'), table([['Agent', (r) => r.agent], [t('Alerts'), (r) => number(r.count), 'num'], collected], all.agent_counts)),
  ];
}

export const alerts = { title: t('Alerts'), render };

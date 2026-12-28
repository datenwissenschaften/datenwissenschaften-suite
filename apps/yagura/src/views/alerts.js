// Alerts: one line per rule and agent. "Seen" hides it until a newer alert arrives.

import { api } from '../bridge.js';
import { h, age, attempt, card, collected, details, number, table } from '../ui.js';

export function groupRow(g, withSeen = true) {
  const span = g.alerts.length > 1 ? [' · first ', new Date(g.first).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' }), ', newest ', age(g.newest)] : [' · ', age(g.newest)];
  return h('div', { class: 'group' },
    details(`${g.rule}|${g.agent}`,
      [h('span', { class: `level ${g.level >= 12 ? 'is-bad' : ''}` }, g.level), h('strong', {}, g.description), h('span', { class: 'muted' }, ` ${g.agent} · rule ${g.rule} · ${g.alerts.length}×`, span, g.new && g.new < g.alerts.length ? ` · ${g.new} new` : '')],
      h('ul', { class: 'events' }, g.alerts.map((a) => h('li', {}, h('div', { class: 'muted' }, new Date(a.at).toLocaleString(), ' · ', a.location), h('pre', {}, a.text))))),
    withSeen && g.new ? h('button', { class: 'btn', onclick: () => attempt(() => api.alertSeen(g)) }, 'Seen') : null);
}

function render({ data }) {
  const { all, wazuh, sources } = data.view;
  const [fresh, seen] = [all.alerts.filter((g) => g.new), all.alerts.filter((g) => !g.new)];
  // Without a readable, current file "no alerts" would be a guess.
  const known = sources.some((s) => s.key === 'status/wazuh-alerts' && s.state === 'fresh');
  return [
    card('New alerts, level 10 and above, last 7 days',
      fresh.length ? fresh.map((g) => groupRow(g)) : h('p', { class: 'hint pad' }, known ? 'No new alerts.' : 'Unknown: the alerts are missing, late or unreadable.')),
    seen.length ? card(`Seen (${seen.length})`, seen.map((g) => groupRow(g))) : null,
    wazuh.map((w) => h('p', { class: 'hint' }, `${number(w.total)} alerts at level 7 and above in ${number(w.events)} events since ${new Date(w.since).toLocaleString()}, collected `, age(w.at, w.stale))),
    card('Top rules, last 24 hours', table([
      ['Level', (r) => r.level, 'num'], ['Rule', (r) => r.description], ['Agents', (r) => Object.entries(r.agents).map(([a, n]) => `${a} ${n}×`).join(', ')], ['Count', (r) => number(r.count), 'num'],
    ], all.rules)),
    card('Alerts per agent, last 24 hours', table([['Agent', (r) => r.agent], ['Alerts', (r) => number(r.count), 'num'], collected], all.agent_counts)),
  ];
}

export const alerts = { title: 'Alerts', render };

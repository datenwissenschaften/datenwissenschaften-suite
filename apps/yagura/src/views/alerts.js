// Alerts from level 10: one line per rule and device. "Seen" hides it until a newer alert arrives.

import { api } from '../bridge.js';
import { locale, t } from '../i18n.js';
import { h, age, attempt, card, details, sentence } from '../ui.js';

const time = (at) => new Date(at).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });

function groupRow(g) {
  return h('div', { class: 'group' },
    details(`${g.rule}|${g.agent}`,
      [h('span', { class: `level ${g.level >= 12 ? 'is-bad' : ''}` }, g.level), h('strong', {}, g.description), h('span', { class: 'muted' }, ` ${g.agent} · ${g.alerts.length}× · `, age(g.newest))],
      h('p', { class: 'hint' }, `${t('rule {rule}', { rule: g.rule })} · ${t('Original entries from the log')}`),
      h('ul', { class: 'events' }, g.alerts.map((a) => h('li', {}, h('div', { class: 'muted' }, time(a.at), ' · ', a.location), h('pre', {}, a.text))))),
    g.new ? h('button', { class: 'btn', onclick: () => attempt(() => api.alertsSeen([g])) }, t('Seen')) : null);
}

function render({ data }) {
  const { all, sources } = data.view;
  const [fresh, seen] = [all.alerts.filter((g) => g.new), all.alerts.filter((g) => !g.new)];
  // Without a readable, current file "no alerts" would be a guess.
  const known = sources.some((s) => s.key === 'status/wazuh-alerts' && s.state === 'fresh');
  return [
    h('section', { class: 'card' },
      h('div', { class: 'card-head' }, h('h3', {}, t('New alerts, level 10 and above, last 7 days')),
        fresh.length ? h('button', { class: 'btn', onclick: () => attempt(() => api.alertsSeen(fresh)) }, t('All seen')) : null),
      fresh.length ? fresh.map(groupRow) : sentence(known ? t('No new alerts.') : t('Unknown: the alerts are missing, late or unreadable.'), !known),
      seen.length ? details('seen', t('Already seen ({count})', { count: seen.length }), seen.map(groupRow)) : null),
  ];
}

export const alerts = { title: t('Alerts'), render };

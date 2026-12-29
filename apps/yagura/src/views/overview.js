// Overview: what needs attention, the evidence in one sentence, and the company's deadlines.

import { deadlines } from './deadlines.js';
import { t } from '../i18n.js';
import { h, age, badge, card, details, sentence, table } from '../ui.js';

const words = { fresh: 'current', late: 'late', future: 'dated ahead', missing: 'missing', unreadable: 'unreadable' };

function render({ data, show }) {
  const { attention, sources } = data.view;
  const list = attention.length
    ? h('div', { class: 'list' }, attention.map((a) => h('button', { class: `list-row is-${a.level}`, onclick: () => show(a.screen) },
        h('span', { class: 'dot', 'aria-hidden': 'true' }), h('strong', {}, a.text), h('span', { class: 'muted detail' }, a.detail), a.at ? age(a.at) : null)))
    : sentence(t('Nothing needs to be done.'));
  const current = sources.filter((s) => s.state === 'fresh').length;
  return [
    data.problem ? h('p', { class: 'error-text' }, data.problem) : null,
    card(attention.length ? `${t('Needs attention')} (${attention.length})` : t('Needs attention'), list),
    deadlines(data.view.all.deadlines),
    card(t('Evidence'),
      sentence(sources.length ? t('Current evidence: {current} of {total}.', { current, total: sources.length }) : t('Choose the evidence folder in Settings.')),
      sources.length ? details('sources', t('Show details'), table([
        [t('Evidence'), (s) => (s.host ? `${s.label} · ${s.host}` : s.label)],
        [t('State'), (s) => badge(s.state === 'late' && s.key.startsWith('evidence/') ? 'old' : words[s.state], ['current'])],
        [t('Collected'), (s) => [age(s.at), s.state === 'unreadable' ? h('div', { class: 'muted' }, s.detail) : null]],
      ], sources)) : null),
  ];
}

export const overview = { title: t('Overview'), render };

// Overview: what needs attention, and how old every category of evidence is.

import { deadlines } from './iso.js';
import { t } from '../i18n.js';
import { h, age, badge, card, table } from '../ui.js';

const words = { fresh: 'current', late: 'late', future: 'dated ahead', missing: 'missing', unreadable: 'unreadable' };

function render({ data, show }) {
  const { attention, sources } = data.view;
  const list = attention.length
    ? h('div', { class: 'list' }, attention.map((a) => h('button', { class: `list-row is-${a.level}`, onclick: () => show(a.screen) },
        h('span', { class: 'dot', 'aria-hidden': 'true' }), h('strong', {}, a.text), h('span', { class: 'muted detail' }, a.detail), a.at ? age(a.at) : null)))
    : h('p', { class: 'hint pad' }, t('Nothing. All expected evidence is current.'));
  return [
    data.problem ? h('p', { class: 'error-text' }, data.problem) : null,
    card(attention.length ? `${t('Needs attention')} (${attention.length})` : t('Needs attention'), list),
    card(t('Evidence'), table([
      [t('Category'), (s) => (s.host ? `${s.key} · ${s.host}` : s.key)],
      [t('State'), (s) => badge(s.state === 'late' && s.key.startsWith('evidence/') ? 'old' : words[s.state], ['current'])],
      [t('Collected'), (s) => age(s.at)],
      [t('Expected'), (s) => (s.hours ? t('every {span}', { span: s.hours % 24 ? `${s.hours} h` : `${s.hours / 24} d` }) : t('not expected'))],
      ['', (s) => h('span', { class: 'muted' }, s.detail)],
    ], sources, t('Choose the evidence folder in Settings.'))),
    deadlines(data.view.all.deadlines, t('Deadlines')),
  ];
}

export const overview = { title: t('Overview'), render };

// ISO: one short statement per topic for the certification scope, made from the evidence in Rust. No tables.

import { t } from '../i18n.js';
import { h, badge, card, proof, sentence } from '../ui.js';

const verdicts = { ok: 'in order', warn: 'to do', unknown: 'not proven' };

function render({ data, show }) {
  const { scope, statements } = data.view;
  if (!scope.length) {
    return h('div', { class: 'empty' }, h('p', {}, t('No names are in scope yet.')), h('button', { class: 'btn primary', onclick: () => show('settings') }, t('Open Settings')));
  }
  return [
    card(t('Status of the technical evidence (ISO/IEC 27001:2022)'),
      sentence(t('The statements cover only the scope of the ISMS and describe what the evidence shows. They do not replace an audit.')),
      statements.map((s) => h('article', { class: 'statement' },
        h('div', { class: 'statement-head' }, h('strong', {}, s.title), h('span', { class: 'muted' }, s.reference), badge(verdicts[s.verdict], ['in order'])),
        h('p', {}, s.text),
        s.evidence.length ? h('div', { class: 'proofs' }, h('span', { class: 'muted' }, `${t('Evidence')}: `), s.evidence.map((e) => proof(e.key, e.label))) : null))),
  ];
}

export const iso = { title: 'ISO', render };

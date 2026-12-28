// Register: the ISMS register from CISO Assistant, read only.

import { h, age, badge, card, link, number, table } from '../ui.js';

const good = ['compliant', 'not_applicable', 'active', 'deprecated'];
const result = (text) => badge(text, good, ['non_compliant']);

function render({ data }) {
  const registers = data.view.register;
  if (!registers.length) return h('p', { class: 'empty' }, 'No readable register (status/ciso.json) in the evidence folder.');
  return registers.map((r) => {
    const open = r.requirements.filter((q) => q.open).length;
    return [
      h('p', { class: 'hint' }, 'Collected ', age(r.at, r.stale), r.url ? [' · ', link(r.url, 'Open the register')] : null),
      card('Assessments', table([
        ['Assessment', (a) => a.name], ['Framework', (a) => a.framework], ['Requirements', (a) => number(a.total), 'num'],
        ['Results', (a) => h('div', { class: 'badges' }, Object.entries(a.by_result).map(([name, n]) => h('span', {}, result(name), ` ${number(n)}`)))],
      ], r.assessments)),
      card(`Requirements (${open} open)`, table([
        ['Ref', (q) => q.ref], ['Requirement', (q) => q.name], ['Result', (q) => result(q.result)], ['Note', (q) => q.note], ['Assessment', (q) => q.assessment],
      ], r.requirements)),
      card('Risks', table([['Risk', (k) => k.name], ['Current', (k) => k.current ?? '–'], ['Residual', (k) => k.residual ?? '–'], ['Treatment', (k) => k.treatment ?? '–']], r.risks)),
      card('Controls', table([
        ['Control', (c) => c.name], ['Status', (c) => badge(c.status, good)], ['Due', (c) => (c.overdue ? h('span', { class: 'bad-text' }, `${c.due}, overdue`) : (c.due ?? '–'))],
      ], r.controls)),
    ];
  });
}

export const register = { title: 'Register', render };

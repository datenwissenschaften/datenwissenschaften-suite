// Deadlines: a line each for what someone has to do. Certificates renew themselves, so they are one sentence.

import { t } from '../i18n.js';
import { h, card, day, kind, sentence, term } from '../ui.js';

const daysLeft = (date) => Math.round((Date.parse(date) - Date.parse(new Date().toISOString().slice(0, 10))) / 86400000);

function left(date) {
  const days = daysLeft(date); // '1 days' is only a key of its own because German has a singular here
  return h('span', { class: days < 0 ? 'bad-text' : days <= 30 ? 'warn-text' : 'muted' }, days < 0 ? t('overdue') : days === 1 ? t('1 days') : t('{count} days', { count: days }));
}

export function deadlines(rows) {
  const certificates = rows.filter((r) => r.kind === 'certificate');
  const dated = rows.filter((r) => r.kind !== 'certificate' && (r.date || r.error));
  const failed = certificates.filter((r) => r.error);
  const next = certificates.filter((r) => r.date)[0];
  const stale = rows.some((r) => r.stale);
  return card(t('Deadlines'),
    dated.length ? h('div', { class: 'list' }, dated.map((r) => h('div', { class: 'list-row is-plain' },
      h('strong', {}, term(r.name)), h('span', { class: 'muted detail' }, r.name === r.kind ? '' : kind(r.kind)),
      r.error ? h('span', { class: 'warn-text' }, r.error) : [h('span', {}, day(r.date)), left(r.date)]))) : null,
    next ? sentence(t('Valid certificates: {count}. The next one to renew is {name}, by {date}.', { count: certificates.length - failed.length, name: next.name, date: day(next.date) })) : null,
    failed.length ? sentence(t('Certificates that could not be checked: {names}.', { names: failed.map((r) => r.name).join(', ') }), true) : null,
    !dated.length && !certificates.length ? sentence(t('No deadlines are known.')) : null,
    stale ? sentence(t('The evidence is not current.'), true) : null);
}

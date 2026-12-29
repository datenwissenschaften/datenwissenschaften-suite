// Deadlines: a line each for what someone has to do. Certificates renew themselves, so they are one sentence.

import { t } from '../i18n.js';
import { h, card, day, kind, proof, sentence, term } from '../ui.js';

const daysLeft = (date) => Math.round((Date.parse(date) - Date.parse(new Date().toISOString().slice(0, 10))) / 86400000);

function left(date) {
  const days = daysLeft(date); // '1 days' is only a key of its own because German has a singular here
  return h('span', { class: days < 0 ? 'bad-text' : days <= 30 ? 'warn-text' : 'muted' }, days < 0 ? t('overdue') : days === 1 ? t('1 days') : t('{count} days', { count: days }));
}

/** What the deadline is for. The ISMS's own have English names in the evidence. */
const why = {
  'Access and supplier reviews': t('Check who has access to what, and whether the suppliers are still safe enough.'),
  'Internal audit': t('Check whether the ISMS meets its own rules and ISO/IEC 27001.'),
  'Management review': t('Management assesses how well the ISMS works and decides on improvements.'),
  'security.txt': t('File on the website with the contact for security reports. Check the contact and renew the date before it expires.'),
  registration: t('The domain must be renewed by then, or its website and e-mail stop working.'),
};
const reason = (r) => (Object.hasOwn(why, r.name) ? why[r.name] : Object.hasOwn(why, r.kind) ? why[r.kind] : '');

export function deadlines(rows) {
  const certificates = rows.filter((r) => r.kind === 'certificate');
  const dated = rows.filter((r) => r.kind !== 'certificate' && (r.date || r.error));
  const failed = certificates.filter((r) => r.error);
  const next = certificates.filter((r) => r.date)[0];
  const stale = rows.some((r) => r.stale);
  return card(t('Deadlines'),
    dated.length ? h('div', { class: 'list' }, dated.map((r) => h('div', { class: 'list-row is-plain' },
      h('div', { class: 'detail' }, h('strong', {}, term(r.name)), h('span', { class: 'muted' }, r.name === r.kind ? '' : `  ${kind(r.kind)}`), h('div', { class: 'muted why' }, reason(r), ' ', proof(r.name, t('Show evidence')))),
      r.error ? h('span', { class: 'warn-text' }, r.error) : [h('span', {}, day(r.date)), left(r.date)]))) : null,
    next ? sentence(t('Valid certificates: {count}. The next one to renew is {name}, by {date}.', { count: certificates.length - failed.length, name: next.name, date: day(next.date) }) + ' ' + t('Certificates encrypt the connection to a website.')) : null,
    failed.length ? sentence(t('Certificates that could not be checked: {names}.', { names: failed.map((r) => r.name).join(', ') }), true) : null,
    !dated.length && !certificates.length ? sentence(t('No deadlines are known.')) : null,
    stale ? sentence(t('The evidence is not current.'), true) : null);
}

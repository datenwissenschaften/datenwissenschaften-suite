// The panel for one todo. Closing it saves; what someone else changed meanwhile is shown and never overwritten unasked.

import { api } from './bridge.js';
import { t } from './i18n.js';
import { merge } from './merge.js';
import { areas, columns, day, h, options, toast, whos } from './ui.js';

const panel = document.getElementById('editor');
const names = { title: t('Title'), column: t('Column'), who: t('Who'), area: t('Area'), due: t('Deadline'), from: t('Waits until'), waiting_for: t('Waits for'), done_when: t('Done when'), notes: t('Notes') };
/** The todo that is open: { card, field(name) }. */
let open = null;
let saved = () => {};

export const onSaved = (fn) => (saved = fn);
export const openId = () => open?.card.id;

function values() {
  const todo = { ...open.card.todo };
  for (const name of Object.keys(names)) {
    const value = open.fields[name].value.trim();
    if (value) todo[name] = value;
    else delete todo[name];
  }
  todo.notes ??= '';
  todo.title ??= '';
  if (open.approve) todo.approval = open.approve.checked ? 'given' : 'needed';
  return todo;
}

const same = (a, b) => Object.keys({ ...a, ...b }).every((key) => (a[key] ?? '') === (b[key] ?? ''));

/** Saves `mine`, made from `card`; when the file changed meanwhile without a clash, saves both changes. */
export async function save(card, mine) {
  try {
    await api.save(card, mine);
  } catch (refused) {
    const both = refused.kind === 'changed' && merge(card.todo, mine, refused.current.todo);
    if (!both || both.clash.length) throw { ...refused, ...both };
    await api.save(refused.current, both.todo);
  }
}

/** Saves when something was changed. False when that was refused; the panel then stays, as it does for `next`. */
export async function close(next = false) {
  if (!open) return true;
  const { card } = open;
  const todo = values();
  const changed = !same(todo, card.todo);
  if (changed) {
    try {
      await save(card, todo);
    } catch (refused) {
      if (open?.card === card) explain(refused);
      return false;
    }
  }
  if (next && !changed) return true;
  if (!next && open?.card === card) discard();
  await saved(card.id);
  return true;
}

export function discard() {
  open = null;
  panel.hidden = true;
  panel.replaceChildren();
}

function explain(refused) {
  if (refused.kind === 'reason') {
    note(t('Who or what does it wait for, or until when?'));
    return open.fields.waiting_for.focus();
  }
  if (refused.kind === 'full') return note(t('Today is full. Move another todo back first.'));
  if (refused.kind !== 'changed') return note(refused.message ?? String(refused));
  const theirs = refused.current;
  const words = (name) => ({ column: columns, who: whos, area: areas })[name]?.[theirs.todo[name]] ?? theirs.todo[name] ?? t('(empty)');
  note(
    t('This todo was changed meanwhile. The other version says:'),
    h('dl', {}, refused.clash.map((name) => [h('dt', {}, names[name] ?? name), h('dd', {}, words(name) || t('(empty)'))])),
    h('div', { class: 'actions' },
      h('button', { class: 'btn', type: 'button', onclick: () => keep(theirs, refused.todo) }, t('Keep mine')),
      h('button', { class: 'btn', type: 'button', onclick: () => edit(theirs) }, t('Take the other'))));
}

async function keep(theirs, todo) {
  const { card } = open;
  try {
    await save(theirs, todo);
  } catch (refused) {
    return explain(refused);
  }
  discard();
  await saved(card.id);
}

const note = (...content) => {
  const el = panel.querySelector('.note');
  el.replaceChildren(...content);
  el.hidden = false;
  el.scrollIntoView({ block: 'nearest' });
};

/** `column`: where it was to go when it needed more words first. */
export function edit(card, column = card.todo.column) {
  const { todo } = card;
  const fields = {
    title: h('textarea', { rows: 2, class: 'title' }),
    column: h('select', {}, options(columns, column)),
    who: h('select', {}, options(whos, todo.who)),
    area: h('select', {}, options(areas, todo.area)),
    due: h('input', { type: 'date' }),
    from: h('input', { type: 'date' }),
    waiting_for: h('input', {}),
    done_when: h('input', {}),
    notes: h('textarea', { rows: 8 }),
  };
  for (const name of ['title', 'due', 'from', 'waiting_for', 'done_when', 'notes']) fields[name].value = todo[name] ?? '';
  // A title is one line, however long.
  fields.title.addEventListener('input', () => (fields.title.value = fields.title.value.replace(/\s*\n\s*/g, ' ')));
  const waits = () => [fields.from, fields.waiting_for].forEach((f) => (f.closest('label').hidden = fields.column.value !== 'waiting'));
  const field = (name) => h('label', {}, h('span', {}, names[name]), fields[name]);
  const approve = todo.approval && h('input', { type: 'checkbox', checked: todo.approval === 'given' });
  panel.replaceChildren(
    h('form', { onsubmit: (e) => (e.preventDefault(), close()) },
      h('div', { class: 'note', role: 'alert', hidden: true }),
      field('title'),
      h('div', { class: 'row' }, field('column'), field('who'), field('area')),
      h('div', { class: 'row' }, field('due'), field('from')),
      field('waiting_for'),
      field('done_when'),
      approve && h('label', { class: 'check' }, approve, h('span', {}, t('Claude may do this'))),
      todo.original && h('p', { class: 'hint' }, t('Your words: {words}', { words: todo.original })),
      field('notes'),
      h('p', { class: 'hint' }, t('Created {day}', { day: day(todo.created) }), ' · ', h('span', { class: 'path' }, `${card.id}.md`)),
      h('div', { class: 'actions' },
        h('button', { class: 'btn primary', title: 'Esc' }, t('Save and close')),
        h('button', { class: 'btn', type: 'button', onclick: () => (discard(), saved(card.id)) }, t('Discard changes')))));
  open = { card, fields, approve };
  fields.column.addEventListener('change', waits);
  waits();
  panel.hidden = false;
  if (column === 'waiting' && todo.column !== 'waiting') explain({ kind: 'reason' });
  else fields.title.focus();
}

/** A fresh version of the open todo: taken over while nothing was typed. */
export function renew(card) {
  if (!open || card.rev === open.card.rev || !same(values(), open.card.todo)) return;
  edit(card);
  toast(t('This todo was just changed'));
}

// The panel for one todo, always open. What someone else changed meanwhile is shown and never overwritten unasked.

import { api } from './bridge.js';
import { t } from './i18n.js';
import { merge } from './merge.js';
import { areas, columns, day, h, options, toast, whos } from './ui.js';

const panel = document.getElementById('editor');
const names = { title: t('Title'), column: t('Column'), who: t('Who'), area: t('Area'), due: t('Must be done by (optional)'), from: t('Bring it back on (optional)'), waiting_for: t('Who or what are you waiting for?'), notes: t('Notes') };
/** The todo that is open: { card, fields, approve, newer }; `newer` is its file when that changed while something was typed. */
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

/** Saves when something was changed; the todo stays open. False when that was refused. */
export async function store() {
  if (!open) return true;
  const { card } = open;
  const todo = values();
  if (same(todo, card.todo)) return true;
  try {
    await save(card, todo);
  } catch (refused) {
    if (open?.card === card) explain(refused);
    return false;
  }
  if (open?.card === card) settle({ ...card, todo });
  await saved();
  return true;
}

/** What was typed is saved now; the next `renew` brings the file as it is. */
function settle(card) {
  open.card = card;
  open.newer = null;
  panel.querySelector('.note').hidden = true;
}

/** Saves and says so. */
export const submit = async () => (await store()) && toast(t('Saved'));

/** Empties the panel, for a board without todos. */
export function clear() {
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
  try {
    await save(theirs, todo);
  } catch (refused) {
    return explain(refused);
  }
  edit({ ...theirs, todo });
  await saved();
}

const note = (...content) => {
  const el = panel.querySelector('.note');
  el.replaceChildren(...content);
  el.hidden = false;
  el.scrollIntoView({ block: 'nearest' });
};

/** The files the notes name, to click. */
async function showFiles(el, notes) {
  const text = notes.value;
  const links = text.includes('`') ? await api.links(text) : [];
  // An older answer must not replace a newer one.
  if (text !== notes.value) return;
  el.hidden = !links.length;
  el.replaceChildren(...links.map(({ text, path }) => h('button', { class: 'link', type: 'button', title: path, onclick: () => api.openFile(text).catch((e) => toast(e, 'error')) }, text)));
}

/** `column`: where it was to go when it needed more words first. `focus`: the field to type in, none when nobody asked for this todo. */
export function edit(card, { column = card.todo.column, focus = 'title' } = {}) {
  const { todo } = card;
  const fields = {
    title: h('textarea', { rows: 2, class: 'title' }),
    column: h('select', {}, options(columns, column)),
    who: h('select', {}, options(whos, todo.who)),
    area: h('select', {}, options(areas, todo.area)),
    due: h('input', { type: 'date' }),
    from: h('input', { type: 'date' }),
    waiting_for: h('input', { placeholder: t('e.g. a reply from the tax office') }),
    notes: h('textarea', { rows: 8 }),
  };
  for (const name of ['title', 'due', 'from', 'waiting_for', 'notes']) fields[name].value = todo[name] ?? '';
  // A title is one line, however long.
  fields.title.addEventListener('input', () => (fields.title.value = fields.title.value.replace(/\s*\n\s*/g, ' ')));
  const waits = () => [fields.from, fields.waiting_for].forEach((f) => (f.closest('label').hidden = fields.column.value !== 'waiting'));
  const field = (name) => h('label', {}, h('span', {}, names[name]), fields[name]);
  const files = h('div', { class: 'files', hidden: true });
  fields.notes.addEventListener('input', () => showFiles(files, fields.notes));
  showFiles(files, fields.notes);
  const approve = todo.approval && h('input', { type: 'checkbox', checked: todo.approval === 'given' });
  panel.replaceChildren(
    h('form', { onsubmit: (e) => (e.preventDefault(), submit()) },
      h('div', { class: 'note', role: 'alert', hidden: true }),
      field('title'),
      h('div', { class: 'row' }, field('column'), field('who'), field('area')),
      field('waiting_for'),
      field('from'),
      field('due'),
      approve && h('label', { class: 'check' }, approve, h('span', {}, t('Claude may do this'))),
      todo.original && h('p', { class: 'hint' }, t('Your words: {words}', { words: todo.original })),
      field('notes'),
      files,
      h('p', { class: 'hint' }, t('Created {day}', { day: day(todo.created) }), ' · ', h('span', { class: 'path' }, `${card.id}.md`)),
      h('div', { class: 'actions' },
        h('button', { class: 'btn primary', title: 'Esc' }, t('Save')),
        h('button', { class: 'btn', type: 'button', onclick: () => edit(open.newer ?? open.card) }, t('Discard changes')))));
  open = { card, fields, approve };
  fields.column.addEventListener('change', waits);
  waits();
  panel.hidden = false;
  if (column === 'waiting' && todo.column !== 'waiting') explain({ kind: 'reason' });
  else fields[focus]?.focus();
}

/** A fresh version of the open todo, or none when it is gone: taken over while nothing was typed. True when the panel can show another one. */
export function renew(card) {
  if (!open) return true;
  if (card?.rev === open.card.rev) return false;
  if (!same(values(), open.card.todo)) {
    open.newer = card;
    return false;
  }
  if (!card) return true;
  if (same(card.todo, open.card.todo)) {
    open.card = card;
    open.newer = null;
    return false;
  }
  const typing = panel.contains(document.activeElement);
  const focus = typing ? (Object.keys(open.fields).find((name) => open.fields[name] === document.activeElement) ?? 'title') : null;
  edit(card, { focus });
  return false;
}

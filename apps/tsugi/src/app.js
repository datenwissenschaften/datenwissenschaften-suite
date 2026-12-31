// The board: six columns, moved by mouse or keyboard.

import '@fontsource-variable/inter';
import './styles.css';
import { api } from './bridge.js';
import * as editor from './editor.js';
import { t, translatePage } from './i18n.js';
import { areas, columns, day, h, moment, options, source, toast, whos } from './ui.js';

const $ = (id) => document.getElementById(id);
const order = Object.keys(columns);
let data = null;
let drawn = '';
let dragged = null;

const find = (id) => data?.board?.cards.find((c) => c.id === id);
const place = (card) => ['today', 'doing'].includes(card.todo.column) && card.todo.who !== 'claude';

/** The first of these is open when nothing else is. */
const first = ['today', 'doing', 'ready', 'waiting', 'inbox', 'done'];

/** Fetches and draws again, unless nothing changed or a card is being dragged. One todo is always open. */
async function reload() {
  const fresh = await api.board();
  const text = JSON.stringify(fresh);
  if (dragged) return;
  if (text !== drawn) {
    drawn = text;
    data = fresh;
    draw();
  }
  if (editor.renew(find(editor.openId()))) {
    const cards = data.board?.cards ?? [];
    const next = first.map((name) => cards.find((c) => c.todo.column === name)).find(Boolean);
    if (next) editor.edit(next, { focus: null });
    else editor.clear();
  }
  mark();
}

/** Shows on the board which todo is open. */
function mark() {
  for (const el of document.querySelectorAll('.card[data-id]')) el.setAttribute('aria-current', el.dataset.id === editor.openId());
}

function draw() {
  const { folder, board, problem, update } = data;
  const focused = document.activeElement?.dataset?.id;
  $('btn-update').hidden = !update;
  if (update) $('btn-update').textContent = t('Restart to update to {version}', { version: update });
  $('btn-settings').hidden = !folder;
  const failing = data.servers[2].error ? t('Servers: {problem}', { problem: data.servers[2].error }) : data.mail[1].error && t('Mail: {problem}', { problem: data.mail[1].error });
  $('btn-settings').textContent = failing ? `⚠ ${t('Settings')}` : t('Settings');
  $('btn-settings').title = failing || '';
  $('quick').hidden = !board;
  $('problem').hidden = !problem;
  $('problem').textContent = problem ?? '';
  if (!board) {
    const text = t('Tsugi keeps every todo as a small text file. Choose the folder for them.');
    $('board').replaceChildren(h('div', { class: 'empty' }, h('p', {}, text), h('button', { class: 'btn primary', onclick: pick }, t('Choose a folder'))));
    return;
  }
  const scrolled = [...document.querySelectorAll('.cards')].map((el) => el.scrollTop);
  $('board').replaceChildren(...order.map((name) => column(name, board)));
  document.querySelectorAll('.cards').forEach((el, i) => (el.scrollTop = scrolled[i] ?? 0));
  if (focused) focus(focused);
}

function column(name, board) {
  const cards = board.cards.filter((c) => c.todo.column === name);
  // What is in progress still takes its place in today.
  const taken = name === 'today' ? board.cards.filter(place).length : 0;
  const count = name === 'today' ? t('{count} of {places}', { count: taken, places: data.places }) : cards.length;
  const el = h('section', { class: `column is-${name}`, 'aria-label': columns[name] },
    h('h2', {}, columns[name], h('span', { class: `count ${taken > data.places ? 'is-over' : ''}` }, String(count))),
    h('div', { class: 'cards' },
      name === 'inbox' && board.broken.map((b) => h('div', { class: 'card is-broken' }, h('strong', {}, t('{file} can’t be read', { file: b.file })), h('p', { class: 'meta' }, b.error))),
      cards.map(card),
      name === 'done' && cards.length > 0 && h('p', { class: 'hint' }, t('The last 7 days'))));
  el.addEventListener('dragover', (e) => {
    if (!dragged) return;
    e.preventDefault();
    el.classList.add('is-target');
  });
  el.addEventListener('dragleave', (e) => el.contains(e.relatedTarget) || el.classList.remove('is-target'));
  el.addEventListener('drop', (e) => {
    e.preventDefault();
    const card = dragged;
    dragged = null;
    el.classList.remove('is-target');
    if (card) move(card, name);
  });
  return el;
}

function card(c) {
  const { todo } = c;
  const late = todo.due && todo.due <= data.today && todo.column !== 'done';
  const waits = todo.column === 'waiting';
  const allowed = todo.approval === 'given' && todo.column !== 'done';
  const act = (fn) => (e) => (e.stopPropagation(), fn());
  const el = h('article', { class: `card ${todo.rejected ? 'is-rejected' : ''} ${allowed ? 'is-allowed' : ''}`, 'data-id': c.id, tabIndex: 0, draggable: true, onclick: () => open(c) },
    h('strong', {}, todo.title),
    h('p', { class: 'meta' },
      h('span', { class: `who is-${todo.who}` }, whos[todo.who]),
      h('span', {}, areas[todo.area]),
      source(todo.source) && h('span', {}, source(todo.source)),
      todo.due && todo.column !== 'done' && h('span', { class: late ? 'is-late' : '' }, t('due {day}', { day: day(todo.due) })),
      todo.count && todo.column !== 'done' && h('span', {}, t('failed {count}×, last {time}', { count: todo.count, time: moment(todo.last) })),
      todo.client_mails && h('span', {}, t('{count} mails', { count: todo.client_mails })),
      waits && todo.waiting_for && h('span', {}, t('for {whom}', { whom: todo.waiting_for })),
      waits && todo.from && h('span', {}, t('until {day}', { day: day(todo.from) })),
      todo.rejected && h('span', {}, t('rejected'))),
    allowed && h('p', { class: 'allowed' }, '✓ ', t('Claude may do this')),
    todo.column === 'inbox' && h('div', { class: 'actions' },
      h('button', { class: 'btn', onclick: act(() => move(c, 'ready')) }, '✓ ', t('Accept')),
      h('button', { class: 'btn', onclick: act(() => save(c, { column: 'done', rejected: 'yes' })) }, '✗ ', t('Reject'))),
    todo.approval === 'needed' && ['ready', 'today', 'doing'].includes(todo.column) && h('div', { class: 'actions' },
      h('span', { class: 'ask' }, t('Claude needs your OK')),
      h('button', { class: 'btn', onclick: act(() => save(c, { approval: 'given' })) }, t('Allow'))));
  el.addEventListener('dragstart', (e) => {
    dragged = c;
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', todo.title);
  });
  el.addEventListener('dragend', () => {
    dragged = null;
    reload();
  });
  return el;
}

const focus = (id) => document.querySelector(`[data-id="${CSS.escape(id)}"]`)?.focus();

async function open(c) {
  if (editor.openId() === c.id || !(await editor.store())) return;
  editor.edit(find(c.id) ?? c);
  mark();
}

/** True when it was saved. */
async function save(c, change) {
  if (editor.openId() === c.id) {
    if (!(await editor.store())) return false;
    c = find(c.id) ?? c;
  }
  try {
    await editor.save(c, { ...c.todo, ...change });
    await reload();
    focus(c.id);
    return true;
  } catch (refused) {
    await reload();
    if (refused.kind === 'full') makeRoom(c, change);
    else if (refused.kind === 'reason') (await editor.store()) && (editor.edit(find(c.id) ?? c, { column: change.column }), mark());
    else if (refused.kind === 'changed') toast(t('This todo was changed meanwhile. Look at it and try again.'), 'error');
    else toast(refused.message ?? refused, 'error');
    return false;
  }
}

const move = (c, name) => c.todo.column !== name && save(c, { column: name });

/** Today is full: which todo goes back? */
function makeRoom(c, change) {
  const dialog = $('full');
  const back = async (other) => {
    dialog.close();
    if (await save(other, { column: 'ready' })) await save(find(c.id) ?? c, change);
  };
  dialog.replaceChildren(
    h('h3', {}, t('Today is full. Which one goes back to Ready?')),
    h('div', { class: 'choices' }, data.board.cards.filter(place).map((other) => h('button', { class: 'btn', onclick: () => back(other) }, other.todo.title))),
    h('button', { class: 'btn quiet', onclick: () => dialog.close() }, t('None, leave it')));
  dialog.showModal();
}

async function pick() {
  try {
    if ((await editor.store()) && (await api.pickFolder())) await reload();
  } catch (e) {
    toast(e, 'error');
  }
}

function settings() {
  const dialog = $('settings');
  const clients = h('textarea', { rows: 4 });
  clients.value = data.clients.join('\n');
  const [address, login, checks] = data.servers;
  const url = h('input', { type: 'url', placeholder: 'https://', value: address });
  const user = h('input', { value: login ?? '', autocomplete: 'off' });
  const password = h('input', { type: 'password', placeholder: login ? t('stored') : '', autocomplete: 'off' });
  const state = ({ error, at }) => {
    const text = error ? t('The last check failed: {problem}', { problem: error }) : at && t('Last checked {time}', { time: moment(at) });
    return text && h('p', { class: `hint ${error ? 'is-late' : ''}` }, text);
  };
  const mail = h('input', { type: 'checkbox', checked: data.mail[0] });
  const done = async (e) => {
    e.preventDefault();
    try {
      const wanted = [url.value.trim(), user.value.trim()];
      if (wanted[0] !== address || wanted[1] !== (login ?? '') || password.value) await api.setServers(...wanted, password.value);
      await api.setClients(clients.value.split('\n'));
      if (mail.checked !== data.mail[0]) await api.setMail(mail.checked);
      dialog.close();
      await reload();
    } catch (error) {
      toast(error, 'error');
    }
  };
  dialog.replaceChildren(
    h('form', { onsubmit: done },
      h('h3', {}, t('Settings')),
      h('p', { class: 'path' }, data.folder),
      h('button', { class: 'btn', type: 'button', onclick: () => (dialog.close(), pick()) }, t('Choose another folder')),
      h('label', {}, h('span', {}, t('Clients, one per line')), clients),
      h('p', { class: 'hint' }, t('Names, domains or addresses. Notes and mails that have to do with one of them never go to Claude.')),
      h('h4', {}, t('Mail')),
      h('label', { class: 'check' }, mail, h('span', {}, t('Read new mail and propose todos'))),
      h('p', { class: 'hint' }, t('Twice a day Claude sees the text of each new mail, without attachments, and proposes a todo in the inbox. You accept or reject it.')),
      state(data.mail[1]),
      h('h4', {}, t('Servers')),
      h('p', { class: 'hint' }, t('Twice a day, services that keep failing become todos for Claude; a silent server does at once. Only names, counts and times are read.')),
      h('label', {}, h('span', {}, t('Log server')), url),
      h('div', { class: 'row' }, h('label', {}, h('span', {}, t('User')), user), h('label', {}, h('span', {}, t('Password')), password)),
      state(checks),
      h('div', { class: 'actions' },
        h('button', { class: 'btn primary' }, t('Save')),
        h('button', { class: 'btn', type: 'button', onclick: () => dialog.close() }, t('Cancel')))));
  dialog.showModal();
}

async function add(e) {
  e.preventDefault();
  const title = $('quick-title').value.trim();
  if (!title) return;
  const todo = { title, column: 'ready', who: $('quick-who').value, area: $('quick-area').value, source: 'note', created: data.today, notes: '' };
  try {
    const id = await api.add(todo);
    $('quick-title').value = '';
    await reload();
    document.querySelector(`[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'nearest' });
  } catch (refused) {
    toast(refused.message ?? refused, 'error');
  }
}

function keys(e) {
  if (e.key === 'Escape' && editor.openId() && !document.querySelector('dialog[open]')) {
    e.preventDefault();
    return editor.submit();
  }
  if (e.target.closest('input, select, textarea, dialog')) return;
  if (e.key.toLowerCase() === 'n' && !e.ctrlKey && !e.altKey && !e.metaKey) {
    e.preventDefault();
    return $('quick-title').focus();
  }
  const c = find(e.target.dataset?.id);
  const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
  if (!c) {
    if (e.key.startsWith('Arrow')) document.querySelector('.card[data-id]')?.focus();
    return;
  }
  if (e.key === 'Enter') return e.preventDefault(), open(c);
  const at = order.indexOf(c.todo.column);
  if (e.ctrlKey && step) {
    e.preventDefault();
    const name = order[at + step];
    if (name) move(c, name);
  } else if (step) {
    e.preventDefault();
    for (let i = at + step; order[i]; i += step) {
      const next = document.querySelector(`.column.is-${order[i]} .card[data-id]`);
      if (next) return next.focus();
    }
  } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    const all = [...e.target.parentElement.querySelectorAll('.card[data-id]')];
    all[all.indexOf(e.target) + (e.key === 'ArrowDown' ? 1 : -1)]?.focus();
  }
}

function start() {
  translatePage();
  const kept = (name, names, first) => {
    const el = $(`quick-${name}`);
    el.append(...options(names, localStorage.getItem(name) ?? first));
    el.addEventListener('change', () => localStorage.setItem(name, el.value));
  };
  kept('who', whos, 'me');
  kept('area', areas, 'company');
  $('quick').addEventListener('submit', add);
  $('btn-update').addEventListener('click', api.updateNow);
  $('btn-settings').addEventListener('click', settings);
  $('win-min').addEventListener('click', api.minimize);
  $('win-max').addEventListener('click', api.toggleMaximize);
  $('win-close').addEventListener('click', async () => (await editor.store()) && api.close());
  api.onResized(async () => document.body.classList.toggle('is-maximized', await api.isMaximized()));
  const dark = matchMedia('(prefers-color-scheme: dark)');
  const theme = () => (document.documentElement.dataset.theme = dark.matches ? 'dark' : 'light');
  dark.addEventListener('change', theme);
  theme();
  document.addEventListener('keydown', keys);
  editor.onSaved(reload);
  document.body.classList.add('is-ready');
  api.onRead(reload);
  reload();
}

start();

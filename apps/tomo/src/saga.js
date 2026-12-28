// Saga (探): a thread of questions, each with its result cards and, for questions that ask
// for a fact, Claude's streamed answer whose [n] citations open the source in Kami at the page.
// The backend (src-tauri/src/search, rules in tomo-core) plans, searches, ranks and answers.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import './saga.css';

const $ = (id) => document.getElementById(id);
const thread = $('thread');
const input = $('q');
let turns = []; // { id, question, hits, answer, node }
let nextId = 1;
let hasKey = false;
const SHOWN = 3; // results at first; the rest wait behind "Show more"

/** Builds an element: el('div', { class: 'x', onclick }, child, 'text'). */
function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) node.setAttribute(k, v === true ? '' : v);
  }
  node.append(...children.flat().filter((c) => c != null && c !== false));
  return node;
}

/** The snippet with its «matches» as <mark>, built from text nodes only. */
function snippet(text) {
  return text.split(/(«[^»]*»)/).map((part) => (part.startsWith('«') ? el('mark', {}, part.slice(1, -1)) : part));
}

const folder = (path) => path.split('\\').slice(-3, -1).join(' › ');
const showError = (e) => toast(String(e));

function toast(text) {
  const t = el('div', { class: 'toast', role: 'alert' }, text);
  document.body.append(t);
  setTimeout(() => t.remove(), 5000);
}

function open(path, page) {
  invoke('saga_open', { path, page }).catch(showError);
}

function card(hit, n) {
  return el('li', {},
    el('button', {
      class: 'card',
      'data-nav': '',
      'aria-label': `${n}. ${hit.file}, page ${hit.page}${hit.reason ? `. ${hit.reason}` : ''}. Opens in Kami.`,
      onclick: () => open(hit.path, hit.page),
    },
    el('span', { class: 'top' },
      el('span', { class: 'file' }, hit.file, hit.local && el('span', { class: 'badge' }, 'local only')),
      el('span', { class: 'meta' }, `p. ${hit.page}${hit.date ? ` · ${hit.date}` : ''} · ${folder(hit.path)}`)),
    el('span', { class: 'snippet' }, snippet(hit.snippet)),
    hit.reason && el('span', { class: `reason${hit.private ? ' private' : ''}` }, hit.reason)));
}

/** The best few results, and a button for the rest. */
function results(hits) {
  const list = el('ol', { class: 'results', 'aria-label': `${hits.length} results` }, hits.slice(0, SHOWN).map((h, i) => card(h, i + 1)));
  const rest = hits.slice(SHOWN);
  const more = rest.length > 0 && el('button', {
    class: 'more',
    'data-nav': '',
    onclick: () => {
      const cards = rest.map((h, i) => card(h, SHOWN + i + 1));
      list.append(...cards);
      more.remove();
      cards[0].querySelector('button').focus();
    },
  }, `Show ${rest.length} more`);
  return [list, more];
}

/** The answer text with [n] as buttons to source n, and **bold** kept. */
function renderAnswer(text, sources) {
  return text.split(/(\[\d+(?:,\s*\d+)*\]|\*\*[^*]+\*\*)/).flatMap((part) => {
    if (part.startsWith('**')) return [el('strong', {}, part.slice(2, -2))];
    const m = part.match(/^\[(.+)\]$/);
    if (!m) return [part];
    return m[1].split(/,\s*/).map((n) => {
      const s = sources[Number(n) - 1];
      if (!s) return `[${n}]`;
      return el('button', {
        class: 'cite', 'data-nav': '', title: `${s.file}, page ${s.page}`,
        'aria-label': `Source ${n}: ${s.file}, page ${s.page}`, onclick: () => open(s.path, s.page),
      }, n);
    });
  });
}

function scrollDown() {
  thread.scrollTop = thread.scrollHeight;
}

async function ask(question) {
  $('empty')?.remove();
  const turn = { id: nextId++, question, hits: [], answer: '' };
  const node = el('section', { class: 'turn', 'aria-busy': 'true' },
    el('div', { class: 'q' }, question),
    el('div', { class: 'working' }, 'Searching…'));
  turn.node = node;
  thread.append(node);
  scrollDown();
  const history = turns.map(({ question: q, answer }) => ({ question: q, answer }));
  turns.push(turn);
  try {
    const found = await invoke('saga_find', { question, history });
    turn.hits = found.hits;
    const p = found.plan;
    const plan = [p.keywords.join(', '), p.date_from && `from ${p.date_from}`, p.date_to && `to ${p.date_to}`, p.sender, ...p.folders].filter(Boolean).join(' · ');
    node.querySelector('.working').remove();
    node.append(...[
      el('div', { class: 'plan' }, `Searched for ${plan || '(nothing)'}`),
      found.hits.length
        ? results(found.hits)
        : el('p', { class: 'none' }, 'Nothing found. Try other words, or a wider date range.'),
      found.note && el('p', { class: 'note' }, found.note),
    ].flat().filter(Boolean));
    if (found.hits.length && hasKey) {
      node.append(el('button', { class: 'answer-btn', onclick: () => answer(turn) }, 'Answer from these (A)'));
      if (p.intent === 'answer') answer(turn);
    }
  } catch (e) {
    node.querySelector('.working')?.remove();
    node.append(el('p', { class: 'note' }, String(e)));
  }
  node.setAttribute('aria-busy', 'false');
  scrollDown();
}

async function answer(turn) {
  if (turn.answering) return;
  turn.answering = true;
  turn.node.querySelector('.answer-btn')?.remove();
  const box = el('div', { class: 'answer', 'aria-live': 'polite' }, el('span', { class: 'working' }, 'Claude is reading the excerpts…'));
  turn.node.append(box);
  turn.stream = (text) => {
    if (!turn.answer) box.replaceChildren();
    turn.answer += text;
    box.textContent = turn.answer;
    scrollDown();
  };
  const history = turns.filter((t) => t !== turn).map(({ question, answer: a }) => ({ question, answer: a }));
  try {
    const sources = await invoke('saga_answer', { id: turn.id, question: turn.question, hits: turn.hits, history });
    box.replaceChildren(...renderAnswer(turn.answer, sources));
  } catch (e) {
    turn.answer = '';
    box.replaceChildren(el('span', { class: 'note' }, String(e)));
  }
  turn.stream = null;
  scrollDown();
}

listen('saga:delta', (e) => turns.find((t) => t.id === e.payload.id)?.stream?.(e.payload.text));

function newSearch() {
  turns = [];
  thread.replaceChildren();
  input.value = '';
  input.focus();
}

// ---------------------------------------------------------------- status

/** The semantic index's state: words only until the model is downloaded and the pages embedded. */
function semanticText(st) {
  const [done, total] = st.embedding;
  if (st.model.startsWith('downloading')) return `meaning: model ${st.model.slice(12)} (words only until then)`;
  if (st.model.startsWith('failed')) return 'meaning: off (model failed, words only)';
  if (total) return `meaning: ${done} of ${total} PDFs`;
  if (st.model === 'ready') return `meaning: ${st.chunks.toLocaleString()} passages`;
  return st.model === 'loading' ? 'meaning: loading model' : '';
}

function showStatus(st) {
  const last = st.last;
  const text = st.error ? st.error
    : st.updating && st.total && st.done < st.total ? `Indexing ${st.done} of ${st.total}`
      : last ? `${last.files.toLocaleString()} PDFs · ${last.pages.toLocaleString()} pages` : 'Index not built yet';
  $('status').textContent = [text, semanticText(st)].filter(Boolean).join(' · ');
}

async function refresh() {
  try {
    const o = await invoke('saga_overview');
    hasKey = o.hasKey;
    showStatus(o.status);
  } catch (e) {
    showError(e);
  }
}
listen('saga:index', (e) => showStatus(e.payload));
listen('saga:focus', () => { refresh(); input.focus(); });

// ---------------------------------------------------------------- keys

const hide = () => getCurrentWindow().hide();
const navs = () => [...thread.querySelectorAll('[data-nav]')];

function move(by) {
  const all = navs();
  const at = all.indexOf(document.activeElement);
  if (at === -1) return lastTurnFirst(all);
  const next = at + by;
  if (next < 0) input.focus();
  else if (next < all.length) all[next].focus();
  all[Math.min(Math.max(next, 0), all.length - 1)]?.scrollIntoView({ block: 'nearest' });
}

/** ↓ from the input goes to the first result of the newest question. */
function lastTurnFirst(all) {
  const first = turns.at(-1)?.node.querySelector('[data-nav]') ?? all[0];
  first?.focus();
  first?.scrollIntoView({ block: 'nearest' });
}

input.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault();
    const q = input.value.trim();
    if (q) { input.value = ''; ask(q); }
  } else if (e.key === 'ArrowDown' && input.selectionStart === input.value.length) {
    e.preventDefault();
    lastTurnFirst(navs());
  } else if (e.key === 'Escape') {
    e.preventDefault();
    if (input.value) input.value = '';
    else hide();
  }
});

thread.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowDown') { e.preventDefault(); move(1); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); move(-1); }
  else if (e.key === 'Escape') { e.preventDefault(); input.focus(); }
  else if (e.key.toLowerCase() === 'a' && !e.ctrlKey && !e.altKey && hasKey) {
    const turn = turns.find((t) => t.node.contains(document.activeElement));
    if (turn?.hits.length) { e.preventDefault(); answer(turn); }
  }
});

document.addEventListener('keydown', (e) => {
  if (e.ctrlKey && e.key.toLowerCase() === 'n') { e.preventDefault(); newSearch(); }
});
// Typing with nothing focused goes to the question box.
document.addEventListener('keydown', (e) => {
  if (document.activeElement === document.body && e.key.length === 1 && !e.ctrlKey && !e.altKey) input.focus();
});

$('new').addEventListener('click', newSearch);
$('close').addEventListener('click', hide);
input.addEventListener('input', () => {
  input.style.height = 'auto';
  input.style.height = `${Math.min(input.scrollHeight, 160)}px`;
});

refresh();
input.focus();

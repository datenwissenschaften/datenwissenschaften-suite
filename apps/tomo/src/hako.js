// Hako (箱): the clipboard history as a strip of cards, newest left, pinned first. Typing searches,
// ← → choose, Enter pastes into the app that was in front, Ctrl+P pins, Delete deletes, Esc closes.
// The history and its rules live in Rust (src-tauri/src/hako, tomo-core); this page only shows it.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { translations } from '../../../shared/i18n.js';
import de from '../de.json';
import './hako.css';

const { t, translatePage } = translations(de);
translatePage();

const $ = (id) => document.getElementById(id);
const strip = $('strip');
const input = $('q');
let clips = [];
let sel = 0;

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

const LABELS = { text: 'Text', link: 'Link', image: t('Image'), files: t('Files') };

/** "now", "5 min", "3 h", "Yesterday 14:05", "Mon 09:12", "12 Dec". */
function when(seconds) {
  const at = new Date(seconds * 1000);
  const ago = (Date.now() - at) / 1000;
  const time = at.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  if (ago < 60) return t('now');
  if (ago < 3600) return t('{n} min', { n: Math.floor(ago / 60) });
  const today = new Date().setHours(0, 0, 0, 0);
  if (at >= today) return t('{n} h', { n: Math.floor(ago / 3600) });
  if (at >= today - 86400000) return t('Yesterday {time}', { time });
  if (at >= today - 6 * 86400000) return `${at.toLocaleDateString([], { weekday: 'short' })} ${time}`;
  return at.toLocaleDateString([], { day: 'numeric', month: 'short' });
}

/** `chrome.exe` → "Chrome". */
const app = (exe) => (exe ? exe.replace(/\.exe$/i, '').replace(/^./, (c) => c.toUpperCase()) : t('Unknown app'));

function body(c) {
  if (c.kind === 'image') return el('div', { class: 'body image' }, el('img', { src: c.thumb, alt: t('Copied image') }));
  if (c.kind === 'link') {
    try {
      const u = new URL(c.text.trim());
      return el('div', { class: 'body link' }, el('div', { class: 'host' }, u.host), el('div', { class: 'path' }, `${u.pathname}${u.search}`));
    } catch { /* shown as text */ }
  }
  if (c.kind === 'files') {
    const files = c.text.split('\n');
    return el('div', { class: 'body files' }, files.slice(0, 6).map((f) => el('div', { title: f }, f.split('\\').pop())),
      files.length > 6 && el('small', {}, t('and {count} more', { count: files.length - 6 })));
  }
  const code = /[{};=<>]|^\s{2,}/m.test(c.text);
  return el('div', { class: `body text${code ? ' mono' : ''}` }, c.text.slice(0, 600));
}

function card(c, i) {
  const size = c.kind === 'text' ? t('{count} characters', { count: c.text.length.toLocaleString() })
    : c.kind === 'files' ? t('{count} file(s)', { count: c.text.split('\n').length }) : c.kind === 'link' ? c.text.trim() : '';
  return el('div', {
    class: `clip${i === sel ? ' sel' : ''}`, role: 'option', 'aria-selected': String(i === sel), title: c.kind === 'image' ? '' : c.text.slice(0, 400),
    onclick: () => { sel = i; render(); }, ondblclick: () => paste(),
  },
  el('div', { class: 'top' },
    el('span', { class: `kind ${c.kind}` }, LABELS[c.kind]),
    c.pinned && el('span', { class: 'pin', title: t('Pinned') }, t('● pinned')),
    el('span', { class: 'when' }, when(c.copied))),
  body(c),
  el('div', { class: 'foot' }, [app(c.source), size].filter(Boolean).join(' · ')));
}

function render() {
  $('count').textContent = !clips.length ? '' : clips.length === 1 ? t('1 clip') : t('{count} clips', { count: clips.length });
  if (!clips.length) {
    strip.replaceChildren(el('div', { class: 'empty' }, input.value ? t('Nothing matches.') : t('Nothing copied yet. Copy something and press Ctrl+Alt+V.')));
    return;
  }
  strip.replaceChildren(...clips.map(card));
  strip.children[sel]?.scrollIntoView({ inline: 'nearest', block: 'nearest' });
}

async function load() {
  clips = await invoke('hako_list', { query: input.value });
  sel = Math.min(sel, Math.max(clips.length - 1, 0));
  render();
}

function toast(e) {
  const t = el('div', { class: 'toast', role: 'alert' }, String(e));
  document.body.append(t);
  setTimeout(() => t.remove(), 3000);
}

const current = () => clips[sel];
const paste = () => current() && invoke('hako_paste', { id: current().id }).catch(toast);
const pin = () => current() && invoke('hako_pin', { id: current().id, pinned: !current().pinned }).then(load, toast);
const remove = () => current() && invoke('hako_delete', { id: current().id }).then(load, toast);

document.addEventListener('keydown', (e) => {
  const move = (d) => { e.preventDefault(); sel = Math.max(0, Math.min(clips.length - 1, sel + d)); render(); };
  if (e.key === 'ArrowRight' || (e.key === 'Tab' && !e.shiftKey)) move(1);
  else if (e.key === 'ArrowLeft' || (e.key === 'Tab' && e.shiftKey)) move(-1);
  else if (e.key === 'Home' && !input.value) move(-sel);
  else if (e.key === 'End' && !input.value) move(clips.length);
  else if (e.key === 'Enter') { e.preventDefault(); paste(); }
  else if (e.ctrlKey && e.key.toLowerCase() === 'p') { e.preventDefault(); pin(); }
  else if (e.key === 'Delete' && input.selectionStart === input.value.length) { e.preventDefault(); remove(); }
  else if (e.key === 'Escape') {
    e.preventDefault();
    if (input.value) { input.value = ''; load(); } else getCurrentWindow().hide();
  }
});
input.addEventListener('input', () => { sel = 0; load(); });
listen('hako:show', () => { input.value = ''; sel = 0; load(); input.focus(); });
listen('hako:changed', load);
load();

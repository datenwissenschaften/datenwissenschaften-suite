// ISMS handbook: the PDF in WebView2's own viewer. The frame stays loaded, so only a new build starts at page 1.

import { h, age } from '../ui.js';

let loaded = null;

function render({ data, show }) {
  const book = data.view.handbook;
  if (!book) {
    return h('div', { class: 'empty' }, h('p', {}, 'No handbook is chosen yet.'), h('button', { class: 'btn primary', onclick: () => show('settings') }, 'Open Settings'));
  }
  const frame = document.getElementById('book');
  if (!book.error && loaded !== book.built_at) {
    loaded = book.built_at;
    frame.src = `http://handbook.localhost/?built=${encodeURIComponent(book.built_at)}`;
  }
  frame.hidden = Boolean(book.error);
  const more = book.newer_count - book.newer.length;
  return [
    book.error ? h('p', { class: 'error-text' }, `The handbook can't be shown: ${book.error}`) : h('p', { class: 'hint' }, 'Built ', age(book.built_at), ` (${new Date(book.built_at).toLocaleString()})`),
    book.build_error ? h('p', { class: 'error-text' }, book.build_error) : null,
    book.newer_count ? h('p', { class: 'warn-text' }, `Out of date, newer: ${book.newer.join(', ')}${more > 0 ? ` and ${more} more` : ''}`) : null,
    book.sources_error ? h('p', { class: 'warn-text' }, book.sources_error) : null,
  ];
}

export const handbook = { title: 'ISMS handbook', render };

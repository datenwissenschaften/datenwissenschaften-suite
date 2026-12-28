// ISMS handbook: the PDF in WebView2's own viewer. The frame stays loaded, so only a new build starts at page 1.

import { locale, t } from '../i18n.js';
import { h, age } from '../ui.js';

let loaded = null;

function render({ data, show }) {
  const book = data.view.handbook;
  if (!book) {
    return h('div', { class: 'empty' }, h('p', {}, t('No handbook is chosen yet.')), h('button', { class: 'btn primary', onclick: () => show('settings') }, t('Open Settings')));
  }
  const frame = document.getElementById('book');
  if (!book.error && loaded !== book.built_at) {
    loaded = book.built_at;
    frame.src = `http://handbook.localhost/?built=${encodeURIComponent(book.built_at)}`;
  }
  frame.hidden = Boolean(book.error);
  const count = book.newer_count - book.newer.length;
  const names = book.newer.join(', ');
  const files = count > 0 ? t('{files} and {count} more', { files: names, count }) : names;
  return [
    book.error ? h('p', { class: 'error-text' }, t("The handbook can't be shown: {error}", { error: book.error })) : h('p', { class: 'hint' }, `${t('Built')} `, age(book.built_at), ` (${new Date(book.built_at).toLocaleString(locale())})`),
    book.build_error ? h('p', { class: 'error-text' }, book.build_error) : null,
    book.newer_count ? h('p', { class: 'warn-text' }, t('Out of date, newer: {files}', { files })) : null,
    book.sources_error ? h('p', { class: 'warn-text' }, book.sources_error) : null,
  ];
}

export const handbook = { title: t('ISMS handbook'), render };

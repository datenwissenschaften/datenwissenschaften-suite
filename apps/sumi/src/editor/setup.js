// Builds CodeMirror states for the different file types in a pandoc project.

import { EditorState, EditorSelection } from '@codemirror/state';
import {
  EditorView,
  keymap,
  drawSelection,
  dropCursor,
  highlightActiveLine,
  highlightSpecialChars,
  rectangularSelection,
  crosshairCursor,
  lineNumbers,
  highlightActiveLineGutter,
  placeholder,
} from '@codemirror/view';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import {
  HighlightStyle,
  syntaxHighlighting,
  indentOnInput,
  bracketMatching,
  foldGutter,
  foldKeymap,
  StreamLanguage,
} from '@codemirror/language';
import { searchKeymap, highlightSelectionMatches } from '@codemirror/search';
import { closeBrackets, closeBracketsKeymap } from '@codemirror/autocomplete';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { languages } from '@codemirror/language-data';
import { tags as t } from '@lezer/highlight';
import { lua } from '@codemirror/legacy-modes/mode/lua';
import { stex } from '@codemirror/legacy-modes/mode/stex';
import { powerShell } from '@codemirror/legacy-modes/mode/powershell';
import { shell } from '@codemirror/legacy-modes/mode/shell';
import { yaml } from '@codemirror/legacy-modes/mode/yaml';
import { json } from '@codemirror/legacy-modes/mode/javascript';
import { css } from '@codemirror/legacy-modes/mode/css';
import { xml, html } from '@codemirror/legacy-modes/mode/xml';
import { toml } from '@codemirror/legacy-modes/mode/toml';
import { livePreview, documentPath, Frontmatter } from './livepreview.js';
import { phrases, emptyHint } from './phrases.js';

export const MARKDOWN_EXT = /\.(md|markdown|mdown|mkd|pandoc|txt|rmd|qmd)$/i;

const legacy = {
  lua,
  latex: stex, tex: stex, sty: stex, cls: stex,
  ps1: powerShell, psm1: powerShell, psd1: powerShell,
  sh: shell, bash: shell, zsh: shell,
  yaml, yml: yaml,
  json, csl: xml, bib: stex,
  css, scss: css,
  xml, svg: xml, html, htm: html,
  toml,
};

export function isEditable(p) {
  const ext = p.split('.').pop().toLowerCase();
  return MARKDOWN_EXT.test(p) || ext in legacy || ['cmd', 'bat', 'gitignore', 'csv', 'log', 'ini', 'cfg'].includes(ext) || !p.split(/[\\/]/).pop().includes('.');
}

// --------------------------------------------------------------- Highlight

const markdownHighlight = HighlightStyle.define([
  { tag: t.heading1, class: 'tok-heading' },
  { tag: t.heading2, class: 'tok-heading' },
  { tag: [t.heading3, t.heading4, t.heading5, t.heading6], class: 'tok-heading' },
  { tag: t.strong, fontWeight: '650' },
  { tag: t.emphasis, fontStyle: 'italic' },
  { tag: t.strikethrough, textDecoration: 'line-through' },
  { tag: t.link, class: 'tok-link' },
  { tag: t.url, class: 'tok-url' },
  { tag: t.monospace, class: 'tok-mono' },
  { tag: t.processingInstruction, class: 'tok-mark' },
  { tag: t.quote, class: 'tok-quote' },
  { tag: t.contentSeparator, class: 'tok-mark' },
  { tag: t.meta, class: 'tok-meta' },
  { tag: t.comment, class: 'tok-comment' },
  { tag: t.labelName, class: 'tok-label' },
  { tag: t.escape, class: 'tok-mark' },
  // Fenced code contents
  { tag: t.keyword, class: 'tok-keyword' },
  { tag: [t.string, t.special(t.string)], class: 'tok-string' },
  { tag: [t.number, t.bool, t.null, t.atom], class: 'tok-number' },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], class: 'tok-function' },
  { tag: [t.typeName, t.className, t.tagName], class: 'tok-type' },
  { tag: [t.propertyName, t.attributeName], class: 'tok-property' },
  { tag: [t.operator, t.punctuation, t.bracket], class: 'tok-punct' },
  { tag: [t.lineComment, t.blockComment], class: 'tok-comment' },
  { tag: t.variableName, class: 'tok-variable' },
]);

const editorTheme = EditorView.theme({
  '&': { height: '100%', backgroundColor: 'transparent' },
  '.cm-scroller': { fontFamily: 'inherit', lineHeight: '1.7' },
  '&.cm-focused': { outline: 'none' },
});

// -------------------------------------------------------------- Formatting

function toggleWrap(marker) {
  return (view) => {
    const { state } = view;
    const len = marker.length;
    const tr = state.changeByRange((range) => {
      const before = state.sliceDoc(range.from - len, range.from);
      const after = state.sliceDoc(range.to, range.to + len);
      if (before === marker && after === marker) {
        return {
          changes: [{ from: range.from - len, to: range.from }, { from: range.to, to: range.to + len }],
          range: EditorSelection.range(range.from - len, range.to - len),
        };
      }
      const text = state.sliceDoc(range.from, range.to);
      if (text.length >= 2 * len && text.startsWith(marker) && text.endsWith(marker)) {
        return {
          changes: { from: range.from, to: range.to, insert: text.slice(len, -len) },
          range: EditorSelection.range(range.from, range.to - 2 * len),
        };
      }
      return {
        changes: [{ from: range.from, insert: marker }, { from: range.to, insert: marker }],
        range: EditorSelection.range(range.from + len, range.to + len),
      };
    });
    view.dispatch(state.update(tr, { scrollIntoView: true, userEvent: 'input.format' }));
    return true;
  };
}

function setHeading(level) {
  return (view) => {
    const { state } = view;
    const changes = [];
    const seen = new Set();
    for (const r of state.selection.ranges) {
      for (let n = state.doc.lineAt(r.from).number; n <= state.doc.lineAt(r.to).number; n++) {
        if (seen.has(n)) continue;
        seen.add(n);
        const line = state.doc.line(n);
        const m = /^#{1,6}\s+/.exec(line.text);
        const current = m ? m[0].trim().length : 0;
        const prefix = level === 0 || level === current ? '' : '#'.repeat(level) + ' ';
        changes.push({ from: line.from, to: line.from + (m ? m[0].length : 0), insert: prefix });
      }
    }
    view.dispatch({ changes, userEvent: 'input.format' });
    return true;
  };
}

function insertLink(view) {
  const { state } = view;
  const tr = state.changeByRange((range) => {
    const text = state.sliceDoc(range.from, range.to);
    const isUrl = /^https?:\/\//.test(text);
    const insert = isUrl ? `[](${text})` : `[${text}]()`;
    const cursor = isUrl ? range.from + 1 : range.from + text.length + 3;
    return { changes: { from: range.from, to: range.to, insert }, range: EditorSelection.cursor(cursor) };
  });
  view.dispatch(tr);
  return true;
}

function toggleTask(view) {
  const { state } = view;
  const changes = [];
  for (const r of state.selection.ranges) {
    for (let n = state.doc.lineAt(r.from).number; n <= state.doc.lineAt(r.to).number; n++) {
      const line = state.doc.line(n);
      const task = /^(\s*[-*+]\s+)\[([ xX])\]/.exec(line.text);
      const bullet = /^(\s*)([-*+]\s+)?/.exec(line.text);
      if (task) {
        const at = line.from + task[1].length + 1;
        changes.push({ from: at, to: at + 1, insert: task[2] === ' ' ? 'x' : ' ' });
      } else {
        const from = line.from + bullet[0].length;
        changes.push({ from: line.from + bullet[1].length, to: from, insert: '- [ ] ' });
      }
    }
  }
  view.dispatch({ changes, userEvent: 'input.format' });
  return true;
}

const formattingKeymap = [
  { key: 'Mod-b', run: toggleWrap('**') },
  { key: 'Mod-i', run: toggleWrap('*') },
  { key: 'Mod-e', run: toggleWrap('`') },
  { key: 'Mod-Shift-x', run: toggleWrap('~~') },
  { key: 'Mod-k', run: insertLink },
  { key: 'Mod-l', run: toggleTask },
  ...[0, 1, 2, 3, 4, 5, 6].map((n) => ({ key: `Mod-${n}`, run: setHeading(n) })),
];

// ------------------------------------------------------------------ States

function commonExtensions(onChange) {
  return [
    history(),
    drawSelection(),
    dropCursor(),
    highlightSpecialChars(),
    rectangularSelection(),
    crosshairCursor(),
    highlightSelectionMatches(),
    EditorState.allowMultipleSelections.of(true),
    editorTheme,
    phrases,
    EditorView.updateListener.of((u) => onChange?.(u)),
  ];
}

// Spell check follows the setting live: the attribute is recomputed on every editor update.
let spellcheckOn = true;

/** Sets the spell check setting. Returns true if it changed. */
export function setSpellcheck(on) {
  const changed = spellcheckOn !== on;
  spellcheckOn = on;
  return changed;
}

export function createState(path, content, { onChange } = {}) {
  const ext = path.split('.').pop().toLowerCase();
  const base = commonExtensions(onChange);

  if (MARKDOWN_EXT.test(path)) {
    return EditorState.create({
      doc: content,
      extensions: [
        ...base,
        documentPath.of(path),
        markdown({ base: markdownLanguage, codeLanguages: languages, extensions: [Frontmatter] }),
        syntaxHighlighting(markdownHighlight),
        livePreview(),
        closeBrackets(),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of(() => ({ spellcheck: String(spellcheckOn), class: 'cm-prose' })),
        placeholder(emptyHint),
        keymap.of([...formattingKeymap, ...closeBracketsKeymap, ...searchKeymap, ...historyKeymap, indentWithTab, ...defaultKeymap]),
      ],
    });
  }

  const mode = legacy[ext];
  return EditorState.create({
    doc: content,
    extensions: [
      ...base,
      lineNumbers(),
      highlightActiveLineGutter(),
      highlightActiveLine(),
      foldGutter(),
      indentOnInput(),
      bracketMatching(),
      closeBrackets(),
      mode ? StreamLanguage.define(mode) : [],
      syntaxHighlighting(markdownHighlight),
      EditorView.contentAttributes.of({ spellcheck: 'false', class: 'cm-source' }),
      keymap.of([...closeBracketsKeymap, ...searchKeymap, ...historyKeymap, ...foldKeymap, indentWithTab, ...defaultKeymap]),
    ],
  });
}

/** Headings of a Markdown document, for the outline panel. */
export function outline(state) {
  const items = [];
  const doc = state.doc;
  let inCode = false;
  let inFront = false;
  for (let n = 1; n <= doc.lines; n++) {
    const text = doc.line(n).text;
    if (n === 1 && /^---\s*$/.test(text)) { inFront = true; continue; }
    if (inFront) { if (/^(---|\.\.\.)\s*$/.test(text)) inFront = false; continue; }
    if (/^\s*(```|~~~)/.test(text)) { inCode = !inCode; continue; }
    if (inCode) continue;
    const m = /^(#{1,6})\s+(.*?)\s*#*\s*$/.exec(text);
    if (m) {
      items.push({
        level: m[1].length,
        text: m[2].replace(/\s*\{[^}]*\}\s*$/, '').replace(/[*_`~]/g, ''),
        pos: doc.line(n).from,
      });
    }
  }
  return items;
}

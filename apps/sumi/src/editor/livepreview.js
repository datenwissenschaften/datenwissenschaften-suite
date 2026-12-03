// Typora/MarkText-style live preview on top of plain Markdown source.
//
// Markup (#, **, >, [ ], link targets...) is hidden unless the cursor is on it,
// so the file on disk is never rewritten. Pandoc-specific syntax (attributes,
// fenced divs, math, raw TeX, footnotes) is styled rather than interpreted.

import { Decoration, EditorView, ViewPlugin, WidgetType } from '@codemirror/view';
import { Facet } from '@codemirror/state';
import { syntaxTree } from '@codemirror/language';
import { styleTags, tags } from '@lezer/highlight';
import { convertFileSrc } from '@tauri-apps/api/core';

/** Absolute path of the document being edited, for resolving relative images. */
export const documentPath = Facet.define({ combine: (v) => v[0] || '' });

// ------------------------------------------------------------- Frontmatter

/** Lezer markdown extension: a YAML block at the very top of the document. */
export const Frontmatter = {
  defineNodes: [{ name: 'Frontmatter', block: true }, 'FrontmatterMark'],
  props: [styleTags({ Frontmatter: tags.meta, FrontmatterMark: tags.processingInstruction })],
  parseBlock: [
    {
      name: 'Frontmatter',
      before: 'HorizontalRule',
      parse(cx, line) {
        if (cx.lineStart !== 0 || !/^---\s*$/.test(line.text)) return false;
        const marks = [cx.elt('FrontmatterMark', 0, line.text.length)];
        let end = line.text.length;
        while (cx.nextLine()) {
          end = cx.lineStart + line.text.length;
          if (/^(---|\.\.\.)\s*$/.test(line.text)) {
            marks.push(cx.elt('FrontmatterMark', cx.lineStart, end));
            cx.nextLine();
            break;
          }
        }
        cx.addElement(cx.elt('Frontmatter', 0, end, marks));
        return true;
      },
    },
  ],
};

// ----------------------------------------------------------------- Widgets

class CheckboxWidget extends WidgetType {
  constructor(checked) {
    super();
    this.checked = checked;
  }
  eq(other) {
    return other.checked === this.checked;
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'cm-lp-checkbox' + (this.checked ? ' is-checked' : '');
    el.setAttribute('role', 'checkbox');
    el.setAttribute('aria-checked', String(this.checked));
    el.innerHTML =
      '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>';
    return el;
  }
  ignoreEvent() {
    return false;
  }
}

class BulletWidget extends WidgetType {
  constructor(depth) {
    super();
    this.depth = depth;
  }
  eq(other) {
    return other.depth === this.depth;
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'cm-lp-bullet';
    el.textContent = ['•', '◦', '▪'][this.depth % 3];
    return el;
  }
}

class RuleWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'cm-lp-hr';
    return el;
  }
}

// Local images load through Tauri's asset protocol.
function fileUrl(abs) {
  return convertFileSrc(abs.replace(/\//g, '\\'));
}

function resolvePath(base, rel) {
  if (/^[a-z]+:/i.test(rel) && !/^[a-z]:[\\/]/i.test(rel)) return rel; // http:, data:, file:
  if (/^([a-z]:)?[\\/]/i.test(rel)) return fileUrl(rel);
  const parts = base.replace(/\\/g, '/').split('/');
  parts.pop();
  for (const seg of decodeURI(rel).split('/')) {
    if (seg === '..') parts.pop();
    else if (seg !== '.' && seg !== '') parts.push(seg);
  }
  return fileUrl(parts.join('/'));
}

class ImageWidget extends WidgetType {
  constructor(src, alt) {
    super();
    this.src = src;
    this.alt = alt;
  }
  eq(other) {
    return other.src === this.src && other.alt === this.alt;
  }
  toDOM() {
    const wrap = document.createElement('span');
    wrap.className = 'cm-lp-image';
    const img = document.createElement('img');
    img.src = this.src;
    img.alt = this.alt;
    img.title = this.alt;
    img.onerror = () => {
      wrap.classList.add('is-broken');
      wrap.textContent = `🖼 ${this.alt || 'image not found'}`;
    };
    wrap.appendChild(img);
    return wrap;
  }
  ignoreEvent() {
    return false;
  }
}

const hidden = Decoration.replace({});
const checkboxOn = Decoration.replace({ widget: new CheckboxWidget(true) });
const checkboxOff = Decoration.replace({ widget: new CheckboxWidget(false) });
const rule = Decoration.replace({ widget: new RuleWidget() });
const bullets = [0, 1, 2].map((d) => Decoration.replace({ widget: new BulletWidget(d) }));
const markCache = new Map();
const mark = (cls) => {
  if (!markCache.has(cls)) markCache.set(cls, Decoration.mark({ class: cls }));
  return markCache.get(cls);
};
const lineCache = new Map();
const lineClass = (cls) => {
  if (!lineCache.has(cls)) lineCache.set(cls, Decoration.line({ class: cls }));
  return lineCache.get(cls);
};

// Pandoc syntax that lezer's CommonMark parser treats as plain text.
const INLINE_PATTERNS = [
  [/\{[#.][^{}\n]*\}|\{[\w-]+=(?:"[^"\n]*"|[^}\s]+)(?:\s+[^{}\n]*)?\}/g, 'cm-lp-attr'],
  [/\$\$[^$\n]+\$\$|(?<![\\$\w])\$(?=\S)[^$\n]*?\S\$(?![\w$])/g, 'cm-lp-math'],
  [/\\[a-zA-Z@]+\*?/g, 'cm-lp-tex'],
  [/\[\^[^\]\s]+\]/g, 'cm-lp-footnote'],
  [/(?<![\w.])@[\w][\w:.#$%&\-+?<>~/]*/g, 'cm-lp-cite'],
];

// ------------------------------------------------------------ Decorations

function buildDecorations(view) {
  const { state } = view;
  const doc = state.doc;
  const ranges = [];
  const sel = state.selection.ranges;
  const focused = view.hasFocus;

  const activeLines = new Set();
  if (focused) {
    for (const r of sel) {
      for (let n = doc.lineAt(r.from).number, end = doc.lineAt(r.to).number; n <= end; n++) activeLines.add(n);
    }
  }
  const lineActive = (pos) => activeLines.has(doc.lineAt(pos).number);
  const touches = (from, to) => focused && sel.some((r) => r.from <= to && r.to >= from);

  const seenLines = new Set();
  const addLine = (pos, cls) => {
    const from = doc.lineAt(pos).from;
    const key = from + cls;
    if (seenLines.has(key)) return;
    seenLines.add(key);
    ranges.push(lineClass(cls).range(from));
  };
  const eachLine = (from, to, fn) => {
    for (let n = doc.lineAt(from).number, end = doc.lineAt(to).number; n <= end; n++) fn(doc.line(n), n);
  };
  const hide = (from, to) => {
    if (from < to) ranges.push(hidden.range(from, to));
  };
  // Hide a mark plus one following space ("# ", "> ", "- ").
  const hideWithSpace = (from, to) => hide(from, doc.sliceString(to, to + 1) === ' ' ? to + 1 : to);

  const verbatimLines = new Set();
  const tree = syntaxTree(state);

  for (const { from, to } of view.visibleRanges) {
    tree.iterate({
      from,
      to,
      enter(ref) {
        const { name } = ref;
        const node = ref.node;

        const heading = /^ATXHeading(\d)$/.exec(name) || /^SetextHeading(\d)$/.exec(name);
        if (heading) {
          addLine(ref.from, `cm-lp-h cm-lp-h${heading[1]}`);
          return;
        }

        switch (name) {
          case 'Frontmatter':
            eachLine(ref.from, ref.to, (l) => {
              addLine(l.from, 'cm-lp-frontmatter');
              verbatimLines.add(l.number);
            });
            addLine(ref.from, 'cm-lp-frontmatter-first');
            addLine(ref.to, 'cm-lp-frontmatter-last');
            return false;

          case 'HeaderMark':
            if (node.parent?.name.startsWith('ATX') && !lineActive(ref.from)) {
              // Closing marks ("## Title ##") have the space before them.
              if (ref.from > doc.lineAt(ref.from).from && doc.sliceString(ref.from - 1, ref.from) === ' ') {
                hide(ref.from - 1, ref.to);
              } else hideWithSpace(ref.from, ref.to);
            }
            return;

          case 'EmphasisMark':
          case 'StrikethroughMark': {
            const p = node.parent;
            if (p && !touches(p.from, p.to)) hide(ref.from, ref.to);
            return;
          }

          case 'InlineCode': {
            ranges.push(mark('cm-lp-inline-code').range(ref.from, ref.to));
            if (!touches(ref.from, ref.to)) {
              for (let c = node.firstChild; c; c = c.nextSibling) if (c.name === 'CodeMark') hide(c.from, c.to);
            }
            return false;
          }

          case 'Link': {
            const kids = [];
            for (let c = node.firstChild; c; c = c.nextSibling) kids.push(c);
            const url = kids.find((c) => c.name === 'URL');
            const marks = kids.filter((c) => c.name === 'LinkMark');
            if (!url || marks.length < 2) return; // reference link or pandoc span: leave visible
            const textFrom = marks[0].to;
            const textTo = marks[1].from;
            ranges.push(
              Decoration.mark({
                class: 'cm-lp-link',
                attributes: { 'data-href': doc.sliceString(url.from, url.to), title: doc.sliceString(url.from, url.to) },
              }).range(textFrom, textTo)
            );
            if (!touches(ref.from, ref.to)) {
              hide(ref.from, textFrom);
              // Keep a trailing pandoc attribute block "{...}" visible.
              hide(textTo, marks[marks.length - 1].to);
            }
            return;
          }

          case 'Image': {
            const urlNode = node.getChild('URL');
            if (!urlNode || touches(ref.from, ref.to)) return;
            const raw = doc.sliceString(urlNode.from, urlNode.to).replace(/^<|>$/g, '');
            const altMatch = /^!\[([^\]]*)\]/.exec(doc.sliceString(ref.from, ref.to));
            const src = resolvePath(state.facet(documentPath), raw);
            ranges.push(Decoration.replace({ widget: new ImageWidget(src, altMatch ? altMatch[1] : '') }).range(ref.from, ref.to));
            return false;
          }

          case 'Autolink':
          case 'URL':
            if (node.parent?.name !== 'Link' && node.parent?.name !== 'Image') {
              ranges.push(Decoration.mark({ class: 'cm-lp-link', attributes: { 'data-href': doc.sliceString(ref.from, ref.to) } }).range(ref.from, ref.to));
            }
            return;

          case 'Blockquote':
            eachLine(ref.from, ref.to, (l) => addLine(l.from, 'cm-lp-quote'));
            addLine(ref.from, 'cm-lp-quote-first');
            addLine(ref.to, 'cm-lp-quote-last');
            return;

          case 'QuoteMark':
            if (!lineActive(ref.from)) hideWithSpace(ref.from, ref.to);
            return;

          case 'ListMark': {
            const item = node.parent;
            const isTask = node.nextSibling?.name === 'Task';
            const ordered = item?.parent?.name === 'OrderedList';
            const line = doc.lineAt(ref.from);
            if (!lineActive(ref.from) && ref.from === line.from) addLine(ref.from, 'cm-lp-li');
            if (isTask) {
              if (!lineActive(ref.from)) hideWithSpace(ref.from, ref.to);
            } else if (!ordered) {
              if (!lineActive(ref.from)) {
                let depth = 0;
                for (let p = item?.parent; p; p = p.parent) if (p.name === 'BulletList') depth++;
                ranges.push(bullets[(depth - 1) % 3].range(ref.from, ref.to));
              }
            } else {
              ranges.push(mark('cm-lp-ordered').range(ref.from, ref.to));
            }
            return;
          }

          case 'TaskMarker': {
            const checked = /x/i.test(doc.sliceString(ref.from, ref.to));
            addLine(ref.from, checked ? 'cm-lp-task cm-lp-task-done' : 'cm-lp-task');
            ranges.push((checked ? checkboxOn : checkboxOff).range(ref.from, ref.to));
            return;
          }

          case 'HorizontalRule':
            if (!lineActive(ref.from)) ranges.push(rule.range(ref.from, ref.to));
            return;

          case 'FencedCode':
          case 'CodeBlock': {
            const first = doc.lineAt(ref.from).number;
            const last = doc.lineAt(ref.to).number;
            eachLine(ref.from, ref.to, (l, n) => {
              let cls = 'cm-lp-code';
              if (n === first) cls += ' cm-lp-code-first';
              if (n === last) cls += ' cm-lp-code-last';
              addLine(l.from, cls);
              verbatimLines.add(n);
            });
            if (name === 'FencedCode') {
              for (let c = node.firstChild; c; c = c.nextSibling) {
                if (c.name === 'CodeMark' || c.name === 'CodeInfo') ranges.push(mark('cm-lp-fence').range(c.from, c.to));
              }
            }
            return;
          }

          case 'Table':
            eachLine(ref.from, ref.to, (l) => {
              addLine(l.from, 'cm-lp-table');
              verbatimLines.add(l.number);
            });
            return;

          case 'HTMLBlock':
          case 'CommentBlock':
            eachLine(ref.from, ref.to, (l) => {
              addLine(l.from, 'cm-lp-html');
              verbatimLines.add(l.number);
            });
            return false;
        }
      },
    });

    // Pandoc extensions, matched line by line.
    eachLine(from, to, (l, n) => {
      if (verbatimLines.has(n)) return;
      const text = l.text;
      if (/^\s*:{3,}/.test(text)) {
        addLine(l.from, 'cm-lp-div');
        ranges.push(mark('cm-lp-div-fence').range(l.from, l.to));
        return;
      }
      if (/^\s*\[\^[^\]]+\]:/.test(text)) addLine(l.from, 'cm-lp-footnote-def');
      for (const [re, cls] of INLINE_PATTERNS) {
        re.lastIndex = 0;
        for (let m; (m = re.exec(text)); ) {
          if (m[0].length) ranges.push(mark(cls).range(l.from + m.index, l.from + m.index + m[0].length));
        }
      }
    });
  }

  return Decoration.set(ranges, true);
}

const livePreviewPlugin = ViewPlugin.fromClass(
  class {
    constructor(view) {
      this.decorations = buildDecorations(view);
    }
    update(u) {
      if (u.docChanged || u.viewportChanged || u.selectionSet || u.focusChanged || syntaxTree(u.startState) !== syntaxTree(u.state)) {
        this.decorations = buildDecorations(u.view);
      }
    }
  },
  { decorations: (v) => v.decorations }
);

// Checkbox toggling and Ctrl+click on links.
const interactions = EditorView.domEventHandlers({
  mousedown(e, view) {
    const box = e.target.closest?.('.cm-lp-checkbox');
    if (box) {
      const pos = view.posAtDOM(box);
      const text = view.state.sliceDoc(pos, pos + 3);
      if (/^\[[ xX]\]$/.test(text)) {
        view.dispatch({ changes: { from: pos + 1, to: pos + 2, insert: text[1] === ' ' ? 'x' : ' ' }, userEvent: 'input.toggle' });
        e.preventDefault();
        return true;
      }
    }
    const link = e.target.closest?.('.cm-lp-link');
    if (link && (e.ctrlKey || e.metaKey)) {
      const href = link.getAttribute('data-href') || link.closest('[data-href]')?.getAttribute('data-href');
      if (href) {
        window.dispatchEvent(new CustomEvent('writer:open-link', { detail: href }));
        e.preventDefault();
        return true;
      }
    }
    return false;
  },
});

export function livePreview() {
  return [livePreviewPlugin, interactions];
}

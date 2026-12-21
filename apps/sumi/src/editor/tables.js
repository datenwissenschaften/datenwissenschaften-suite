// Aligns Markdown pipe tables: every cell is padded so the pipes line up. Alignment colons stay.
// Only tables that start at column 0 and sit outside fenced code blocks are touched.

const ROW = /^\|.*\|\s*$/;
const SEP = /^\|(\s*:?-+:?\s*\|)+\s*$/;
const FENCE = /^\s*(```|~~~)/;
const width = (s) => [...s].length;

/** Cells of one row, split at pipes that are not escaped (`\|`). */
function cells(line) {
  const s = line.trim().slice(1, -1);
  const out = [];
  let cur = '';
  for (let i = 0; i < s.length; i++) {
    if (s[i] === '\\' && i + 1 < s.length) {
      cur += s[i] + s[i + 1];
      i++;
    } else if (s[i] === '|') {
      out.push(cur.trim());
      cur = '';
    } else cur += s[i];
  }
  out.push(cur.trim());
  return out;
}

/** The table's lines, aligned. `lines[1]` is the separator row. */
export function formatTable(lines) {
  const rows = lines.map(cells);
  const n = Math.max(...rows.map((r) => r.length));
  for (const r of rows) while (r.length < n) r.push('');
  const align = rows[1].map((c) => (c.startsWith(':') ? 'l' : '') + (c.endsWith(':') ? 'r' : ''));
  const widths = Array.from({ length: n }, (_, j) =>
    Math.max(3, ...rows.filter((_, i) => i !== 1).map((r) => width(r[j])))
  );
  const pad = (c, j) => {
    const fill = ' '.repeat(widths[j] - width(c));
    return align[j] === 'r' ? fill + c : c + fill;
  };
  const dash = (j) => {
    const w = widths[j];
    if (align[j] === 'l') return ':' + '-'.repeat(w - 1);
    if (align[j] === 'r') return '-'.repeat(w - 1) + ':';
    if (align[j] === 'lr') return ':' + '-'.repeat(w - 2) + ':';
    return '-'.repeat(w);
  };
  return rows.map((r, i) => `| ${(i === 1 ? r.map((_, j) => dash(j)) : r.map(pad)).join(' | ')} |`);
}

/** Changes ({ from, to, insert }) that align every pipe table in `text`; empty if all are aligned. */
export function tableEdits(text) {
  const lines = text.split('\n');
  const starts = [];
  let pos = 0;
  for (const l of lines) {
    starts.push(pos);
    pos += l.length + 1;
  }
  const changes = [];
  let fenced = false;
  for (let i = 0; i < lines.length; i++) {
    if (FENCE.test(lines[i])) fenced = !fenced;
    if (fenced || !ROW.test(lines[i]) || !SEP.test(lines[i + 1] ?? '')) continue;
    let end = i + 2;
    while (end < lines.length && ROW.test(lines[end])) end++;
    const block = lines.slice(i, end);
    const formatted = formatTable(block);
    if (formatted.join('\n') !== block.join('\n')) {
      const last = end - 1;
      changes.push({ from: starts[i], to: starts[last] + lines[last].length, insert: formatted.join('\n') });
    }
    i = end - 1;
  }
  return changes;
}

/** `text` with every pipe table aligned. */
export function formatTables(text) {
  let out = text;
  for (const c of [...tableEdits(text)].reverse()) out = out.slice(0, c.from) + c.insert + out.slice(c.to);
  return out;
}

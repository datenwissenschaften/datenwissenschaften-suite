// Self-check for tables.js: node src/editor/tables.test.mjs
import assert from 'node:assert/strict';
import { formatTables } from './tables.js';

const input = ['Text', '', '| Posten | Betrag |', '|---|--:|', '| RE-1 | 1,00 € |', '| **Summe** | **18.064,20 €** |', ''].join('\n');
const expected = [
  'Text',
  '',
  '| Posten    |          Betrag |',
  '| --------- | --------------: |',
  '| RE-1      |          1,00 € |',
  '| **Summe** | **18.064,20 €** |',
  '',
].join('\n');
assert.equal(formatTables(input), expected);
assert.equal(formatTables(expected), expected, 'aligned tables stay unchanged');

// Empty header row, escaped pipes, missing cells, centred column.
assert.equal(
  formatTables('| | |\n|---|:-:|\n| a \\| b | c |\n| d |\n'),
  '|        |     |\n| ------ | :-: |\n| a \\| b | c   |\n| d      |     |\n'
);

// Code blocks are left alone.
const code = '```\n| a | b |\n|---|---|\n```\n';
assert.equal(formatTables(code), code);
console.log('tables: ok');

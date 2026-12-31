import assert from 'node:assert/strict';
import { add, goals, toggle } from './goals.js';

const notes = 'Why\n- [ ] call `them`\n  * [X] write\n- no goal\n- [] neither\nEnd';
assert.deepEqual(goals(notes), [{ line: 1, done: false, text: 'call `them`' }, { line: 2, done: true, text: 'write' }]);
// Only that line changes, and turning it over twice changes nothing.
assert.equal(toggle(notes, 1), notes.replace('- [ ] call', '- [x] call'));
assert.equal(toggle(notes, 2), notes.replace('[X]', '[ ]'));
assert.equal(toggle(toggle(notes, 1), 1), notes);
assert.equal(toggle(notes, 3), notes);
// A new goal goes to the others, or before the text.
assert.equal(add(notes, ' pay '), notes.replace('* [X] write', '* [X] write\n- [ ] pay'));
assert.equal(add('Why', 'pay'), '- [ ] pay\n\nWhy');
assert.equal(add('', 'pay'), '- [ ] pay');

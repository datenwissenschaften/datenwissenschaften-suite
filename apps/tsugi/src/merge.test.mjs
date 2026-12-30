import assert from 'node:assert/strict';
import { merge } from './merge.js';

const base = { title: 'Contract', area: 'company', notes: '', due: '2027-01-04' };

// Different fields: both changes stay, a field I emptied is gone.
assert.deepEqual(merge(base, { title: 'Contract', area: 'company', notes: 'mine' }, { ...base, area: 'private' }), {
  todo: { title: 'Contract', area: 'private', notes: 'mine' },
  clash: [],
});
// The same field: named, and mine is what would be kept.
assert.deepEqual(merge(base, { ...base, notes: 'mine' }, { ...base, notes: 'theirs' }), { todo: { ...base, notes: 'mine' }, clash: ['notes'] });
// The same change on both sides is no clash; their new field stays.
assert.deepEqual(merge(base, { ...base, notes: 'same' }, { ...base, notes: 'same', from: '2027-02-01' }), { todo: { ...base, notes: 'same', from: '2027-02-01' }, clash: [] });

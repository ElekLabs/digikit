import assert from 'node:assert/strict';
import { test } from 'vitest';
import { orderRefusals, type ImportOrder } from '../src/import-order.ts';

const base: ImportOrder = {
  residentMajor: 5,
  written: ['dk_a', 'dk_menu', 'dk_toast'],
  declared: ['dk_a', 'dk_menu', 'dk_toast'],
  optional: ['dk_menu', 'dk_toast'],
};

const head = (change: Partial<ImportOrder>): ImportOrder => ({ ...base, ...change });

test('calls that no position depends on are added and removed freely', () => {
  const written = [...base.written, 'dk_popup'];
  assert.deepEqual(orderRefusals(base, head({ written, declared: [...written, 'dk_b'] })), []);
  const removed = head({ written: ['dk_menu', 'dk_toast'], declared: ['dk_menu', 'dk_toast'] });
  assert.deepEqual(orderRefusals(base, removed), []);
});

test('an optional import added, moved or removed is refused, and so is a name between the recorded ones', () => {
  const added = head({ written: [...base.written, 'dk_popup'], optional: [...base.optional, 'dk_popup'] });
  assert.equal(orderRefusals(base, added).length, 1);
  const reordered = head({ written: ['dk_a', 'dk_toast', 'dk_menu'], optional: ['dk_toast', 'dk_menu'] });
  assert.equal(orderRefusals(base, reordered).length, 2);
  const inserted = head({ written: ['dk_a', 'dk_new', 'dk_menu', 'dk_toast'] });
  assert.equal(orderRefusals(base, inserted).length, 1);
  const removed = head({ written: ['dk_a', 'dk_toast'], declared: ['dk_a', 'dk_toast'], optional: ['dk_toast'] });
  assert.equal(orderRefusals(base, removed).length, 1);
});

test('only a new RESIDENT_MAJOR frees the order', () => {
  const change = { written: ['dk_toast'], declared: ['dk_toast'], optional: ['dk_toast'] };
  assert.equal(orderRefusals(base, head(change)).length, 1);
  assert.deepEqual(orderRefusals(base, head({ ...change, residentMajor: 6 })), []);
});

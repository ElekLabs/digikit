import assert from 'node:assert/strict';
import { test } from 'vitest';
import { orderRefusals, type ImportOrder } from '../src/import-order.ts';

const base: ImportOrder = {
  version: '0.21.7',
  written: ['dk_a', 'dk_menu', 'dk_toast'],
  declared: ['dk_a', 'dk_menu', 'dk_toast'],
  optional: ['dk_menu', 'dk_toast'],
};

const head = (change: Partial<ImportOrder>): ImportOrder => ({ ...base, ...change });

test('calls added behind, recorded or not, are no refusal', () => {
  const written = [...base.written, 'dk_popup'];
  const added = head({ written, declared: [...written, 'dk_b'], optional: [...base.optional, 'dk_popup'] });
  assert.deepEqual(orderRefusals(base, added), []);
});

test('a reordered, inserted or removed optional import is refused', () => {
  const reordered = head({ written: ['dk_a', 'dk_toast', 'dk_menu'], optional: ['dk_toast', 'dk_menu'] });
  assert.equal(orderRefusals(base, reordered).length, 2);
  const inserted = head({ written: ['dk_a', 'dk_new', 'dk_menu', 'dk_toast'] });
  assert.equal(orderRefusals(base, inserted).length, 1);
  const removed = head({ written: ['dk_a', 'dk_toast'], declared: ['dk_a', 'dk_toast'], optional: ['dk_toast'] });
  assert.equal(orderRefusals(base, removed).length, 1);
});

test('a removed call that no position depends on is left to the version rules, and a new MINOR frees the order', () => {
  const removed = head({ written: ['dk_menu', 'dk_toast'], declared: ['dk_menu', 'dk_toast'] });
  assert.deepEqual(orderRefusals(base, removed), []);
  const next = head({ version: '0.22.0', written: ['dk_toast'], declared: ['dk_toast'], optional: ['dk_toast'] });
  assert.deepEqual(orderRefusals(base, next), []);
});

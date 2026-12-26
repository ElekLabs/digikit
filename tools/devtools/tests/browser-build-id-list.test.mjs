import assert from 'node:assert/strict';
import { test } from 'vitest';
import { withIdList } from '../../patchkit/browser_build/id-list.mjs';

test('the browser build passes the committed id list of the package to the pack', () => {
  const objects = { 'build/demo.dko.json': 'object' };
  const list = new TextEncoder().encode('machine pluck\n');
  assert.deepEqual(withIdList({ 'declared_ids.txt': list }, objects), {
    ...objects,
    'declared_ids.txt': 'machine pluck\n',
  });
  assert.deepEqual(withIdList({}, objects), objects);
});

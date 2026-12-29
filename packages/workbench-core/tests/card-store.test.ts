import assert from 'node:assert/strict';
import { test } from 'vitest';
import type { DkInfoFull, DkSession } from '@digi/dk-session';
import { listModules } from '../src/modules/card-store.ts';

test('a folder entry of LIST is no module file', async () => {
  const file = { path: 'modules/tool/a.dkm', size: 4, hash: '1'.repeat(64) };
  const folder = { path: 'modules/fx', size: 0, hash: '0'.repeat(64) };
  // with a listing the caller has, neither the session nor INFO is asked
  assert.deepEqual(await listModules({} as DkSession, {} as DkInfoFull, [folder, file]), [file]);
});

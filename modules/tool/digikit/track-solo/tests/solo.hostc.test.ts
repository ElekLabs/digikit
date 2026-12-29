import { buildCHarness } from '@digi/test-support/c-harness';
import path from 'node:path';
import { test } from 'vitest';

test('solo owner, built from the module C file', () => {
  const here = import.meta.dirname;
  buildCHarness({
    sources: [path.join(here, 'solo-driver.c'), path.join(here, '../src/c/solo.c')],
  }).run({ timeoutMs: 120_000 });
});

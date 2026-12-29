import { buildCHarness } from '@digi/test-support/c-harness';
import path from 'node:path';
import { test } from 'vitest';

test('project_text and project_query, built from the module C files', () => {
  const here = import.meta.dirname;
  buildCHarness({
    sources: [path.join(here, 'logic-driver.c'), path.join(here, '../src/c/project_text.c'), path.join(here, '../src/c/project_query.c')],
    includes: ['sdk/include'],
  }).run({ timeoutMs: 120_000 });
});

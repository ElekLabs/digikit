import { buildCHarness } from '@digi/test-support/c-harness';
import path from 'node:path';
import { test } from 'vitest';

test('track_names codec and grid_cursor, built from the module C files', () => {
  const here = import.meta.dirname;
  buildCHarness({
    sources: [path.join(here, 'logic-driver.c'), path.join(here, '../src/c/track_names.c'), path.join(here, '../src/c/grid_cursor.c'), 'runtime/apps/ui-components/src/text.c'],
    includes: ['sdk/include'],
  }).run({ timeoutMs: 120_000 });
});

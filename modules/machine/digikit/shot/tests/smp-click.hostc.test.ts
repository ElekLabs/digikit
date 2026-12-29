import { buildCHarness } from '@digi/test-support/c-harness';
import path from 'node:path';
import { test } from 'vitest';

test('the SMP click opens the list on the shown value and sets a pick as a turn', () => {
  const module = path.join(import.meta.dirname, '..');
  buildCHarness({
    sources: [path.join(module, 'tests/smp-click-host.c')],
    includes: ['sdk/include', path.join(module, 'src'), path.join(module, 'tests/stub')],
    // the declaration tables of module.c leave their reserved fields to zero
    warnings: ['-Wall', '-Wextra', '-Werror', '-Wno-missing-field-initializers'],
  }).run();
});

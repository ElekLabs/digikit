import path from 'node:path';
import { buildCHarness } from '@digi/test-support/c-harness';
import { test } from 'vitest';

test('a turn of PLAY and the end of a one-shot go as each case of the table says on the peer voice', () => {
  const module = path.join(import.meta.dirname, '..');
  buildCHarness({ sources: [path.join(module, 'tests/turn-ending-host.c')], includes: [path.join(module, 'src')] }).run({
    args: [path.join(module, 'tests/turn_ending_cases.txt')],
    timeoutMs: 10_000,
  });
}, 40_000);

import { buildCHarness } from '@digi/test-support/c-harness';
import { test } from 'vitest';

test('ordinary input reaches each stock tail once, and consumed keys stop at their owner', () => {
  buildCHarness({
    sources: ['runtime/platform/tool-view/tests/key-route-host.c'],
    includes: ['sdk/include'],
  }).run({ timeoutMs: 10_000 });
}, 40_000);

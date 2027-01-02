import { buildCHarness, type CHarness } from '@digi/test-support/c-harness';
import path from 'node:path';
import { beforeAll, test } from 'vitest';

let harness: CHarness;

beforeAll(() => {
  harness = buildCHarness({
    sources: [path.join(import.meta.dirname, 'remote-pacing.c'), 'runtime/apps/ui-components/src/text.c', 'sdk/src/core/text.c'],
    includes: ['sdk/include'],
  });
});

test('remote pacing unit uses the C handler with a controlled block clock', () => {
  harness.run({ timeoutMs: 120_000 });
});

test('remote commands answer STATE, KEY and RELEASE, refuse malformed bodies and pass on core/input errors', () => {
  harness.run({ args: ['commands'], timeoutMs: 120_000 });
});

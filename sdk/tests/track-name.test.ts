import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';

import cases from '../gen/track-names.json' with { type: 'json' };

test('dk_track_name gives each track the name of the device model, in capitals', () => {
  const harness = buildCHarness({
    sources: ['sdk/tests/host/track_name_driver.c', 'runtime/apps/ui-components/src/text.c'],
    includes: ['sdk/include'],
    warnings: ['-Wall', '-Wextra', '-Werror'],
  });
  expect(harness.run({ timeoutMs: 60_000, args: cases.flatMap(([number, name]) => [String(number), String(name)]) }).status).toBe(0);
}, 120_000);

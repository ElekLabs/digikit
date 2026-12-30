import { expect, test } from 'vitest';
import { buildMantra } from './build-harness.ts';

test.each([
  ['mantra controls the tracks that are on and sends their steps in each pass', 'sync'],
  ['mantra makes the steps of a script at its ticks and drops old results', 'scripts'],
])('%s', (_, part) => {
  const harness = buildMantra({ driver: `mantra-${part}-driver.c`, folders: ['', 'track', 'passes', 'generator', 'settings'] });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);

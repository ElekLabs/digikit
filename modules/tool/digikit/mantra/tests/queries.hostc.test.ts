import { expect, test } from 'vitest';
import { buildMantra } from './build-harness.ts';

test('the query handlers map the settings and the state to the generated messages', () => {
  const harness = buildMantra({ driver: 'mantra_queries-driver.c', folders: ['', 'track', 'passes', 'generator', 'settings', 'workbench'] });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);

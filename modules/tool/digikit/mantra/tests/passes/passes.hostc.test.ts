import { expect, test } from 'vitest';
import { buildMantra } from '../build-harness.ts';

test.each([
  ['the queue of waiting passes', 'pass_queue'],
  ['the script runner: one job at a time', 'script_runner'],
])('%s', (_, owner) => {
  const harness = buildMantra({ driver: `passes/${owner}-driver.c`, folders: ['passes', 'generator'] });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);

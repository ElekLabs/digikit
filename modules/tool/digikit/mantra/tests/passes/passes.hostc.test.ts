import { expect, test } from 'vitest';
import { buildMantra } from '../build-harness.ts';

test('the script runner: one job at a time', () => {
  const harness = buildMantra({ driver: 'passes/script_runner-driver.c', folders: ['passes', 'generator'] });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);

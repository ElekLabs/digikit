import { expect, test } from 'vitest';
import { buildMantra } from '../build-harness.ts';

test('generators, built from the module C files', () => {
  const harness = buildMantra({ driver: 'generator/generators-driver.c', folders: ['generator'] });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);

import { expect, test } from 'vitest';
import { buildMantra } from '../build-harness.ts';

test.each([
  ['the queue of waiting tracks', 'track_queue'],
  ['the stored steps of a preview', 'pass_preview'],
  ['the pass maker: C generators, script jobs and previews', 'pass_maker'],
])('%s', (_, owner) => {
  const harness = buildMantra({ driver: `passes/${owner}-driver.c`, folders: ['passes', 'generator'] });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);

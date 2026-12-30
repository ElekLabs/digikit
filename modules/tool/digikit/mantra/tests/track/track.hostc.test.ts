import { expect, test } from 'vitest';
import { buildMantra } from '../build-harness.ts';

test.each([
  ['what is read of a track from the sequencer', 'track_reader'],
  ['the state of one track: claim, prepared passes and current steps', 'mantra_track'],
])('%s', (_, owner) => {
  const harness = buildMantra({ driver: `track/${owner}-driver.c`, folders: ['track', 'passes', 'generator'] });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);

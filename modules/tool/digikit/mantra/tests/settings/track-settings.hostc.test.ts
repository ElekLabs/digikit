import { expect, test } from 'vitest';
import { buildMantra } from '../build-harness.ts';

test('the stored settings of each track: the format, unreadable values, ranges, and the rules of a set', () => {
  const harness = buildMantra({ driver: 'settings/track_settings-driver.c', folders: ['settings', 'generator'] });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);
